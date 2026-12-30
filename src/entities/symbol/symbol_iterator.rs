use std::hash::Hash;

use crate::entities::symbol::symbol::Symbol;
use crate::entities::symbol::symbol_multiton::SymbolMultiton;
use crate::Result;

/// Lazily interns a key iterator through a [`SymbolMultiton`].
pub struct SymbolIterator<'a, K, S, I>
where
    K: Eq + Hash + Clone,
    S: Symbol,
    I: Iterator<Item = K>,
{
    multiton: &'a mut SymbolMultiton<K, S>,
    keys: I,
}

impl<'a, K, S, I> SymbolIterator<'a, K, S, I>
where
    K: Eq + Hash + Clone,
    S: Symbol,
    I: Iterator<Item = K>,
{
    pub fn new(multiton: &'a mut SymbolMultiton<K, S>, keys: I) -> Self {
        Self { multiton, keys }
    }
}

impl<'a, K, S, I> Iterator for SymbolIterator<'a, K, S, I>
where
    K: Eq + Hash + Clone,
    S: Symbol + Clone,
    I: Iterator<Item = K>,
{
    type Item = Result<S>;

    fn next(&mut self) -> Option<Self::Item> {
        self.keys
            .next()
            .map(|key| self.multiton.intern(key).map(|symbol| symbol.clone()))
    }
}
