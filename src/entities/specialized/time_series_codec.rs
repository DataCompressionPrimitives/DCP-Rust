use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::{BitUtil, ZigZagUtil};
use crate::{DcpError, Result};

pub struct TimeSeriesCodec;

impl TimeSeriesCodec {
    pub fn delta_of_delta(values: &[i64]) -> Vec<i64> {
        if values.is_empty() {
            return Vec::new();
        }
        let mut result = vec![0i64; values.len()];
        result[0] = values[0];
        if values.len() == 1 {
            return result;
        }
        result[1] = values[1].wrapping_sub(values[0]);
        let mut previous_delta = result[1];
        for index in 2..values.len() {
            let delta = values[index].wrapping_sub(values[index - 1]);
            result[index] = delta.wrapping_sub(previous_delta);
            previous_delta = delta;
        }
        result
    }

    pub fn inverse_delta_of_delta(delta_of_delta: &[i64]) -> Vec<i64> {
        if delta_of_delta.is_empty() {
            return Vec::new();
        }
        let mut values = vec![0i64; delta_of_delta.len()];
        values[0] = delta_of_delta[0];
        if delta_of_delta.len() == 1 {
            return values;
        }
        let mut delta = delta_of_delta[1];
        values[1] = values[0].wrapping_add(delta);
        for index in 2..delta_of_delta.len() {
            delta = delta.wrapping_add(delta_of_delta[index]);
            values[index] = values[index - 1].wrapping_add(delta);
        }
        values
    }

    pub fn write_delta_of_delta(output: &mut dyn BitOutputStream, values: &[i64]) -> Result<()> {
        let encoded = Self::delta_of_delta(values);
        UnsignedInteger::new(encoded.len() as i64, 32)?.write_to(output)?;
        for &value in &encoded {
            BitUtil::write_unsigned_long(output, ZigZagUtil::zigzag_encode_long(value), 64)?;
        }
        Ok(())
    }

    pub fn read_delta_of_delta(input: &mut dyn BitInputStream) -> Result<Vec<i64>> {
        let count = UnsignedInteger::read_with_size(input, 32)?.value();
        if count < 0 || count > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Time-series count out of range: {count}"
            )));
        }
        let mut encoded = vec![0i64; count as usize];
        for value in encoded.iter_mut() {
            let encoded_value = BitUtil::read_unsigned_long(input, 64)?;
            *value = ZigZagUtil::zigzag_decode_long(encoded_value);
        }
        Ok(Self::inverse_delta_of_delta(&encoded))
    }

    pub fn write_xor_doubles(output: &mut dyn BitOutputStream, values: &[f64]) -> Result<()> {
        UnsignedInteger::new(values.len() as i64, 32)?.write_to(output)?;
        if values.is_empty() {
            return Ok(());
        }
        let mut previous = values[0].to_bits() as i64;
        BitUtil::write_unsigned_long(output, previous, 64)?;
        for &value in values.iter().skip(1) {
            let bits = value.to_bits() as i64;
            let xor = bits ^ previous;
            if xor == 0 {
                output.write_bit(Bit::FALSE)?;
            } else {
                output.write_bit(Bit::TRUE)?;
                let leading = (xor as u64).leading_zeros() as i32;
                let trailing = (xor as u64).trailing_zeros();
                let meaningful = 64 - leading - trailing as i32;
                UnsignedInteger::new(leading as i64, 6)?.write_to(output)?;
                UnsignedInteger::new((meaningful - 1) as i64, 6)?.write_to(output)?;
                BitUtil::write_unsigned_long(
                    output,
                    ((xor as u64) >> trailing) as i64,
                    meaningful as usize,
                )?;
            }
            previous = bits;
        }
        Ok(())
    }

    pub fn read_xor_doubles(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = UnsignedInteger::read_with_size(input, 32)?.value();
        if count < 0 || count > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Time-series count out of range: {count}"
            )));
        }
        let mut values = vec![0.0f64; count as usize];
        if values.is_empty() {
            return Ok(values);
        }
        let mut previous = BitUtil::read_unsigned_long(input, 64)?;
        values[0] = f64::from_bits(previous as u64);
        for value in values.iter_mut().skip(1) {
            let bits = if !input.read_bit()?.value() {
                previous
            } else {
                let leading = UnsignedInteger::read_with_size(input, 6)?.value() as i32;
                let meaningful = UnsignedInteger::read_with_size(input, 6)?.value() as i32 + 1;
                let trailing = 64 - leading - meaningful;
                if trailing < 0 || meaningful < 1 || meaningful > 64 {
                    return Err(DcpError::invalid_argument("Invalid XOR double window."));
                }
                let payload = BitUtil::read_unsigned_long(input, meaningful as usize)?;
                let xor = ((payload as u64) << trailing) as i64;
                previous ^ xor
            };
            *value = f64::from_bits(bits as u64);
            previous = bits;
        }
        Ok(values)
    }
}
