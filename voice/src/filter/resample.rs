use crate::ffi::{VolkAllocator, VolkVec};
use crate::filter::Filter;
use num_complex::Complex32;
use std::num::NonZeroUsize;

fn build_polyphase_banks<Tap>(interp: usize, taps: &[Tap]) -> (Vec<VolkVec<Tap>>, usize)
where
    Tap: Copy + Default + std::ops::Mul<f32, Output = Tap>,
{
    let taps_per_branch = taps.len().div_ceil(interp);
    let bank = (0..interp)
        .map(|k| {
            let mut branch = VolkVec::with_capacity_in(taps_per_branch, VolkAllocator);
            for i in 0..taps_per_branch {
                let idx = k + i * interp;
                branch.push(if idx < taps.len() {
                    taps[idx] * interp as f32
                } else {
                    Tap::default()
                });
            }
            branch
        })
        .collect();
    (bank, taps_per_branch)
}

/// A polyphase rational resampler backed by VOLK SIMD kernels.
///
/// Resamples a signal by an integer ratio `interp / decim` using a polyphase
/// filter bank.  The prototype low-pass filter (supplied as `taps` to
/// [`new`][Resampler::new]) is split into `interp` branches; each branch is
/// applied to a strided view of the input at the appropriate output phase.
///
/// The same type-parameter dispatch as [`Fir`] applies: choose `Tap = f32`
/// for real-coefficient designs (the common case) and `Sample` to match your
/// signal type.
///
/// # Output length
///
/// For each input sample the resampler may produce 0 or more output samples
/// depending on the current phase.  Over a block of `n` input samples the
/// total output count converges to `floor(n * interp / decim)`.
///
/// [`Fir`]: crate::filter::Fir
pub struct Resampler<Tap, Sample> {
    interp: NonZeroUsize,
    decim: NonZeroUsize,
    taps_per_branch: usize,
    polyphase: Vec<VolkVec<Tap>>,
    samples: Vec<Sample>,
    sample_idx: usize,
    phase: usize,
}

impl<Tap, Sample> Resampler<Tap, Sample>
where
    Tap: Copy + Default + std::ops::Mul<f32, Output = Tap>,
    Sample: Default + Copy,
{
    /// Create a resampler with the given interpolation and decimation factors.
    ///
    /// `taps` should be a prototype low-pass filter designed for the
    /// *interpolated* sample rate.  A good starting point is
    /// [`taps::low_pass`] with `num_taps = interp * taps_per_branch` and
    /// `cutoff = 1 / (2 * max(interp, decim))` (normalised to 1 Hz sample
    /// rate).  The taps are automatically scaled by `interp` to preserve
    /// output amplitude.
    ///
    /// # Panics
    ///
    /// Panics if `taps` is empty.
    ///
    /// [`taps::low_pass`]: crate::filter::taps::low_pass
    pub fn new(interp: NonZeroUsize, decim: NonZeroUsize, taps: &[Tap]) -> Self {
        assert!(!taps.is_empty(), "Taps must be a populated slice");
        let (polyphase, taps_per_branch) = build_polyphase_banks(interp.get(), taps);
        let mut samples = Vec::with_capacity(taps.len() * 2);
        samples.resize(taps.len() * 2, Sample::default());
        Self {
            interp,
            decim,
            taps_per_branch,
            polyphase,
            samples,
            sample_idx: taps.len() - 1,
            phase: 0,
        }
    }
}

impl Filter<f32> for Resampler<f32, f32> {
    fn delay(&self) -> usize {
        self.taps_per_branch - 1
    }

    fn process(&mut self, output: &mut Vec<f32>, input: &[f32]) {
        for sample in input.iter() {
            self.sample_idx = self
                .sample_idx
                .checked_sub(1)
                .unwrap_or(self.taps_per_branch - 1);
            self.samples[self.sample_idx] = *sample;
            self.samples[self.sample_idx + self.taps_per_branch] = *sample;

            while self.phase < self.interp.get() {
                let mut out = 0.0_f32;
                unsafe {
                    crate::ffi::volk_32f_x2_dot_prod_32f_u(
                        &mut out as *mut _,
                        self.samples.as_ptr().add(self.sample_idx),
                        self.polyphase[self.phase].as_ptr(),
                        self.taps_per_branch as u32,
                    );
                }
                output.push(out);
                self.phase += self.decim.get();
            }
            self.phase -= self.interp.get();
        }
    }
}

impl Filter<Complex32> for Resampler<f32, Complex32> {
    fn delay(&self) -> usize {
        self.taps_per_branch - 1
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        for sample in input.iter() {
            self.sample_idx = self
                .sample_idx
                .checked_sub(1)
                .unwrap_or(self.taps_per_branch - 1);
            self.samples[self.sample_idx] = *sample;
            self.samples[self.sample_idx + self.taps_per_branch] = *sample;

            while self.phase < self.interp.get() {
                let mut out = Complex32::ZERO;
                unsafe {
                    crate::ffi::volk_32fc_32f_dot_prod_32fc_u(
                        &mut out as *mut _,
                        self.samples.as_ptr().add(self.sample_idx),
                        self.polyphase[self.phase].as_ptr(),
                        self.taps_per_branch as u32,
                    );
                }
                output.push(out);
                self.phase += self.decim.get();
            }
            self.phase -= self.interp.get();
        }
    }
}

impl Filter<Complex32> for Resampler<Complex32, Complex32> {
    fn delay(&self) -> usize {
        self.taps_per_branch - 1
    }

