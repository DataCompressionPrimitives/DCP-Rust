use crate::util::ZigZagUtil;
use crate::{DcpError, Result};

/// Iterator over signed integers in ZigZag order: 0, -1, 1, -2, 2, -3, 3, ...
pub struct ZigZagIterator {
    index: i64,
    limit: i64,
}

impl ZigZagIterator {
    pub fn new() -> Self {
        Self {
            index: 0,
            limit: i64::MAX,
        }
    }

    pub fn with_limit(limit: i64) -> Result<Self> {
        if limit < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Limit cannot be negative. Limit: {limit}"
            )));
        }
        Ok(Self { index: 0, limit })
    }

    pub fn has_next(&self) -> bool {
        self.index < self.limit
    }
}

impl Default for ZigZagIterator {
    fn default() -> Self {
        Self::new()
    }
}

impl Iterator for ZigZagIterator {
    type Item = i64;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }
        let encoded = self.index;
        self.index += 1;
        Some(ZigZagUtil::zigzag_decode_long(encoded))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zigzag_iterator_emits_alternating_order() {
        assert!(ZigZagIterator::with_limit(-1).is_err());
        let zero = ZigZagIterator::with_limit(0).unwrap();
        assert_eq!(zero.collect::<Vec<_>>(), Vec::<i64>::new());
        let values: Vec<i64> = ZigZagIterator::with_limit(8).unwrap().collect();
        assert_eq!(values, vec![0, -1, 1, -2, 2, -3, 3, -4]);
    }
}
