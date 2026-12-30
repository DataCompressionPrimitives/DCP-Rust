use crate::{DcpError, Result};

/// L2-normalized factorized residual vector quantization (RVQ).
///
/// Codebooks contain unit-norm candidates; quantization selects the nearest
/// candidate per stage and subtracts it from the residual. Once no unit
/// candidate reduces the residual error the stage is marked with [`SKIP`].
pub struct FactorizedRvq;

/// Result of a factorized RVQ quantization pass.
#[derive(Clone, Debug, PartialEq)]
pub struct FactorizedRvqResult {
    indices: Vec<i32>,
    reconstruction: Vec<f32>,
}

impl FactorizedRvqResult {
    fn new(indices: Vec<i32>, reconstruction: Vec<f32>) -> Self {
        Self {
            indices,
            reconstruction,
        }
    }

    pub fn indices(&self) -> Vec<i32> {
        self.indices.clone()
    }

    pub fn reconstruction(&self) -> Vec<f32> {
        self.reconstruction.clone()
    }
}

impl FactorizedRvq {
    /// Stage index indicating that the residual was small enough to leave the stage unused.
    pub const SKIP: i32 = -1;

    pub fn normalize(vector: &[f32]) -> Result<Vec<f32>> {
        let mut norm = 0.0f64;
        for &value in vector {
            if !value.is_finite() {
                return Err(DcpError::invalid_argument("Vector values must be finite."));
            }
            norm += (value as f64) * (value as f64);
        }
        if norm == 0.0 {
            return Err(DcpError::invalid_argument(
                "Vector must have non-zero norm.",
            ));
        }
        let length = norm.sqrt();
        let mut result = Vec::with_capacity(vector.len());
        for &value in vector {
            result.push((value as f64 / length) as f32);
        }
        Ok(result)
    }

    pub fn quantize(vector: &[f32], codebooks: &[Vec<Vec<f32>>]) -> Result<FactorizedRvqResult> {
        if codebooks.is_empty() {
            return Err(DcpError::invalid_argument(
                "Codebooks must not be null or empty.",
            ));
        }
        let dimension = vector.len();
        if dimension == 0 {
            return Err(DcpError::invalid_argument("Vector must not be empty."));
        }
        let mut residual = vector.to_vec();
        let mut reconstruction = vec![0.0f32; dimension];
        let mut indices = vec![0i32; codebooks.len()];
        for (stage, codebook) in codebooks.iter().enumerate() {
            if codebook.is_empty() {
                return Err(DcpError::invalid_argument(
                    "Codebook stage must not be empty.",
                ));
            }
            let mut residual_squared = 0.0f64;
            for &value in &residual {
                residual_squared += (value as f64) * (value as f64);
            }
            let mut best: i32 = -1;
            let mut best_distance = f64::MAX;
            for (entry, candidate) in codebook.iter().enumerate() {
                if candidate.len() != dimension {
                    return Err(DcpError::invalid_argument(
                        "Codebook entry dimension mismatch.",
                    ));
                }
                let mut distance = 0.0f64;
                for axis in 0..dimension {
                    let candidate_value = candidate[axis];
                    if !candidate_value.is_finite() {
                        return Err(DcpError::invalid_argument(
                            "Codebook values must be finite.",
                        ));
                    }
                    let difference = (residual[axis] - candidate_value) as f64;
                    distance += difference * difference;
                }
                if distance < best_distance {
                    best_distance = distance;
                    best = entry as i32;
                }
            }
            if best_distance >= residual_squared {
                indices[stage] = Self::SKIP;
                continue;
            }
            indices[stage] = best;
            let best_entry = &codebook[best as usize];
            for axis in 0..dimension {
                residual[axis] -= best_entry[axis];
                reconstruction[axis] += best_entry[axis];
            }
        }
        Ok(FactorizedRvqResult::new(indices, reconstruction))
    }

    pub fn reconstruct(indices: &[i32], codebooks: &[Vec<Vec<f32>>]) -> Result<Vec<f32>> {
        if indices.len() != codebooks.len() || indices.is_empty() {
            return Err(DcpError::invalid_argument(
                "Indices and codebooks must match.",
            ));
        }
        let dimension = match codebooks.first().and_then(|stage| stage.first()) {
            Some(first_entry) if !first_entry.is_empty() => first_entry.len(),
            _ => return Err(DcpError::invalid_argument("Invalid codebook dimensions.")),
        };
        let mut reconstruction = vec![0.0f32; dimension];
        for (stage, &index) in indices.iter().enumerate() {
            if index == Self::SKIP {
                continue;
            }
            let codebook = &codebooks[stage];
            if index < 0 || index as usize >= codebook.len() {
                return Err(DcpError::invalid_argument("Invalid RVQ index or entry."));
            }
            let entry = &codebook[index as usize];
            if entry.len() != dimension {
                return Err(DcpError::invalid_argument("Invalid RVQ index or entry."));
            }
            for axis in 0..dimension {
                reconstruction[axis] += entry[axis];
            }
        }
        Ok(reconstruction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_and_quantize_skip() {
        let normalized = FactorizedRvq::normalize(&[3.0, 4.0]).unwrap();
        assert!((normalized[0] - 0.6).abs() < 1e-6);
        assert!((normalized[1] - 0.8).abs() < 1e-6);
        assert!(FactorizedRvq::normalize(&[0.0, 0.0]).is_err());
        assert!(FactorizedRvq::normalize(&[f32::NAN, 1.0]).is_err());

        let codebooks = vec![vec![vec![0.5f32, 0.5]], vec![vec![0.25f32, 0.25]]];
        let result = FactorizedRvq::quantize(&[1.75, 0.75], &codebooks).unwrap();
        assert_eq!(result.indices(), vec![0, 0]);
        let reconstruction = result.reconstruction();
        assert!((reconstruction[0] - 0.75).abs() < 1e-6);
        assert!((reconstruction[1] - 0.75).abs() < 1e-6);
        assert_eq!(
            FactorizedRvq::reconstruct(&result.indices(), &codebooks).unwrap(),
            reconstruction
        );

        let skipped = FactorizedRvq::quantize(&[0.0, 0.0], &codebooks).unwrap();
        assert_eq!(
            skipped.indices(),
            vec![FactorizedRvq::SKIP, FactorizedRvq::SKIP]
        );
        assert_eq!(skipped.reconstruction(), vec![0.0, 0.0]);
        assert!(FactorizedRvq::reconstruct(&[], &codebooks).is_err());
    }
}
