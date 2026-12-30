use crate::{DcpError, Result};

/// Shared normalized ANS frequency table and cumulative table helpers.
pub struct AnsFrequencyTable;

impl AnsFrequencyTable {
    pub const SYMBOL_COUNT: usize = 256;
    pub const SCALE_BITS: usize = 12;
    pub const TOTAL_FREQUENCY: i32 = 1 << Self::SCALE_BITS;

    pub fn normalize(counts: &[i64], total_count: i32) -> Result<Vec<i32>> {
        if counts.len() < Self::SYMBOL_COUNT {
            return Err(DcpError::index_out_of_bounds(format!(
                "Count table too short. Size: {}, Required: {}",
                counts.len(),
                Self::SYMBOL_COUNT
            )));
        }
        if total_count == 0 {
            return Err(DcpError::invalid_argument("Total count must not be zero."));
        }
        let mut frequencies = vec![0i32; Self::SYMBOL_COUNT];
        let mut present_symbols = Vec::new();
        for symbol in 0..Self::SYMBOL_COUNT {
            if counts[symbol] > 0 {
                present_symbols.push(symbol);
            }
        }
        if present_symbols.len() == 1 {
            frequencies[present_symbols[0]] = Self::TOTAL_FREQUENCY;
            return Ok(frequencies);
        }
        if present_symbols.is_empty() {
            return Err(DcpError::invalid_argument(
                "No symbols with positive count.",
            ));
        }
        let total = i64::from(total_count);
        let mut sum: i64 = 0;
        for &symbol in &present_symbols {
            let quotient = (counts[symbol].wrapping_mul(i64::from(Self::TOTAL_FREQUENCY))) / total;
            let frequency = quotient.max(1) as i32;
            frequencies[symbol] = frequency;
            sum += i64::from(frequency);
        }
        while sum < i64::from(Self::TOTAL_FREQUENCY) {
            let mut best_symbol = present_symbols[0];
            for &symbol in &present_symbols {
                if counts[symbol] > counts[best_symbol]
                    || (counts[symbol] == counts[best_symbol] && symbol < best_symbol)
                {
                    best_symbol = symbol;
                }
            }
            frequencies[best_symbol] += 1;
            sum += 1;
        }
        while sum > i64::from(Self::TOTAL_FREQUENCY) {
            let mut best_symbol: Option<usize> = None;
            for &symbol in &present_symbols {
                if frequencies[symbol] > 1
                    && match best_symbol {
                        None => true,
                        Some(best) => {
                            frequencies[symbol] > frequencies[best]
                                || (frequencies[symbol] == frequencies[best] && symbol < best)
                        }
                    }
                {
                    best_symbol = Some(symbol);
                }
            }
            let best_symbol = best_symbol
                .ok_or_else(|| DcpError::invalid_state("Unable to normalize ANS frequencies."))?;
            frequencies[best_symbol] -= 1;
            sum -= 1;
        }
        Ok(frequencies)
    }

    pub fn cumulative(frequencies: &[i32]) -> Result<Vec<i32>> {
        if frequencies.len() < Self::SYMBOL_COUNT {
            return Err(DcpError::index_out_of_bounds(format!(
                "Frequency table too short. Size: {}, Required: {}",
                frequencies.len(),
                Self::SYMBOL_COUNT
            )));
        }
        let mut cumulative = vec![0i32; Self::SYMBOL_COUNT];
        let mut sum: i32 = 0;
        for symbol in 0..Self::SYMBOL_COUNT {
            cumulative[symbol] = sum;
            sum = sum.wrapping_add(frequencies[symbol]);
        }
        Ok(cumulative)
    }
}
