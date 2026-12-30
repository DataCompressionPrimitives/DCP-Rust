use num_bigint::{BigInt, Sign};
use num_traits::{Signed, ToPrimitive};

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::BigInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Minimal arbitrary-precision decimal represented as an unscaled integer and a base-10 scale.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecimalNumber {
    unscaled_value: BigInt,
    scale: i32,
}

impl DecimalNumber {
    pub fn new(unscaled_value: BigInt, scale: i32) -> Self {
        Self {
            unscaled_value,
            scale,
        }
    }

    pub fn zero() -> Self {
        Self::new(BigInt::from(0), 0)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(DcpError::invalid_argument("Decimal value must not be empty."));
        }
        let (sign, rest) = if let Some(rest) = trimmed.strip_prefix('-') {
            (Sign::Minus, rest)
        } else if let Some(rest) = trimmed.strip_prefix('+') {
            (Sign::Plus, rest)
        } else {
            (Sign::Plus, trimmed)
        };
        let (mantissa, exponent) = match rest.find(['e', 'E']) {
            Some(index) => {
                let exponent: i32 = rest[index + 1..].parse().map_err(|_| {
                    DcpError::invalid_argument(format!("Invalid decimal exponent: {text}"))
                })?;
                (&rest[..index], exponent)
            }
            None => (rest, 0),
        };
        let (integer_part, fraction_part) = match mantissa.find('.') {
            Some(index) => (&mantissa[..index], &mantissa[index + 1..]),
            None => (mantissa, ""),
        };
        if integer_part.is_empty() && fraction_part.is_empty()
            || !integer_part.bytes().all(|byte| byte.is_ascii_digit())
            || !fraction_part.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(DcpError::invalid_argument(format!(
                "Invalid decimal value: {text}"
            )));
        }
        let digits = format!("{integer_part}{fraction_part}");
        let digits = if digits.is_empty() { "0" } else { &digits };
        let magnitude = BigInt::parse_bytes(digits.as_bytes(), 10)
            .ok_or_else(|| DcpError::invalid_argument(format!("Invalid decimal value: {text}")))?;
        let unscaled = if sign == Sign::Minus {
            -magnitude
        } else {
            magnitude
        };
        let scale = fraction_part.len() as i32 - exponent;
        Ok(Self::new(unscaled, scale))
    }

    pub fn unscaled_value(&self) -> &BigInt {
        &self.unscaled_value
    }

    pub const fn scale(&self) -> i32 {
        self.scale
    }

    pub fn to_plain_string(&self) -> String {
        let negative = self.unscaled_value.sign() == Sign::Minus;
        let digits = self.unscaled_value.abs().to_string();
        let sign_prefix = if negative { "-" } else { "" };
        if self.scale == 0 {
            return format!("{sign_prefix}{digits}");
        }
        if self.scale < 0 {
            let zeros = "0".repeat((-self.scale) as usize);
            return format!("{sign_prefix}{digits}{zeros}");
        }
        let scale = self.scale as usize;
        if digits.len() <= scale {
            let zeros = "0".repeat(scale - digits.len());
            format!("{sign_prefix}0.{zeros}{digits}")
        } else {
            let split = digits.len() - scale;
            format!("{sign_prefix}{}.{}", &digits[..split], &digits[split..])
        }
    }
}

impl std::fmt::Display for DecimalNumber {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.to_plain_string())
    }
}

/// Arbitrary precision decimal with fixed-width signed serialization.
///
/// The value is represented by its unscaled integer and decimal scale. Both are written in
/// sign-magnitude form using [`BigInteger`]: first the unscaled value in `value_bits` bits,
/// then the scale in `scale_bits` bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigDecimal {
    decimal_value: DecimalNumber,
    value_bits: usize,
    scale_bits: usize,
}

impl BigDecimal {
    pub fn new(decimal_value: DecimalNumber, value_bits: usize, scale_bits: usize) -> Result<Self> {
        if value_bits < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Value size must be at least 1. Size: {value_bits}"
            )));
        }
        if scale_bits < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Scale size must be at least 1. Size: {scale_bits}"
            )));
        }
        let unscaled_value = decimal_value.unscaled_value();
        if unscaled_value.abs().bits() as usize > value_bits - 1 {
            return Err(DcpError::invalid_argument(format!(
                "Unscaled value does not fit in given size. Value: {unscaled_value} Size: {value_bits}"
            )));
        }
        let scale_value = BigInt::from(decimal_value.scale());
        if scale_value.abs().bits() as usize > scale_bits - 1 {
            return Err(DcpError::invalid_argument(format!(
                "Scale does not fit in given size. Scale: {} Size: {scale_bits}",
                decimal_value.scale()
            )));
        }
        Ok(Self {
            decimal_value,
            value_bits,
            scale_bits,
        })
    }

    pub fn with_sizes(value_bits: usize, scale_bits: usize) -> Result<Self> {
        Self::new(DecimalNumber::zero(), value_bits, scale_bits)
    }

    pub fn parse(text: &str, value_bits: usize, scale_bits: usize) -> Result<Self> {
        Self::new(DecimalNumber::parse(text)?, value_bits, scale_bits)
    }

    pub fn value(&self) -> &DecimalNumber {
        &self.decimal_value
    }

    pub const fn value_bits(&self) -> usize {
        self.value_bits
    }

    pub const fn scale_bits(&self) -> usize {
        self.scale_bits
    }

    pub const fn size_in_bits(&self) -> usize {
        self.value_bits + self.scale_bits
    }
}

impl BitStreamSerializable for BigDecimal {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let unscaled_value = BigInteger::with_size(self.value_bits)?
            .read_from(bit_input_stream)?
            .value()
            .clone();
        let scale_value = BigInteger::with_size(self.scale_bits)?
            .read_from(bit_input_stream)?
            .value()
            .clone();
        let scale = scale_value.to_i32().ok_or_else(|| {
            DcpError::invalid_argument(format!("Decoded scale out of range. Scale: {scale_value}"))
        })?;
        Self::new(
            DecimalNumber::new(unscaled_value, scale),
            self.value_bits,
            self.scale_bits,
        )
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        BigInteger::new(
            self.decimal_value.unscaled_value().clone(),
            self.value_bits,
        )?
        .write_to(bit_output_stream)?;
        BigInteger::new(
            BigInt::from(self.decimal_value.scale()),
            self.scale_bits,
        )?
        .write_to(bit_output_stream)
    }
}

impl std::fmt::Display for BigDecimal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.decimal_value.to_plain_string())
    }
}

impl PartialEq<DecimalNumber> for BigDecimal {
    fn eq(&self, other: &DecimalNumber) -> bool {
        &self.decimal_value == other
    }
}
