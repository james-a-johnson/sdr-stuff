pub mod rtl;
pub mod socket;

use num_complex::Complex32;

pub trait Sdr {
    type Error;
    type RxStream: Receiver;
    type TxStream: Transmitter;

    fn receive_stream(&mut self, freq: f64, sample: f64) -> Result<Self::RxStream, Self::Error>;
    fn transmit_stream(&mut self, freq: f64, sample: f64) -> Result<Self::TxStream, Self::Error>;
}

pub trait Receiver {
    type Error;

    fn read(&mut self, data: &mut [Complex32]) -> Result<usize, Self::Error>;
}

pub trait Transmitter {
    type Error;

    fn write(&mut self, data: &[Complex32]) -> Result<usize, Self::Error>;
}

impl Receiver for ! {
    type Error = &'static str;

    fn read(&mut self, _data: &mut [Complex32]) -> Result<usize, Self::Error> {
        unreachable!("Called method on uninhabitable type")
    }
}

impl Transmitter for ! {
    type Error = &'static str;

    fn write(&mut self, _data: &[Complex32]) -> Result<usize, Self::Error> {
        unreachable!("Called method on uninhabitable type")
    }
}
