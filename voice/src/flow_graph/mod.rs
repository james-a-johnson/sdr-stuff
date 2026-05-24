//! This module provides a way to collect filters and modulators together.
//!
//! Similar to a gnu radio flow graph, [`ReceiveGraph`] allows you to connect
//! filters together to make a full analog radio chain.

pub mod receive;

pub use receive::{ReceiveBuilder, ReceiveGraph};
