use crate::{DcpError, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollingHash {
    window_size: i32,
    base: i64,
    base_power: i64,
    hash: i64,
}

impl RollingHash {
    pub fn new(window_size: i32, base: i64) -> Result<Self> {
        if window_size < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Window size must be positive: {window_size}"
            )));
        }
        if base <= 1 {
            return Err(DcpError::invalid_argument(format!(
                "Hash base must be greater than one: {base}"
            )));
        }
        let mut power: i64 = 1;
        for _ in 0..(window_size - 1) {
            power = power.wrapping_mul(base);
        }
        Ok(Self {
            window_size,
            base,
            base_power: power,
            hash: 0,
        })
    }

    pub fn window_size(&self) -> i32 {
        self.window_size
    }

    pub fn value(&self) -> i64 {
        self.hash
    }

    pub fn reset(&mut self) {
        self.hash = 0;
    }

    pub fn append(&mut self, value: u8) -> i64 {
        self.hash = self
            .hash
            .wrapping_mul(self.base)
            .wrapping_add((value as i64) & 0xFF);
        self.hash
    }

    pub fn slide(&mut self, outgoing: u8, incoming: u8) -> i64 {
        let removed = ((outgoing as i64) & 0xFF).wrapping_mul(self.base_power);
        self.hash = self
            .hash
            .wrapping_sub(removed)
            .wrapping_mul(self.base)
            .wrapping_add((incoming as i64) & 0xFF);
        self.hash
    }
}
