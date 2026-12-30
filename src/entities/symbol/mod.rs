//! Symbol tables, tries and unique-symbol registries.

pub mod string_trie;
pub mod symbol;
pub mod symbol_iterator;
pub mod symbol_multiton;
pub mod symbol_sequence_codec;
pub mod symbol_table;
pub mod trie;

pub use string_trie::StringTrie;
pub use symbol::{Symbol, SymbolState};
pub use symbol_iterator::SymbolIterator;
pub use symbol_multiton::{SymbolMultiton, SymbolMultitonIter};
pub use symbol_sequence_codec::SymbolSequenceCodec;
pub use symbol_table::SymbolTable;
pub use trie::Trie;
