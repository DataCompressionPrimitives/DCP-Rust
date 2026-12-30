use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::primitives::EliasGammaInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Boldi-Vigna Zeta coded non-negative integer with parameter `1 <= k <= 15`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoldiVignaInteger {
    integral_value: i64,
    parameter: usize,
}

impl BoldiVignaInteger {
    pub fn new(integral_value: i64, parameter: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if !(1..=15).contains(&parameter) {
            return Err(DcpError::invalid_argument(format!(
                "Boldi-Vigna parameter k must be in range 1-15. k: {parameter}"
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

    fn floor_log2_of_shifted(value: i64) -> i64 {
        if value == i64::MAX {
            return 63;
        }
        let shifted = (value + 1) as u64;
        63 - shifted.leading_zeros() as i64
    }

    pub fn size_in_bits_for_value(value: i64, parameter: usize) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if !(1..=15).contains(&parameter) {
            return Err(DcpError::invalid_argument(format!(
                "Boldi-Vigna parameter k must be in range 1-15. k: {parameter}"
            )));
        }
        if parameter == 1 {
            return EliasGammaInteger::size_in_bits_for_value(value);
        }
        let floor_log2 = Self::floor_log2_of_shifted(value);
        let h = floor_log2 / parameter as i64;
        let hk = h * parameter as i64;
        let bit_count = hk + parameter as i64;
        let shifted_value = if value == i64::MAX {
            1u64 << 63
        } else {
            (value + 1) as u64
        };
        let threshold = 1u64 << hk;
        let remainder = shifted_value - threshold;
        let remainder_bits = if remainder < threshold {
            bit_count - 1
        } else {
            bit_count
        };
        h.checked_add(1)
            .and_then(|base| base.checked_add(remainder_bits))
            .ok_or_else(|| DcpError::invalid_argument("Boldi-Vigna size out of range."))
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

impl BitStreamSerializable for BoldiVignaInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        if self.parameter == 1 {
            let decoded_value = EliasGammaInteger::default()
                .read_from(bit_input_stream)?
                .value();
            return Self::new(decoded_value, 1);
        }
        let mut h: usize = 0;
        while !bit_input_stream.read_bit()?.value() {
            h += 1;
            if h > 64 {
                return Err(DcpError::invalid_argument(
                    "Boldi-Vigna value out of range.",
                ));
            }
        }
        let hk = h * self.parameter;
        if hk > 63 {
            return Err(DcpError::invalid_argument(
                "Boldi-Vigna value out of range.",
            ));
        }
        let threshold = 1u64 << hk;
        let bit_count = hk + self.parameter;
        let first_bits = BitUtil::read_unsigned_long(bit_input_stream, bit_count - 1)? as u64;
        let remainder = if first_bits < threshold {
            first_bits
        } else {
            let extra_bit = bit_input_stream.read_bit()?.int_value() as u64;
            ((first_bits << 1) | extra_bit) - threshold
        };
        let decoded_value = (threshold + remainder - 1) as i64;
        Self::new(decoded_value, self.parameter)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.parameter == 1 {
            return EliasGammaInteger::new(self.integral_value)?.write_to(bit_output_stream);
        }
        let floor_log2 = Self::floor_log2_of_shifted(self.integral_value);
        let h = floor_log2 / self.parameter as i64;
        let hk = h * self.parameter as i64;
        let bit_count = hk + self.parameter as i64;
        let shifted_value = if self.integral_value == i64::MAX {
            1u64 << 63
        } else {
            (self.integral_value + 1) as u64
        };
        let threshold = 1u64 << hk;
        let remainder = shifted_value - threshold;
        for _ in 0..h {
            bit_output_stream.write_bit(Bit::FALSE)?;
        }
        bit_output_stream.write_bit(Bit::TRUE)?;
        if remainder < threshold {
            BitUtil::write_unsigned_long(
                bit_output_stream,
                remainder as i64,
                (bit_count - 1) as usize,
            )
        } else {
            BitUtil::write_unsigned_long(
                bit_output_stream,
                (remainder + threshold) as i64,
                bit_count as usize,
            )
        }
    }
}

impl std::fmt::Display for BoldiVignaInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
