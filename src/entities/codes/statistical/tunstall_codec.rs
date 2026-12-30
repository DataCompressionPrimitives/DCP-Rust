use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::{Bit, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Tunstall (variable-to-fixed) codec for byte arrays.
///
/// A phrase dictionary is built by repeatedly expanding the most probable leaf phrase until the
/// leaf count reaches the fixed codeword capacity. Each dictionary phrase is assigned a fixed
/// `codeBits`-bit code. A trailing partial phrase is padded with byte value 0 to complete a leaf;
/// the original length stored in the header trims padding during decoding.
pub struct TunstallCodec {
    code_bits: i32,
}

const PADDING_SYMBOL: i32 = 0;

struct EncodeNode {
    symbol: i32,
    children: Option<Vec<usize>>,
    code_index: i32,
}

impl EncodeNode {
    fn is_leaf(&self) -> bool {
        self.children.is_none()
    }
}

struct DecodeNode {
    children: Option<Vec<DecodeNode>>,
}

impl DecodeNode {
    fn is_leaf(&self) -> bool {
        self.children.is_none()
    }
}

struct LeafEntry {
    probability: f64,
    sequence: i64,
    node_index: usize,
}

impl PartialEq for LeafEntry {
    fn eq(&self, other: &Self) -> bool {
        self.probability.total_cmp(&other.probability) == Ordering::Equal
            && self.sequence == other.sequence
    }
}

impl Eq for LeafEntry {}

impl PartialOrd for LeafEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for LeafEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.probability
            .total_cmp(&other.probability)
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}

impl TunstallCodec {
    pub fn new() -> Self {
        Self { code_bits: 8 }
    }

    pub fn with_code_bits(code_bits: i32) -> Result<Self> {
        if !(1..=16).contains(&code_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Code width must be in range 1-16. Width: {code_bits}"
            )));
        }
        Ok(Self { code_bits })
    }

    pub fn new_with_code_bits(code_bits: i32) -> Result<Self> {
        Self::with_code_bits(code_bits)
    }

    pub fn code_bits(&self) -> i32 {
        self.code_bits
    }

    fn replace_child(
        arena: &mut [EncodeNode],
        node_index: usize,
        old_child: usize,
        new_child: usize,
    ) {
        let child_count = match &arena[node_index].children {
            Some(children) => children.len(),
            None => return,
        };
        for index in 0..child_count {
            let child = arena[node_index].children.as_ref().expect("checked above")[index];
            if child == old_child {
                arena[node_index].children.as_mut().expect("checked above")[index] = new_child;
                return;
            }
            Self::replace_child(arena, child, old_child, new_child);
        }
    }

    fn find_child(
        arena: &[EncodeNode],
        node_index: usize,
        symbol: i32,
        alphabet: &[i32],
    ) -> Option<usize> {
        let children = arena[node_index].children.as_ref()?;
        for (index, &alphabet_symbol) in alphabet.iter().enumerate() {
            if alphabet_symbol == symbol {
                return children.get(index).copied();
            }
        }
        None
    }

    fn assign_codes(arena: &mut [EncodeNode], node_index: usize, leaves: &mut Vec<usize>) {
        if arena[node_index].is_leaf() {
            let code_index = leaves.len() as i32;
            arena[node_index].code_index = code_index;
            leaves.push(node_index);
            return;
        }
        let children = arena[node_index].children.clone().unwrap_or_default();
        for child in children {
            Self::assign_codes(arena, child, leaves);
        }
    }

    fn write_tree(
        bit_output_stream: &mut dyn BitOutputStream,
        arena: &[EncodeNode],
        node_index: usize,
        depth: i32,
    ) -> Result<()> {
        if depth > 1024 {
            return Err(DcpError::invalid_argument("Tunstall tree is too deep."));
        }
        let node = &arena[node_index];
        if node.is_leaf() {
            bit_output_stream.write_bit(Bit::FALSE)?;
            BitStreamCodecSupport::write_unsigned(bit_output_stream, i64::from(node.symbol), 8)?;
            return Ok(());
        }
        bit_output_stream.write_bit(Bit::TRUE)?;
        if let Some(children) = &node.children {
            for &child in children {
                Self::write_tree(bit_output_stream, arena, child, depth + 1)?;
            }
        }
        Ok(())
    }

    fn read_tree(
        bit_input_stream: &mut dyn BitInputStream,
        alphabet_size: usize,
        depth: i32,
    ) -> Result<DecodeNode> {
        if depth > 1024 {
            return Err(DcpError::invalid_argument("Tunstall tree is too deep."));
        }
        let is_internal = bit_input_stream.read_bit()?.value();
        if !is_internal {
            let symbol = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
            let _ = symbol;
            return Ok(DecodeNode { children: None });
        }
        let mut children = Vec::with_capacity(alphabet_size);
        for _ in 0..alphabet_size {
            children.push(Self::read_tree(bit_input_stream, alphabet_size, depth + 1)?);
        }
        Ok(DecodeNode {
            children: Some(children),
        })
    }

    fn collect_phrases(
        node: &DecodeNode,
        alphabet: &[i32],
        current_phrase: &mut Vec<u8>,
        leaf_phrases: &mut Vec<Vec<u8>>,
        next_code: &mut i32,
    ) {
        if node.is_leaf() {
            leaf_phrases.push(current_phrase.clone());
            *next_code += 1;
            return;
        }
        if let Some(children) = &node.children {
            for (index, child) in children.iter().enumerate() {
                current_phrase.push(alphabet[index] as u8);
                Self::collect_phrases(child, alphabet, current_phrase, leaf_phrases, next_code);
                current_phrase.pop();
            }
        }
    }
}

