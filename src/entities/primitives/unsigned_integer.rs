use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::constants::BITS_IN_A_INTEGER;
use crate::entities::entropy::EntropyUtil;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Unsigned integer backed by a signed 64-bit value for widths 0-63 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UnsignedInteger {
    size_in_bits: usize,
    integral_value: i64,
}

impl UnsignedInteger {
    pub fn new(integral_value: i64, size_in_bits: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        let maximum_value = EntropyUtil::find_maximum_value_representible(size_in_bits)?;
        if integral_value > maximum_value {
            return Err(DcpError::invalid_argument(format!(
                "Value cannot be greater than Maximum: {maximum_value}. Value: {integral_value}"
            )));
        }
        Ok(Self {
            integral_value,
            size_in_bits,
        })
    }

    pub fn with_size(size_in_bits: usize) -> Result<Self> {
        Self::new(0, size_in_bits)
    }

    pub fn from_bits(bits: &[Bit], size_in_bits: usize) -> Result<Self> {
        let max_size_in_bits = BITS_IN_A_INTEGER - 1;
        if size_in_bits > max_size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Given Size cannot be greater than Maximum: {max_size_in_bits}. Size: {size_in_bits}"
            )));
        }
        let mut integral_value: u64 = 0;
        let mut mask: u64 = 1u64 << size_in_bits;
        for bit in bits {
            mask >>= 1;
            if bit.value() {
                integral_value |= mask;
            }
        }
        Ok(Self {
            integral_value: integral_value as i64,
            size_in_bits,
        })
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }

    pub fn bits(&self) -> Vec<Bit> {
        let mut bits = Vec::with_capacity(self.size_in_bits);
        let mut mask: u64 = 1u64 << self.size_in_bits;
        while mask != 1 {
            mask >>= 1;
            bits.push(Bit::value_of((self.integral_value as u64 & mask) != 0));
        }
        bits
    }

    pub fn read_from_bits(
        bit_input_stream: &mut dyn BitInputStream,
        size_in_bits: usize,
    ) -> Result<Self> {
        let bits = bit_input_stream.read_bits(size_in_bits)?;
        Self::from_bits(&bits, size_in_bits)
    }
}

impl BitStreamSerializable for UnsignedInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        Self::read_from_bits(bit_input_stream, self.size_in_bits)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        bit_output_stream.write_bits(&self.bits())
    }
}

impl UnsignedInteger {
    /// Reads an unsigned integer of `size_in_bits` bits from the stream.
    pub fn read_with_size(
        bit_input_stream: &mut dyn BitInputStream,
        size_in_bits: usize,
    ) -> Result<Self> {
        Self::read_from_bits(bit_input_stream, size_in_bits)
    }
}

impl std::fmt::Display for UnsignedInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value())
    }
}
