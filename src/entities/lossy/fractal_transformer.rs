use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Self-similar decimation transformer: stores a coarse sample and interpolates the signal.
pub struct FractalTransformer;

impl FractalTransformer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], stride: i32) -> Result<()> {
        if stride < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Stride must be >= 1: {stride}"
            )));
        }
        let stride = stride as usize;
        let coarse_length = if values.is_empty() {
            0
        } else {
            (values.len() - 1) / stride + 1
        };
        let mut coarse = vec![0.0; coarse_length];
        for (index, value) in coarse.iter_mut().enumerate() {
            *value = values[index * stride];
        }
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, stride as i32)?;
        BitStreamCodecSupport::write_doubles(out, &coarse)
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let length = BitStreamCodecSupport::read_int(input)?;
        let stride = BitStreamCodecSupport::read_int(input)?;
        let coarse = BitStreamCodecSupport::read_doubles(input)?;
        if length < 0 || stride < 1 {
            return Err(DcpError::invalid_argument(
                "Invalid fractal transform header.",
            ));
        }
        let stride = stride as usize;
        let mut result = vec![0.0; length as usize];
        for (index, value) in result.iter_mut().enumerate() {
            let coarse_index = index / stride;
            if coarse_index >= coarse.len() {
                return Err(DcpError::invalid_argument(
                    "Invalid fractal transform header.",
                ));
            }
            if coarse_index + 1 >= coarse.len() {
                *value = coarse[coarse_index];
            } else {
                let fraction = (index % stride) as f64 / stride as f64;
                *value = coarse[coarse_index]
                    + fraction * (coarse[coarse_index + 1] - coarse[coarse_index]);
            }
        }
        Ok(result)
    }
}
