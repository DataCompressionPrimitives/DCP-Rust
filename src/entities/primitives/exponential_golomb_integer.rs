use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::{EliasGammaInteger, GolombUtil};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Exponential-Golomb coded non-negative integer with order `k >= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExponentialGolombInteger {
    integral_value: i64,
    parameter: usize,
}

impl ExponentialGolombInteger {
    pub fn new(integral_value: i64, parameter: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if parameter > 63 {
            return Err(DcpError::invalid_argument(format!(
                "Exponential-Golomb order k must be in range 0-63. k: {parameter}"
            )));
        }
        Ok(Self {
            integral_value,
            parameter,
        })
    }

    pub fn with_default_parameter(integral_value: i64) -> Result<Self> {
        Self::new(integral_value, 0)
    }

    pub fn size_in_bits_for_value(value: i64, parameter: usize) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if parameter > 63 {
            return Err(DcpError::invalid_argument(format!(
                "Exponential-Golomb order k must be in range 0-63. k: {parameter}"
            )));
        }
        let quotient = if parameter == 63 {
            0
        } else {
            value >> parameter
        };
        EliasGammaInteger::size_in_bits_for_value(quotient)?
            .checked_add(parameter as i64)
            .ok_or_else(|| DcpError::invalid_argument("Exponential-Golomb size out of range."))
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn parameter(&self) -> usize {
        self.parameter
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value, self.parameter)
    }
}

impl BitStreamSerializable for ExponentialGolombInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let quotient = EliasGammaInteger::default()
            .read_from(bit_input_stream)?
            .value();
        if self.parameter == 0 {
            return Self::new(quotient, self.parameter);
        }
        let remainder = BitUtil::read_unsigned_long(bit_input_stream, self.parameter)?;
        if self.parameter == 63 {
            if quotient != 0 {
                return Err(DcpError::invalid_argument(
                    "Exponential-Golomb decoded value out of range.",
                ));
            }
            return Self::new(remainder, self.parameter);
        }
        if quotient > (i64::MAX >> self.parameter) {
            return Err(DcpError::invalid_argument(
                "Exponential-Golomb decoded value out of range.",
            ));
        }
        Self::new((quotient << self.parameter) | remainder, self.parameter)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        GolombUtil::write_gamma_with_raw_remainder(
            bit_output_stream,
            self.integral_value,
            self.parameter,
        )
    }
}

impl std::fmt::Display for ExponentialGolombInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
