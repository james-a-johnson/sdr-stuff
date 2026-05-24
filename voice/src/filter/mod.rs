/// A streaming signal-processing filter.
///
/// The generic parameter `Sample` is the element type of both the input and
/// output signal (e.g. `f32` or `Complex32`).
pub trait Filter<Sample> {
    /// Group delay introduced by this filter, in samples.
    ///
    /// For FIR filters this is `num_taps` rounded down; for
    /// zero-delay processors such as [`Rotator`] it is `0`.
    ///
    /// [`Rotator`]: crate::filter::Rotator
    fn delay(&self) -> usize;

    /// Process `input` and append the results to `output`.
    ///
    /// Appending rather than replacing allows callers to amortise allocation
    /// across multiple calls or to concatenate the output of several filter
    /// stages into a single buffer.
    fn process(&mut self, output: &mut Vec<Sample>, input: &[Sample]);

    /// Process `input` and return a freshly allocated output `Vec`.
    ///
    /// Convenience wrapper around [`process`][Self::process] for cases where
    /// a new allocation per call is acceptable.
    ///
    /// Default implementation allocates a new vector with `input.len()`
    /// capacity and passes that to [`Filter::process`].
    fn process_new(&mut self, input: &[Sample]) -> Vec<Sample> {
        let mut data = Vec::with_capacity(input.len());
        self.process(&mut data, input);
        data
    }
}

impl<S, T: ?Sized + Filter<S>> Filter<S> for Box<T> {
    fn delay(&self) -> usize {
        (**self).delay()
    }

    fn process(&mut self, output: &mut Vec<S>, input: &[S]) {
        (**self).process(output, input);
    }
}

pub mod fir;
pub mod iir;
pub mod resample;
pub mod rotator;
pub mod taps;

pub use fir::Fir;
pub use iir::Deemphasis;
pub use resample::Resampler;
pub use rotator::Rotator;
