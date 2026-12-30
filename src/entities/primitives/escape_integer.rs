use crate::entities::bit::BitStreamSerializable;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Escape coded non-negative integer using a sequence of fixed-width blocks.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EscapeInteger {
    integral_value: i64,
    block_bits: Vec<usize>,
}

impl EscapeInteger {
    pub fn new(integral_value: i64, block_bits: &[usize]) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if block_bits.is_empty() {
            return Err(DcpError::invalid_argument(
                "At least one block width is required.",
            ));
        }
        for &bits in block_bits {
            if !(1..=63).contains(&bits) {
                return Err(DcpError::invalid_argument(format!(
                    "Block width must be in range 1-63. Width: {bits}"
                )));
            }
        }
        Ok(Self {
            integral_value,
            block_bits: block_bits.to_vec(),
        })
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub fn block_bits(&self) -> Vec<usize> {
        self.block_bits.clone()
    }

    fn maximum_value(bits: usize) -> i64 {
        ((1u64 << bits) - 1) as i64
    }

    pub fn size_in_bits_for_value(value: i64, block_bits: &[usize]) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if block_bits.is_empty() {
            return Err(DcpError::invalid_argument(
                "At least one block width is required.",
            ));
        }
        for &bits in block_bits {
            if !(1..=63).contains(&bits) {
                return Err(DcpError::invalid_argument(format!(
                    "Block width must be in range 1-63. Width: {bits}"
                )));
            }
        }
        let mut remaining = value;
        let mut total_bits: i64 = 0;
        for (block_iter, &bits) in block_bits.iter().enumerate() {
            let max_value = Self::maximum_value(bits);
            let last_block = block_iter == block_bits.len() - 1;
            let max_data = if last_block { max_value } else { max_value - 1 };
            total_bits = total_bits
                .checked_add(bits as i64)
                .ok_or_else(|| DcpError::invalid_argument("Escape size out of range."))?;
            if remaining <= max_data {
                return Ok(total_bits);
            }
            if last_block {
                return Err(DcpError::invalid_argument(
                    "Value too large for configured Escape blocks.",
                ));
            }
            remaining -= max_value;
        }
        Err(DcpError::invalid_argument(
            "Value too large for configured Escape blocks.",
        ))
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value, &self.block_bits)
    }
}

impl BitStreamSerializable for EscapeInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut minimum_value: i64 = 0;
        for (block_iter, &bits) in self.block_bits.iter().enumerate() {
            let max_value = Self::maximum_value(bits);
            let last_block = block_iter == self.block_bits.len() - 1;
            let chunk = BitUtil::read_unsigned_long(bit_input_stream, bits)?;
            if !last_block && chunk == max_value {
                minimum_value = minimum_value.checked_add(max_value).ok_or_else(|| {
                    DcpError::invalid_argument("Escape decoded value out of range.")
                })?;
                continue;
            }
            let decoded_value = minimum_value
                .checked_add(chunk)
                .ok_or_else(|| DcpError::invalid_argument("Escape decoded value out of range."))?;
            return Self::new(decoded_value, &self.block_bits);
        }
        Err(DcpError::invalid_argument(
            "Escape code did not terminate within configured blocks.",
        ))
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let mut remaining = self.integral_value;
        for (block_iter, &bits) in self.block_bits.iter().enumerate() {
            let max_value = Self::maximum_value(bits);
            let last_block = block_iter == self.block_bits.len() - 1;
            let max_data = if last_block { max_value } else { max_value - 1 };
            if remaining <= max_data {
                return BitUtil::write_unsigned_long(bit_output_stream, remaining, bits);
            }
            BitUtil::write_unsigned_long(bit_output_stream, max_value, bits)?;
            remaining -= max_value;
        }
        Err(DcpError::invalid_argument(
            "Value too large for configured Escape blocks.",
        ))
    }
}

impl std::fmt::Display for EscapeInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
