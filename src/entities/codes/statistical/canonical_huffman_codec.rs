use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::{BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::codes::statistical::canonical_huffman::CanonicalHuffman;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Explicit canonical Huffman codec for byte streams.
///
/// The payload stores only the alphabet's symbols and canonical code lengths, followed by the
/// coded bit sequence. This is a compact alternative to the tree-serialized [`HuffmanCodec`].
pub struct CanonicalHuffmanCodec;

impl CanonicalHuffmanCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CanonicalHuffmanCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for CanonicalHuffmanCodec {
    fn encode_to(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Canonical Huffman")?;
        if length == 0 {
            return Ok(());
        }
        let bytes = BitStreamCodecSupport::read_bytes(input, length)?;
        let mut frequencies = [0i64; 256];
        for &value in &bytes {
            frequencies[value as usize] += 1;
        }
        let mut symbols = Vec::new();
        let mut weights = Vec::new();
        for symbol in 0..256usize {
            if frequencies[symbol] > 0 {
                symbols.push(symbol as i32);
                weights.push(frequencies[symbol]);
            }
        }
        let table =
            CanonicalHuffman::build(&symbols, &weights, CanonicalHuffman::MAXIMUM_CODE_BITS)?;
        UnsignedInteger::new(table.symbol_count() as i64, 32)?.write_to(output)?;
        for entry in 0..table.symbol_count() {
            UnsignedInteger::new(i64::from(table.symbol_at(entry)), 8)?.write_to(output)?;
            UnsignedInteger::new(i64::from(table.length_at(entry)), 16)?.write_to(output)?;
        }
        for &value in &bytes {
            table.write_symbol(output, i32::from(value))?;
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
                    "Canonical Huffman length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let symbol_count_long = UnsignedInteger::with_size(32)?.read_from(input)?.value();
        if !(1..=256).contains(&symbol_count_long) {
            return Err(DcpError::invalid_argument(format!(
                "Canonical Huffman symbol count out of range: {symbol_count_long}"
            )));
        }
        let symbol_count = symbol_count_long as usize;
        let mut symbols = vec![0i32; symbol_count];
        let mut lengths = vec![0i32; symbol_count];
        for index in 0..symbol_count {
            symbols[index] = UnsignedInteger::with_size(8)?.read_from(input)?.value() as i32;
            lengths[index] = UnsignedInteger::with_size(16)?.read_from(input)?.value() as i32;
        }
        let table = CanonicalHuffman::from_code_lengths(&symbols, &lengths)?;
        let mut index: i64 = 0;
        while index < hint {
            let symbol = table.read_symbol(input)?;
            output.write_byte(symbol as u8)?;
            index += 1;
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for CanonicalHuffmanCodec {}
