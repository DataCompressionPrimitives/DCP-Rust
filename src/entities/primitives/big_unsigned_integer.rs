use num_bigint::{BigInt, Sign};

use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Arbitrary precision unsigned integer with a fixed bit width.
///
/// Serialized as the big-endian binary representation of the value using exactly
/// `size_in_bits` bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigUnsignedInteger {
    integral_value: BigInt,
    size_in_bits: usize,
}

impl BigUnsignedInteger {
    pub fn new(integral_value: BigInt, size_in_bits: usize) -> Result<Self> {
        if integral_value.sign() == Sign::Minus {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if integral_value.magnitude().bits() as usize > size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Value does not fit in given size. Value: {integral_value} Size: {size_in_bits}"
            )));
        }
        Ok(Self {
            integral_value,
            size_in_bits,
        })
    }

    pub fn with_size(size_in_bits: usize) -> Result<Self> {
        Self::new(BigInt::from(0), size_in_bits)
    }

    pub fn value(&self) -> &BigInt {
        &self.integral_value
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }
}

impl BitStreamSerializable for BigUnsignedInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut decoded_value = BigInt::from(0);
        for _ in 0..self.size_in_bits {
            decoded_value <<= 1;
            if bit_input_stream.read_bit()?.value() {
                decoded_value |= BigInt::from(1);
            }
        }
        Self::new(decoded_value, self.size_in_bits)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let bits = self.size_in_bits;
        for bit_iter in (0..bits).rev() {
            bit_output_stream.write_bit(Bit::value_of(
                self.integral_value.magnitude().bit(bit_iter as u64),
            ))?;
        }
        Ok(())
    }
}

impl std::fmt::Display for BigUnsignedInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
