use crate::{DcpError, Result};

pub struct ShapeBinner;

impl ShapeBinner {
    pub fn bin(values: &[i32], minimum: i32, maximum: i32, bin_count: i32) -> Result<Vec<i32>> {
        if bin_count < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Bin count must be >= 1: {bin_count}"
            )));
        }
        if maximum < minimum {
            return Err(DcpError::invalid_argument("Maximum must be >= minimum."));
        }
        let range = maximum as i64 - minimum as i64 + 1;
        let mut histogram = vec![0i32; bin_count as usize];
        for &value in values {
            let clamped = value.max(minimum).min(maximum);
            let numerator = (clamped as i64 - minimum as i64).wrapping_mul(bin_count as i64);
            let mut bin_index = (numerator / range) as i32;
            if bin_index >= bin_count {
                bin_index = bin_count - 1;
            }
            let slot = &mut histogram[bin_index as usize];
            *slot = slot.wrapping_add(1);
        }
        Ok(histogram)
    }
}
