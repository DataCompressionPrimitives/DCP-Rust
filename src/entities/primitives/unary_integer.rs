use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Unary-coded non-negative integer: n one-bits followed by a terminating zero bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnaryInteger {
    integral_value: i64,
}

impl UnaryInteger {
    /// Upper bound guarding against accidental multi-gigabit unary expansion.
    pub const MAXIMUM_REASONABLE_VALUE: i64 = 1 << 20;

    pub fn new(integral_value: i64) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if integral_value > Self::MAXIMUM_REASONABLE_VALUE {
            return Err(DcpError::invalid_argument(format!(
                "Unary value exceeds reasonable limit {}. Value: {integral_value}",
                Self::MAXIMUM_REASONABLE_VALUE
            )));
        }
        Ok(Self { integral_value })
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn size_in_bits(&self) -> i64 {
        self.integral_value + 1
    }
}

impl Default for UnaryInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for UnaryInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let mut count: i64 = 0;
        while bit_input_stream.read_bit()?.value() {
            count += 1;
            if count > Self::MAXIMUM_REASONABLE_VALUE {
                return Err(DcpError::invalid_argument(format!(
                    "Unary value exceeds reasonable limit {}.",
                    Self::MAXIMUM_REASONABLE_VALUE
                )));
            }
        }
        Self::new(count)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        for _ in 0..self.integral_value {
            bit_output_stream.write_bit(Bit::TRUE)?;
        }
        bit_output_stream.write_bit(Bit::FALSE)
    }
}

impl std::fmt::Display for UnaryInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
