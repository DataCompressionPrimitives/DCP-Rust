use crate::{DcpError, Result};

/// Orthonormal Walsh-Hadamard transform for power-of-two length signals.
pub struct HadamardTransform;

impl HadamardTransform {
    pub fn forward(input: &[f64]) -> Result<Vec<f64>> {
        Self::transform(input)
    }

    pub fn inverse(input: &[f64]) -> Result<Vec<f64>> {
        Self::transform(input)
    }

    fn transform(input: &[f64]) -> Result<Vec<f64>> {
        let length = input.len();
        if length == 0 {
            return Ok(Vec::new());
        }
        if length & (length - 1) != 0 {
            return Err(DcpError::invalid_argument(format!(
                "Hadamard length must be a power of two: {length}"
            )));
        }
        let mut result = input.to_vec();
        let mut span = 1;
        while span < length {
            let mut offset = 0;
            while offset < length {
                for index in 0..span {
                    let first = result[offset + index];
                    let second = result[offset + index + span];
                    result[offset + index] = first + second;
                    result[offset + index + span] = first - second;
                }
                offset += span << 1;
            }
            span <<= 1;
        }
        let normalization = (1.0 / length as f64).sqrt();
        for value in result.iter_mut() {
            *value *= normalization;
        }
        Ok(result)
    }
}
