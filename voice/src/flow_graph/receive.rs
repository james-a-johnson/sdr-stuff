use num_complex::Complex32;

use crate::filter::Filter;
use crate::modulation::AnalogDemodulator;

#[cfg(feature = "debug_rx")]
use std::fs;
#[cfg(feature = "debug_rx")]
use std::io::Write;

pub type DynamicFilter<T> = Box<dyn Filter<T>>;

/// Graph of filters and demodulator for an analong receive chain.
///
/// The only way to create a receive graph is by using the [`ReceiveBuilder`]. That
/// provides a builder pattern that ensures a valid graph is created.
///
/// # Debugging
/// Setting the `debug_rx` compile option will cause lots of debug output to
/// be generated in the `/tmp` directory. Each step of the debug graph will
/// write to a file with a name like `/tmp/rx_{step}.bin`. You can then
/// parse the data out and graph it to see exactly what is happening.
///
/// The format is just the raw data in native endian format. Either a list of
/// 32 bit floats or a list of tuples of 32 bit floats for the real and imaginary
/// parts of a complex value.
///
/// The data format is not encoded in the file anywhere. The name `{step}` part
/// of the file name is the name of the filter or demodulator used. You have to
/// correlate that with the file name to know what the specific structure of the
/// data is.
pub struct ReceiveGraph {
    pre_filters: Vec<DynamicFilter<Complex32>>,
    pre_names: Vec<&'static str>,
    pre_buffers: Vec<Vec<Complex32>>,
    demod: Box<dyn AnalogDemodulator>,
    demod_name: &'static str,
    demod_buf: Vec<f32>,
    post_filters: Vec<DynamicFilter<f32>>,
    post_names: Vec<&'static str>,
    post_buffers: Vec<Vec<f32>>,
}

impl ReceiveGraph {
    // TODO: Is this the right function signature for this API?
    pub fn process(&mut self, data: &[Complex32]) -> &[f32] {
        debug_assert_eq!(
            self.pre_filters.len(),
            self.pre_buffers.len(),
            "Mismatching complex filters and buffers",
        );
        debug_assert_eq!(
            self.pre_names.len(),
            self.pre_filters.len(),
            "Need names for each complex filter",
        );
        debug_assert!(
            !self.pre_filters.is_empty(),
            "Receive builder makes sure there is at least one pre filter",
        );
        debug_assert_eq!(
            self.post_filters.len(),
            self.post_buffers.len(),
            "Mismatching real filters and buffers",
        );
        debug_assert_eq!(
            self.post_names.len(),
            self.post_filters.len(),
            "Need names for each real filter",
        );
        debug_assert!(
            !self.post_filters.is_empty(),
            "Receiver builder makes sure there is at least one post filter",
        );

        #[cfg(feature = "debug_rx")]
        write_debug_complex("rx_input", data);

        self.clear_buffers();

        let complex_filter = &mut self.pre_filters[0];
        complex_filter.process(&mut self.pre_buffers[0], data);
        #[cfg(feature = "debug_rx")]
        write_debug_complex(&format!("rx_{}", self.pre_names[0]), &self.pre_buffers[0]);

        for (idx, filter) in self.pre_filters.iter_mut().enumerate().skip(1) {
            let [dst, src] = unsafe { self.pre_buffers.get_disjoint_unchecked_mut([idx, idx - 1]) };
            filter.process(dst, src);
            #[cfg(feature = "debug_rx")]
            write_debug_complex(&format!("rx_{}", self.pre_names[idx]), dst);
        }

        self.demod.process(
            &mut self.demod_buf,
            self.pre_buffers[self.pre_buffers.len() - 1].as_ref(),
        );

        #[cfg(feature = "debug_rx")]
        write_debug_real(&format!("rx_{}", self.demod_name), &self.demod_buf);

        let real_filter = &mut self.post_filters[0];
        real_filter.process(&mut self.post_buffers[0], &self.demod_buf);

        #[cfg(feature = "debug_rx")]
        write_debug_real(&format!("rx_{}", self.post_names[0]), &self.post_buffers[0]);

        for (idx, filter) in self.post_filters.iter_mut().enumerate().skip(1) {
            let [dst, src] =
                unsafe { self.post_buffers.get_disjoint_unchecked_mut([idx, idx - 1]) };
            filter.process(dst, src);
            #[cfg(feature = "debug_rx")]
            write_debug_real(&format!("rx_{}", self.post_names[idx]), dst);
        }

        self.post_buffers[self.post_buffers.len() - 1].as_ref()
    }

