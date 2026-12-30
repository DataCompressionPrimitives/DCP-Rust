use crate::{DcpError, Result};

use super::rank_select_bit_vector::RankSelectBitVector;

/// Wavelet tree over non-negative integers with access, rank and range-count queries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaveletTree {
    length: usize,
    max_value: i32,
    root: Option<Box<Node>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Node {
    low: i32,
    high: i32,
    bits: Option<RankSelectBitVector>,
    zero: Option<Box<Node>>,
    one: Option<Box<Node>>,
}

impl Node {
    fn is_leaf(&self) -> bool {
        self.low == self.high
    }
}

impl WaveletTree {
    pub fn new(values: &[i32]) -> Result<Self> {
        let length = values.len();
        let mut maximum = 0i32;
        for &value in values {
            if value < 0 {
                return Err(DcpError::invalid_argument(format!(
                    "Negative wavelet value: {value}"
                )));
            }
            maximum = maximum.max(value);
        }
        let root = if length == 0 {
            None
        } else {
            Some(Box::new(build(values, 0, maximum)?))
        };
        Ok(Self {
            length,
            max_value: maximum,
            root,
        })
    }

    pub fn size(&self) -> usize {
        self.length
    }

    pub fn max_value(&self) -> i32 {
        self.max_value
    }

    pub fn access(&self, index: usize) -> Result<i32> {
        if index >= self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Access index out of range: {index}"
            )));
        }
        let mut node = self
            .root
            .as_deref()
            .ok_or_else(|| DcpError::invalid_state("Wavelet tree is empty."))?;
        let mut position = index;
        while !node.is_leaf() {
            let bits = node
                .bits
                .as_ref()
                .ok_or_else(|| DcpError::invalid_state("Wavelet tree node is missing bits."))?;
            if bits.get(position)? {
                position = bits.rank1(position)?;
                node = node
                    .one
                    .as_deref()
                    .ok_or_else(|| DcpError::invalid_state("Wavelet tree child is missing."))?;
            } else {
                position = bits.rank0(position)?;
                node = node
                    .zero
                    .as_deref()
                    .ok_or_else(|| DcpError::invalid_state("Wavelet tree child is missing."))?;
            }
        }
        Ok(node.low)
    }

    /// Counts occurrences of `value` in `values[0..position)`.
    pub fn rank(&self, value: i32, position: usize) -> Result<usize> {
        if position > self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Rank position out of range: {position}"
            )));
        }
        let root = match self.root.as_deref() {
            Some(root) => root,
            None => return Ok(0),
        };
        if value < root.low || value > root.high {
            return Ok(0);
        }
        let mut node = root;
        let mut current_position = position;
        while !node.is_leaf() {
            let middle = node.low + (node.high - node.low) / 2;
            let bits = node
                .bits
                .as_ref()
                .ok_or_else(|| DcpError::invalid_state("Wavelet tree node is missing bits."))?;
            if value <= middle {
                current_position = bits.rank0(current_position)?;
                node = match node.zero.as_deref() {
                    Some(child) => child,
                    None => return Ok(0),
                };
            } else {
                current_position = bits.rank1(current_position)?;
                node = match node.one.as_deref() {
                    Some(child) => child,
                    None => return Ok(0),
                };
            }
        }
        Ok(current_position)
    }

    /// Counts occurrences of `value` over positions `[left, right)`.
    pub fn range_count_value(&self, value: i32, left: usize, right: usize) -> Result<usize> {
        if right < left {
            return Err(DcpError::index_out_of_bounds(format!(
                "Range out of bounds. Left: {left} Right: {right} Length: {}",
                self.length
            )));
        }
        let right_rank = self.rank(value, right)?;
        let left_rank = self.rank(value, left)?;
        Ok(right_rank - left_rank)
    }

    /// Alias for [`range_count_value`](Self::range_count_value).
    pub fn count_value(&self, value: i32, left: usize, right: usize) -> Result<usize> {
        self.range_count_value(value, left, right)
    }

    /// Counts values in `[low_inclusive, high_inclusive]` over positions `[left, right)`.
    pub fn range_count(
        &self,
        low_inclusive: i32,
        high_inclusive: i32,
        left: usize,
        right: usize,
    ) -> Result<usize> {
        if low_inclusive > high_inclusive {
            return Err(DcpError::invalid_argument(
                "Range low must not exceed high.",
            ));
        }
        self.validate_range(left, right)?;
        if self.root.is_none() || high_inclusive < 0 || low_inclusive > self.max_value {
            return Ok(0);
        }
        let high_count = count_less_or_equal(self.root.as_deref(), high_inclusive, left, right)?;
        let low_count = count_less_or_equal(
            self.root.as_deref(),
            low_inclusive.wrapping_sub(1),
            left,
            right,
        )?;
        Ok(high_count - low_count)
    }

    /// Returns the 0-based `k`-th smallest value over positions `[left, right)`.
    pub fn quantile(&self, left: usize, right: usize, k: usize) -> Result<i32> {
        self.validate_range(left, right)?;
        let range_size = right - left;
        let mut node = match self.root.as_deref() {
            Some(root) => root,
            None => {
                return Err(DcpError::invalid_argument(format!(
                    "Quantile k out of range: {k} Range size: {range_size}"
                )))
            }
        };
        if k >= range_size {
            return Err(DcpError::invalid_argument(format!(
                "Quantile k out of range: {k} Range size: {range_size}"
            )));
        }
        let mut current_left = left;
        let mut current_right = right;
        let mut remaining = k;
        while !node.is_leaf() {
            let bits = node
                .bits
                .as_ref()
                .ok_or_else(|| DcpError::invalid_state("Wavelet tree node is missing bits."))?;
            let zero_left = bits.rank0(current_left)?;
            let zero_right = bits.rank0(current_right)?;
            let zero_count = zero_right - zero_left;
            if remaining < zero_count {
                current_left = zero_left;
                current_right = zero_right;
                node = node
                    .zero
                    .as_deref()
                    .ok_or_else(|| DcpError::invalid_state("Wavelet tree child is missing."))?;
            } else {
                remaining -= zero_count;
                current_left = bits.rank1(current_left)?;
                current_right = bits.rank1(current_right)?;
                node = node
                    .one
                    .as_deref()
                    .ok_or_else(|| DcpError::invalid_state("Wavelet tree child is missing."))?;
            }
        }
        Ok(node.low)
    }

    fn validate_range(&self, left: usize, right: usize) -> Result<()> {
        if right < left || right > self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Range out of bounds. Left: {left} Right: {right} Length: {}",
                self.length
            )));
        }
        Ok(())
    }
}

