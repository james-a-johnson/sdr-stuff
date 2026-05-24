use crate::filter::Filter;

/// First-order IIR de-emphasis filter for FM broadcast audio.
///
/// FM transmitters apply a *pre-emphasis* high-frequency boost (a 6 dB/octave
/// rise above the corner frequency) to improve SNR over the air.  Receivers
/// must apply the inverse — a first-order RC low-pass — to restore a flat
/// audio spectrum and suppress the amplified high-frequency noise.
///
/// The transfer function is a leaky integrator:
///
/// ```text
/// y[n] = (1 − α) · x[n] + α · y[n−1]
/// ```
///
/// where `α = e^(−1 / (τ · Fs))` and τ is the time constant.
///
/// Standard time constants:
/// - **75 µs** — North America, South Korea, Japan
/// - **50 µs** — Europe, Australia, and most of the rest of the world
///
/// # Example
///
/// ```
/// use voice::filter::{Deemphasis, Filter};
///
/// // 75 µs de-emphasis at 32 kHz (North American FM broadcast)
/// let mut f = Deemphasis::new(75e-6, 32_000.0);
/// let out = f.process_new(&[1.0_f32; 64]);
/// ```
pub struct Deemphasis {
    alpha: f32,
    prev: f32,
}

impl Deemphasis {
    /// Create a de-emphasis filter.
    ///
    /// `tau` is the time constant in seconds (e.g. `75e-6` for 75 µs).
    /// `sample_rate` is in Hz.
    pub fn new(tau: f32, sample_rate: f32) -> Self {
        let alpha = (-1.0 / (tau * sample_rate)).exp();
        Self { alpha, prev: 0.0 }
    }
}

impl Filter<f32> for Deemphasis {
    /// De-emphasis has effectively zero group delay (it is a recursive filter).
    fn delay(&self) -> usize {
        0
    }

    fn process(&mut self, output: &mut Vec<f32>, input: &[f32]) {
        output.reserve(input.len());
        for &x in input {
            self.prev = (1.0 - self.alpha) * x + self.alpha * self.prev;
            output.push(self.prev);
        }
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
    fn dc_gain_is_unity() {
        // A de-emphasis filter is a low-pass; it must pass DC at unity gain.
        // Feed a long DC input and check the output settles to 1.0.
        let mut f = Deemphasis::new(75e-6, 32_000.0);
        let input = vec![1.0_f32; 2000];
        let out = f.process_new(&input);
        assert_approx_eq(*out.last().unwrap(), 1.0, 1e-3);
    }

    #[test]
    fn high_frequency_is_attenuated() {
        // At the corner frequency (1/(2π·τ) ≈ 2.12 kHz for 75 µs), gain ≈ −3 dB.
        // Well above that frequency the gain should fall off noticeably.
        let sample_rate = 32_000.0_f32;
        let tau = 75e-6_f32;
        let mut f = Deemphasis::new(tau, sample_rate);

        // Generate a tone at 10 kHz — well above the corner frequency.
        let freq = 10_000.0_f32;
        let n = 2000_usize;
        let input: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * freq * i as f32 / sample_rate).sin())
            .collect();
        let out = f.process_new(&input);

        // Measure RMS of the settled output (skip first 200 samples).
        let rms = (out[200..].iter().map(|&s| s * s).sum::<f32>() / (n - 200) as f32).sqrt();

        // Discrete-time gain: |H(e^jω)| = (1−α) / sqrt(1 − 2α·cos(ω) + α²)
        // where ω = 2π·f/Fs and α = e^(−1/(τ·Fs)).
        // This differs from the continuous-time formula 1/sqrt(1+(2πfτ)²)
        // due to frequency warping inherent in the bilinear/impulse-invariant
        // mapping from s-domain to z-domain.
        let alpha = (-1.0 / (tau * sample_rate)).exp();
        let omega = 2.0 * PI * freq / sample_rate;
        let expected_gain =
            (1.0 - alpha) / (1.0 - 2.0 * alpha * omega.cos() + alpha.powi(2)).sqrt();
        // RMS of a unit sine is 1/√2; attenuated RMS = expected_gain / √2.
        let expected_rms = expected_gain / 2.0_f32.sqrt();
        assert_approx_eq(rms, expected_rms, 0.02);
    }

    #[test]
    fn output_length_matches_input() {
        let mut f = Deemphasis::new(75e-6, 32_000.0);
        let input = vec![0.5_f32; 100];
        let out = f.process_new(&input);
        assert_eq!(out.len(), input.len());
    }

    #[test]
    fn state_is_preserved_across_calls() {
        // Splitting the input across two calls must give the same result as
        // a single call — the filter state must persist between invocations.
        let mut f_single = Deemphasis::new(75e-6, 32_000.0);
        let mut f_split = Deemphasis::new(75e-6, 32_000.0);

        let input = vec![1.0_f32; 200];
        let expected = f_single.process_new(&input);

        let mut actual = Vec::new();
        f_split.process(&mut actual, &input[..100]);
        f_split.process(&mut actual, &input[100..]);

        for (a, b) in expected.iter().zip(actual.iter()) {
            assert_approx_eq(*a, *b, 1e-6);
        }
    }
}
