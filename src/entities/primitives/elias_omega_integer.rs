use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Elias Omega coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EliasOmegaInteger {
    integral_value: i64,
}

impl EliasOmegaInteger {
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

    fn bit_length_of_unsigned(value: u64) -> usize {
        if value == 0 {
            0
        } else {
            (64 - value.leading_zeros()) as usize
        }
    }

    fn encode_groups(integral_value: i64) -> Vec<(u64, usize)> {
        let mut groups = Vec::new();
        let mut current_value: u64;
        let mut current_bit_length: usize;
        if integral_value == i64::MAX {
            current_value = 1u64 << 63;
            current_bit_length = 64;
        } else {
            current_value = (integral_value + 1) as u64;
            current_bit_length = Self::bit_length_of_unsigned(current_value);
        }
        while current_value != 1 {
            groups.push((current_value, current_bit_length));
            let next_value = (current_bit_length - 1) as u64;
            current_value = next_value;
            current_bit_length = Self::bit_length_of_unsigned(current_value);
        }
        groups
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
        let groups = Self::encode_groups(value);
        let mut total_bits = 1i64;
        for group in groups {
            total_bits += group.1 as i64;
        }
        Ok(total_bits)
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for EliasOmegaInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for EliasOmegaInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut state: u64 = 1;
        while bit_input_stream.read_bit()?.value() {
            if !(1..=63).contains(&state) {
                return Err(DcpError::invalid_argument(
                    "Elias Omega value out of range.",
                ));
            }
            let bits_to_read = state as usize;
            let next_bits = BitUtil::read_unsigned_long(bit_input_stream, bits_to_read)? as u64;
            if bits_to_read == 63 {
                if next_bits != 0 {
                    return Err(DcpError::invalid_argument(
                        "Elias Omega value out of range.",
                    ));
                }
                state = 1u64 << 63;
            } else {
                state = (1u64 << bits_to_read) | next_bits;
            }
        }
        Self::new((state - 1) as i64)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.integral_value == 0 {
            return bit_output_stream.write_bit(Bit::FALSE);
        }
        let groups = Self::encode_groups(self.integral_value);
        for group in groups.iter().rev() {
            BitUtil::write_unsigned_long(bit_output_stream, group.0 as i64, group.1)?;
        }
        bit_output_stream.write_bit(Bit::FALSE)
    }
}

impl std::fmt::Display for EliasOmegaInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
