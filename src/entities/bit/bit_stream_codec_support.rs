use num_bigint::BigInt;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::constants::BITS_IN_A_LONG;
use crate::entities::primitives::{BigUnsignedInteger, Decimal, Integer, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Stream helpers built on [`BitStreamSerializable`] primitives.
pub struct BitStreamCodecSupport;

impl BitStreamCodecSupport {
    pub fn write_unsigned(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        size_in_bits: usize,
    ) -> Result<()> {
        if size_in_bits <= BITS_IN_A_LONG - 1 {
            UnsignedInteger::new(value, size_in_bits)?.write_to(bit_output_stream)
        } else if size_in_bits == BITS_IN_A_LONG {
            BitUtil::write_unsigned_long(bit_output_stream, value, size_in_bits)
        } else {
            BigUnsignedInteger::new(BigInt::from(value), size_in_bits)?
                .write_to(bit_output_stream)
        }
    }

    pub fn read_unsigned(bit_input_stream: &mut dyn BitInputStream, size_in_bits: usize) -> Result<i64> {
        if size_in_bits <= BITS_IN_A_LONG - 1 {
            return Ok(UnsignedInteger::read_with_size(bit_input_stream, size_in_bits)?.value());
        }
        if size_in_bits == BITS_IN_A_LONG {
            return BitUtil::read_unsigned_long(bit_input_stream, size_in_bits);
        }
        let value = BigUnsignedInteger::with_size(size_in_bits)?
            .read_from(bit_input_stream)?
            .value()
            .clone();
        Ok(Self::big_int_to_wrapping_i64(&value))
    }

    fn big_int_to_wrapping_i64(value: &BigInt) -> i64 {
        let mut result: u64 = 0;
        let bytes = value.to_signed_bytes_le();
        for (index, byte) in bytes.iter().take(8).enumerate() {
            result |= (*byte as u64) << (8 * index);
        }
        result as i64
    }

    pub fn write_fixed_width(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        width: usize,
    ) -> Result<()> {
        Self::validate_fixed_width(width)?;
        BitUtil::write_unsigned_long(bit_output_stream, value, width)
    }

    pub fn read_fixed_width(
        bit_input_stream: &mut dyn BitInputStream,
        width: usize,
    ) -> Result<i64> {
        Self::validate_fixed_width(width)?;
        BitUtil::read_unsigned_long(bit_input_stream, width)
    }

    pub fn write_fixed_width_values(
        bit_output_stream: &mut dyn BitOutputStream,
        values: &[i64],
        width: usize,
    ) -> Result<()> {
        Self::validate_fixed_width(width)?;
        for &value in values {
            BitUtil::write_unsigned_long(bit_output_stream, value, width)?;
        }
        Ok(())
    }

    pub fn read_fixed_width_values(
        bit_input_stream: &mut dyn BitInputStream,
        count: usize,
        width: usize,
    ) -> Result<Vec<i64>> {
        Self::validate_fixed_width(width)?;
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            values.push(BitUtil::read_unsigned_long(bit_input_stream, width)?);
        }
        Ok(values)
    }

    pub fn read_fixed_width_into(
        bit_input_stream: &mut dyn BitInputStream,
        values: &mut [i64],
        width: usize,
    ) -> Result<()> {
        Self::validate_fixed_width(width)?;
        for value in values.iter_mut() {
            *value = BitUtil::read_unsigned_long(bit_input_stream, width)?;
        }
        Ok(())
    }

    pub fn write_signed(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        size_in_bits: usize,
    ) -> Result<()> {
        Integer::new(value, size_in_bits)?.write_to(bit_output_stream)
    }

    pub fn read_signed(
        bit_input_stream: &mut dyn BitInputStream,
        size_in_bits: usize,
    ) -> Result<i64> {
        Ok(Integer::with_size(size_in_bits)?.read_from(bit_input_stream)?.value())
    }

    pub fn checked_int_length(hint: Option<i64>, codec_name: &str) -> Result<usize> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(format!(
                    "{codec_name} length hint must be non-negative."
                )))
            }
        };
        if hint > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "{codec_name} length hint exceeds {}. Value: {hint}",
                i32::MAX
            )));
        }
        Ok(hint as usize)
    }

    pub fn read_bytes(bit_input_stream: &mut dyn BitInputStream, count: usize) -> Result<Vec<u8>> {
        let mut bytes = vec![0u8; count];
        bit_input_stream.read_bytes(&mut bytes)?;
        Ok(bytes)
    }

    pub fn write_int(bit_output_stream: &mut dyn BitOutputStream, value: i32) -> Result<()> {
        Self::write_signed(bit_output_stream, value as i64, 32)
    }

    pub fn read_int(bit_input_stream: &mut dyn BitInputStream) -> Result<i32> {
        Ok(Self::read_signed(bit_input_stream, 32)? as i32)
    }

    pub fn write_double(
        bit_output_stream: &mut dyn BitOutputStream,
        value: f64,
    ) -> Result<()> {
        Decimal::from_f64(value)?.write_to(bit_output_stream)
    }

    pub fn read_double(bit_input_stream: &mut dyn BitInputStream) -> Result<f64> {
        Decimal::default()
            .read_from(bit_input_stream)?
            .double_value()
    }

    pub fn write_doubles(
        bit_output_stream: &mut dyn BitOutputStream,
        values: &[f64],
    ) -> Result<()> {
        Self::write_int(bit_output_stream, values.len() as i32)?;
        for &value in values {
            Self::write_double(bit_output_stream, value)?;
        }
        Ok(())
    }

    pub fn read_doubles(bit_input_stream: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = Self::read_int(bit_input_stream)?;
        if count < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Negative value count: {count}"
            )));
        }
        let mut values = Vec::with_capacity(count as usize);
        for _ in 0..count {
            values.push(Self::read_double(bit_input_stream)?);
        }
        Ok(values)
    }

    pub fn write_bytes(
        bit_output_stream: &mut dyn BitOutputStream,
        bytes: &[u8],
    ) -> Result<()> {
        bit_output_stream.write_bytes(bytes)
    }

    pub fn write_little_endian(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        byte_count: usize,
    ) -> Result<()> {
        Self::validate_byte_count(byte_count)?;
        for byte_iter in 0..byte_count {
            bit_output_stream
                .write_byte(((value as u64 >> (8 * byte_iter)) & 0xFF) as u8)?;
        }
        Ok(())
    }

    pub fn read_little_endian(
        bit_input_stream: &mut dyn BitInputStream,
        byte_count: usize,
    ) -> Result<i64> {
        Self::validate_byte_count(byte_count)?;
        let mut value: u64 = 0;
        for byte_iter in 0..byte_count {
            value |= (bit_input_stream.read_byte()? as u64) << (8 * byte_iter);
        }
        Ok(value as i64)
    }

    fn validate_byte_count(byte_count: usize) -> Result<()> {
        if byte_count > 8 {
            return Err(DcpError::invalid_argument(format!(
                "Byte count must be in range 0-8. Byte count: {byte_count}"
            )));
        }
        Ok(())
    }

    fn validate_fixed_width(width: usize) -> Result<()> {
        if width > 64 {
            return Err(DcpError::invalid_argument(format!(
                "Fixed width must be in range 0-64. Width: {width}"
            )));
        }
        Ok(())
    }
}

