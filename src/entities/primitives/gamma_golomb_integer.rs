use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::{EliasGammaInteger, GolombUtil};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Gamma-Golomb coded non-negative integer with parameter `m >= 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GammaGolombInteger {
    integral_value: i64,
    parameter: i64,
}

impl GammaGolombInteger {
    pub fn new(integral_value: i64, parameter: i64) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if parameter < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Gamma-Golomb parameter m must be >= 1. m: {parameter}"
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
                "Gamma-Golomb parameter m must be >= 1. m: {parameter}"
            )));
        }
        let quotient = value / parameter;
        let mut total_bits = EliasGammaInteger::size_in_bits_for_value(quotient)?;
        if parameter > 1 {
            total_bits = total_bits
                .checked_add(GolombUtil::truncated_binary_size_in_bits(
                    value % parameter,
                    parameter,
                )? as i64)
                .ok_or_else(|| DcpError::invalid_argument("Gamma-Golomb size out of range."))?;
        }
        Ok(total_bits)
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

impl BitStreamSerializable for GammaGolombInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let quotient = EliasGammaInteger::default()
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
        EliasGammaInteger::new(quotient)?.write_to(bit_output_stream)?;
        if self.parameter == 1 {
            return Ok(());
        }
        let remainder = self.integral_value % self.parameter;
        GolombUtil::write_truncated_binary(bit_output_stream, remainder, self.parameter)
    }
}

impl std::fmt::Display for GammaGolombInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
