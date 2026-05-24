use num_complex::Complex32;
use rtl_sdr_rs::RtlSdr as Device;

pub struct RtlSdr {
    inner: Device,
}

impl super::Sdr for RtlSdr {
    type Error = &'static str;
    type RxStream = RtlSdrRx;
    type TxStream = !;

    fn receive_stream(&mut self, freq: f64, sample: f64) -> Result<Self::RxStream, Self::Error> {
        todo!();
    }

    fn transmit_stream(&mut self, _freq: f64, _sample: f64) -> Result<Self::TxStream, Self::Error> {
        Err("rtl sdr does not support transmission")
    }
}

pub struct RtlSdrRx {}

impl super::Receiver for RtlSdrRx {
    type Error = &'static str;

    fn read(&mut self, _data: &mut [Complex32]) -> Result<usize, Self::Error> {
        todo!()
    }
}

pub fn first_available() -> Result<RtlSdr, &'static str> {
    rtl_sdr_rs::RtlSdr::open_first_available()
        .map(|inner| RtlSdr { inner })
        .map_err(|_| "no rtl sdr device found")
}
