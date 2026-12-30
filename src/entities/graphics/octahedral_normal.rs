use crate::entities::lossy::java_round_float;
use crate::{DcpError, Result};

/// Octahedral unit-normal mapping with configurable per-component quantization.
pub struct OctahedralNormal;

impl OctahedralNormal {
    pub const MINIMUM_BITS: i32 = 2;
    pub const MAXIMUM_BITS: i32 = 15;
    pub const DEFAULT_BITS: i32 = 10;

    pub fn pack(x: f32, y: f32, z: f32, bits: i32) -> Result<i32> {
        validate_bits(bits)?;
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(DcpError::invalid_argument(
                "Normal components must be finite.",
            ));
        }
        let length = x.abs() + y.abs() + z.abs();
        if length == 0.0f32 {
            return Ok(pack_coordinates(0.0, 0.0, bits));
        }
        let mut oct_x = x / length;
        let mut oct_y = y / length;
        if z < 0.0f32 {
            let old_x = oct_x;
            oct_x = (1.0f32 - oct_y.abs()) * sign(old_x);
            oct_y = (1.0f32 - old_x.abs()) * sign(oct_y);
        }
        Ok(pack_coordinates(oct_x, oct_y, bits))
    }

    pub fn unpack(packed: i32, bits: i32) -> Result<Vec<f32>> {
        validate_bits(bits)?;
        let mask = (1i32 << bits) - 1;
        let qx = packed & mask;
        let qy = ((packed as u32 >> bits) & mask as u32) as i32;
        let mut x = (qx as f32 / mask as f32) * 2.0f32 - 1.0f32;
        let mut y = (qy as f32 / mask as f32) * 2.0f32 - 1.0f32;
        let z = 1.0f32 - x.abs() - y.abs();
        if z < 0.0f32 {
            let old_x = x;
            x = (1.0f32 - y.abs()) * sign(old_x);
            y = (1.0f32 - old_x.abs()) * sign(y);
        }
        let length = (f64::from(x) * f64::from(x)
            + f64::from(y) * f64::from(y)
            + f64::from(z) * f64::from(z))
        .sqrt() as f32;
        if length == 0.0f32 {
            return Ok(vec![0.0f32, 0.0f32, 1.0f32]);
        }
        Ok(vec![x / length, y / length, z / length])
    }
}

fn pack_coordinates(oct_x: f32, oct_y: f32, bits: i32) -> i32 {
    let mask = (1i32 << bits) - 1;
    let qx = 0i32.max(mask.min(java_round_float((oct_x + 1.0f32) * 0.5f32 * mask as f32)));
    let qy = 0i32.max(mask.min(java_round_float((oct_y + 1.0f32) * 0.5f32 * mask as f32)));
    qx | (qy << bits)
}

fn validate_bits(bits: i32) -> Result<()> {
    if !(OctahedralNormal::MINIMUM_BITS..=OctahedralNormal::MAXIMUM_BITS).contains(&bits) {
        return Err(DcpError::invalid_argument(format!(
            "Octahedral bits must be in range {}-{}: {bits}",
            OctahedralNormal::MINIMUM_BITS,
            OctahedralNormal::MAXIMUM_BITS
        )));
    }
    Ok(())
}

fn sign(value: f32) -> f32 {
    if value >= 0.0f32 {
        1.0
    } else {
        -1.0
    }
}
