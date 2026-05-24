use crate::ffi::{VolkAllocator, VolkVec};
use crate::filter::Filter;

use num_complex::Complex32;

/// A direct-form FIR filter backed by VOLK SIMD kernels.
///
/// The type parameters select which VOLK dot-product kernel is used:
///
/// | `Tap`      | `Signal`   | VOLK kernel                          | Use case                    |
/// |------------|------------|--------------------------------------|-----------------------------|
/// | `f32`      | `f32`      | `volk_32f_x2_dot_prod_32f`           | Real filtering              |
/// | `f32`      | `Complex32`| `volk_32fc_32f_dot_prod_32fc`        | Complex filtering, real taps |
/// | `Complex32`| `Complex32`| `volk_32fc_32fc_dot_prod_32fc`       | Complex filtering, complex taps |
///
/// Both the tap and sample buffers are allocated through `VolkAllocator` so
/// that VOLK's SIMD paths can use aligned loads.
pub struct Fir<Tap, Signal> {
    taps: VolkVec<Tap>,
    samples: Vec<Signal>,
    sample_idx: usize,
}

impl<Tap: Copy, Signal: Default + Copy> Fir<Tap, Signal> {
    /// Create a new FIR filter from a slice of tap coefficients.
    ///
    /// The taps are copied into a VOLK-aligned buffer.  The signal history is
    /// zero-initialised, so the filter starts in a "cold" state with
    /// `delay()` samples of transient at the beginning of the output.
    pub fn new(taps: &[Tap]) -> Self {
        let mut ts = Vec::with_capacity_in(taps.len(), VolkAllocator);
        ts.extend_from_slice(taps);
        let mut samples = Vec::with_capacity(taps.len() * 2);
        samples.resize(taps.len() * 2, Signal::default());
        Self {
            taps: ts,
            samples,
            sample_idx: taps.len() - 1,
        }
    }

    /// Returns a reference to the tap coefficients.
    pub fn taps(&self) -> &[Tap] {
        self.taps.as_ref()
    }

    /// Returns a mutable reference to the tap coefficients.
    ///
    /// Modifying taps takes effect immediately on the next call to
    /// [`process`][crate::filter::Filter::process].
    pub fn taps_mut(&mut self) -> &mut [Tap] {
        self.taps.as_mut()
    }

    pub fn delay(&self) -> usize {
        self.taps.len() - 1
    }

    /// Push a single sample into the circular history buffer.
    ///
    /// This is called internally by `process` for each input sample.  It is
    /// exposed publicly for cases where the convolution step is handled
    /// externally (e.g. custom SIMD paths).
    #[inline]
    pub fn push_sample(&mut self, sample: Signal) {
        self.sample_idx = self
            .sample_idx
            .checked_sub(1)
            .unwrap_or(self.taps.len() - 1);
        self.samples[self.sample_idx] = sample;
        self.samples[self.sample_idx + self.taps.len()] = sample;
    }
}

impl<Tap: Copy, Signal: Default + Copy> From<&[Tap]> for Fir<Tap, Signal> {
    fn from(value: &[Tap]) -> Self {
        Self::new(value)
    }
}

impl Filter<f32> for Fir<f32, f32> {
    fn delay(&self) -> usize {
        Fir::delay(self)
    }

    fn process(&mut self, output: &mut Vec<f32>, input: &[f32]) {
        for sample in input.iter() {
            self.push_sample(*sample);
            let mut new_sample = 0.0_f32;
            unsafe {
                crate::ffi::volk_32f_x2_dot_prod_32f_u(
                    &mut new_sample as *mut f32,
                    self.samples.as_ptr().add(self.sample_idx),
                    self.taps.as_ptr(),
                    self.taps.len() as u32,
                );
            }
            output.push(new_sample);
        }
    }
}

impl Filter<Complex32> for Fir<f32, Complex32> {
    fn delay(&self) -> usize {
        Fir::delay(self)
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        for sample in input.iter() {
            self.push_sample(*sample);
            let mut new_sample = Complex32::ZERO;
            unsafe {
                crate::ffi::volk_32fc_32f_dot_prod_32fc_u(
                    &mut new_sample as *mut Complex32,
                    self.samples.as_ptr().add(self.sample_idx),
                    self.taps.as_ptr(),
                    self.taps.len() as u32,
                );
            }
            output.push(new_sample);
        }
    }
}

impl Filter<Complex32> for Fir<Complex32, Complex32> {
    fn delay(&self) -> usize {
        Fir::delay(self)
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        for sample in input.iter() {
            self.push_sample(*sample);
            let mut new_sample = Complex32::ZERO;
            unsafe {
                crate::ffi::volk_32fc_32fc_dot_prod_32fc_u(
                    &mut new_sample as *mut Complex32,
                    self.samples.as_ptr().add(self.sample_idx),
                    self.taps.as_ptr(),
                    self.taps.len() as u32,
                );
            }
            output.push(new_sample);
        }
    }
}

impl Filter<Complex32> for Fir<i16, Complex32> {
    fn delay(&self) -> usize {
        Fir::delay(self)
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        for sample in input.iter() {
            self.push_sample(*sample);
            let mut new_sample = Complex32::ZERO;
            unsafe {
                crate::ffi::volk_16i_32fc_dot_prod_32fc_u(
                    &mut new_sample as *mut Complex32,
                    self.samples.as_ptr().add(self.sample_idx),
                    self.taps.as_ptr(),
                    self.taps.len() as u32,
                );
            }
            output.push(new_sample);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn identity_fir_real() {
        let filter = [1.0, 0.0, 0.0];
        let mut filter = Fir::<f32, f32>::from(&filter[..]);
        let mut output = Vec::with_capacity(20);
        let input = [1.0_f32, 2.0, 3.0, 4.0];
        filter.process(&mut output, &input[..]);
        assert_eq!(output, &input);
    }

    #[test]
    fn identity_fir() {
        let filter = [1.0, 0.0, 0.0];
        let mut filter = Fir::<f32, Complex32>::from(&filter[..]);
        let mut output = Vec::with_capacity(20);
        let input = [
            Complex32::new(1.0, 2.0),
            Complex32::new(2.0, 3.0),
            Complex32::new(3.0, 4.0),
            Complex32::new(4.0, 5.0),
        ];
        filter.process(&mut output, &input[..]);
        assert_eq!(output, &input);
    }
}
