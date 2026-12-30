use crate::{DcpError, Result};

pub struct PredictiveFilter;

impl PredictiveFilter {
    pub const NONE: i32 = 0;
    pub const SUB: i32 = 1;
    pub const UP: i32 = 2;
    pub const AVERAGE: i32 = 3;
    pub const PAETH: i32 = 4;

    pub fn predict(filter: i32, left: i32, up: i32, up_left: i32) -> Result<i32> {
        match filter {
            Self::NONE => Ok(0),
            Self::SUB => Ok(left),
            Self::UP => Ok(up),
            Self::AVERAGE => {
                let sum = left.wrapping_add(up) as u32;
                Ok((sum >> 1) as i32)
            }
            Self::PAETH => Ok(Self::paeth(left, up, up_left)),
            _ => Err(DcpError::invalid_argument(format!(
                "Unknown predictive filter: {filter}"
            ))),
        }
    }

    pub fn encode(filter: i32, value: i32, left: i32, up: i32, up_left: i32) -> Result<i32> {
        Ok(value.wrapping_sub(Self::predict(filter, left, up, up_left)?) & 0xFF)
    }

    pub fn decode(filter: i32, value: i32, left: i32, up: i32, up_left: i32) -> Result<i32> {
        Ok(value.wrapping_add(Self::predict(filter, left, up, up_left)?) & 0xFF)
    }

    pub fn paeth(left: i32, up: i32, up_left: i32) -> i32 {
        let estimate = left.wrapping_add(up).wrapping_sub(up_left);
        let left_distance = estimate.wrapping_sub(left).wrapping_abs();
        let up_distance = estimate.wrapping_sub(up).wrapping_abs();
        let up_left_distance = estimate.wrapping_sub(up_left).wrapping_abs();
        if left_distance <= up_distance && left_distance <= up_left_distance {
            left
        } else if up_distance <= up_left_distance {
            up
        } else {
            up_left
        }
    }
}