    fn clear_buffers(&mut self) {
        self.demod_buf.clear();
        self.pre_buffers.iter_mut().for_each(|b| b.clear());
        self.post_buffers.iter_mut().for_each(|b| b.clear());
    }
}

impl std::fmt::Debug for ReceiveGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReceiveGraph")
            .field("demod", &self.demod_name)
            .field("complex filters", &self.pre_names)
            .field("real filters", &self.post_names)
            .finish_non_exhaustive()
    }
}

#[derive(Default)]
pub struct ReceiveBuilder {
    pre: Vec<DynamicFilter<Complex32>>,
    pre_names: Vec<&'static str>,
    demod: Option<Box<dyn AnalogDemodulator>>,
    demod_name: Option<&'static str>,
    post: Vec<DynamicFilter<f32>>,
    post_names: Vec<&'static str>,
}

impl ReceiveBuilder {
    pub fn new() -> Self {
        ReceiveBuilder::default()
    }

    pub fn set_demodulator<T: 'static + AnalogDemodulator>(self, demod: T) -> Self {
        self.set_named_demodulator(demod, std::any::type_name::<T>())
    }

    pub fn set_named_demodulator<T: 'static + AnalogDemodulator>(
        mut self,
        demod: T,
        name: &'static str,
    ) -> Self {
        let boxed: Box<dyn AnalogDemodulator> = Box::new(demod);
        self.demod = Some(boxed);
        self.demod_name = Some(name);
        self
    }

    pub fn add_complex_filter<T: 'static + Filter<Complex32>>(self, filter: T) -> Self {
        self.add_named_complex_filter(filter, std::any::type_name::<T>())
    }

    pub fn add_named_complex_filter<T: 'static + Filter<Complex32>>(
        mut self,
        filter: T,
        name: &'static str,
    ) -> Self {
        let boxed: Box<dyn Filter<Complex32>> = Box::new(filter);
        self.pre.push(boxed);
        self.pre_names.push(name);
        self
    }

    pub fn add_real_filter<T: 'static + Filter<f32>>(self, filter: T) -> Self {
        self.add_named_real_filter(filter, std::any::type_name::<T>())
    }

    pub fn add_named_real_filter<T: 'static + Filter<f32>>(
        mut self,
        filter: T,
        name: &'static str,
    ) -> Self {
        let boxed: Box<dyn Filter<f32>> = Box::new(filter);
        self.post.push(boxed);
        self.post_names.push(name);
        self
    }

    pub fn build(self) -> ReceiveGraph {
        if self.demod.is_none() {
            panic!("Need to set a demodulator");
        }
        if self.pre.is_empty() {
            panic!("Need to set at least one complex filter");
        }
        if self.post.is_empty() {
            panic!("Need to set at least one real filter");
        }
        let demod = self.demod.unwrap();
        let mut pre_buffers = Vec::with_capacity(self.pre.len());
        pre_buffers.resize(self.pre.len(), Vec::new());
        let mut post_buffers = Vec::with_capacity(self.post.len());
        post_buffers.resize(self.post.len(), Vec::new());

        ReceiveGraph {
            pre_filters: self.pre,
            pre_names: self.pre_names,
            pre_buffers,
            demod,
            demod_name: self.demod_name.unwrap(),
            demod_buf: Vec::new(),
            post_filters: self.post,
            post_names: self.post_names,
            post_buffers,
        }
    }
}

#[cfg(feature = "debug_rx")]
fn write_debug_complex(name: &str, data: &[Complex32]) {
    let path = format!("/tmp/{}.bin", name);
    let mut input_data = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    for sample in data.iter() {
        input_data.write_all(&sample.re.to_ne_bytes()).unwrap();
        input_data.write_all(&sample.im.to_ne_bytes()).unwrap();
    }
}

