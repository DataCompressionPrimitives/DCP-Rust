use super::java_round_double;
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Logarithmic/exponential range quantizer for strictly positive values spanning many decades.
pub struct ExponentialRangeTransformer;

impl ExponentialRangeTransformer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], bits: i32) -> Result<()> {
        if bits < 1 || bits > 32 {
            return Err(DcpError::invalid_argument(format!(
                "Bits must be 1-32: {bits}"
            )));
        }
        let mut minimum_log = f64::INFINITY;
        let mut maximum_log = f64::NEG_INFINITY;
        for &value in values {
            if !(value > 0.0) || value.is_infinite() {
                return Err(DcpError::invalid_argument(format!(
                    "Exponential range values must be positive finite: {value}"
                )));
            }
            let logarithm = value.ln();
            if logarithm < minimum_log {
                minimum_log = logarithm;
            }
            if logarithm > maximum_log {
                maximum_log = logarithm;
            }
        }
        if values.is_empty() {
            minimum_log = 0.0;
            maximum_log = 0.0;
        }
        let levels = (1i64 << bits) - 1;
        let range = maximum_log - minimum_log;
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, bits)?;
        BitStreamCodecSupport::write_double(out, minimum_log)?;
        BitStreamCodecSupport::write_double(out, maximum_log)?;
        for &value in values {
            let quantized = if range == 0.0 {
                0
            } else {
                java_round_double(((value.ln() - minimum_log) / range) * levels as f64)
            };
            BitStreamCodecSupport::write_unsigned(out, quantized, bits as usize)?;
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let bits = BitStreamCodecSupport::read_int(input)?;
        if count < 0 || bits < 1 || bits > 32 {
            return Err(DcpError::invalid_argument(
                "Invalid exponential range header.",
            ));
        }
        let minimum_log = BitStreamCodecSupport::read_double(input)?;
        let maximum_log = BitStreamCodecSupport::read_double(input)?;
        let levels = ((1i64 << bits) - 1) as f64;
        let mut result = vec![0.0; count as usize];
        for value in result.iter_mut() {
            let quantized = BitStreamCodecSupport::read_unsigned(input, bits as usize)?;
            let logarithm = if levels == 0.0 {
                minimum_log
            } else {
                minimum_log + (quantized as f64 / levels) * (maximum_log - minimum_log)
            };
            *value = logarithm.exp();
        }
        Ok(result)
    }
}
