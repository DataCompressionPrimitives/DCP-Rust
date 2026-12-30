use crate::entities::codes::RoaringBitmap;
use crate::{DcpError, Result};

use super::rank_select_bit_vector::RankSelectBitVector;
use super::wavelet_tree::WaveletTree;

/// Query helpers over compact data structures for range counts, quantiles and equality filters.
pub struct CompressedQuerySupport;

impl CompressedQuerySupport {
    pub fn range_count(
        tree: &WaveletTree,
        low_inclusive: i32,
        high_inclusive: i32,
        left: usize,
        right: usize,
    ) -> Result<usize> {
        tree.range_count(low_inclusive, high_inclusive, left, right)
    }

    pub fn quantile(tree: &WaveletTree, left: usize, right: usize, k: usize) -> Result<i32> {
        tree.quantile(left, right, k)
    }

    pub fn equality_count(
        tree: &WaveletTree,
        value: i32,
        left: usize,
        right: usize,
    ) -> Result<usize> {
        if right < left || right > tree.size() {
            return Err(DcpError::index_out_of_bounds(
                "Wavelet query range is out of bounds.",
            ));
        }
        tree.range_count_value(value, left, right)
    }

    pub fn equality_filter(tree: &WaveletTree, value: i32) -> Result<Vec<usize>> {
        let matches = Self::equality_count(tree, value, 0, tree.size())?;
        let mut positions = Vec::with_capacity(matches);
        for index in 0..tree.size() {
            if tree.access(index)? == value {
                positions.push(index);
            }
        }
        Ok(positions)
    }

    pub fn range_count_ones(
        vector: &RankSelectBitVector,
        left: usize,
        right: usize,
    ) -> Result<usize> {
        if right < left || right > vector.length() {
            return Err(DcpError::index_out_of_bounds(
                "Bit vector range is out of bounds.",
            ));
        }
        Ok(vector.rank1(right)? - vector.rank1(left)?)
    }

    pub fn range_count_zeros(
        vector: &RankSelectBitVector,
        left: usize,
        right: usize,
    ) -> Result<usize> {
        if right < left || right > vector.length() {
            return Err(DcpError::index_out_of_bounds(
                "Bit vector range is out of bounds.",
            ));
        }
        Ok(vector.rank0(right)? - vector.rank0(left)?)
    }

    pub fn equality_filter_bits(vector: &RankSelectBitVector, bit: bool) -> Result<Vec<usize>> {
        let count = if bit {
            vector.cardinality()
        } else {
            vector.length() - vector.cardinality()
        };
        let mut positions = Vec::with_capacity(count);
        for occurrence in 1..=count {
            let position = if bit {
                vector.select1(occurrence)?
            } else {
                vector.select0(occurrence)?
            };
            positions.push(position);
        }
        Ok(positions)
    }

    /// Alias for [`equality_filter_bits`](Self::equality_filter_bits).
    pub fn equality_filter_rank_select(
        vector: &RankSelectBitVector,
        bit: bool,
    ) -> Result<Vec<usize>> {
        Self::equality_filter_bits(vector, bit)
    }

    pub fn range_count_bitmap(
        bitmap: &RoaringBitmap,
        low_inclusive: i32,
        high_inclusive: i32,
    ) -> Result<usize> {
        if low_inclusive > high_inclusive {
            return Err(DcpError::invalid_argument(
                "Range low must not exceed high.",
            ));
        }
        let values: Vec<i32> = bitmap.to_array().into();
        Ok(upper_bound(&values, high_inclusive) - lower_bound(&values, low_inclusive))
    }

    /// Alias for [`range_count_bitmap`](Self::range_count_bitmap).
    pub fn range_count_roaring(
        bitmap: &RoaringBitmap,
        low_inclusive: i32,
        high_inclusive: i32,
    ) -> Result<usize> {
        Self::range_count_bitmap(bitmap, low_inclusive, high_inclusive)
    }

    pub fn quantile_bitmap(bitmap: &RoaringBitmap, k: usize) -> Result<i32> {
        let values: Vec<i32> = bitmap.to_array().into();
        if k >= values.len() {
            return Err(DcpError::invalid_argument(format!(
                "Bitmap quantile out of range: {k} Size: {}",
                values.len()
            )));
        }
        Ok(values[k])
    }

    /// Alias for [`quantile_bitmap`](Self::quantile_bitmap).
    pub fn quantile_roaring(bitmap: &RoaringBitmap, k: usize) -> Result<i32> {
        Self::quantile_bitmap(bitmap, k)
    }

    pub fn contains(bitmap: &RoaringBitmap, value: i32) -> bool {
        bitmap.contains(value)
    }
}

fn lower_bound(values: &[i32], target: i32) -> usize {
    let mut low = 0usize;
    let mut high = values.len();
    while low < high {
        let middle = (low + high) >> 1;
        if values[middle] < target {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

fn upper_bound(values: &[i32], target: i32) -> usize {
    let mut low = 0usize;
    let mut high = values.len();
    while low < high {
        let middle = (low + high) >> 1;
        if values[middle] <= target {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavelet_queries() {
        let tree = WaveletTree::new(&[3, 1, 4, 1, 5, 9, 2, 6]).unwrap();
        assert_eq!(
            CompressedQuerySupport::range_count(&tree, 1, 2, 0, 8).unwrap(),
            3
        );
        assert_eq!(CompressedQuerySupport::quantile(&tree, 0, 8, 7).unwrap(), 9);
        assert_eq!(
            CompressedQuerySupport::equality_count(&tree, 1, 0, 8).unwrap(),
            2
        );
        assert_eq!(
            CompressedQuerySupport::equality_filter(&tree, 1).unwrap(),
            vec![1, 3]
        );
        assert_eq!(
            CompressedQuerySupport::equality_filter(&tree, 99).unwrap(),
            Vec::<usize>::new()
        );
        assert_eq!(
            CompressedQuerySupport::range_count(&tree, 20, 30, 0, 8).unwrap(),
            0
        );
        assert_eq!(
            CompressedQuerySupport::range_count(&tree, 0, 0, 0, 0).unwrap(),
            0
        );
        let empty = WaveletTree::new(&[]).unwrap();
        assert_eq!(
            CompressedQuerySupport::range_count(&empty, 0, 5, 0, 0).unwrap(),
            0
        );
        assert!(CompressedQuerySupport::quantile(&empty, 0, 0, 0).is_err());
    }

    #[test]
    fn rank_select_queries() {
        let vector = RankSelectBitVector::new(&[true, false, true, true, false, true]).unwrap();
        assert_eq!(
            CompressedQuerySupport::range_count_ones(&vector, 0, 3).unwrap(),
            2
        );
        assert_eq!(
            CompressedQuerySupport::range_count_zeros(&vector, 0, 3).unwrap(),
            1
        );
        assert_eq!(
            CompressedQuerySupport::range_count_ones(&vector, 2, 6).unwrap(),
            3
        );
        assert_eq!(
            CompressedQuerySupport::range_count_zeros(&vector, 2, 6).unwrap(),
            1
        );
        assert_eq!(
            CompressedQuerySupport::equality_filter_bits(&vector, true).unwrap(),
            vec![0, 2, 3, 5]
        );
        assert_eq!(
            CompressedQuerySupport::equality_filter_bits(&vector, false).unwrap(),
            vec![1, 4]
        );
        assert!(CompressedQuerySupport::range_count_ones(&vector, 2, 9).is_err());
        assert!(CompressedQuerySupport::range_count_zeros(&vector, 4, 2).is_err());
    }
}
