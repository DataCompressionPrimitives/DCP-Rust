use crate::{DcpError, Result};

/// Bit vector with rank (1s before a position) and select (position of the k-th 1 or 0).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankSelectBitVector {
    length: usize,
    words: Vec<u64>,
    word_ranks: Vec<usize>,
}

impl RankSelectBitVector {
    pub fn new(bits: &[bool]) -> Result<Self> {
        let length = bits.len();
        let word_count = length / 64 + usize::from(length % 64 != 0);
        let mut words = vec![0u64; word_count];
        for (index, &bit) in bits.iter().enumerate() {
            if bit {
                words[index >> 6] |= 1u64 << (index & 63);
            }
        }
        let mut word_ranks = vec![0usize; word_count + 1];
        for word in 0..word_count {
            word_ranks[word + 1] = word_ranks[word] + words[word].count_ones() as usize;
        }
        Ok(Self {
            length,
            words,
            word_ranks,
        })
    }

    pub fn length(&self) -> usize {
        self.length
    }

    pub fn cardinality(&self) -> usize {
        self.word_ranks[self.words.len()]
    }

    pub fn get(&self, index: usize) -> Result<bool> {
        self.validate_index(index)?;
        Ok((self.words[index >> 6] & (1u64 << (index & 63))) != 0)
    }

    pub fn rank1(&self, position: usize) -> Result<usize> {
        self.validate_position(position)?;
        if position == 0 {
            return Ok(0);
        }
        let word = (position - 1) >> 6;
        let used = position - (word << 6);
        let mask = if used == 64 {
            u64::MAX
        } else {
            (1u64 << used) - 1
        };
        Ok(self.word_ranks[word] + (self.words[word] & mask).count_ones() as usize)
    }

    pub fn rank0(&self, position: usize) -> Result<usize> {
        Ok(position - self.rank1(position)?)
    }

    pub fn select1(&self, occurrence: usize) -> Result<usize> {
        self.select(true, occurrence)
    }

    pub fn select0(&self, occurrence: usize) -> Result<usize> {
        self.select(false, occurrence)
    }

    fn select(&self, one: bool, occurrence: usize) -> Result<usize> {
        let total = if one {
            self.rank1(self.length)?
        } else {
            self.rank0(self.length)?
        };
        if occurrence < 1 || occurrence > total {
            return Err(DcpError::invalid_argument(format!(
                "Select occurrence out of range: {occurrence} Total: {total}"
            )));
        }
        let mut low = 0usize;
        let mut high = self.words.len() - 1;
        while low < high {
            let middle = (low + high) >> 1;
            if self.count_up_to_word(one, middle as isize) >= occurrence {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        let word_index = low;
        let before = self.count_up_to_word(one, word_index as isize - 1);
        let remaining = occurrence - before;
        let mut word = if one {
            self.words[word_index]
        } else {
            !self.words[word_index]
        };
        if !one && word_index == self.words.len() - 1 && (self.length & 63) != 0 {
            word &= (1u64 << (self.length & 63)) - 1;
        }
        for _ in 1..remaining {
            word &= word - 1;
        }
        Ok((word_index << 6) + word.trailing_zeros() as usize)
    }

    fn count_up_to_word(&self, one: bool, word_index: isize) -> usize {
        if word_index < 0 {
            return 0;
        }
        let index = word_index as usize;
        let ones = self.word_ranks[index + 1];
        let bits = self.length.min((index + 1) << 6);
        if one {
            ones
        } else {
            bits - ones
        }
    }

    fn validate_index(&self, index: usize) -> Result<()> {
        if index >= self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of range: {index}"
            )));
        }
        Ok(())
    }

    fn validate_position(&self, position: usize) -> Result<()> {
        if position > self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Position out of range: {position}"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_select_all_positions() {
        let bits = [true, false, true, true, false, false, true, false, true];
        let vector = RankSelectBitVector::new(&bits).unwrap();
        assert_eq!(vector.length(), bits.len());
        assert_eq!(vector.cardinality(), 5);
        let mut ones = 0usize;
        for position in 0..=bits.len() {
            assert_eq!(vector.rank1(position).unwrap(), ones);
            assert_eq!(vector.rank0(position).unwrap(), position - ones);
            if position < bits.len() && bits[position] {
                ones += 1;
            }
        }
        let mut occurrence1 = 0usize;
        let mut occurrence0 = 0usize;
        for (index, &bit) in bits.iter().enumerate() {
            if bit {
                occurrence1 += 1;
                assert_eq!(vector.select1(occurrence1).unwrap(), index);
            } else {
                occurrence0 += 1;
                assert_eq!(vector.select0(occurrence0).unwrap(), index);
            }
        }
        assert!(vector.select1(0).is_err());
        assert!(vector.rank1(bits.len() + 1).is_err());
        assert!(vector.get(bits.len()).is_err());
    }

    #[test]
    fn empty_and_full_vector_boundaries() {
        let empty = RankSelectBitVector::new(&[]).unwrap();
        assert_eq!(empty.length(), 0);
        assert_eq!(empty.cardinality(), 0);
        assert_eq!(empty.rank1(0).unwrap(), 0);
        assert_eq!(empty.rank0(0).unwrap(), 0);
        assert!(empty.select1(1).is_err());
        let all_true = vec![true; 130];
        let full = RankSelectBitVector::new(&all_true).unwrap();
        assert_eq!(full.cardinality(), 130);
        assert_eq!(full.rank1(64).unwrap(), 64);
        assert_eq!(full.rank1(130).unwrap(), 130);
        assert_eq!(full.select1(130).unwrap(), 129);
        assert!(full.select0(1).is_err());
    }
}
