use crate::filter::Filter;
use num_complex::Complex32;
use std::f32::consts::PI;

/// Shifts the frequency of a complex signal by `freq` Hz using VOLK's
/// vectorised rotator kernel.
///
/// Each sample is multiplied by a rotating phasor `e^(j·2π·freq·n/fs)`,
/// translating the spectrum up (positive `freq`) or down (negative `freq`)
/// by that amount. The filter has zero delay.
///
/// The phasor is renormalised after every call to `process` to prevent
/// magnitude drift from floating-point accumulation.
#[derive(Debug, Clone, Copy)]
pub struct Rotator {
    phase: Complex32,
    phase_inc: Complex32,
}

impl Rotator {
    /// Create a rotator that shifts the spectrum by `freq` Hz.
    ///
    /// Positive `freq` shifts up; negative `freq` shifts down.
    /// Both `freq` and `sample_rate` must use the same unit (e.g. Hz).
    pub fn new(freq: f32, sample_rate: f32) -> Self {
        let angle = 2.0 * PI * freq / sample_rate;
        Self {
            phase: Complex32::new(1.0, 0.0),
            phase_inc: Complex32::new(angle.cos(), angle.sin()),
        }
    }
}

impl std::fmt::Display for Rotator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "phase_inc: {}", self.phase_inc)
    }
}

impl Filter<Complex32> for Rotator {
    fn delay(&self) -> usize {
        0
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        if input.is_empty() {
            return;
        }
        output.reserve(input.len());
        unsafe {
            let out_ptr = output.as_mut_ptr().add(output.len());
            crate::ffi::volk_32fc_s32fc_x2_rotator_32fc_u(
                out_ptr,
                input.as_ptr(),
                self.phase_inc,
                &mut self.phase,
                input.len() as u32,
            );
            output.set_len(output.len() + input.len());
        }
        self.phase /= self.phase.norm();
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::f32::consts::PI;

    fn assert_approx_eq(a: f32, b: f32, tol: f32) {
        assert!((a - b).abs() < tol, "expected {b}, got {a}");
    }

    #[test]
    fn zero_shift_is_identity() {
        let mut rotator = Rotator::new(0.0, 8000.0);
        let input: Vec<Complex32> = (0..8)
            .map(|i| Complex32::new(i as f32, -(i as f32)))
            .collect();
        let output = rotator.process_new(&input);
        for (a, b) in input.iter().zip(output.iter()) {
            assert_approx_eq(a.re, b.re, 1e-6);
            assert_approx_eq(a.im, b.im, 1e-6);
        }
    }

    #[test]
    fn shift_moves_tone_to_dc() {
        // A tone at 1 000 Hz shifted down by 1 000 Hz should become DC,
        // i.e. a constant complex value with near-zero phase rotation.
        let sample_rate = 8000.0_f32;
        let freq = 1000.0_f32;
        let n = 512_usize;

        let tone: Vec<Complex32> = (0..n)
            .map(|i| {
                let phase = 2.0 * PI * freq * i as f32 / sample_rate;
                Complex32::new(phase.cos(), phase.sin())
            })
            .collect();

        let mut rotator = Rotator::new(-freq, sample_rate);
        let output = rotator.process_new(&tone);

        for s in &output {
            assert_approx_eq(s.re, 1.0, 1e-4);
            assert_approx_eq(s.im, 0.0, 1e-4);
        }
    }

    #[test]
    fn phase_continuous_across_calls() {
        // Splitting the input across two calls must produce the same output
        // as a single call — the rotator must preserve phase state between calls.
        let sample_rate = 8000.0_f32;
        let freq = 500.0_f32;
        let n = 256_usize;

        let input: Vec<Complex32> = (0..n)
            .map(|i| {
                let phase = 2.0 * PI * freq * i as f32 / sample_rate;
                Complex32::new(phase.cos(), phase.sin())
            })
            .collect();

        let mut r_single = Rotator::new(-freq, sample_rate);
        let expected = r_single.process_new(&input);

        let mut r_split = Rotator::new(-freq, sample_rate);
        let mut actual = Vec::with_capacity(n);
        r_split.process(&mut actual, &input[..128]);
        r_split.process(&mut actual, &input[128..]);

        for (a, b) in expected.iter().zip(actual.iter()) {
            assert_approx_eq(a.re, b.re, 1e-4);
            assert_approx_eq(a.im, b.im, 1e-4);
        }
    }
}
