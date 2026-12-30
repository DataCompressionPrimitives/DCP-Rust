use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Linear regression transformer fitting y = intercept + slope * x and reconstructing the line.
pub struct RegressionTransformer;

impl RegressionTransformer {
    pub fn fit_linear(values: &[f64]) -> Vec<f64> {
        let count = values.len();
        let mean_x = (count as i64 - 1) as f64 / 2.0;
        let mut mean_y = 0.0;
        for &value in values {
            mean_y += value;
        }
        mean_y = if count == 0 {
            0.0
        } else {
            mean_y / count as f64
        };
        let mut covariance = 0.0;
        let mut variance_x = 0.0;
        for (index, &value) in values.iter().enumerate() {
            let dx = index as f64 - mean_x;
            covariance += dx * (value - mean_y);
            variance_x += dx * dx;
        }
        let slope = if variance_x == 0.0 {
            0.0
        } else {
            covariance / variance_x
        };
        let intercept = mean_y - slope * mean_x;
        vec![intercept, slope]
    }

    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64]) -> Result<()> {
        let coefficients = Self::fit_linear(values);
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_double(out, coefficients[0])?;
        BitStreamCodecSupport::write_double(out, coefficients[1])
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let intercept = BitStreamCodecSupport::read_double(input)?;
        let slope = BitStreamCodecSupport::read_double(input)?;
        if count < 0 {
            return Err(DcpError::invalid_argument("Invalid regression count."));
        }
        let mut result = vec![0.0; count as usize];
        for (index, value) in result.iter_mut().enumerate() {
            *value = intercept + slope * index as f64;
        }
        Ok(result)
    }
}
