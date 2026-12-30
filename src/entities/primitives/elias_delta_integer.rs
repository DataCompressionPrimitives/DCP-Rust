use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::EliasGammaInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Elias Delta coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EliasDeltaInteger {
    integral_value: i64,
}

impl EliasDeltaInteger {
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

    fn bit_length_of_shifted_value(value: i64) -> usize {
        if value == i64::MAX {
            return 64;
        }
        (64 - ((value + 1) as u64).leading_zeros()) as usize
    }

    pub fn size_in_bits_for_value(value: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        let bit_length = Self::bit_length_of_shifted_value(value);
        let leading_zero_bits = bit_length - 1;
        Ok(
            EliasGammaInteger::size_in_bits_for_value(leading_zero_bits as i64)?
                + leading_zero_bits as i64,
        )
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for EliasDeltaInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for EliasDeltaInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let leading_zero_bits = EliasGammaInteger::default()
            .read_from(bit_input_stream)?
            .value();
        if leading_zero_bits > 63 {
            return Err(DcpError::invalid_argument(
                "Elias Delta value out of range.",
            ));
        }
        if leading_zero_bits == 63 {
            let remaining_bits = BitUtil::read_unsigned_long(bit_input_stream, 63)?;
            if remaining_bits != 0 {
                return Err(DcpError::invalid_argument(
                    "Elias Delta value out of range.",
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
            EliasGammaInteger::new(63)?.write_to(bit_output_stream)?;
            return BitUtil::write_unsigned_long(bit_output_stream, 0, 63);
        }
        let shifted_value = (self.integral_value + 1) as u64;
        let bit_length = 64 - shifted_value.leading_zeros();
        let leading_zero_bits = bit_length - 1;
        EliasGammaInteger::new(leading_zero_bits as i64)?.write_to(bit_output_stream)?;
        BitUtil::write_unsigned_long(
            bit_output_stream,
            shifted_value as i64,
            leading_zero_bits as usize,
        )
    }
}

impl std::fmt::Display for EliasDeltaInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
