use crate::entities::bit::BitStreamSerializable;

/// Mutable occurrence counter and immutable index shared by symbol implementations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SymbolState {
    index_value: i32,
    occurences: i32,
}

impl SymbolState {
    pub const fn new(index_value: i32) -> Self {
        Self {
            index_value,
            occurences: 0,
        }
    }

    pub const fn index_value(&self) -> i32 {
        self.index_value
    }

    /// Increments the occurrence count and returns the new count.
    pub fn increment_and_get(&mut self) -> i32 {
        self.occurences = self.occurences.wrapping_add(1);
        self.occurences
    }

    pub const fn number_of_occurrences(&self) -> i32 {
        self.occurences
    }

    /// Alias matching the Java spelling of `numberOfOccurences`.
    pub const fn number_of_occurences(&self) -> i32 {
        self.occurences
    }

    /// Key identifying this symbol's distinct value within its type.
    pub const fn key(&self) -> i32 {
        self.index_value
    }
}

impl Default for SymbolState {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Base behaviour for unique derivable symbols.
///
/// Java models this as an abstract class carrying `indexValue` and `occurences`. In Rust the
/// abstract class becomes a trait and implementations embed [`SymbolState`] (or supply their own
/// storage) to share the counter semantics.
pub trait Symbol: BitStreamSerializable + Sized {
    fn symbol_state(&self) -> &SymbolState;

    fn symbol_state_mut(&mut self) -> &mut SymbolState;

    fn index_value(&self) -> i32 {
        self.symbol_state().index_value()
    }

    fn increment_and_get(&mut self) -> i32 {
        self.symbol_state_mut().increment_and_get()
    }

    fn number_of_occurrences(&self) -> i32 {
        self.symbol_state().number_of_occurrences()
    }

    fn number_of_occurences(&self) -> i32 {
        self.number_of_occurrences()
    }

    fn key(&self) -> i32 {
        self.index_value()
    }
}
