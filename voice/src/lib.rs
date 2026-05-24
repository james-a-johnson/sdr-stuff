//! SIMD-accelerated complex baseband signal processing.
//!
//! This crate provides building blocks for processing `Complex32` signals
//! (and real `f32` signals) using VOLK (GNU Radio's Vector-Optimized Library
//! of Kernels) for SIMD-dispatched inner loops.
//!
//! # Core abstractions
//!
//! All processing types implement [`filter::Filter<Sample>`], which exposes
//! a streaming [`process`][filter::Filter::process] method that appends
//! output samples to a caller-supplied `Vec`.
//!
//! # Filter types
//!
//! | Type | Description |
//! |------|-------------|
//! | [`filter::Fir<Tap, Signal>`] | FIR filter with real or complex taps |
//! | [`filter::Resampler<Tap, Signal>`] | Polyphase rational resampler |
//! | [`filter::Rotator`] | Frequency shift (VOLK-accelerated phasor) |
//!
//! # Filter design
//!
//! The [`filter::taps`] module provides windowed-sinc and arbitrary magnitude-response
//! designers that return `Vec<f32>` tap vectors ready to pass to `Fir::new` or
//! `Resampler::new`.
//!
//! # Requirements
//!
//! Linking requires **libvolk** (`libvolk-dev` on Debian/Ubuntu).  Without it
//! the build will fail at the link step.

#![deny(clippy::all)]
#![feature(allocator_api)]
#![feature(never_type)]
pub mod ffi;
pub mod filter;
pub mod flow_graph;
pub mod modulation;
pub mod sdr;
