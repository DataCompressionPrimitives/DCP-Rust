use super::{java_min_f64, java_round_double};
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Quantizes values into fixed-width bands and reconstructs band midpoints.
pub struct BandingTransformer;

impl BandingTransformer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], band_width: f64) -> Result<()> {
        if !(band_width > 0.0) || band_width.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Band width must be positive and finite.",
            ));
        }
        let mut origin = 0.0;
        if !values.is_empty() {
            origin = values[0];
            for &value in values {
                origin = java_min_f64(origin, value);
            }
        }
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_double(out, origin)?;
        BitStreamCodecSupport::write_double(out, band_width)?;
        for &value in values {
            let band = java_round_double((value - origin) / band_width);
            BitStreamCodecSupport::write_int(out, band as i32)?;
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let origin = BitStreamCodecSupport::read_double(input)?;
        let band_width = BitStreamCodecSupport::read_double(input)?;
        if count < 0 || !(band_width > 0.0) {
            return Err(DcpError::invalid_argument("Invalid banding header."));
        }
        let mut result = vec![0.0; count as usize];
        for value in result.iter_mut() {
            let band = BitStreamCodecSupport::read_int(input)?;
            *value = origin + (band as f64 + 0.5) * band_width;
        }
        Ok(result)
    }
}
