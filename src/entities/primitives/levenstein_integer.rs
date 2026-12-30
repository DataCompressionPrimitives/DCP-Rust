use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Levenstein (Levenshtein) coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LevensteinInteger {
    integral_value: i64,
}

impl LevensteinInteger {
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

    fn floor_log2(value: i64) -> i64 {
        63 - (value as u64).leading_zeros() as i64
    }

    fn encode_levels(value: i64) -> Vec<(i64, usize)> {
        let mut levels = Vec::new();
        let mut current_value = value;
        while current_value > 1 {
            let width = Self::floor_log2(current_value);
            levels.push((current_value, width as usize));
            current_value = width;
        }
        levels
    }

    pub fn size_in_bits_for_value(value: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if value == 0 {
            return Ok(1);
        }
        let levels = Self::encode_levels(value);
        let mut total_bits: i64 = levels.len() as i64 + 2;
        for level in levels {
            total_bits += level.1 as i64;
        }
        Ok(total_bits)
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for LevensteinInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for LevensteinInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut group_count: usize = 0;
        while bit_input_stream.read_bit()?.value() {
            group_count += 1;
            if group_count > 64 {
                return Err(DcpError::invalid_argument(
                    "Levenstein value out of range.",
                ));
            }
        }
        if group_count == 0 {
            return Self::new(0);
        }
        let mut state: u64 = 1;
        for _ in 1..group_count {
            if state > 62 {
                return Err(DcpError::invalid_argument(
                    "Levenstein value out of range.",
                ));
            }
            let next_bits =
                BitUtil::read_unsigned_long(bit_input_stream, state as usize)? as u64;
            state = (1u64 << state) | next_bits;
        }
        Self::new(state as i64)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.integral_value == 0 {
            return bit_output_stream.write_bit(Bit::FALSE);
        }
        let levels = Self::encode_levels(self.integral_value);
        let group_count = levels.len() + 1;
        for _ in 0..group_count {
            bit_output_stream.write_bit(Bit::TRUE)?;
        }
        bit_output_stream.write_bit(Bit::FALSE)?;
        for level in levels.iter().rev() {
            BitUtil::write_unsigned_long(bit_output_stream, level.0, level.1)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for LevensteinInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
