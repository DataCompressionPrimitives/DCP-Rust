use super::{java_max_f64, java_min_f64, java_round_double};
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Maps values from their observed dynamic range to fixed-width unsigned integers and back.
pub struct DynamicRangeTransformer;

impl DynamicRangeTransformer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], bits: i32) -> Result<()> {
        if bits < 1 || bits > 32 {
            return Err(DcpError::invalid_argument(format!(
                "Bits must be 1-32: {bits}"
            )));
        }
        let mut minimum = f64::INFINITY;
        let mut maximum = f64::NEG_INFINITY;
        for &value in values {
            if value.is_nan() || value.is_infinite() {
                return Err(DcpError::invalid_argument("Values must be finite."));
            }
            minimum = java_min_f64(minimum, value);
            maximum = java_max_f64(maximum, value);
        }
        if values.is_empty() {
            minimum = 0.0;
            maximum = 0.0;
        }
        let levels = (1i64 << bits) - 1;
        let range = maximum - minimum;
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, bits)?;
        BitStreamCodecSupport::write_double(out, minimum)?;
        BitStreamCodecSupport::write_double(out, maximum)?;
        for &value in values {
            let quantized = if range == 0.0 {
                0
            } else {
                java_round_double(((value - minimum) / range) * levels as f64)
            };
            BitStreamCodecSupport::write_unsigned(out, quantized, bits as usize)?;
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let bits = BitStreamCodecSupport::read_int(input)?;
        if count < 0 || bits < 1 || bits > 32 {
            return Err(DcpError::invalid_argument("Invalid dynamic range header."));
        }
        let minimum = BitStreamCodecSupport::read_double(input)?;
        let maximum = BitStreamCodecSupport::read_double(input)?;
        let levels = ((1i64 << bits) - 1) as f64;
        let mut result = vec![0.0; count as usize];
        for value in result.iter_mut() {
            let quantized = BitStreamCodecSupport::read_unsigned(input, bits as usize)?;
            *value = if levels == 0.0 {
                minimum
            } else {
                minimum + (quantized as f64 / levels) * (maximum - minimum)
            };
        }
        Ok(result)
    }
}
