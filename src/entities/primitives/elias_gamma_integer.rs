use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Elias Gamma coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EliasGammaInteger {
    integral_value: i64,
}

impl EliasGammaInteger {
    pub fn new(integral_value: i64) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        Ok(Self { integral_value })
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub fn size_in_bits_for_value(value: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if value == i64::MAX {
            return Ok(127);
        }
        let shifted_value = (value + 1) as u64;
        let bit_length = 64 - shifted_value.leading_zeros() as i64;
        let leading_zero_bits = bit_length - 1;
        Ok(leading_zero_bits * 2 + 1)
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for EliasGammaInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for EliasGammaInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut leading_zero_bits: i64 = 0;
        while !bit_input_stream.read_bit()?.value() {
            leading_zero_bits += 1;
            if leading_zero_bits > 63 {
                return Err(DcpError::invalid_argument(
                    "Elias Gamma value out of range.",
                ));
            }
        }
        if leading_zero_bits == 63 {
            let remaining_bits = BitUtil::read_unsigned_long(bit_input_stream, 63)?;
            if remaining_bits != 0 {
                return Err(DcpError::invalid_argument(
                    "Elias Gamma value out of range.",
                ));
            }
            return Self::new(i64::MAX);
        }
        let remaining_bits =
            BitUtil::read_unsigned_long(bit_input_stream, leading_zero_bits as usize)?;
        let decoded_value = ((1u64 << leading_zero_bits) | remaining_bits as u64) - 1;
        Self::new(decoded_value as i64)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.integral_value == i64::MAX {
            for _ in 0..63 {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
            bit_output_stream.write_bit(Bit::TRUE)?;
            for _ in 0..63 {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
            return Ok(());
        }
        let shifted_value = (self.integral_value + 1) as u64;
        let bit_length = 64 - shifted_value.leading_zeros();
        let leading_zero_bits = bit_length - 1;
        for _ in 0..leading_zero_bits {
            bit_output_stream.write_bit(Bit::FALSE)?;
        }
        BitUtil::write_unsigned_long(bit_output_stream, shifted_value as i64, bit_length as usize)
    }
}

impl std::fmt::Display for EliasGammaInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
