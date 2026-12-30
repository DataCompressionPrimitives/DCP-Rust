use crate::entities::bit::{Bit, BitStreamCodecSupport};
use crate::entities::constants::{BITS_IN_AN_INT, BITS_IN_A_BYTE, BITS_IN_A_LONG};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::ZigZagUtil;
use crate::{DcpError, Result};

const MAXIMUM_DECIMAL_EXPONENT: i32 = 18;

/// Educational Adaptive Lossless floating-Point (ALP) codec.
///
/// Chooses a decimal exponent so values become exact integers after multiplying by a power of ten.
/// Values that cannot be represented exactly at the chosen exponent fall back to their raw
/// IEEE-754 bits, preserving bit-exact round trips including negative zero, NaN and infinities.
#[derive(Clone, Copy, Debug, Default)]
pub struct AlpCodec;

impl AlpCodec {
    fn scale_for(exponent: i32) -> f64 {
        let mut scale = 1.0f64;
        for _ in 0..exponent {
            scale *= 10.0f64;
        }
        scale
    }

    fn java_round_double(value: f64) -> i64 {
        if value.is_nan() {
            return 0;
        }
        if value.is_infinite() {
            return if value.is_sign_positive() {
                i64::MAX
            } else {
                i64::MIN
            };
        }
        const LONG_MAX_AS_DOUBLE: f64 = 9_223_372_036_854_776_000.0;
        if value >= LONG_MAX_AS_DOUBLE {
            return i64::MAX;
        }
        if value <= -LONG_MAX_AS_DOUBLE {
            return i64::MIN;
        }
        let floor = value.floor();
        let fraction = value - floor;
        if fraction >= 0.5 {
            floor as i64 + 1
        } else {
            floor as i64
        }
    }

    fn fits_double(value: f64, scale: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let scaled = value * scale;
        if !scaled.is_finite() || scaled.abs() >= 9.0e18 {
            return false;
        }
        let rounded = Self::java_round_double(scaled);
        if rounded == i64::MAX || rounded == i64::MIN {
            return false;
        }
        ((rounded as f64) / scale).to_bits() == value.to_bits()
    }

    fn fits_float(value: f32, scale: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let scaled = value as f64 * scale;
        if !scaled.is_finite() || scaled.abs() >= 9.0e18 {
            return false;
        }
        let rounded = Self::java_round_double(scaled);
        if rounded == i64::MAX || rounded == i64::MIN {
            return false;
        }
        (((rounded as f64) / scale) as f32).to_bits() == value.to_bits()
    }

    fn choose_exponent_doubles(values: &[f64]) -> i32 {
        let mut best_exponent = 0i32;
        let mut best_fits = -1i32;
        for exponent in 0..=MAXIMUM_DECIMAL_EXPONENT {
            let scale = Self::scale_for(exponent);
            let mut fits = 0i32;
            for &value in values {
                if Self::fits_double(value, scale) {
                    fits += 1;
                }
            }
            if fits > best_fits {
                best_fits = fits;
                best_exponent = exponent;
            }
        }
        best_exponent
    }

    fn choose_exponent_floats(values: &[f32]) -> i32 {
        let mut best_exponent = 0i32;
        let mut best_fits = -1i32;
        for exponent in 0..=MAXIMUM_DECIMAL_EXPONENT {
            let scale = Self::scale_for(exponent);
            let mut fits = 0i32;
            for &value in values {
                if Self::fits_float(value, scale) {
                    fits += 1;
                }
            }
            if fits > best_fits {
                best_fits = fits;
                best_exponent = exponent;
            }
        }
        best_exponent
    }

    pub fn write_doubles(output: &mut dyn BitOutputStream, values: &[f64]) -> Result<()> {
        let exponent = Self::choose_exponent_doubles(values);
        let scale = Self::scale_for(exponent);
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        BitStreamCodecSupport::write_unsigned(output, exponent as i64, BITS_IN_A_BYTE)?;
        for &value in values {
            let fits = Self::fits_double(value, scale);
            output.write_bit(if fits { Bit::TRUE } else { Bit::FALSE })?;
            if fits {
                let rounded = Self::java_round_double(value * scale);
                BitStreamCodecSupport::write_fixed_width(
                    output,
                    ZigZagUtil::zigzag_encode_long(rounded),
                    BITS_IN_A_LONG,
                )?;
            } else {
                BitStreamCodecSupport::write_fixed_width(
                    output,
                    value.to_bits() as i64,
                    BITS_IN_A_LONG,
                )?;
            }
        }
        Ok(())
    }

    pub fn read_doubles(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        if count < 0 {
            return Err(DcpError::invalid_argument("Invalid ALP count."));
        }
        let count = count as usize;
        let exponent = BitStreamCodecSupport::read_unsigned(input, BITS_IN_A_BYTE)? as i32;
        if exponent > MAXIMUM_DECIMAL_EXPONENT {
            return Err(DcpError::invalid_argument(format!(
                "ALP exponent out of range: {exponent}"
            )));
        }
        let scale = Self::scale_for(exponent);
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            if input.read_bit()?.value() {
                let scaled = ZigZagUtil::zigzag_decode_long(
                    BitStreamCodecSupport::read_fixed_width(input, BITS_IN_A_LONG)?,
                );
                values.push((scaled as f64) / scale);
            } else {
                let bits = BitStreamCodecSupport::read_fixed_width(input, BITS_IN_A_LONG)?;
                values.push(f64::from_bits(bits as u64));
            }
        }
        Ok(values)
    }

    pub fn write_floats(output: &mut dyn BitOutputStream, values: &[f32]) -> Result<()> {
        let exponent = Self::choose_exponent_floats(values);
        let scale = Self::scale_for(exponent);
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        BitStreamCodecSupport::write_unsigned(output, exponent as i64, BITS_IN_A_BYTE)?;
        for &value in values {
            let fits = Self::fits_float(value, scale);
            output.write_bit(if fits { Bit::TRUE } else { Bit::FALSE })?;
            if fits {
                let rounded = Self::java_round_double(value as f64 * scale);
                BitStreamCodecSupport::write_fixed_width(
                    output,
                    ZigZagUtil::zigzag_encode_long(rounded),
                    BITS_IN_A_LONG,
                )?;
            } else {
                BitStreamCodecSupport::write_fixed_width(
                    output,
                    (value.to_bits() as u32) as i64,
                    BITS_IN_AN_INT,
                )?;
            }
        }
        Ok(())
    }

    pub fn read_floats(input: &mut dyn BitInputStream) -> Result<Vec<f32>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        if count < 0 {
            return Err(DcpError::invalid_argument("Invalid ALP count."));
        }
        let count = count as usize;
        let exponent = BitStreamCodecSupport::read_unsigned(input, BITS_IN_A_BYTE)? as i32;
        if exponent > MAXIMUM_DECIMAL_EXPONENT {
            return Err(DcpError::invalid_argument(format!(
                "ALP exponent out of range: {exponent}"
            )));
        }
        let scale = Self::scale_for(exponent);
        let mut values = Vec::with_capacity(count);
        for _ in 0..count {
            if input.read_bit()?.value() {
                let scaled = ZigZagUtil::zigzag_decode_long(
                    BitStreamCodecSupport::read_fixed_width(input, BITS_IN_A_LONG)?,
                );
                values.push((scaled as f64 / scale) as f32);
            } else {
                let bits = BitStreamCodecSupport::read_fixed_width(input, BITS_IN_AN_INT)? as i32;
                values.push(f32::from_bits(bits as u32));
            }
        }
        Ok(values)
    }
}
