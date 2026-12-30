use crate::{DcpError, Result};

const COMPONENTS: usize = 4;
const LINEAR_BLEND_THRESHOLD: f64 = 0.9995;

/// Unit-quaternion spherical linear interpolation for rotation splines.
pub struct QuaternionSpline;

impl QuaternionSpline {
    pub fn slerp(start: &[f32], end: &[f32], t: f64) -> Result<Vec<f32>> {
        if start.len() != COMPONENTS || end.len() != COMPONENTS {
            return Err(DcpError::invalid_argument(format!(
                "Quaternions must be {COMPONENTS}-element arrays."
            )));
        }
        if !(t >= 0.0) || !(t <= 1.0) {
            return Err(DcpError::invalid_argument(
                "Interpolation parameter must be in [0, 1].",
            ));
        }
        let a = normalize(start)?;
        let b = normalize(end)?;
        let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
        let clamped_dot = (-1.0f64).max(1.0f64.min(dot));
        let adjusted = if clamped_dot < 0.0 {
            vec![-b[0], -b[1], -b[2], -b[3]]
        } else {
            b.to_vec()
        };
        let adjacency = clamped_dot.abs();
        let mut result = vec![0.0f32; COMPONENTS];
        if adjacency > LINEAR_BLEND_THRESHOLD {
            for index in 0..COMPONENTS {
                result[index] = (a[index] + t * (adjusted[index] - a[index])) as f32;
            }
            return normalize_float(&result);
        }
        let theta = clamped_dot.acos();
        let sin_theta = theta.sin();
        let weight_a = ((1.0 - t) * theta).sin() / sin_theta;
        let weight_b = (t * theta).sin() / sin_theta;
        for index in 0..COMPONENTS {
            result[index] = (weight_a * a[index] + weight_b * adjusted[index]) as f32;
        }
        normalize_float(&result)
    }
}

fn normalize(quaternion: &[f32]) -> Result<[f64; COMPONENTS]> {
    let mut norm = 0.0f64;
    for &component in quaternion {
        if !component.is_finite() {
            return Err(DcpError::invalid_argument(
                "Quaternion components must be finite.",
            ));
        }
        norm += f64::from(component) * f64::from(component);
    }
    if norm == 0.0 {
        return Err(DcpError::invalid_argument(
            "Quaternion must have non-zero norm.",
        ));
    }
    let length = norm.sqrt();
    let mut normalized = [0.0f64; COMPONENTS];
    for index in 0..COMPONENTS {
        normalized[index] = f64::from(quaternion[index]) / length;
    }
    Ok(normalized)
}

fn normalize_float(quaternion: &[f32]) -> Result<Vec<f32>> {
    let normalized = normalize(quaternion)?;
    let mut result = vec![0.0f32; COMPONENTS];
    for index in 0..COMPONENTS {
        result[index] = normalized[index] as f32;
    }
    Ok(result)
}