impl Default for TunstallCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for TunstallCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Tunstall")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;

        let mut frequencies = [0i64; 256];
        for &symbol in &input {
            frequencies[symbol as usize] += 1;
        }
        if frequencies[PADDING_SYMBOL as usize] == 0 {
            frequencies[PADDING_SYMBOL as usize] = 1;
        }
        let mut alphabet = Vec::new();
        let mut total_frequency: i64 = 0;
        for symbol in 0..256usize {
            if frequencies[symbol] > 0 {
                alphabet.push(symbol as i32);
                total_frequency += frequencies[symbol];
            }
        }
        let alphabet_size = alphabet.len();
        let maximum_leaves = 1i64 << self.code_bits;
        if alphabet_size as i64 > maximum_leaves {
            return Err(DcpError::invalid_argument(format!(
                "Alphabet size {alphabet_size} exceeds codeword capacity {maximum_leaves}. codeBits: {}",
                self.code_bits
            )));
        }
        let mut symbol_probabilities = Vec::with_capacity(alphabet_size);
        for &symbol in &alphabet {
            symbol_probabilities.push(frequencies[symbol as usize] as f64 / total_frequency as f64);
        }

        let mut sequence_counter: i64 = 0;
        let mut arena: Vec<EncodeNode> = Vec::new();
        let mut root_children = Vec::with_capacity(alphabet_size);
        let mut leaf_queue: BinaryHeap<LeafEntry> = BinaryHeap::new();
        for (index, &symbol) in alphabet.iter().enumerate() {
            let probability = symbol_probabilities[index];
            let sequence = sequence_counter;
            sequence_counter += 1;
            let node_index = arena.len();
            arena.push(EncodeNode {
                symbol,
                children: None,
                code_index: -1,
            });
            root_children.push(node_index);
            leaf_queue.push(LeafEntry {
                probability,
                sequence,
                node_index,
            });
        }
        sequence_counter += 1;
        let root_index = arena.len();
        arena.push(EncodeNode {
            symbol: -1,
            children: Some(root_children),
            code_index: -1,
        });

        let mut leaf_count = alphabet_size as i64;
        while alphabet_size > 1 && !leaf_queue.is_empty() {
            let (best_probability, _best_sequence, best_node_index) = match leaf_queue.peek() {
                Some(entry) => (entry.probability, entry.sequence, entry.node_index),
                None => break,
            };
            if best_probability <= 0.0 {
                break;
            }
            if leaf_count + (alphabet_size as i64 - 1) > maximum_leaves {
                break;
            }
            leaf_queue.pop();
            let base_probability = best_probability;
            let mut new_children = Vec::with_capacity(alphabet_size);
            for (index, &symbol) in alphabet.iter().enumerate() {
                let probability = base_probability * symbol_probabilities[index];
                let sequence = sequence_counter;
                sequence_counter += 1;
                let node_index = arena.len();
                arena.push(EncodeNode {
                    symbol,
                    children: None,
                    code_index: -1,
                });
                new_children.push(node_index);
                leaf_queue.push(LeafEntry {
                    probability,
                    sequence,
                    node_index,
                });
            }
            let expanded_index = arena.len();
            arena.push(EncodeNode {
                symbol: -1,
                children: Some(new_children),
                code_index: -1,
            });
            Self::replace_child(&mut arena, root_index, best_node_index, expanded_index);
            leaf_count += alphabet_size as i64 - 1;
        }

        let mut leaves = Vec::new();
        Self::assign_codes(&mut arena, root_index, &mut leaves);

        BitStreamCodecSupport::write_unsigned(bit_output_stream, i64::from(self.code_bits), 8)?;
        BitStreamCodecSupport::write_unsigned(bit_output_stream, alphabet_size as i64, 16)?;
        for &symbol in &alphabet {
            BitStreamCodecSupport::write_unsigned(bit_output_stream, i64::from(symbol), 8)?;
        }
        Self::write_tree(bit_output_stream, &arena, root_index, 0)?;

        let mut current_node = root_index;
        for &input_symbol in &input {
            let symbol = i32::from(input_symbol);
            current_node = match Self::find_child(&arena, current_node, symbol, &alphabet) {
                Some(node) => node,
                None => {
                    return Err(DcpError::invalid_argument(format!(
                        "Symbol cannot be encoded by Tunstall tree. Symbol: {symbol}"
                    )))
                }
            };
            if arena[current_node].is_leaf() {
                BitStreamCodecSupport::write_unsigned(
                    bit_output_stream,
                    i64::from(arena[current_node].code_index),
                    self.code_bits as usize,
                )?;
                current_node = root_index;
            }
        }
        if current_node != root_index {
            while !arena[current_node].is_leaf() {
                current_node =
                    match Self::find_child(&arena, current_node, PADDING_SYMBOL, &alphabet) {
                        Some(node) => node,
                        None => {
                            return Err(DcpError::invalid_argument(
                                "Unable to pad partial Tunstall phrase.",
                            ))
                        }
                    };
            }
            BitStreamCodecSupport::write_unsigned(
                bit_output_stream,
                i64::from(arena[current_node].code_index),
                self.code_bits as usize,
            )?;
        }
        Ok(())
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
                    "Tunstall length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let stream_code_bits = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
        if !(1..=16).contains(&stream_code_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Code width out of range. Width: {stream_code_bits}"
            )));
        }
        let alphabet_size = BitStreamCodecSupport::read_unsigned(bit_input_stream, 16)? as i32;
        if !(1..=256).contains(&alphabet_size) {
            return Err(DcpError::invalid_argument(format!(
                "Alphabet size out of range. Size: {alphabet_size}"
            )));
        }
        let mut alphabet = Vec::with_capacity(alphabet_size as usize);
        for _ in 0..alphabet_size {
            alphabet.push(BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32);
        }
        let root = Self::read_tree(bit_input_stream, alphabet_size as usize, 0)?;
        let mut leaf_phrases = Vec::new();
        let mut current_phrase = Vec::new();
        let mut next_code = 0i32;
        Self::collect_phrases(
            &root,
            &alphabet,
            &mut current_phrase,
            &mut leaf_phrases,
            &mut next_code,
        );
        if next_code > (1i32 << stream_code_bits) {
            return Err(DcpError::invalid_argument(
                "Tunstall dictionary exceeds code capacity.",
            ));
        }

        let mut decoded_count: i64 = 0;
        while decoded_count < hint {
            let code_index =
                BitStreamCodecSupport::read_unsigned(bit_input_stream, stream_code_bits as usize)?;
            if code_index < 0 || code_index >= leaf_phrases.len() as i64 {
                return Err(DcpError::invalid_argument(format!(
                    "Tunstall code index out of range. Index: {code_index}"
                )));
            }
            let phrase = &leaf_phrases[code_index as usize];
            for &symbol in phrase {
                if decoded_count >= hint {
                    break;
                }
                bit_output_stream.write_byte(symbol)?;
                decoded_count += 1;
            }
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for TunstallCodec {}
