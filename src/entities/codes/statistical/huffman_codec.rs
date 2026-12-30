use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::codes::statistical::prefix_codec_support::{Node, PrefixCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Huffman coding codec for byte arrays.
///
/// Encoded bytes contain a 32-bit symbol count, a serialized prefix tree, and the Huffman coded
/// symbols padded to a byte boundary.
pub struct HuffmanCodec;

impl HuffmanCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HuffmanCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct HeapLeaf {
    weight: i64,
    min_symbol: i32,
    node: Node,
}

impl PartialEq for HeapLeaf {
    fn eq(&self, other: &Self) -> bool {
        self.weight == other.weight && self.min_symbol == other.min_symbol
    }
}

impl Eq for HeapLeaf {}

impl PartialOrd for HeapLeaf {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapLeaf {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .weight
            .cmp(&self.weight)
            .then_with(|| other.min_symbol.cmp(&self.min_symbol))
    }
}

impl BitStreamCodec<Option<i64>> for HuffmanCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "HuffmanCodec")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let tree = Self::build_tree(&input);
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
                    "HuffmanCodec length hint must be non-negative.",
                ))
            }
        };
        PrefixCodecSupport::decode_payload(bit_input_stream, bit_output_stream, hint)
    }
}

impl BufferingBitStreamCodec for HuffmanCodec {}

impl HuffmanCodec {
    fn build_tree(input: &[u8]) -> Option<Node> {
        let mut frequencies = [0i64; 256];
        for &symbol in input {
            frequencies[symbol as usize] += 1;
        }
        let mut queue: BinaryHeap<HeapLeaf> = BinaryHeap::new();
        for symbol in 0..256usize {
            if frequencies[symbol] > 0 {
                queue.push(HeapLeaf {
                    weight: frequencies[symbol],
                    min_symbol: symbol as i32,
                    node: Node::leaf(symbol as i32, frequencies[symbol]),
                });
            }
        }
        while queue.len() > 1 {
            let first = queue.pop().expect("queue has at least two nodes");
            let second = queue.pop().expect("queue has at least two nodes");
            let node = Node::internal(first.node, second.node);
            let weight = node.weight;
            let min_symbol = node.min_symbol;
            queue.push(HeapLeaf {
                weight,
                min_symbol,
                node,
            });
        }
        queue.pop().map(|entry| entry.node)
    }
}
