use num_complex::Complex32;

pub trait AnalogModulator {
    fn process(&mut self, output: &mut Vec<Complex32>, data: &[f32]);
    fn process_new(&mut self, data: &[f32]) -> Vec<Complex32> {
        let mut output = Vec::with_capacity(data.len());
        self.process(&mut output, data);
        output
    }
}

pub trait AnalogDemodulator {
    fn process(&mut self, output: &mut Vec<f32>, data: &[Complex32]);
    fn process_new(&mut self, data: &[Complex32]) -> Vec<f32> {
        let mut output = Vec::with_capacity(data.len());
        self.process(&mut output, data);
        output
    }
}

impl<T: ?Sized + AnalogModulator> AnalogModulator for Box<T> {
    fn process(&mut self, output: &mut Vec<Complex32>, data: &[f32]) {
        (**self).process(output, data);
    }
}

impl<T: ?Sized + AnalogDemodulator> AnalogDemodulator for Box<T> {
    fn process(&mut self, output: &mut Vec<f32>, data: &[Complex32]) {
        (**self).process(output, data);
    }
}

pub mod fsk;