    fn process(&mut self, output: &mut Vec<Complex32>, input: &[Complex32]) {
        for sample in input.iter() {
            self.sample_idx = self
                .sample_idx
                .checked_sub(1)
                .unwrap_or(self.taps_per_branch - 1);
            self.samples[self.sample_idx] = *sample;
            self.samples[self.sample_idx + self.taps_per_branch] = *sample;

            while self.phase < self.interp.get() {
                let mut out = Complex32::ZERO;
                unsafe {
                    crate::ffi::volk_32fc_32fc_dot_prod_32fc_u(
                        &mut out as *mut _,
                        self.samples.as_ptr().add(self.sample_idx),
                        self.polyphase[self.phase].as_ptr(),
                        self.taps_per_branch as u32,
                    );
                }
                output.push(out);
                self.phase += self.decim.get();
            }
            self.phase -= self.interp.get();
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::filter::taps;
    use std::f32::consts::PI;

    fn assert_approx_eq(a: f32, b: f32, tol: f32) {
        assert!((a - b).abs() < tol, "expected {b}, got {a}");
    }

    fn design_taps(interp: usize, decim: usize, taps_per_branch: usize) -> Vec<f32> {
        let n = interp * taps_per_branch;
        let cutoff = 1.0 / (2.0 * interp.max(decim) as f32);
        taps::low_pass(n, cutoff, 1.0)
    }

    #[test]
    fn output_count_downsample() {
        // 1:2 — half as many outputs as inputs
        let taps = design_taps(1, 2, 32);
        let mut r = Resampler::<f32, f32>::new(
            NonZeroUsize::new(1).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            &taps,
        );
        let input = vec![0.0_f32; 100];
        let output = r.process_new(&input);
        assert_eq!(output.len(), 50);
    }

    #[test]
    fn output_count_upsample() {
        // 2:1 — twice as many outputs as inputs
        let taps = design_taps(2, 1, 16);
        let mut r = Resampler::<f32, f32>::new(
            NonZeroUsize::new(2).unwrap(),
            NonZeroUsize::new(1).unwrap(),
            &taps,
        );
        let input = vec![0.0_f32; 100];
        let output = r.process_new(&input);
        assert_eq!(output.len(), 200);
    }

    #[test]
    fn output_count_rational() {
        // 3:2 — 1.5× outputs
        let taps = design_taps(3, 2, 16);
        let mut r = Resampler::<f32, f32>::new(
            NonZeroUsize::new(3).unwrap(),
            NonZeroUsize::new(2).unwrap(),
            &taps,
        );
        let input = vec![0.0_f32; 100];
        let output = r.process_new(&input);
        assert_eq!(output.len(), 150); // floor(100 * 3 / 2)
    }

    #[test]
    fn dc_passthrough_downsample() {
        let interp = NonZeroUsize::new(1).unwrap();
        let decim = NonZeroUsize::new(2).unwrap();
        let taps = design_taps(interp.get(), decim.get(), 32);
        let delay = taps.len() - 1; // input-referred settling samples
        let n = delay + 200;
        let mut r = Resampler::<f32, f32>::new(interp, decim, &taps);
        let input = vec![1.0_f32; n];
        let output = r.process_new(&input);
        // After settling, DC should pass through with unity gain.
        let settled = &output[delay / decim..];
        for &s in settled {
            assert_approx_eq(s, 1.0, 0.01);
        }
    }

    #[test]
    fn passband_tone_complex() {
        // 2:3 downsample. Prototype cutoff = 1/6; effective passband edge = 1/3.
        // A tone at fs_in/8 is comfortably inside the passband.
        let interp = NonZeroUsize::new(2).unwrap();
        let decim = NonZeroUsize::new(3).unwrap();
        let taps = design_taps(interp.get(), decim.get(), 32);
        let delay = taps.len() - 1;
        let n_in = delay + 300;
        let fs_in = 1.0_f32;
        let freq = fs_in / 8.0;

        let input: Vec<Complex32> = (0..n_in)
            .map(|i| {
                let p = 2.0 * PI * freq * i as f32 / fs_in;
                Complex32::new(p.cos(), p.sin())
            })
            .collect();

        let mut r = Resampler::<f32, Complex32>::new(interp, decim, &taps);
        let output = r.process_new(&input);

        let settled_start = (delay * interp.get() / decim) + 10;
        let settled = &output[settled_start..];
        let mean_amp = settled.iter().map(|s| s.norm()).sum::<f32>() / settled.len() as f32;
        assert_approx_eq(mean_amp, 1.0, 0.1);
    }

    #[test]
    fn stopband_tone_complex() {
        // 2:3 downsample. Prototype cutoff = 1/6; effective passband edge = 1/3.
        // A tone at fs_in * 0.45 is well past the transition band and should
        // be heavily attenuated.
        let interp = NonZeroUsize::new(2).unwrap();
        let decim = NonZeroUsize::new(3).unwrap();
        let taps = design_taps(interp.get(), decim.get(), 32);
        let delay = taps.len() - 1;
        let n_in = delay + 300;
        let fs_in = 1.0_f32;
        let freq = fs_in * 0.45;

        let input: Vec<Complex32> = (0..n_in)
            .map(|i| {
                let p = 2.0 * PI * freq * i as f32 / fs_in;
                Complex32::new(p.cos(), p.sin())
            })
            .collect();

        let mut r = Resampler::<f32, Complex32>::new(interp, decim, &taps);
        let output = r.process_new(&input);

        let settled_start = (delay * interp.get() / decim) + 10;
        let settled = &output[settled_start..];
        let mean_amp = settled.iter().map(|s| s.norm()).sum::<f32>() / settled.len() as f32;
        assert!(mean_amp < 0.1, "stopband amplitude too high: {mean_amp}");
    }
}
