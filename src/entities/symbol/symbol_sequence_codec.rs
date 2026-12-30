use std::collections::BTreeMap;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::codes::CanonicalHuffman;
use crate::entities::primitives::UnsignedInteger;
use crate::entities::symbol::symbol::Symbol;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Canonical Huffman codec for sequences of unique [`Symbol`] instances.
///
/// Symbols are identified by their symbol key and reconstructed with the supplied factory.
pub struct SymbolSequenceCodec<T: Symbol> {
    symbol_factory: Box<dyn Fn(i32) -> Result<T>>,
    symbol_key: Box<dyn Fn(&T) -> i32>,
}

impl<T: Symbol> SymbolSequenceCodec<T> {
    pub fn new<F>(symbol_factory: F) -> Self
    where
        F: Fn(i32) -> Result<T> + 'static,
    {
        Self::with_key(symbol_factory, |symbol: &T| symbol.key())
    }

    pub fn with_key<F, K>(symbol_factory: F, symbol_key: K) -> Self
    where
        F: Fn(i32) -> Result<T> + 'static,
        K: Fn(&T) -> i32 + 'static,
    {
        Self {
            symbol_factory: Box::new(symbol_factory),
            symbol_key: Box::new(symbol_key),
        }
    }

    pub fn new_infallible<F>(symbol_factory: F) -> Self
    where
        F: Fn(i32) -> T + 'static,
    {
        Self::new(move |key| Ok(symbol_factory(key)))
    }

    pub fn with_key_infallible<F, K>(symbol_factory: F, symbol_key: K) -> Self
    where
        F: Fn(i32) -> T + 'static,
        K: Fn(&T) -> i32 + 'static,
    {
        Self::with_key(move |key| Ok(symbol_factory(key)), symbol_key)
    }

    pub fn write_to(&self, output: &mut dyn BitOutputStream, symbols: &[T]) -> Result<()> {
        let mut frequencies: BTreeMap<i32, i64> = BTreeMap::new();
        for symbol in symbols {
            let key = (self.symbol_key)(symbol);
            *frequencies.entry(key).or_insert(0) += 1;
        }
        let symbol_count = symbols.len();
        if symbol_count > i32::MAX as usize {
            return Err(DcpError::invalid_argument(format!(
                "Symbol count out of range: {symbol_count}"
            )));
        }
        UnsignedInteger::new(symbol_count as i64, 32)?.write_to(output)?;
        if symbol_count == 0 {
            return Ok(());
        }

        let mut symbols_by_key = Vec::with_capacity(frequencies.len());
        let mut weights = Vec::with_capacity(frequencies.len());
        for (key, weight) in frequencies {
            symbols_by_key.push(key);
            weights.push(weight);
        }
        let table = CanonicalHuffman::build(
            &symbols_by_key,
            &weights,
            CanonicalHuffman::MAXIMUM_CODE_BITS as usize,
        )?;
        UnsignedInteger::new(table.symbol_count() as i64, 32)?.write_to(output)?;
        for entry in 0..table.symbol_count() {
            UnsignedInteger::new((table.symbol_at(entry) as i64) & 0xFFFF_FFFF, 32)?
                .write_to(output)?;
            UnsignedInteger::new(table.length_at(entry) as i64, 16)?.write_to(output)?;
        }
        for symbol in symbols {
            table.write_symbol(output, (self.symbol_key)(symbol))?;
        }
        Ok(())
    }

    pub fn read_from(&self, input: &mut dyn BitInputStream) -> Result<Vec<T>> {
        let symbol_count_long = UnsignedInteger::read_with_size(input, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&symbol_count_long) {
            return Err(DcpError::invalid_argument(format!(
                "Symbol count out of range: {symbol_count_long}"
            )));
        }
        let symbol_count = symbol_count_long as usize;
        let mut result = Vec::with_capacity(symbol_count);
        if symbol_count == 0 {
            return Ok(result);
        }

        let alphabet_size_long = UnsignedInteger::read_with_size(input, 32)?.value();
        if alphabet_size_long < 1 || alphabet_size_long > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Symbol alphabet size out of range: {alphabet_size_long}"
            )));
        }
        let alphabet_size = alphabet_size_long as usize;
        let mut symbols_by_key = Vec::with_capacity(alphabet_size);
        let mut lengths = Vec::with_capacity(alphabet_size);
        for _ in 0..alphabet_size {
            symbols_by_key.push(UnsignedInteger::read_with_size(input, 32)?.value() as i32);
            lengths.push(UnsignedInteger::read_with_size(input, 16)?.value() as i32);
        }
        let table = CanonicalHuffman::from_code_lengths(&symbols_by_key, &lengths)?;
        for _ in 0..symbol_count {
            let key = table.read_symbol(input)?;
            let symbol = (self.symbol_factory)(key)?;
            result.push(symbol);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::symbol::symbol::SymbolState;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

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
    fn symbol_sequence_roundtrip() {
        let codec = SymbolSequenceCodec::new_infallible(TestSymbol::new);
        let symbols: Vec<TestSymbol> = [2, 1, 2, 2, 1].into_iter().map(TestSymbol::new).collect();
        let mut output = ByteArrayBitOutputStream::new();
        codec.write_to(&mut output, &symbols).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = codec.read_from(&mut input).unwrap();
        assert_eq!(
            decoded.iter().map(Symbol::index_value).collect::<Vec<_>>(),
            vec![2, 1, 2, 2, 1]
        );

        let mut output = ByteArrayBitOutputStream::new();
        codec.write_to(&mut output, &[]).unwrap();
        let bytes = output.into_bytes().unwrap();
        let decoded = codec
            .read_from(&mut ByteArrayBitInputStream::new(&bytes))
            .unwrap();
        assert!(decoded.is_empty());
    }
}
