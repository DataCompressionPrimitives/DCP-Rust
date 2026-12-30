use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Even-Rodeh coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EvenRodehInteger {
    integral_value: i64,
}

impl EvenRodehInteger {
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

    fn bit_length_of(value: i64) -> usize {
        (64 - (value as u64).leading_zeros()) as usize
    }

    fn encode_chain(value: i64) -> Vec<i64> {
        let mut chain = Vec::new();
        let mut current_value = value;
        while current_value > 3 {
            chain.push(current_value);
            current_value = Self::bit_length_of(current_value) as i64;
        }
        chain
    }

    pub fn size_in_bits_for_value(value: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if value <= 3 {
            return Ok(3);
        }
        let chain = Self::encode_chain(value);
        let mut total_bits: i64 = 4;
        for &item in chain.iter().take(chain.len().saturating_sub(1)) {
            total_bits += Self::bit_length_of(item) as i64;
        }
        Ok(total_bits)
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for EvenRodehInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for EvenRodehInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut value = BitUtil::read_unsigned_long(bit_input_stream, 3)?;
        if value > 3 {
            loop {
                let continuation_bit = bit_input_stream.read_bit()?;
                if !continuation_bit.value() {
                    break;
                }
                if value > 63 {
                    return Err(DcpError::invalid_argument(
                        "Even-Rodeh value out of range.",
                    ));
                }
                let bits_to_read = value as usize - 1;
                if bits_to_read > 62 {
                    return Err(DcpError::invalid_argument(
                        "Even-Rodeh value out of range.",
                    ));
                }
                let next_bits = BitUtil::read_unsigned_long(bit_input_stream, bits_to_read)? as u64;
                value = ((1u64 << bits_to_read) | next_bits) as i64;
            }
        }
        Self::new(value)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.integral_value <= 3 {
            return BitUtil::write_unsigned_long(bit_output_stream, self.integral_value, 3);
        }
        let mut chain = Self::encode_chain(self.integral_value);
        let inner_value = chain.pop().expect("non-empty chain");
        BitUtil::write_unsigned_long(bit_output_stream, inner_value, 3)?;
        for &current_value in chain.iter().rev() {
            let bits_to_write = Self::bit_length_of(current_value) - 1;
            bit_output_stream.write_bit(Bit::TRUE)?;
            BitUtil::write_unsigned_long(bit_output_stream, current_value, bits_to_write)?;
        }
        bit_output_stream.write_bit(Bit::FALSE)
    }
}

impl std::fmt::Display for EvenRodehInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
