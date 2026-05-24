use crate::sdr::{Receiver, Sdr};
use num_complex::Complex32;
use std::net::SocketAddr;
use std::net::UdpSocket;

pub struct UDPSdr(SocketAddr);

impl UDPSdr {
    pub fn new(address: SocketAddr) -> Self {
        Self(address)
    }
}

pub struct UDPRxStream(UdpSocket);

impl Sdr for UDPSdr {
    type Error = std::io::Error;
    type RxStream = UDPRxStream;
    type TxStream = !;

    fn receive_stream(&mut self, _freq: f64, _sample: f64) -> Result<Self::RxStream, Self::Error> {
        let socket = UdpSocket::bind(&self.0)?;
        socket.set_read_timeout(Some(std::time::Duration::from_millis(500)))?;
        Ok(UDPRxStream(socket))
    }

    fn transmit_stream(&mut self, _freq: f64, _sample: f64) -> Result<Self::TxStream, Self::Error> {
        Err(std::io::Error::other(
            "UDPsdr does not support transmitting right now",
        ))
    }
}

impl Receiver for UDPRxStream {
    type Error = std::io::Error;

    fn read(&mut self, buf: &mut [Complex32]) -> Result<usize, Self::Error> {
        let byte_buf = unsafe {
            std::slice::from_raw_parts_mut(
                buf.as_mut_ptr() as *mut _,
                buf.len() * std::mem::size_of::<Complex32>(),
            )
        };
        let (len, _addr) = self.0.recv_from(byte_buf)?;
        assert!(
            len % std::mem::size_of::<Complex32>() == 0,
            "Received data length is not a multiple of Complex32 size"
        );
        Ok(len / std::mem::size_of::<Complex32>())
    }
}
