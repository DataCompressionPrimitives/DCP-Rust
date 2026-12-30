use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::EntropyUtil;
use crate::entities::primitives::Boolean;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Signed sign-magnitude integer bit-stream primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Integer {
    unsigned_integer: UnsignedInteger,
    size_in_bits: usize,
    is_negative: bool,
}

impl Integer {
    pub fn new(integral_value: i64, size_in_bits: usize) -> Result<Self> {
        if size_in_bits < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Signed integer size must be at least 1. Size: {size_in_bits}"
            )));
        }
        let is_negative = integral_value < 0;
        let unsigned_int_value = if is_negative {
            integral_value.wrapping_neg()
        } else {
            integral_value
        };
        let size_in_bits_unsigned = size_in_bits - 1;
        let needed_size_in_bits = EntropyUtil::find_size_of_bits_to_hold(unsigned_int_value);
        if needed_size_in_bits > size_in_bits_unsigned {
            return Err(DcpError::invalid_argument(format!(
                "Size too small to Hold Value. NeededSize: {needed_size_in_bits} SizeUnsigned: {size_in_bits_unsigned}"
            )));
        }
        Ok(Self {
            size_in_bits,
            unsigned_integer: UnsignedInteger::new(unsigned_int_value, size_in_bits_unsigned)?,
            is_negative,
        })
    }

    pub fn with_size(size_in_bits: usize) -> Result<Self> {
        Self::new(0, size_in_bits)
    }

    pub const fn value(&self) -> i64 {
        let unsigned_value = self.unsigned_integer.value();
        if self.is_negative {
            unsigned_value.wrapping_neg()
        } else {
            unsigned_value
        }
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }
}

impl BitStreamSerializable for Integer {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        if self.size_in_bits < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Signed integer size must be at least 1. Size: {}",
                self.size_in_bits
            )));
        }
        let is_negative = bit_input_stream.read_bit()?.value();
        let read_integer =
            UnsignedInteger::read_with_size(bit_input_stream, self.size_in_bits - 1)?;
        let unsigned_value = read_integer.value();
        let integral_value = if is_negative {
            unsigned_value.wrapping_neg()
        } else {
            unsigned_value
        };
        Self::new(integral_value, read_integer.size_in_bits() + 1)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        Boolean::new(self.is_negative).write_to(bit_output_stream)?;
        self.unsigned_integer.write_to(bit_output_stream)
    }
}

impl std::fmt::Display for Integer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value())
    }
}
