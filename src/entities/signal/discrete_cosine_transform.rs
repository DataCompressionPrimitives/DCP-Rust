use crate::{DcpError, Result};

/// Orthonormal DCT-II / inverse DCT-II transforms for one- and two-dimensional blocks.
pub struct DiscreteCosineTransform;

impl DiscreteCosineTransform {
    pub fn forward(input: &[f64]) -> Vec<f64> {
        let size = input.len();
        let mut output = vec![0.0; size];
        if size == 0 {
            return output;
        }
        let zero_scale = (1.0 / size as f64).sqrt();
        let scale = (2.0 / size as f64).sqrt();
        for k in 0..size {
            let mut sum = 0.0;
            for (n, &value) in input.iter().enumerate() {
                sum += value
                    * (std::f64::consts::PI * (n as f64 + 0.5) * k as f64 / size as f64).cos();
            }
            output[k] = sum * if k == 0 { zero_scale } else { scale };
        }
        output
    }

    pub fn inverse(coefficients: &[f64]) -> Vec<f64> {
        let size = coefficients.len();
        let mut output = vec![0.0; size];
        if size == 0 {
            return output;
        }
        let zero_scale = (1.0 / size as f64).sqrt();
        let scale = (2.0 / size as f64).sqrt();
        for n in 0..size {
            let mut sum = coefficients[0] * zero_scale;
            for (k, &coefficient) in coefficients.iter().enumerate().skip(1) {
                sum += coefficient
                    * scale
                    * (std::f64::consts::PI * (n as f64 + 0.5) * k as f64 / size as f64).cos();
            }
            output[n] = sum;
        }
        output
    }

    pub fn forward_2d(block: &[f64], size: i32) -> Result<Vec<f64>> {
        let size = validate_block(block, size)?;
        let mut temp = vec![0.0; block.len()];
        for y in 0..size {
            let row = &block[y * size..(y + 1) * size];
            let transformed_row = Self::forward(row);
            temp[y * size..(y + 1) * size].copy_from_slice(&transformed_row);
        }
        let mut result = vec![0.0; block.len()];
        let mut column = vec![0.0; size];
        for x in 0..size {
            for y in 0..size {
                column[y] = temp[y * size + x];
            }
            let transformed_column = Self::forward(&column);
            for y in 0..size {
                result[y * size + x] = transformed_column[y];
            }
        }
        Ok(result)
    }

    pub fn inverse_2d(coefficients: &[f64], size: i32) -> Result<Vec<f64>> {
        let size = validate_block(coefficients, size)?;
        let mut temp = vec![0.0; coefficients.len()];
        for y in 0..size {
            let row = &coefficients[y * size..(y + 1) * size];
            let inverse_row = Self::inverse(row);
            temp[y * size..(y + 1) * size].copy_from_slice(&inverse_row);
        }
        let mut result = vec![0.0; coefficients.len()];
        let mut column = vec![0.0; size];
        for x in 0..size {
            for y in 0..size {
                column[y] = temp[y * size + x];
            }
            let inverse_column = Self::inverse(&column);
            for y in 0..size {
                result[y * size + x] = inverse_column[y];
            }
        }
        Ok(result)
    }

    /// Alias for [`DiscreteCosineTransform::forward_2d`] matching the Java `forward2D` spelling.
    pub fn forward2d(block: &[f64], size: i32) -> Result<Vec<f64>> {
        Self::forward_2d(block, size)
    }

    /// Alias for [`DiscreteCosineTransform::inverse_2d`] matching the Java `inverse2D` spelling.
    pub fn inverse2d(coefficients: &[f64], size: i32) -> Result<Vec<f64>> {
        Self::inverse_2d(coefficients, size)
    }
}

fn validate_block(block: &[f64], size: i32) -> Result<usize> {
    if size < 1 {
        return Err(DcpError::invalid_argument("Invalid DCT block dimensions."));
    }
    let size = size as usize;
    let expected = size
        .checked_mul(size)
        .ok_or_else(|| DcpError::invalid_argument("Invalid DCT block dimensions."))?;
    if block.len() != expected {
        return Err(DcpError::invalid_argument("Invalid DCT block dimensions."));
    }
    Ok(size)
}
