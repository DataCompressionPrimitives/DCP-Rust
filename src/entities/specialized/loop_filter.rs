use crate::{DcpError, Result};

pub struct LoopFilter;

impl LoopFilter {
    pub fn deblock(
        frame: &mut [i32],
        width: i32,
        height: i32,
        block_size: i32,
        threshold: i32,
    ) -> Result<()> {
        if width <= 0 || height <= 0 || frame.len() as i64 != width as i64 * height as i64 {
            return Err(DcpError::invalid_argument("Invalid loop filter frame."));
        }
        if block_size < 1 {
            return Err(DcpError::invalid_argument("Block size must be positive."));
        }
        if threshold <= 0 {
            return Ok(());
        }
        let width_usize = width as usize;
        let height_usize = height as usize;
        let block_size_usize = block_size as usize;
        for y in 0..height_usize {
            let mut x = block_size_usize;
            while x < width_usize {
                let left_index = y * width_usize + x - 1;
                let right_index = y * width_usize + x;
                Self::smooth(frame, left_index, right_index, threshold);
                x += block_size_usize;
            }
        }
        let mut y = block_size_usize;
        while y < height_usize {
            for x in 0..width_usize {
                let top_index = (y - 1) * width_usize + x;
                let bottom_index = y * width_usize + x;
                Self::smooth(frame, top_index, bottom_index, threshold);
            }
            y += block_size_usize;
        }
        Ok(())
    }

    fn smooth(frame: &mut [i32], first_index: usize, second_index: usize, threshold: i32) {
        let first = frame[first_index];
        let second = frame[second_index];
        if first.wrapping_sub(second).wrapping_abs() <= threshold {
            frame[first_index] = first.wrapping_mul(3).wrapping_add(second).wrapping_add(2) / 4;
            frame[second_index] = second.wrapping_mul(3).wrapping_add(first).wrapping_add(2) / 4;
        }
    }
}
