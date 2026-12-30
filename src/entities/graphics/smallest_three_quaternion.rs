use crate::entities::lossy::java_round_float;
use crate::{DcpError, Result};

/// Smallest-three quaternion packing: 2 bits for the largest component index plus three 10-bit
/// quantized components.
pub struct SmallestThreeQuaternion;

impl SmallestThreeQuaternion {
    pub const COMPONENT_BITS: i32 = 10;
    const COMPONENT_MASK: i32 = (1 << Self::COMPONENT_BITS) - 1;
    const COMPONENT_MAX: f32 = 1.0f32 / std::f32::consts::SQRT_2;

    pub fn pack(x: f32, y: f32, z: f32, w: f32) -> Result<i32> {
        validate_finite(x, y, z, w)?;
        let norm = (f64::from(x) * f64::from(x)
            + f64::from(y) * f64::from(y)
            + f64::from(z) * f64::from(z)
            + f64::from(w) * f64::from(w))
        .sqrt();
        if norm == 0.0 {
            return Err(DcpError::invalid_argument(
                "Quaternion must have non-zero norm.",
            ));
        }
        let mut components = [
            (f64::from(x) / norm) as f32,
            (f64::from(y) / norm) as f32,
            (f64::from(z) / norm) as f32,
            (f64::from(w) / norm) as f32,
        ];
        let mut largest = 0usize;
        for index in 1..4 {
            if components[index].abs() > components[largest].abs() {
                largest = index;
            }
        }
        if components[largest] < 0.0f32 {
            for component in &mut components {
                *component = -*component;
            }
        }
        let mut packed = (largest as i32) & 3;
        let mut shift = 2i32;
        for index in 0..4 {
            if index == largest {
                continue;
            }
            let quantized = quantize(components[index]);
            packed |= quantized << shift;
            shift += Self::COMPONENT_BITS;
        }
        Ok(packed)
    }

    pub fn unpack(packed: i32) -> Vec<f32> {
        let largest = (packed & 3) as usize;
        let mut components = vec![0.0f32; 4];
        let mut sum_squares = 0.0f64;
        let mut shift = 2i32;
        for index in 0..4 {
            if index == largest {
                continue;
            }
            let quantized = ((packed as u32 >> shift) & Self::COMPONENT_MASK as u32) as i32;
            let value = dequantize(quantized);
            components[index] = value;
            sum_squares += f64::from(value) * f64::from(value);
            shift += Self::COMPONENT_BITS;
        }
        components[largest] = (0.0f64.max(1.0 - sum_squares)).sqrt() as f32;
        components
    }
}

fn quantize(value: f32) -> i32 {
    let clamped = (-SmallestThreeQuaternion::COMPONENT_MAX)
        .max(SmallestThreeQuaternion::COMPONENT_MAX.min(value));
    let normalized = (clamped + SmallestThreeQuaternion::COMPONENT_MAX)
        / (2.0f32 * SmallestThreeQuaternion::COMPONENT_MAX);
    0i32.max(
        SmallestThreeQuaternion::COMPONENT_MASK.min(java_round_float(
            normalized * SmallestThreeQuaternion::COMPONENT_MASK as f32,
        )),
    )
}

fn dequantize(value: i32) -> f32 {
    let normalized = value as f32 / SmallestThreeQuaternion::COMPONENT_MASK as f32;
    normalized * (2.0f32 * SmallestThreeQuaternion::COMPONENT_MAX)
        - SmallestThreeQuaternion::COMPONENT_MAX
}

fn validate_finite(x: f32, y: f32, z: f32, w: f32) -> Result<()> {
    if !x.is_finite() || !y.is_finite() || !z.is_finite() || !w.is_finite() {
        return Err(DcpError::invalid_argument(
            "Quaternion components must be finite.",
        ));
    }
    Ok(())
}
