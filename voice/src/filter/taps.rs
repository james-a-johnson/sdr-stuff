use num_complex::Complex32;
use rustfft::FftPlanner;
use std::f32::consts::PI;

fn hamming(n: usize, num_taps: usize) -> f32 {
    0.54 - 0.46 * (2.0 * PI * n as f32 / (num_taps - 1) as f32).cos()
}

fn windowed_sinc(num_taps: usize, cutoff: f32, sample_rate: f32) -> Vec<f32> {
    let fc = cutoff / sample_rate;
    let center = (num_taps - 1) as f32 / 2.0;
    let mut taps: Vec<f32> = (0..num_taps)
        .map(|n| {
            let x = n as f32 - center;
            let sinc = if x == 0.0 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * x).sin() / (PI * x)
            };
            sinc * hamming(n, num_taps)
        })
        .collect();
    let sum: f32 = taps.iter().sum();
    taps.iter_mut().for_each(|t| *t /= sum);
    taps
}

/// Compute low-pass FIR taps using a Hamming-windowed sinc.
/// `cutoff` and `sample_rate` must use the same units (e.g. Hz).
pub fn low_pass(num_taps: usize, cutoff: f32, sample_rate: f32) -> Vec<f32> {
    windowed_sinc(num_taps, cutoff, sample_rate)
}

/// Compute FIR taps from a one-sided magnitude response via IFFT.
///
/// `bins` holds N/2+1 real magnitude values covering DC through Nyquist,
/// matching the one-sided layout produced by a real-to-complex FFT.  The
/// number of output taps equals `bins.len() * 2 - 2` (the full FFT length N).
///
/// ## Bin-to-frequency mapping
///
/// Given a sample rate `fs`, bin index `k` corresponds to the frequency:
///
/// ```text
/// f(k) = k * fs / N      where N = (bins.len() - 1) * 2
/// ```
///
/// So for a 33-element `bins` slice (N = 64) at 8 000 Hz sample rate:
///
/// | bin | frequency |
/// |-----|-----------|
/// | 0   | 0 Hz (DC) |
/// | 1   | 125 Hz    |
/// | 16  | 2 000 Hz  |
/// | 32  | 4 000 Hz (Nyquist) |
///
/// The first bin is always DC and the last is always Nyquist (fs/2).
/// Every bin in between is spaced `fs / N` Hz apart.
///
/// ## Windowing
///
/// The full Hermitian spectrum is reconstructed internally so the IFFT
/// output is purely real.  A Hamming window is applied after the IFFT to
/// reduce Gibbs ringing caused by sharp transitions between bins.
pub fn from_magnitude_response(bins: &[f32]) -> Vec<f32> {
    let n = (bins.len() - 1) * 2; // full FFT length

    // Build the full Hermitian spectrum from the one-sided magnitudes.
    let mut spectrum: Vec<Complex32> = Vec::with_capacity(n);
    spectrum.extend(bins.iter().map(|&m| Complex32::new(m, 0.0)));
    // Mirror bins[1..n/2] in reverse (skip DC and Nyquist, both purely real).
    spectrum.extend(
        bins[1..bins.len() - 1]
            .iter()
            .rev()
            .map(|&m| Complex32::new(m, 0.0)),
    );

    // IFFT.
    let mut planner = FftPlanner::new();
    let ifft = planner.plan_fft_inverse(n);
    ifft.process(&mut spectrum);

    // fftshift: rotate left by n/2 so the impulse is centred.
    spectrum.rotate_left(n / 2);

    // Extract real parts, apply Hamming window, and normalise by 1/n
    // (rustfft does not normalise the inverse transform).
    spectrum
        .iter()
        .enumerate()
        .map(|(i, c)| c.re / n as f32 * hamming(i, n))
        .collect()
}

