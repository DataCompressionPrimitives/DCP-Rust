//! Data Compression Primitives (DCP) for Rust.
//!
//! A streaming bit-stream library ported from the DCP-Java reference
//! implementation.

#![forbid(unsafe_code)]

pub mod entities;
pub mod error;
pub mod io;
pub mod util;

pub use error::{DcpError, Result};
