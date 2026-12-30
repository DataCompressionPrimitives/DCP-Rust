use std::collections::HashMap;
use std::hash::Hash;

use crate::entities::symbol::symbol::Symbol;
use crate::entities::symbol::symbol_iterator::SymbolIterator;
use crate::{DcpError, Result};

/// Multiton registry for unique [`Symbol`] instances.
///
/// Each key owns exactly one symbol instance and each registered symbol maps back to exactly one
/// key, providing a stable key-to-symbol and symbol-to-key bijection. Symbols are identified by
/// object identity (their allocation address), matching Java's `IdentityHashMap` semantics.
pub struct SymbolMultiton<K, S: Symbol> {
    creator: Box<dyn Fn(&K) -> Result<S>>,
    entries: Vec<(K, Box<S>)>,
    key_to_index: HashMap<K, usize>,
    symbol_to_index: HashMap<usize, usize>,
}

impl<K: Eq + Hash + Clone, S: Symbol> SymbolMultiton<K, S> {
    pub fn new<F>(creator: F) -> Self
    where
        F: Fn(&K) -> Result<S> + 'static,
    {
        Self {
            creator: Box::new(creator),
            entries: Vec::new(),
            key_to_index: HashMap::new(),
            symbol_to_index: HashMap::new(),
        }
    }

    pub fn intern(&mut self, key: K) -> Result<&mut S> {
        if let Some(&index) = self.key_to_index.get(&key) {
            return Ok(self.entries[index].1.as_mut());
        }
        let created = (self.creator)(&key)?;
        let boxed = Box::new(created);
        let address = &*boxed as *const S as usize;
        if self.symbol_to_index.contains_key(&address) {
            return Err(DcpError::invalid_argument(
                "Symbol creator reused an existing symbol.",
            ));
        }
        let index = self.entries.len();
        self.key_to_index.insert(key.clone(), index);
        self.symbol_to_index.insert(address, index);
        self.entries.push((key, boxed));
        Ok(self.entries[index].1.as_mut())
    }

    pub fn get(&self, key: &K) -> Option<&S> {
        self.key_to_index
            .get(key)
            .map(|&index| self.entries[index].1.as_ref())
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut S> {
        self.key_to_index
            .get(key)
            .map(|&index| self.entries[index].1.as_mut())
    }

    pub fn key_of(&self, symbol: &S) -> Result<K> {
        let address = symbol as *const S as usize;
        let &index = self.symbol_to_index.get(&address).ok_or_else(|| {
            DcpError::invalid_argument("Symbol is not registered in this multiton.")
        })?;
        Ok(self.entries[index].0.clone())
    }

    pub fn contains(&self, symbol: &S) -> bool {
        let address = symbol as *const S as usize;
        self.symbol_to_index.contains_key(&address)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.key_to_index.contains_key(key)
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn symbols(&self) -> Vec<&S> {
        self.entries
            .iter()
            .map(|(_, symbol)| symbol.as_ref())
            .collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &S> {
        self.entries.iter().map(|(_, symbol)| symbol.as_ref())
    }

    pub fn iterator<'a, I>(&'a mut self, keys: I) -> SymbolIterator<'a, K, S, I>
    where
        I: Iterator<Item = K>,
    {
        SymbolIterator::new(self, keys)
    }
}

/// Borrowing iterator over the interned symbols in insertion order.
pub struct SymbolMultitonIter<'a, K, S: Symbol> {
    inner: std::slice::Iter<'a, (K, Box<S>)>,
}

impl<'a, K, S: Symbol> Iterator for SymbolMultitonIter<'a, K, S> {
    type Item = &'a S;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next().map(|(_, symbol)| symbol.as_ref())
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<'a, K, S: Symbol> IntoIterator for &'a SymbolMultiton<K, S> {
    type Item = &'a S;
    type IntoIter = SymbolMultitonIter<'a, K, S>;

    fn into_iter(self) -> Self::IntoIter {
        SymbolMultitonIter {
            inner: self.entries.iter(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::bit::BitStreamSerializable;
    use crate::entities::symbol::symbol::SymbolState;
    use crate::io::{BitInputStream, BitOutputStream};

    #[derive(Clone)]
    struct TestSymbol {
        state: SymbolState,
    }

    impl TestSymbol {
        fn new(index: i32) -> Self {
            Self {
                state: SymbolState::new(index),
            }
        }
    }

    impl BitStreamSerializable for TestSymbol {
        fn read_from(&self, _bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
            Ok(Self::new(self.index_value()))
        }

        fn write_to(&self, _bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
            Ok(())
        }
    }

    impl Symbol for TestSymbol {
        fn symbol_state(&self) -> &SymbolState {
            &self.state
        }

        fn symbol_state_mut(&mut self) -> &mut SymbolState {
            &mut self.state
        }
    }

    #[test]
    fn symbol_state_counters() {
        let mut symbol = TestSymbol::new(7);
        assert_eq!(symbol.index_value(), 7);
        assert_eq!(symbol.number_of_occurrences(), 0);
        assert_eq!(symbol.increment_and_get(), 1);
        assert_eq!(symbol.increment_and_get(), 2);
        assert_eq!(symbol.number_of_occurrences(), 2);
    }

    #[test]
    fn multiton_interns_bijectively_and_iterates() {
        let mut multiton: SymbolMultiton<i32, TestSymbol> =
            SymbolMultiton::new(|key| Ok(TestSymbol::new(*key)));
        {
            let symbol = multiton.intern(3).unwrap();
            assert_eq!(symbol.index_value(), 3);
        }
        assert_eq!(multiton.size(), 1);
        assert!(multiton.contains_key(&3));
        assert_eq!(multiton.get(&3).unwrap().index_value(), 3);
        assert!(multiton.get(&4).is_none());
        let address = multiton.get(&3).unwrap() as *const TestSymbol as usize;
        assert_eq!(multiton.key_of(multiton.get(&3).unwrap()).unwrap(), 3);
        assert!(multiton.contains(multiton.get(&3).unwrap()));
        let other = TestSymbol::new(3);
        assert!(!multiton.contains(&other));
        assert_eq!(
            multiton.intern(3).unwrap() as *const TestSymbol as usize,
            address
        );
        assert_eq!(multiton.symbols().len(), 1);

        let keys = vec![1, 3, 2];
        let collected: Vec<TestSymbol> = multiton
            .iterator(keys.into_iter())
            .collect::<Result<Vec<_>>>()
            .unwrap();
        assert_eq!(collected.len(), 3);
        assert_eq!(multiton.size(), 3);
        assert_eq!(multiton.intern(1).unwrap().index_value(), 1);
    }
}