/// Compute high-pass FIR taps using a Hamming-windowed sinc.
/// `num_taps` must be odd.
/// `cutoff` and `sample_rate` must use the same units (e.g. Hz).
pub fn high_pass(num_taps: usize, cutoff: f32, sample_rate: f32) -> Vec<f32> {
    assert!(
        num_taps % 2 == 1,
        "num_taps must be odd for high-pass filters"
    );
    let mut taps = windowed_sinc(num_taps, cutoff, sample_rate);
    for tap in taps.iter_mut() {
        *tap = -*tap;
    }
    taps[num_taps / 2] += 1.0;
    taps
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::filter::Filter;
    use crate::filter::fir::Fir;
    use num_complex::Complex32;

    fn assert_approx_eq(a: f32, b: f32, tol: f32) {
        assert!((a - b).abs() < tol, "expected {b}, got {a}");
    }

    /// Generate a complex exponential at `freq` Hz for `n_samples` samples.
    fn complex_tone(freq: f32, sample_rate: f32, n_samples: usize) -> Vec<Complex32> {
        (0..n_samples)
            .map(|n| {
                let phase = 2.0 * PI * freq * n as f32 / sample_rate;
                Complex32::new(phase.cos(), phase.sin())
            })
            .collect()
    }

    /// Average magnitude of the output after the filter has fully settled.
    fn steady_state_amplitude(output: &[Complex32], transient: usize) -> f32 {
        let steady = &output[transient..];
        steady.iter().map(|s| s.norm()).sum::<f32>() / steady.len() as f32
    }

    #[test]
    fn from_magnitude_response_low_pass() {
        // Build a brick-wall low-pass: pass DC through bin 16, block the rest.
        // FFT length = 64, so bins.len() = 33 (DC through Nyquist).
        let mut bins = vec![0.0_f32; 33];
        bins[0..=16].fill(1.0);
        let taps = from_magnitude_response(&bins);
        assert_eq!(taps.len(), 64);

        let sample_rate = 8000.0_f32;
        let mut filter = Fir::<f32, Complex32>::from(taps.as_slice());
        // 1 kHz = bin 8 of 64 at 8 kHz sample rate → well inside passband
        let output = filter.process_new(&complex_tone(1000.0, sample_rate, 256));
        assert_approx_eq(steady_state_amplitude(&output, taps.len()), 1.0, 0.1);
        // 3.5 kHz → well into stopband
        let mut filter = Fir::<f32, Complex32>::from(from_magnitude_response(&bins).as_slice());
        let output = filter.process_new(&complex_tone(3500.0, sample_rate, 256));
        assert!(
            steady_state_amplitude(&output, taps.len()) < 0.1,
            "stopband gain too high"
        );
    }

    #[test]
    fn low_pass_unity_dc_gain() {
        // Sum of LP taps = 1 (unity gain at DC)
        let taps = low_pass(65, 1000.0, 8000.0);
        let sum: f32 = taps.iter().sum();
        assert_approx_eq(sum, 1.0, 1e-5);
    }

    #[test]
    fn high_pass_unity_nyquist_gain() {
        // Alternating sum of HP taps ≈ 1 (unity gain at Nyquist).
        // Spectral inversion leaves a small residual (~0.03%) due to LP leakage at Nyquist.
        let taps = high_pass(65, 1000.0, 8000.0);
        let sum: f32 = taps
            .iter()
            .enumerate()
            .map(|(i, &t)| if i % 2 == 0 { t } else { -t })
            .sum();
        assert_approx_eq(sum, 1.0, 1e-3);
    }

    #[test]
    fn low_pass_filter_passes_low_freq() {
        let sample_rate = 8000.0_f32;
        let num_taps = 65;
        let mut filter =
            Fir::<f32, Complex32>::from(low_pass(num_taps, 2000.0, sample_rate).as_slice());
        // 500 Hz is well within the passband — expect near-unity gain
        let output = filter.process_new(&complex_tone(500.0, sample_rate, 200));
        assert_approx_eq(steady_state_amplitude(&output, num_taps), 1.0, 0.05);
    }

    #[test]
    fn low_pass_filter_attenuates_high_freq() {
        let sample_rate = 8000.0_f32;
        let num_taps = 65;
        let mut filter =
            Fir::<f32, Complex32>::from(low_pass(num_taps, 2000.0, sample_rate).as_slice());
        // 3500 Hz is well into the stopband — expect heavy attenuation
        let output = filter.process_new(&complex_tone(3500.0, sample_rate, 200));
        assert!(
            steady_state_amplitude(&output, num_taps) < 0.05,
            "LP stopband gain too high"
        );
    }

    #[test]
    fn high_pass_filter_passes_high_freq() {
        let sample_rate = 8000.0_f32;
        let num_taps = 65;
        let mut filter =
            Fir::<f32, Complex32>::from(high_pass(num_taps, 2000.0, sample_rate).as_slice());
        // 3500 Hz is well within the passband — expect near-unity gain
        let output = filter.process_new(&complex_tone(3500.0, sample_rate, 200));
        assert_approx_eq(steady_state_amplitude(&output, num_taps), 1.0, 0.05);
    }

    #[test]
    fn high_pass_filter_attenuates_low_freq() {
        let sample_rate = 8000.0_f32;
        let num_taps = 65;
        let mut filter =
            Fir::<f32, Complex32>::from(high_pass(num_taps, 2000.0, sample_rate).as_slice());
        // 500 Hz is well into the stopband — expect heavy attenuation
        let output = filter.process_new(&complex_tone(500.0, sample_rate, 200));
        assert!(
            steady_state_amplitude(&output, num_taps) < 0.05,
            "HP stopband gain too high"
        );
    }
}
