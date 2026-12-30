use std::iter::Peekable;

use crate::{DcpError, Result};

/// Interleaves multiple iterators in round-robin chunks of a configurable size.
///
/// With chunk size 1 this yields one element from each source in turn, skipping exhausted
/// sources. Larger chunk sizes emit that many consecutive elements from each source before moving
/// to the next one.
pub struct InterleavingIterator<I: Iterator> {
    iterators: Vec<Peekable<I>>,
    chunk_size: i32,
    current_source: Option<usize>,
    remaining_in_chunk: i32,
}

impl<I: Iterator> InterleavingIterator<I> {
    pub fn new(chunk_size: i32, iterators: Vec<I>) -> Result<Self> {
        if chunk_size < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Chunk size must be >= 1. ChunkSize: {chunk_size}"
            )));
        }
        Ok(Self {
            iterators: iterators
                .into_iter()
                .map(|iterator| iterator.peekable())
                .collect(),
            chunk_size,
            current_source: None,
            remaining_in_chunk: 0,
        })
    }

    pub fn from_iterables<S>(chunk_size: i32, sources: Vec<S>) -> Result<Self>
    where
        S: IntoIterator<IntoIter = I>,
    {
        let iterators: Vec<I> = sources.into_iter().map(IntoIterator::into_iter).collect();
        Self::new(chunk_size, iterators)
    }

    fn advance_to_available(&mut self) -> bool {
        if self.iterators.is_empty() {
            return false;
        }
        if self.remaining_in_chunk > 0 {
            if let Some(current) = self.current_source {
                if self.iterators[current].peek().is_some() {
                    return true;
                }
            }
        }
        let source_count = self.iterators.len();
        let start = match self.current_source {
            Some(current) => (current + 1) % source_count,
            None => 0,
        };
        for attempt in 0..source_count {
            let candidate = (start + attempt) % source_count;
            self.current_source = Some(candidate);
            if self.iterators[candidate].peek().is_some() {
                self.remaining_in_chunk = self.chunk_size;
                return true;
            }
        }
        false
    }

    pub fn has_next(&mut self) -> bool {
        self.advance_to_available()
    }
}

impl<I: Iterator> Iterator for InterleavingIterator<I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.advance_to_available() {
            return None;
        }
        self.remaining_in_chunk -= 1;
        let current = self.current_source?;
        self.iterators[current].next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interleaving_iterator_round_robin_chunks() {
        assert!(InterleavingIterator::new(0, Vec::<std::vec::IntoIter<i32>>::new()).is_err());
        let mut empty =
            InterleavingIterator::<std::vec::IntoIter<i32>>::new(1, Vec::new()).unwrap();
        assert!(!empty.has_next());
        assert_eq!(empty.next(), None);

        let sources: Vec<Vec<i32>> = vec![vec![1, 2], vec![3, 4, 5]];
        let mut iterator = InterleavingIterator::from_iterables(2, sources).unwrap();
        assert!(iterator.has_next());
        assert_eq!(iterator.next(), Some(1));
        assert_eq!(iterator.next(), Some(2));
        assert_eq!(iterator.next(), Some(3));
        assert_eq!(iterator.next(), Some(4));
        assert_eq!(iterator.next(), Some(5));
        assert_eq!(iterator.next(), None);
    }
}
