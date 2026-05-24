use num_complex::Complex32;

use crate::{ffi::volk_32fc_x2_multiply_conjugate_32fc_u, modulation::AnalogDemodulator};

pub struct FSKDemodulator {
    gain: f32,
    buffer: Vec<Complex32>,
}

impl FSKDemodulator {
    pub fn new(gain: f32) -> Self {
        Self {
            gain,
            buffer: Vec::new(),
        }
    }
}

impl AnalogDemodulator for FSKDemodulator {
    fn process(&mut self, output: &mut Vec<f32>, data: &[Complex32]) {
        if data.len() <= 1 {
            // Can't produce any output in this case
            return;
        }
        self.buffer.resize(data.len() - 1, Complex32::ZERO);
        unsafe {
            volk_32fc_x2_multiply_conjugate_32fc_u(
                self.buffer.as_mut_ptr(),
                &data[1] as *const _,
                &data[0] as *const _,
                (data.len() - 1) as u32,
            );
        }
        for sample in self.buffer.iter() {
            let angle = f32::atan2(sample.im, sample.re);
            output.push(angle * self.gain);
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::modulation::AnalogDemodulator;
    use std::f32::consts::PI;

    fn complex_tone(freq: f32, sample_rate: f32, n: usize) -> Vec<Complex32> {
        (0..n)
            .map(|i| {
                let phase = 2.0 * PI * freq * i as f32 / sample_rate;
                Complex32::new(phase.cos(), phase.sin())
            })
            .collect()
    }

    #[test]
    fn constant_frequency_gives_constant_output() {
        // For a pure tone at frequency f, the discriminator computes
        // data[n+1] * conj(data[n]) = e^(j·2π·f/fs), whose angle is 2π·f/fs.
        // With gain = 1/(2π) the output is f/fs.
        let sample_rate = 8000.0_f32;
        let freq = 1000.0_f32;
        let mut demod = FSKDemodulator::new(1.0 / (2.0 * PI));
        let output = demod.process_new(&complex_tone(freq, sample_rate, 64));
        let expected = freq / sample_rate;
        assert_eq!(output.len(), 63);
        for &s in &output {
            assert!((s - expected).abs() < 1e-5, "expected {expected}, got {s}");
        }
    }

    #[test]
    fn gain_scales_output() {
        let input = complex_tone(1000.0, 8000.0, 32);
        let out1 = FSKDemodulator::new(1.0).process_new(&input);
        let out2 = FSKDemodulator::new(2.0).process_new(&input);
        for (&a, &b) in out1.iter().zip(out2.iter()) {
            assert!((b - 2.0 * a).abs() < 1e-5, "gain doubling failed: {a} * 2 != {b}");
        }
    }

    #[test]
    fn empty_input_produces_no_output() {
        assert!(FSKDemodulator::new(1.0).process_new(&[]).is_empty());
    }

    #[test]
    fn single_sample_produces_no_output() {
        assert!(FSKDemodulator::new(1.0)
            .process_new(&[Complex32::new(1.0, 0.0)])
            .is_empty());
    }

    #[test]
    fn repeated_calls_produce_identical_output() {
        // Regression: an earlier version used buffer.reserve() which grew the
        // internal buffer unboundedly, corrupting output on subsequent calls.
        let input = complex_tone(1000.0, 8000.0, 32);
        let mut demod = FSKDemodulator::new(1.0);
        let first = demod.process_new(&input);
        let second = demod.process_new(&input);
        assert_eq!(first.len(), second.len());
        for (&a, &b) in first.iter().zip(second.iter()) {
            assert!((a - b).abs() < 1e-6, "outputs differed: {a} vs {b}");
        }
    }
}
