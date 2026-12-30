//! Configurable cyclic redundancy checks and SHA-256 digest helpers.

pub mod crc;
pub mod sha256;

pub use crc::Crc;
pub use sha256::Sha256;
