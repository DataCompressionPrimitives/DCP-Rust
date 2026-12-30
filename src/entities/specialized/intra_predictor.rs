use crate::{DcpError, Result};

pub struct IntraPredictor;

impl IntraPredictor {
    pub const DC: i32 = 0;
    pub const PLANAR: i32 = 1;
    pub const VERTICAL: i32 = 2;
    pub const HORIZONTAL: i32 = 3;
    pub const MODE_COUNT: i32 = 4;

    pub fn predict(
        frame: &[i32],
        width: i32,
        height: i32,
        x: i32,
        y: i32,
        block_size: i32,
        mode: i32,
        fallback: i32,
    ) -> Result<Vec<i32>> {
        if width <= 0 || height <= 0 || frame.len() as i64 != width as i64 * height as i64 {
            return Err(DcpError::invalid_argument(
                "Invalid intra prediction frame.",
            ));
        }
        if block_size < 1
            || x < 0
            || y < 0
            || x as i64 + block_size as i64 > width as i64
            || y as i64 + block_size as i64 > height as i64
        {
            return Err(DcpError::invalid_argument(
                "Invalid intra prediction block bounds.",
            ));
        }
        if mode < 0 || mode >= Self::MODE_COUNT {
            return Err(DcpError::invalid_argument(format!(
                "Unknown intra prediction mode: {mode}"
            )));
        }
        let size = block_size as usize;
        let width_usize = width as usize;
        let x_usize = x as usize;
        let y_usize = y as usize;
        let mut prediction = vec![0i32; size * size];
        let mut top = vec![0i32; size];
        let mut left = vec![0i32; size];
        let mut has_top = false;
        let mut has_left = false;
        let mut sum: i32 = 0;
        let mut count: i32 = 0;
        if y > 0 {
            has_top = true;
            for index in 0..size {
                let value = frame[(y_usize - 1) * width_usize + x_usize + index];
                top[index] = value;
                sum = sum.wrapping_add(value);
                count += 1;
            }
        }
        if x > 0 {
            has_left = true;
            for index in 0..size {
                let value = frame[(y_usize + index) * width_usize + x_usize - 1];
                left[index] = value;
                sum = sum.wrapping_add(value);
                count += 1;
            }
        }
        let dc = if count == 0 {
            fallback
        } else {
            sum.wrapping_add(count / 2) / count
        };
        for row in 0..size {
            for column in 0..size {
                let value = match mode {
                    Self::DC => dc,
                    Self::PLANAR => {
                        if has_top && has_left {
                            top[column].wrapping_add(left[row]) / 2
                        } else if has_top {
                            top[column]
                        } else if has_left {
                            left[row]
                        } else {
                            fallback
                        }
                    }
                    Self::VERTICAL => {
                        if has_top {
                            top[column]
                        } else {
                            fallback
                        }
                    }
                    Self::HORIZONTAL => {
                        if has_left {
                            left[row]
                        } else {
                            fallback
                        }
                    }
                    _ => {
                        return Err(DcpError::invalid_argument(format!(
                            "Unknown intra prediction mode: {mode}"
                        )))
                    }
                };
                prediction[row * size + column] = value.max(0).min(255);
            }
        }
        Ok(prediction)
    }
}
