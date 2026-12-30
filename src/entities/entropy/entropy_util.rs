use num_bigint::BigInt;

use crate::entities::constants::BITS_IN_A_INTEGER;
use crate::{DcpError, Result};

/// Bit-width and digit-count utilities shared by integer and entropy primitives.
pub struct EntropyUtil;

impl EntropyUtil {
    pub fn find_size_of_digits_to_hold(given_value: i64, base: i64) -> Result<usize> {
        if base <= 1 {
            return Err(DcpError::invalid_argument("Base must be greater than 1."));
        }
        if given_value == 0 {
            return Ok(1);
        }
        let mut digits = 0;
        let mut value = given_value;
        while value > 0 {
            value /= base;
            digits += 1;
        }
        Ok(digits)
    }

    pub(crate) fn find_size_of_bits_to_hold_with_complement(given_value: i64) -> usize {
        let mut bit_count = 0;
        let mut bit_shift_value = given_value as u64;
        while bit_shift_value != 0 {
            bit_shift_value >>= 1;
            bit_count += 1;
        }
        bit_count
    }

    pub fn find_size_of_bits_to_hold(given_value: i64) -> usize {
        let is_negative = given_value < 0;
        let bit_count = Self::find_size_of_bits_to_hold_with_complement(if is_negative {
            given_value.wrapping_neg()
        } else {
            given_value
        }) + usize::from(is_negative);
        bit_count
    }

    pub fn find_size_of_bits_to_hold_big(given_value: &BigInt) -> usize {
        let is_negative = given_value.sign() == num_bigint::Sign::Minus;
        let bit_count = given_value.magnitude().bits() as usize + usize::from(is_negative);
        bit_count
    }

    pub fn find_maximum_value_representible(size_in_bits: usize) -> Result<i64> {
        let min_size_in_bits = 0;
        let max_size_in_bits = BITS_IN_A_INTEGER - 1;
        if size_in_bits < min_size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Size lesser than Minimum. Size: {size_in_bits} Minimum: {min_size_in_bits}"
            )));
        }
        if size_in_bits > max_size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Size greater than Maximum. Size: {size_in_bits} Maximum: {max_size_in_bits}"
            )));
        }
        if size_in_bits == 0 {
            return Ok(0);
        }
        Ok(((!0u64) >> (64 - size_in_bits)) as i64)
    }

    pub fn find_maximum_value_representible_big(size_in_bits: usize) -> BigInt {
        (BigInt::from(1) << size_in_bits) - 1
    }
}
