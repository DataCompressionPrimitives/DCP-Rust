//! Bit-level serialization primitives and codec contracts.

pub mod bit_buffer;
pub mod bit_stream_codec;
pub mod bit_stream_codec_support;
pub mod bit_stream_serializable;
pub mod progressive_hint;
pub mod seekable_chunk_codec;

pub use bit_buffer::BitBuffer;
pub use bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
pub use bit_stream_codec_support::BitStreamCodecSupport;
pub use bit_stream_serializable::BitStreamSerializable;
pub use progressive_hint::ProgressiveHint;
pub use seekable_chunk_codec::SeekableChunkCodec;

use crate::entities::constants::BITS_IN_A_SEGMENT;

/// A single bit value with boolean and bitwise helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bit(bool);

impl Bit {
    pub const FALSE: Bit = Bit(false);
    pub const TRUE: Bit = Bit(true);

    pub const fn value_of(bool_value: bool) -> Bit {
        if bool_value {
            Self::TRUE
        } else {
            Self::FALSE
        }
    }

    pub fn value_of_str(string_value: &str) -> crate::Result<Bit> {
        match string_value {
            "0" => Ok(Self::FALSE),
            "1" => Ok(Self::TRUE),
            _ => Err(crate::DcpError::invalid_argument(format!(
                "Value should be 0 or 1. Value: {string_value}"
            ))),
        }
    }

    pub fn value_of_char(char_value: char) -> crate::Result<Bit> {
        match char_value {
            '0' => Ok(Self::FALSE),
            '1' => Ok(Self::TRUE),
            _ => Err(crate::DcpError::invalid_argument(format!(
                "Value should be 0 or 1. Value: {char_value}"
            ))),
        }
    }

    pub fn value_of_long(int_value: i64) -> crate::Result<Bit> {
        match int_value {
            0 => Ok(Self::FALSE),
            1 => Ok(Self::TRUE),
            _ => Err(crate::DcpError::invalid_argument(format!(
                "Value should be 0 or 1. Value: {int_value}"
            ))),
        }
    }

    pub const fn value(self) -> bool {
        self.0
    }

    pub const fn int_value(self) -> i64 {
        if self.0 {
            1
        } else {
            0
        }
    }

    pub const fn to_bool(self) -> bool {
        self.0
    }
}

impl From<bool> for Bit {
    fn from(value: bool) -> Self {
        Self::value_of(value)
    }
}

impl From<Bit> for bool {
    fn from(bit: Bit) -> Self {
        bit.value()
    }
}

impl std::fmt::Display for Bit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(if self.0 { "1" } else { "0" })
    }
}

/// Returns the number of 64-bit segments needed to hold `size_in_bits` bits.
pub(crate) const fn size_in_segments(size_in_bits: usize) -> usize {
    (size_in_bits + (BITS_IN_A_SEGMENT - 1)) / BITS_IN_A_SEGMENT
}
