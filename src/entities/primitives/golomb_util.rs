use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::EliasGammaInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

pub(crate) struct GolombUtil;

impl GolombUtil {
    pub(crate) fn ceil_log2(divisor: i64) -> Result<usize> {
        if divisor < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Divisor must be >= 1. Divisor: {divisor}"
            )));
        }
        if divisor == 1 {
            return Ok(0);
        }
        Ok(64 - ((divisor - 1) as u64).leading_zeros() as usize)
    }

    pub(crate) fn threshold(bit_count: usize, divisor: i64) -> i64 {
        if bit_count == 0 {
            return 0;
        }
        if bit_count == 63 {
            return i64::MIN.wrapping_sub(divisor);
        }
        (1i64 << bit_count) - divisor
    }

    pub(crate) fn write_truncated_binary(
        bit_output_stream: &mut dyn BitOutputStream,
        remainder: i64,
        divisor: i64,
    ) -> Result<()> {
        let bit_count = Self::ceil_log2(divisor)?;
        if bit_count == 0 {
            return Ok(());
        }
        let threshold = Self::threshold(bit_count, divisor);
        if remainder < threshold {
            BitUtil::write_unsigned_long(bit_output_stream, remainder, bit_count - 1)
        } else {
            BitUtil::write_unsigned_long(bit_output_stream, remainder + threshold, bit_count)
        }
    }

    pub(crate) fn read_truncated_binary(
        bit_input_stream: &mut dyn BitInputStream,
        divisor: i64,
    ) -> Result<i64> {
        let bit_count = Self::ceil_log2(divisor)?;
        if bit_count == 0 {
            return Ok(0);
        }
        let threshold = Self::threshold(bit_count, divisor);
        if threshold == 0 {
            return BitUtil::read_unsigned_long(bit_input_stream, bit_count);
        }
        let first_bits = BitUtil::read_unsigned_long(bit_input_stream, bit_count - 1)?;
        if first_bits < threshold {
            return Ok(first_bits);
        }
        let extra_bit = bit_input_stream.read_bit()?.int_value();
        Ok(((first_bits << 1) | extra_bit) - threshold)
    }

    pub(crate) fn truncated_binary_size_in_bits(remainder: i64, divisor: i64) -> Result<usize> {
        let bit_count = Self::ceil_log2(divisor)?;
        if bit_count == 0 {
            return Ok(0);
        }
        let threshold = Self::threshold(bit_count, divisor);
        Ok(if remainder < threshold {
            bit_count - 1
        } else {
            bit_count
        })
    }

    pub(crate) fn write_gamma_with_raw_remainder(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        parameter: usize,
    ) -> Result<()> {
        let quotient = if parameter == 63 {
            0
        } else {
            value >> parameter
        };
        EliasGammaInteger::new(quotient)?.write_to(bit_output_stream)?;
        if parameter > 0 {
            BitUtil::write_unsigned_long(bit_output_stream, value, parameter)?;
        }
        Ok(())
    }

    pub(crate) fn checked_combine(quotient: i64, divisor: i64, remainder: i64) -> Result<i64> {
        quotient
            .checked_mul(divisor)
            .and_then(|product| product.checked_add(remainder))
            .ok_or_else(|| DcpError::invalid_argument("Decoded value out of range."))
    }
}
