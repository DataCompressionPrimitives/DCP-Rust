use crate::{DcpError, Result};

const MATRIX_ENTRIES: usize = 16;

/// Pose-space deformation matrix blending and point transformation helpers.
pub struct PoseSpaceDeformation;

impl PoseSpaceDeformation {
    pub fn blend_matrices(matrices: &[Vec<f32>], weights: &[f32]) -> Result<Vec<f32>> {
        if matrices.is_empty() || matrices.len() != weights.len() {
            return Err(DcpError::invalid_argument(
                "Matrices and weights must be non-empty and equal length.",
            ));
        }
        let mut total_weight = 0.0f32;
        for matrix in 0..matrices.len() {
            if matrices[matrix].len() != MATRIX_ENTRIES {
                return Err(DcpError::invalid_argument(format!(
                    "Pose matrices must contain {MATRIX_ENTRIES} entries."
                )));
            }
            if !weights[matrix].is_finite() || weights[matrix] < 0.0f32 {
                return Err(DcpError::invalid_argument(
                    "Pose weights must be finite and non-negative.",
                ));
            }
            total_weight += weights[matrix];
        }
        if total_weight <= 0.0f32 {
            return Err(DcpError::invalid_argument(
                "Pose weight sum must be positive.",
            ));
        }
        let mut blended = vec![0.0f32; MATRIX_ENTRIES];
        for entry in 0..MATRIX_ENTRIES {
            let mut sum = 0.0f32;
            for matrix in 0..matrices.len() {
                let weight = weights[matrix] / total_weight;
                if !matrices[matrix][entry].is_finite() {
                    return Err(DcpError::invalid_argument(
                        "Pose matrix entries must be finite.",
                    ));
                }
                sum += matrices[matrix][entry] * weight;
            }
            blended[entry] = sum;
        }
        Ok(blended)
    }

    pub fn transform_point(matrix: &[f32], x: f32, y: f32, z: f32) -> Result<Vec<f32>> {
        if matrix.len() != MATRIX_ENTRIES {
            return Err(DcpError::invalid_argument(format!(
                "Pose matrix must contain {MATRIX_ENTRIES} entries."
            )));
        }
        let w = matrix[12] * x + matrix[13] * y + matrix[14] * z + matrix[15];
        if w == 0.0f32 {
            return Err(DcpError::invalid_argument("Point transforms to w=0."));
        }
        Ok(vec![
            (matrix[0] * x + matrix[1] * y + matrix[2] * z + matrix[3]) / w,
            (matrix[4] * x + matrix[5] * y + matrix[6] * z + matrix[7]) / w,
            (matrix[8] * x + matrix[9] * y + matrix[10] * z + matrix[11]) / w,
        ])
    }

    pub fn identity() -> Vec<f32> {
        vec![
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }
}
