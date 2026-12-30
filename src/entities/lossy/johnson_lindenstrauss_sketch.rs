use crate::util::Mix64Util;
use crate::{DcpError, Result};

/// Seeded sparse-sign Johnson-Lindenstrauss sketching for dimensionality reduction.
pub struct JohnsonLindenstraussSketch;

impl JohnsonLindenstraussSketch {
    pub fn sketch(vector: &[f64], dimensions: i32) -> Result<Vec<f64>> {
        Self::sketch_with_seed(vector, dimensions, 2, Mix64Util::GAMMA)
    }

    pub fn sketch_with_nonzeros(
        vector: &[f64],
        dimensions: i32,
        nonzeros_per_coordinate: i32,
    ) -> Result<Vec<f64>> {
        Self::sketch_with_seed(
            vector,
            dimensions,
            nonzeros_per_coordinate,
            Mix64Util::GAMMA,
        )
    }

    pub fn sketch_with_seed(
        vector: &[f64],
        dimensions: i32,
        nonzeros_per_coordinate: i32,
        seed: i64,
    ) -> Result<Vec<f64>> {
        let (dimensions, nonzeros) = validate_dimensions(dimensions, nonzeros_per_coordinate)?;
        let mut result = vec![0.0; dimensions];
        let scale = 1.0 / (nonzeros as f64).sqrt();
        for (index, &coordinate) in vector.iter().enumerate() {
            let value = if coordinate == 0.0 {
                0i64
            } else {
                coordinate.to_bits() as i64
            };
            let mut state =
                Mix64Util::mix(seed ^ Mix64Util::mix(((index as i64).wrapping_shl(32)) ^ value));
            for nonzero in 0..nonzeros {
                state = Mix64Util::mix(
                    state
                        .wrapping_add(Mix64Util::GAMMA)
                        .wrapping_add(nonzero as i64),
                );
                let bucket = ((state as u64) % (dimensions as u64)) as usize;
                let sign = if ((state as u64 >> 63) & 1) == 0 {
                    1.0
                } else {
                    -1.0
                };
                result[bucket] += coordinate * sign * scale;
            }
        }
        Ok(result)
    }

    pub fn sketch_f32(vector: &[f32], dimensions: i32) -> Result<Vec<f32>> {
        Self::sketch_f32_with_seed(vector, dimensions, 2, Mix64Util::GAMMA)
    }

    pub fn sketch_f32_with_nonzeros(
        vector: &[f32],
        dimensions: i32,
        nonzeros_per_coordinate: i32,
    ) -> Result<Vec<f32>> {
        Self::sketch_f32_with_seed(
            vector,
            dimensions,
            nonzeros_per_coordinate,
            Mix64Util::GAMMA,
        )
    }

    pub fn sketch_f32_with_seed(
        vector: &[f32],
        dimensions: i32,
        nonzeros_per_coordinate: i32,
        seed: i64,
    ) -> Result<Vec<f32>> {
        let (dimensions, nonzeros) = validate_dimensions(dimensions, nonzeros_per_coordinate)?;
        let mut result = vec![0.0f32; dimensions];
        let scale = (1.0_f64 / (nonzeros as f64).sqrt()) as f32;
        for (index, &coordinate) in vector.iter().enumerate() {
            let value = if coordinate == 0.0 {
                0i64
            } else {
                coordinate.to_bits() as i32 as i64
            };
            let mut state =
                Mix64Util::mix(seed ^ Mix64Util::mix(((index as i64).wrapping_shl(32)) ^ value));
            for nonzero in 0..nonzeros {
                state = Mix64Util::mix(
                    state
                        .wrapping_add(Mix64Util::GAMMA)
                        .wrapping_add(nonzero as i64),
                );
                let bucket = ((state as u64) % (dimensions as u64)) as usize;
                let sign = if ((state as u64 >> 63) & 1) == 0 {
                    1.0f32
                } else {
                    -1.0f32
                };
                result[bucket] += coordinate * sign * scale;
            }
        }
        Ok(result)
    }
}

fn validate_dimensions(dimensions: i32, nonzeros_per_coordinate: i32) -> Result<(usize, usize)> {
    if dimensions <= 0 {
        return Err(DcpError::invalid_argument(format!(
            "Sketch dimensions must be positive: {dimensions}"
        )));
    }
    if nonzeros_per_coordinate <= 0 {
        return Err(DcpError::invalid_argument(format!(
            "Nonzeros per coordinate must be positive: {nonzeros_per_coordinate}"
        )));
    }
    Ok((dimensions as usize, nonzeros_per_coordinate as usize))
}
