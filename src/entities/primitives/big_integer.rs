use num_bigint::{BigInt, Sign};
use num_traits::Signed;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::Boolean;
use crate::entities::primitives::BigUnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Arbitrary precision signed integer with a fixed bit width.
///
/// Encoded in sign-magnitude form: one sign bit followed by the unsigned magnitude in
/// `size_in_bits - 1` bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigInteger {
    integral_value: BigInt,
    size_in_bits: usize,
}

impl BigInteger {
    pub fn new(integral_value: BigInt, size_in_bits: usize) -> Result<Self> {
        if size_in_bits < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Size must be at least 1. Size: {size_in_bits}"
            )));
        }
        let magnitude = integral_value.abs();
        if magnitude.bits() as usize > size_in_bits - 1 {
            return Err(DcpError::invalid_argument(format!(
                "Value does not fit in given size. Value: {integral_value} Size: {size_in_bits}"
            )));
        }
        Ok(Self {
            integral_value,
            size_in_bits,
        })
    }

    pub fn with_size(size_in_bits: usize) -> Result<Self> {
        Self::new(BigInt::from(0), size_in_bits)
    }

    pub fn value(&self) -> &BigInt {
        &self.integral_value
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }
}

impl BitStreamSerializable for BigInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let is_negative = Boolean::default().read_from(bit_input_stream)?.value();
        let magnitude = BigUnsignedInteger::with_size(self.size_in_bits - 1)?
            .read_from(bit_input_stream)?
            .value()
            .clone();
        Self::new(
            if is_negative { -magnitude } else { magnitude },
            self.size_in_bits,
        )
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let is_negative = self.integral_value.sign() == Sign::Minus;
        Boolean::new(is_negative).write_to(bit_output_stream)?;
        let magnitude = self.integral_value.abs();
        BigUnsignedInteger::new(magnitude, self.size_in_bits - 1)?
            .write_to(bit_output_stream)
    }
}

impl std::fmt::Display for BigInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
