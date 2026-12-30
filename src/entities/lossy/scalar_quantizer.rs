use super::java_round_double;
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Uniform scalar quantizer with a fixed step size.
pub struct ScalarQuantizer;

impl ScalarQuantizer {
    pub fn quantize(value: f64, step_size: f64) -> Result<i32> {
        Self::validate_step(step_size)?;
        if value.is_nan() || value.is_infinite() {
            return Err(DcpError::invalid_argument(format!(
                "Value must be finite: {value}"
            )));
        }
        let quantized = java_round_double(value / step_size);
        if quantized < i32::MIN as i64 || quantized > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Quantized value out of range: {quantized}"
            )));
        }
        Ok(quantized as i32)
    }

    pub fn dequantize(quantized: i32, step_size: f64) -> Result<f64> {
        Self::validate_step(step_size)?;
        Ok(quantized as f64 * step_size)
    }

    pub fn quantize_values(values: &[f64], step_size: f64) -> Result<Vec<i32>> {
        Self::validate_step(step_size)?;
        let mut result = vec![0; values.len()];
        for (index, &value) in values.iter().enumerate() {
            result[index] = Self::quantize(value, step_size)?;
        }
        Ok(result)
    }

    pub fn quantize_slice(values: &[f64], step_size: f64) -> Result<Vec<i32>> {
        Self::quantize_values(values, step_size)
    }

    pub fn dequantize_values(quantized: &[i32], step_size: f64) -> Result<Vec<f64>> {
        Self::validate_step(step_size)?;
        let mut result = vec![0.0; quantized.len()];
        for (index, &value) in quantized.iter().enumerate() {
            result[index] = Self::dequantize(value, step_size)?;
        }
        Ok(result)
    }

    pub fn dequantize_slice(quantized: &[i32], step_size: f64) -> Result<Vec<f64>> {
        Self::dequantize_values(quantized, step_size)
    }

    pub fn dequantize_bytes(quantized: &[u8], step_size: f64) -> Result<Vec<f64>> {
        Self::validate_step(step_size)?;
        let mut result = vec![0.0; quantized.len()];
        for (index, &value) in quantized.iter().enumerate() {
            result[index] = (value as i8) as f64 * step_size;
        }
        Ok(result)
    }

    pub fn dequantize_signed_bytes(quantized: &[u8], step_size: f64) -> Result<Vec<f64>> {
        Self::dequantize_bytes(quantized, step_size)
    }

    fn validate_step(step_size: f64) -> Result<()> {
        if !(step_size > 0.0) || step_size.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Step size must be positive and finite.",
            ));
        }
        Ok(())
    }

    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], step_size: f64) -> Result<()> {
        let quantized = Self::quantize_values(values, step_size)?;
        BitStreamCodecSupport::write_int(out, quantized.len() as i32)?;
        BitStreamCodecSupport::write_double(out, step_size)?;
        for value in quantized {
            BitStreamCodecSupport::write_int(out, value)?;
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let step_size = BitStreamCodecSupport::read_double(input)?;
        if count < 0 || !(step_size > 0.0) {
            return Err(DcpError::invalid_argument(
                "Invalid scalar quantizer header.",
            ));
        }
        let mut result = vec![0.0; count as usize];
        for value in result.iter_mut() {
            *value = BitStreamCodecSupport::read_int(input)? as f64 * step_size;
        }
        Ok(result)
    }
}
