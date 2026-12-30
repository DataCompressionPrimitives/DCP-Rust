//! Project-wide bit, byte and symbol constants.

pub const BITS_IN_A_BYTE: usize = 8;
pub const BITS_IN_A_SHORT: usize = 16;
pub const BYTES_IN_A_SHORT: usize = BITS_IN_A_SHORT / BITS_IN_A_BYTE;
pub const BITS_IN_AN_INT: usize = 32;
pub const BYTES_IN_AN_INT: usize = BITS_IN_AN_INT / BITS_IN_A_BYTE;
pub const BITS_IN_A_LONG: usize = 64;
pub const BYTES_IN_A_LONG: usize = BITS_IN_A_LONG / BITS_IN_A_BYTE;

/// Legacy names kept for compatibility with DCP-Java; they refer to the 64-bit long width.
pub const BYTES_IN_A_INTEGER: usize = BYTES_IN_A_LONG;
pub const BITS_IN_A_INTEGER: usize = BITS_IN_A_LONG;

pub const BYTES_IN_A_SEGMENT: usize = 8;
pub const BITS_IN_A_SEGMENT: usize = BITS_IN_A_BYTE * BYTES_IN_A_SEGMENT;

pub const SYMBOL_COUNT: usize = 1 << BITS_IN_A_BYTE;
pub const MAXIMUM_SYMBOL_VALUE: usize = SYMBOL_COUNT - 1;

pub const BYTES_IN_A_BUFFER: usize = 4096;
pub const BITS_IN_A_BUFFER: usize = BITS_IN_A_BYTE * BYTES_IN_A_BUFFER;
