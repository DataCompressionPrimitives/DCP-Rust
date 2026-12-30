use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::codes::statistical::prefix_codec_support::{Node, PrefixCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shannon-Fano coding codec for byte arrays.
///
/// Symbols are ordered by descending frequency and recursively split into two groups with sums as
/// close to equal as possible. The serialized format is shared with [`HuffmanCodec`]: a 32-bit
/// symbol count, a prefix tree, and the coded symbols padded to a byte boundary.
pub struct ShannonFanoCodec;

impl ShannonFanoCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ShannonFanoCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct SymbolFrequency {
    symbol: i32,
    frequency: i64,
}

impl BitStreamCodec<Option<i64>> for ShannonFanoCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "ShannonFanoCodec")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let tree = Self::build_tree(&input)?;
        PrefixCodecSupport::encode_payload(bit_output_stream, &input, tree.as_ref())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "ShannonFanoCodec length hint must be non-negative.",
                ))
            }
        };
        PrefixCodecSupport::decode_payload(bit_input_stream, bit_output_stream, hint)
    }
}

impl BufferingBitStreamCodec for ShannonFanoCodec {}

impl ShannonFanoCodec {
    fn build_tree(input: &[u8]) -> Result<Option<Node>> {
        let mut frequencies = [0i64; 256];
        for &symbol in input {
            frequencies[symbol as usize] += 1;
        }
        let mut symbols = Vec::new();
        for symbol in 0..256usize {
            if frequencies[symbol] > 0 {
                symbols.push(SymbolFrequency {
                    symbol: symbol as i32,
                    frequency: frequencies[symbol],
                });
            }
        }
        symbols.sort_by(|first, second| {
            second
                .frequency
                .cmp(&first.frequency)
                .then_with(|| first.symbol.cmp(&second.symbol))
        });
        if symbols.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self::build_subtree(&symbols, 0, symbols.len())))
    }

    fn build_subtree(symbols: &[SymbolFrequency], start_index: usize, end_index: usize) -> Node {
        if end_index - start_index == 1 {
            let symbol = &symbols[start_index];
            return Node::leaf(symbol.symbol, symbol.frequency);
        }
        let mut total_frequency: i64 = 0;
        for symbol in &symbols[start_index..end_index] {
            total_frequency = total_frequency.wrapping_add(symbol.frequency);
        }
        let mut cumulative_frequency: i64 = 0;
        let mut best_difference = i64::MAX;
        let mut best_split = start_index + 1;
        for split_index in (start_index + 1)..end_index {
            cumulative_frequency =
                cumulative_frequency.wrapping_add(symbols[split_index - 1].frequency);
            let double_cumulative = cumulative_frequency.wrapping_mul(2);
            let difference = {
                let raw = total_frequency.wrapping_sub(double_cumulative);
                if raw < 0 {
                    raw.wrapping_neg()
                } else {
                    raw
                }
            };
            if difference < best_difference {
                best_difference = difference;
                best_split = split_index;
            }
        }
        let left = Self::build_subtree(symbols, start_index, best_split);
        let right = Self::build_subtree(symbols, best_split, end_index);
        Node::internal(left, right)
    }
}