fn count_less_or_equal(
    node: Option<&Node>,
    value: i32,
    left: usize,
    right: usize,
) -> Result<usize> {
    let node = match node {
        Some(node) => node,
        None => return Ok(0),
    };
    if left >= right || value < node.low {
        return Ok(0);
    }
    if node.high <= value {
        return Ok(right - left);
    }
    if node.is_leaf() {
        return Ok(if node.low <= value { right - left } else { 0 });
    }
    let bits = node
        .bits
        .as_ref()
        .ok_or_else(|| DcpError::invalid_state("Wavelet tree node is missing bits."))?;
    let zero_left = bits.rank0(left)?;
    let zero_right = bits.rank0(right)?;
    let one_left = bits.rank1(left)?;
    let one_right = bits.rank1(right)?;
    Ok(
        count_less_or_equal(node.zero.as_deref(), value, zero_left, zero_right)?
            + count_less_or_equal(node.one.as_deref(), value, one_left, one_right)?,
    )
}

fn build(values: &[i32], low: i32, high: i32) -> Result<Node> {
    if low == high {
        return Ok(Node {
            low,
            high,
            bits: None,
            zero: None,
            one: None,
        });
    }
    let middle = low + (high - low) / 2;
    let mut bits = vec![false; values.len()];
    let mut zeros = 0usize;
    for (index, &value) in values.iter().enumerate() {
        let is_one = value > middle;
        bits[index] = is_one;
        if !is_one {
            zeros += 1;
        }
    }
    let mut zero_values = Vec::with_capacity(zeros);
    let mut one_values = Vec::with_capacity(values.len() - zeros);
    for &value in values {
        if value > middle {
            one_values.push(value);
        } else {
            zero_values.push(value);
        }
    }
    let zero = if zeros == 0 {
        None
    } else {
        Some(Box::new(build(&zero_values, low, middle)?))
    };
    let one = if one_values.is_empty() {
        None
    } else {
        Some(Box::new(build(&one_values, middle + 1, high)?))
    };
    Ok(Node {
        low,
        high,
        bits: Some(RankSelectBitVector::new(&bits)?),
        zero,
        one,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_rank_and_range_count() {
        let values = [1, 0, 2, 1, 3, 1, 0, 2, 4, 1, 4, 0];
        let tree = WaveletTree::new(&values).unwrap();
        assert_eq!(tree.size(), values.len());
        assert_eq!(tree.max_value(), 4);
        for (index, &value) in values.iter().enumerate() {
            assert_eq!(tree.access(index).unwrap(), value);
        }
        for value in 0..=4 {
            for position in 0..=values.len() {
                let expected = values[..position]
                    .iter()
                    .filter(|&&item| item == value)
                    .count();
                assert_eq!(tree.rank(value, position).unwrap(), expected);
            }
        }
        assert_eq!(tree.range_count_value(1, 0, values.len()).unwrap(), 4);
        assert_eq!(tree.range_count_value(1, 2, 8).unwrap(), 2);
        assert_eq!(tree.rank(99, values.len()).unwrap(), 0);
        let empty = WaveletTree::new(&[]).unwrap();
        assert_eq!(empty.size(), 0);
        assert_eq!(empty.rank(0, 0).unwrap(), 0);
        assert!(WaveletTree::new(&[-1]).is_err());
        assert!(tree.access(values.len()).is_err());
        assert!(tree.rank(0, values.len() + 1).is_err());
    }

    #[test]
    fn range_counts_and_quantiles() {
        let tree = WaveletTree::new(&[3, 1, 4, 1, 5, 9, 2, 6]).unwrap();
        assert_eq!(tree.range_count(1, 2, 0, 8).unwrap(), 3);
        assert_eq!(tree.range_count(1, 4, 0, 8).unwrap(), 5);
        assert_eq!(tree.range_count(2, 5, 2, 7).unwrap(), 3);
        assert_eq!(tree.quantile(0, 8, 0).unwrap(), 1);
        assert_eq!(tree.quantile(0, 8, 2).unwrap(), 2);
        assert_eq!(tree.quantile(0, 8, 7).unwrap(), 9);
        assert_eq!(tree.quantile(2, 5, 2).unwrap(), 5);
        assert!(tree.quantile(0, 8, 8).is_err());
        assert!(tree.range_count(3, 2, 0, 8).is_err());
        assert!(tree.range_count(0, 5, 2, 9).is_err());
        assert!(tree.range_count(0, 5, 4, 2).is_err());
        let empty = WaveletTree::new(&[]).unwrap();
        assert_eq!(empty.range_count(0, 5, 0, 0).unwrap(), 0);
        assert!(empty.quantile(0, 0, 0).is_err());
    }
}
