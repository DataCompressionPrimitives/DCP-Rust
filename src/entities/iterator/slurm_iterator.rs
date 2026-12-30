use crate::{DcpError, Result};

/// Strided permutation ("slurm") iterator over the index range `[0, size)`.
///
/// Visits indices by repeatedly adding a stride that is coprime to `size`, wrapping around the
/// range, so every index is visited exactly once. With the default stride the permutation spreads
/// nearby indices apart for locality and compression experiments.
pub struct SlurmIterator {
    size: i32,
    stride: i32,
    count: i32,
    current: i32,
}

impl SlurmIterator {
    pub fn new(size: i32) -> Result<Self> {
        let stride = default_stride(size)?;
        Self::with_stride(size, stride)
    }

    pub fn with_stride(size: i32, stride: i32) -> Result<Self> {
        if size < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Size cannot be negative. Size: {size}"
            )));
        }
        if size > 0 && (stride < 1 || gcd(size, stride) != 1) {
            return Err(DcpError::invalid_argument(format!(
                "Stride must be positive and coprime to size. Size: {size} Stride: {stride}"
            )));
        }
        Ok(Self {
            size,
            stride,
            count: 0,
            current: 0,
        })
    }

    pub fn has_next(&self) -> bool {
        self.count < self.size
    }
}

fn default_stride(size: i32) -> Result<i32> {
    if size < 0 {
        return Err(DcpError::invalid_argument(format!(
            "Size cannot be negative. Size: {size}"
        )));
    }
    if size <= 1 {
        return Ok(1);
    }
    let mut candidate = (size / 2).max(1);
    while gcd(size, candidate) != 1 {
        candidate = candidate
            .checked_add(1)
            .ok_or_else(|| DcpError::invalid_argument("No coprime stride found."))?;
    }
    Ok(candidate)
}

fn gcd(first: i32, second: i32) -> i32 {
    let mut a = first.abs();
    let mut b = second.abs();
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

impl Iterator for SlurmIterator {
    type Item = i32;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.has_next() {
            return None;
        }
        let value = self.current;
        if self.size > 0 {
            self.current =
                ((i64::from(self.current) + i64::from(self.stride)) % i64::from(self.size)) as i32;
        }
        self.count += 1;
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slurm_iterator_permutes_range_and_validates_stride() {
        assert!(SlurmIterator::new(-1).is_err());
        assert!(SlurmIterator::with_stride(6, 0).is_err());
        assert!(SlurmIterator::with_stride(6, 2).is_err());
        let single = SlurmIterator::new(1).unwrap();
        assert_eq!(single.collect::<Vec<_>>(), vec![0]);

        let values: Vec<i32> = SlurmIterator::new(6).unwrap().collect();
        let mut sorted = values.clone();
        sorted.sort();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(values, vec![0, 5, 4, 3, 2, 1]);

        let empty = SlurmIterator::new(0).unwrap();
        assert_eq!(empty.collect::<Vec<_>>(), Vec::<i32>::new());
    }
}
