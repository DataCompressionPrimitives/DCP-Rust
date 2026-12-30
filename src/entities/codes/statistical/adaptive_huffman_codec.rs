use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::codes::statistical::canonical_huffman::CanonicalHuffman;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Simple symbol-adaptive canonical Huffman codec.
///
/// Both encoder and decoder start from uniform byte frequencies and rebuild the canonical code
/// after every symbol. No code table is transmitted; adaptation is deterministic on both sides.
pub struct AdaptiveHuffmanCodec;

impl AdaptiveHuffmanCodec {
    const SYMBOL_COUNT: usize = 256;

    pub fn new() -> Self {
        Self
    }

    fn initial_weights() -> [i64; Self::SYMBOL_COUNT] {
        [1i64; Self::SYMBOL_COUNT]
    }

    fn symbols() -> [i32; Self::SYMBOL_COUNT] {
        let mut symbols = [0i32; Self::SYMBOL_COUNT];
        for (symbol, entry) in symbols.iter_mut().enumerate() {
            *entry = symbol as i32;
        }
        symbols
    }
}

impl Default for AdaptiveHuffmanCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for AdaptiveHuffmanCodec {
    fn encode_to(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "Adaptive Huffman length hint must be non-negative.",
                ))
            }
        };
        let mut weights = Self::initial_weights();
        let symbols = Self::symbols();
        let mut index: i64 = 0;
        while index < hint {
            let symbol = i32::from(input.read_byte()?);
            let table =
                CanonicalHuffman::build(&symbols, &weights, CanonicalHuffman::MAXIMUM_CODE_BITS)?;
            table.write_symbol(output, symbol)?;
            weights[symbol as usize] = weights[symbol as usize].wrapping_add(1);
            index += 1;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        input: &mut dyn BitInputStream,
        output: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "Adaptive Huffman length hint must be non-negative.",
                ))
            }
        };
        let mut weights = Self::initial_weights();
        let symbols = Self::symbols();
        let mut index: i64 = 0;
        while index < hint {
            let table =
                CanonicalHuffman::build(&symbols, &weights, CanonicalHuffman::MAXIMUM_CODE_BITS)?;
            let symbol = table.read_symbol(input)?;
            output.write_byte(symbol as u8)?;
            weights[symbol as usize] = weights[symbol as usize].wrapping_add(1);
            index += 1;
        }
        Ok(())
    }
}
