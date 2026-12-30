use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnaryInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Rice coded non-negative integer with parameter `k >= 0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiceInteger {
    integral_value: i64,
    parameter: usize,
}

impl RiceInteger {
    pub fn new(integral_value: i64, parameter: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if parameter > 63 {
            return Err(DcpError::invalid_argument(format!(
                "Rice parameter k must be in range 0-63. k: {parameter}"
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
                "Rice parameter k must be in range 0-63. k: {parameter}"
            )));
        }
        let quotient = if parameter == 63 {
            0
        } else {
            value >> parameter
        };
        quotient
            .checked_add(1)
            .and_then(|base| base.checked_add(parameter as i64))
            .ok_or_else(|| DcpError::invalid_argument("Rice size out of range."))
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

impl BitStreamSerializable for RiceInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let quotient = UnaryInteger::default().read_from(bit_input_stream)?.value();
        if self.parameter == 0 {
            return Self::new(quotient, self.parameter);
        }
        let remainder = BitUtil::read_unsigned_long(bit_input_stream, self.parameter)?;
        if self.parameter == 63 {
            if quotient != 0 {
                return Err(DcpError::invalid_argument(
                    "Rice decoded value out of range.",
                ));
            }
            return Self::new(remainder, self.parameter);
        }
        if quotient > (i64::MAX >> self.parameter) {
            return Err(DcpError::invalid_argument(
                "Rice decoded value out of range.",
            ));
        }
        Self::new((quotient << self.parameter) | remainder, self.parameter)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.parameter == 0 {
            return UnaryInteger::new(self.integral_value)?.write_to(bit_output_stream);
        }
        let quotient = if self.parameter == 63 {
            0
        } else {
            self.integral_value >> self.parameter
        };
        UnaryInteger::new(quotient)?.write_to(bit_output_stream)?;
        BitUtil::write_unsigned_long(bit_output_stream, self.integral_value, self.parameter)
    }
}

impl std::fmt::Display for RiceInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
