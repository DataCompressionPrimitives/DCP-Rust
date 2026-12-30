use crate::{DcpError, Result};

pub struct MotionPredictor;

impl MotionPredictor {
    pub fn find_best_translation(
        previous: &[u8],
        current: &[u8],
        width: i32,
        height: i32,
        search_radius: i32,
    ) -> Result<Vec<i32>> {
        Self::validate_frames(previous, current, width, height)?;
        if search_radius < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Search radius cannot be negative: {search_radius}"
            )));
        }
        let mut best_dx = 0;
        let mut best_dy = 0;
        let mut best_sad = i64::MAX;
        let width_usize = width as usize;
        let height_usize = height as usize;
        for dy in -search_radius..=search_radius {
            for dx in -search_radius..=search_radius {
                let mut sad = 0i64;
                let mut compared = 0i32;
                for y in 0..height_usize {
                    let source_y = y as i32 - dy;
                    if source_y < 0 || source_y as usize >= height_usize {
                        continue;
                    }
                    for x in 0..width_usize {
                        let source_x = x as i32 - dx;
                        if source_x < 0 || source_x as usize >= width_usize {
                            continue;
                        }
                        let current_value = current[y * width_usize + x] as i32;
                        let previous_value =
                            previous[source_y as usize * width_usize + source_x as usize] as i32;
                        sad += (current_value - previous_value).abs() as i64;
                        compared += 1;
                    }
                }
                if compared > 0 && sad < best_sad {
                    best_sad = sad;
                    best_dx = dx;
                    best_dy = dy;
                }
            }
        }
        Ok(vec![best_dx, best_dy])
    }

    pub fn predict(previous: &[u8], width: i32, height: i32, dx: i32, dy: i32) -> Result<Vec<u8>> {
        Self::validate_frame(previous, width, height)?;
        let width_usize = width as usize;
        let height_usize = height as usize;
        let mut prediction = vec![0u8; width_usize * height_usize];
        for y in 0..height_usize {
            let source_y = y as i32 - dy;
            if source_y < 0 || source_y as usize >= height_usize {
                continue;
            }
            for x in 0..width_usize {
                let source_x = x as i32 - dx;
                if source_x < 0 || source_x as usize >= width_usize {
                    continue;
                }
                prediction[y * width_usize + x] =
                    previous[source_y as usize * width_usize + source_x as usize];
            }
        }
        Ok(prediction)
    }

    pub fn residual(
        previous: &[u8],
        current: &[u8],
        width: i32,
        height: i32,
        dx: i32,
        dy: i32,
    ) -> Result<Vec<u8>> {
        Self::validate_frames(previous, current, width, height)?;
        let prediction = Self::predict(previous, width, height, dx, dy)?;
        let mut residual = vec![0u8; current.len()];
        for index in 0..current.len() {
            residual[index] = current[index].wrapping_sub(prediction[index]);
        }
        Ok(residual)
    }

    pub fn reconstruct(
        previous: &[u8],
        residual: &[u8],
        width: i32,
        height: i32,
        dx: i32,
        dy: i32,
    ) -> Result<Vec<u8>> {
        Self::validate_frames(previous, residual, width, height)?;
        let prediction = Self::predict(previous, width, height, dx, dy)?;
        let mut reconstructed = vec![0u8; residual.len()];
        for index in 0..residual.len() {
            reconstructed[index] = prediction[index].wrapping_add(residual[index]);
        }
        Ok(reconstructed)
    }

    fn validate_frame(frame: &[u8], width: i32, height: i32) -> Result<()> {
        if width <= 0 || height <= 0 || frame.len() as i64 != width as i64 * height as i64 {
            return Err(DcpError::invalid_argument(
                "Invalid frame dimensions or length.",
            ));
        }
        Ok(())
    }

    fn validate_frames(first: &[u8], second: &[u8], width: i32, height: i32) -> Result<()> {
        Self::validate_frame(first, width, height)?;
        Self::validate_frame(second, width, height)
    }
}
