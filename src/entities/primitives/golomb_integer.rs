use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::{GolombUtil, UnaryInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Golomb coded non-negative integer with parameter `m >= 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GolombInteger {
    integral_value: i64,
    parameter: i64,
}

impl GolombInteger {
    pub fn new(integral_value: i64, parameter: i64) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if parameter < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Golomb parameter m must be >= 1. m: {parameter}"
            )));
        }
        Ok(Self {
            integral_value,
            parameter,
        })
    }

    pub fn with_default_parameter(integral_value: i64) -> Result<Self> {
        Self::new(integral_value, 1)
    }

    pub fn size_in_bits_for_value(value: i64, parameter: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if parameter < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Golomb parameter m must be >= 1. m: {parameter}"
            )));
        }
        let quotient = value / parameter;
        if parameter == 1 {
            return quotient
                .checked_add(1)
                .ok_or_else(|| DcpError::invalid_argument("Golomb size out of range."));
        }
        let remainder = value % parameter;
        let truncated_bits = GolombUtil::truncated_binary_size_in_bits(remainder, parameter)?;
        quotient
            .checked_add(1)
            .and_then(|base| base.checked_add(truncated_bits as i64))
            .ok_or_else(|| DcpError::invalid_argument("Golomb size out of range."))
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn parameter(&self) -> i64 {
        self.parameter
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value, self.parameter)
    }
}

impl BitStreamSerializable for GolombInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let quotient = UnaryInteger::default()
            .read_from(bit_input_stream)?
            .value();
        if self.parameter == 1 {
            return Self::new(quotient, self.parameter);
        }
        let remainder = GolombUtil::read_truncated_binary(bit_input_stream, self.parameter)?;
        Self::new(
            GolombUtil::checked_combine(quotient, self.parameter, remainder)?,
            self.parameter,
        )
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let quotient = self.integral_value / self.parameter;
        UnaryInteger::new(quotient)?.write_to(bit_output_stream)?;
        if self.parameter == 1 {
            return Ok(());
        }
        let remainder = self.integral_value % self.parameter;
        GolombUtil::write_truncated_binary(bit_output_stream, remainder, self.parameter)
    }
}

impl std::fmt::Display for GolombInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