#[cfg(feature = "debug_rx")]
fn write_debug_real(name: &str, data: &[f32]) {
    let path = format!("/tmp/{}.bin", name);
    let mut input_data = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    for sample in data.iter() {
        input_data.write_all(&sample.to_ne_bytes()).unwrap();
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::filter::{taps, Fir, Rotator};
    use crate::modulation::fsk::FSKDemodulator;
    use std::f32::consts::PI;

    fn basic_graph() -> ReceiveGraph {
        ReceiveBuilder::new()
            .add_complex_filter(Rotator::new(0.0, 8000.0))
            .set_demodulator(FSKDemodulator::new(1.0))
            .add_real_filter(Fir::<f32, f32>::new(&taps::low_pass(65, 2000.0, 8000.0)))
            .build()
    }

    #[test]
    #[should_panic(expected = "Need to set a demodulator")]
    fn build_requires_demodulator() {
        ReceiveBuilder::new()
            .add_complex_filter(Rotator::new(0.0, 8000.0))
            .add_real_filter(Fir::<f32, f32>::new(&taps::low_pass(65, 2000.0, 8000.0)))
            .build();
    }

    #[test]
    #[should_panic(expected = "Need to set at least one complex filter")]
    fn build_requires_complex_filter() {
        ReceiveBuilder::new()
            .set_demodulator(FSKDemodulator::new(1.0))
            .add_real_filter(Fir::<f32, f32>::new(&taps::low_pass(65, 2000.0, 8000.0)))
            .build();
    }

    #[test]
    #[should_panic(expected = "Need to set at least one real filter")]
    fn build_requires_real_filter() {
        ReceiveBuilder::new()
            .add_complex_filter(Rotator::new(0.0, 8000.0))
            .set_demodulator(FSKDemodulator::new(1.0))
            .build();
    }

    #[test]
    fn process_does_not_accumulate_across_calls() {
        // Regression: an earlier version did not clear output buffers between
        // calls, causing each call to append to the previous result.
        let mut graph = basic_graph();
        let input = vec![Complex32::new(1.0, 0.0); 64];
        let first_len = graph.process(&input).len();
        let second_len = graph.process(&input).len();
        assert_eq!(first_len, second_len, "output length grew between calls");
    }

    #[test]
    fn fsk_constant_frequency_demodulates_correctly() {
        // An FM signal at a fixed frequency produces a constant FSK discriminator
        // output equal to the instantaneous phase increment. With gain = 1/(2π)
        // the steady-state output converges to freq / sample_rate.
        let sample_rate = 8000.0_f32;
        let freq = 1000.0_f32;
        let n = 256_usize;
        let input: Vec<Complex32> = (0..n)
            .map(|i| {
                let phase = 2.0 * PI * freq * i as f32 / sample_rate;
                Complex32::new(phase.cos(), phase.sin())
            })
            .collect();
        let mut graph = ReceiveBuilder::new()
            .add_complex_filter(Rotator::new(0.0, sample_rate))
            .set_demodulator(FSKDemodulator::new(1.0 / (2.0 * PI)))
            .add_real_filter(Fir::<f32, f32>::new(&taps::low_pass(65, 3000.0, sample_rate)))
            .build();
        let output = graph.process(&input);
        let expected = freq / sample_rate;
        let settle = 65; // LP FIR transient length
        for &s in &output[settle..] {
            assert!((s - expected).abs() < 0.01, "expected {expected}, got {s}");
        }
    }

    #[test]
    fn debug_output_contains_concrete_type_names() {
        // Verifies that type_name::<T>() is captured before boxing — if it were
        // captured after, all names would show "Box<dyn Filter<...>>".
        let graph = basic_graph();
        let debug = format!("{graph:?}");
        assert!(debug.contains("Rotator"), "expected 'Rotator' in: {debug}");
        assert!(
            debug.contains("FSKDemodulator"),
            "expected 'FSKDemodulator' in: {debug}",
        );
    }

    #[test]
    fn custom_name_appears_in_debug_output() {
        let graph = ReceiveBuilder::new()
            .add_named_complex_filter(Rotator::new(0.0, 8000.0), "channel_filter")
            .set_demodulator(FSKDemodulator::new(1.0))
            .add_real_filter(Fir::<f32, f32>::new(&taps::low_pass(65, 2000.0, 8000.0)))
            .build();
        let debug = format!("{graph:?}");
        assert!(debug.contains("channel_filter"), "expected 'channel_filter' in: {debug}");
    }
}
