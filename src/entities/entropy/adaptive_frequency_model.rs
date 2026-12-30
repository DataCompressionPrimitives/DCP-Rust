use crate::{DcpError, Result};

/// Shared adaptive order-0 frequency model initialized uniformly over byte symbols.
#[derive(Clone, Debug)]
pub struct AdaptiveFrequencyModel {
    frequencies: [i32; Self::SYMBOL_COUNT],
    total: i64,
}

impl AdaptiveFrequencyModel {
    pub const SYMBOL_COUNT: usize = 256;
    const RESCALE_THRESHOLD: i64 = 1 << 15;

    pub fn new() -> Self {
        let mut frequencies = [1i32; Self::SYMBOL_COUNT];
        for frequency in frequencies.iter_mut() {
            *frequency = 1;
        }
        Self {
            frequencies,
            total: Self::SYMBOL_COUNT as i64,
        }
    }

    pub fn total(&self) -> i64 {
        self.total
    }

    pub fn frequency(&self, symbol: usize) -> Result<i32> {
        self.frequencies
            .get(symbol)
            .copied()
            .ok_or_else(|| Self::symbol_index_error(symbol))
    }

    pub fn cumulative(&self, symbol: usize) -> Result<i64> {
        if symbol > Self::SYMBOL_COUNT {
            return Err(DcpError::index_out_of_bounds(format!(
                "Symbol index out of bounds. Symbol: {symbol}, Size: {}",
                Self::SYMBOL_COUNT
            )));
        }
        let mut cumulative = 0i64;
        for index in 0..symbol {
            cumulative += i64::from(self.frequencies[index]);
        }
        Ok(cumulative)
    }

    pub fn symbol_for_value(&self, value: i64) -> Result<usize> {
        let mut cumulative = 0i64;
        for symbol in 0..Self::SYMBOL_COUNT {
            let next = cumulative + i64::from(self.frequencies[symbol]);
            if value < next {
                return Ok(symbol);
            }
            cumulative = next;
        }
        Err(DcpError::invalid_argument(format!(
            "Adaptive model value out of range. Value: {value}"
        )))
    }

    pub fn update(&mut self, symbol: usize) -> Result<()> {
        if symbol >= Self::SYMBOL_COUNT {
            return Err(Self::symbol_index_error(symbol));
        }
        self.frequencies[symbol] = self.frequencies[symbol].wrapping_add(1);
        self.total += 1;
        if self.total >= Self::RESCALE_THRESHOLD {
            self.total = 0;
            for frequency in self.frequencies.iter_mut() {
                *frequency = (*frequency).wrapping_add(1) >> 1;
                self.total += i64::from(*frequency);
            }
        }
        Ok(())
    }

    fn symbol_index_error(symbol: usize) -> DcpError {
        DcpError::index_out_of_bounds(format!(
            "Symbol index out of bounds. Symbol: {symbol}, Size: {}",
            Self::SYMBOL_COUNT
        ))
    }
}

impl Default for AdaptiveFrequencyModel {
    fn default() -> Self {
        Self::new()
    }
}
