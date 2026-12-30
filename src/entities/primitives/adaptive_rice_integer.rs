use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::{EliasGammaInteger, GolombUtil};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Adaptive Rice coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdaptiveRiceInteger {
    integral_value: i64,
    parameter: usize,
    next_parameter: usize,
}

impl AdaptiveRiceInteger {
    const QUOTIENT_LOW: i64 = 0;
    const QUOTIENT_HIGH: i64 = 7;
    const MAXIMUM_K: usize = 60;

    pub fn new(integral_value: i64, parameter: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if parameter > 63 {
            return Err(DcpError::invalid_argument(format!(
                "Adaptive Rice parameter k must be in range 0-63. k: {parameter}"
            )));
        }
        let quotient = if parameter == 63 {
            0
        } else {
            integral_value >> parameter
        };
        Ok(Self {
            integral_value,
            parameter,
            next_parameter: Self::adjust_parameter(parameter, quotient),
        })
    }

    pub fn with_parameter(parameter: usize) -> Result<Self> {
        Self::new(0, parameter)
    }

    fn adjust_parameter(parameter: usize, quotient: i64) -> usize {
        if quotient <= Self::QUOTIENT_LOW && parameter > 0 {
            return parameter - 1;
        }
        if quotient >= Self::QUOTIENT_HIGH && parameter < Self::MAXIMUM_K {
            return parameter + 1;
        }
        parameter
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn parameter(&self) -> usize {
        self.parameter
    }

    pub const fn next_parameter(&self) -> usize {
        self.next_parameter
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        let quotient = if self.parameter == 63 {
            0
        } else {
            self.integral_value >> self.parameter
        };
        EliasGammaInteger::size_in_bits_for_value(quotient)?
            .checked_add(self.parameter as i64)
            .ok_or_else(|| DcpError::invalid_argument("Adaptive Rice size out of range."))
    }
}

impl BitStreamSerializable for AdaptiveRiceInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let parameter_used = self.parameter;
        let quotient = EliasGammaInteger::default()
            .read_from(bit_input_stream)?
            .value();
        let decoded_value = if parameter_used == 0 {
            quotient
        } else {
            let remainder = BitUtil::read_unsigned_long(bit_input_stream, parameter_used)?;
            if parameter_used == 63 {
                if quotient != 0 {
                    return Err(DcpError::invalid_argument(
                        "Adaptive Rice decoded value out of range.",
                    ));
                }
                remainder
            } else {
                if quotient > (i64::MAX >> parameter_used) {
                    return Err(DcpError::invalid_argument(
                        "Adaptive Rice decoded value out of range.",
                    ));
                }
                (quotient << parameter_used) | remainder
            }
        };
        Self::new(decoded_value, parameter_used)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        GolombUtil::write_gamma_with_raw_remainder(
            bit_output_stream,
            self.integral_value,
            self.parameter,
        )
    }
}

impl std::fmt::Display for AdaptiveRiceInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
