use crate::{DcpError, Result};

pub struct BackgroundValueFinder;

impl BackgroundValueFinder {
    pub fn find_background_value(data: &[u8]) -> Result<u8> {
        if data.is_empty() {
            return Err(DcpError::invalid_argument("Data must not be empty."));
        }
        let mut counts = [0i32; 256];
        for &value in data {
            let slot = &mut counts[value as usize];
            *slot = slot.wrapping_add(1);
        }
        let mut best_value = 0usize;
        for symbol in 1..256 {
            if counts[symbol] > counts[best_value] {
                best_value = symbol;
            }
        }
        Ok(best_value as u8)
    }

    pub fn count_background(data: &[u8], background: u8) -> usize {
        data.iter().filter(|&&value| value == background).count()
    }

    pub fn find_foreground_indices(data: &[u8], background: u8) -> Vec<usize> {
        let mut indices = Vec::new();
        for (index, &value) in data.iter().enumerate() {
            if value != background {
                indices.push(index);
            }
        }
        indices
    }
}
