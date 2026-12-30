use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::entities::bit::Bit;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shared canonical Huffman code builder for dense byte and sparse symbol alphabets.
///
/// Codes are assigned canonically by length then symbol value, making the table compact and
/// interoperable without serializing a full binary tree.
pub struct CanonicalHuffman;

#[derive(Clone, Debug)]
struct Node {
    symbol: i32,
    zero: Option<Box<Node>>,
    one: Option<Box<Node>>,
}

impl Node {
    fn new() -> Self {
        Self {
            symbol: -1,
            zero: None,
            one: None,
        }
    }

    fn is_leaf(&self) -> bool {
        self.symbol >= 0
    }
}

#[derive(Debug)]
struct MergeNode {
    symbol: Option<i32>,
    zero: Option<Box<MergeNode>>,
    one: Option<Box<MergeNode>>,
}

#[derive(Debug)]
struct HeapItem {
    weight: i64,
    min_symbol: i32,
    tree: Box<MergeNode>,
}

impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.weight == other.weight && self.min_symbol == other.min_symbol
    }
}

impl Eq for HeapItem {}

impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .weight
            .cmp(&self.weight)
            .then_with(|| other.min_symbol.cmp(&self.min_symbol))
    }
}

/// Canonical Huffman code table with symbol-to-code metadata and tree traversal helpers.
pub struct Table {
    symbols: Vec<i32>,
    lengths: Vec<i32>,
    codes: Vec<i64>,
    index_by_symbol: HashMap<i32, usize>,
    root: Node,
    maximum_length: i32,
}

impl Table {
    fn new(
        symbols: Vec<i32>,
        lengths: Vec<i32>,
        codes: Vec<i64>,
        root: Node,
        maximum_length: i32,
    ) -> Self {
        let mut index_by_symbol = HashMap::new();
        for (index, &symbol) in symbols.iter().enumerate() {
            index_by_symbol.insert(symbol, index);
        }
        Self {
            symbols,
            lengths,
            codes,
            index_by_symbol,
            root,
            maximum_length,
        }
    }

    pub fn symbol_count(&self) -> usize {
        self.symbols.len()
    }

    pub fn symbol_at(&self, index: usize) -> i32 {
        self.symbols[index]
    }

    pub fn length_at(&self, index: usize) -> i32 {
        self.lengths[index]
    }

    pub fn code_length(&self, symbol: i32) -> Result<i32> {
        let index = self.index_by_symbol.get(&symbol).ok_or_else(|| {
            DcpError::invalid_argument(format!("Unknown Huffman symbol: {symbol}"))
        })?;
        Ok(self.lengths[*index])
    }

    pub fn maximum_length(&self) -> i32 {
        self.maximum_length
    }

    pub fn write_symbol(&self, output: &mut dyn BitOutputStream, symbol: i32) -> Result<()> {
        let index = self.index_by_symbol.get(&symbol).ok_or_else(|| {
            DcpError::invalid_argument(format!("Unknown Huffman symbol: {symbol}"))
        })?;
        let length = self.lengths[*index];
        let code = self.codes[*index];
        for bit in (0..length).rev() {
            let one = ((code as u64 >> (bit as u32)) & 1) != 0;
            output.write_bit(if one { Bit::TRUE } else { Bit::FALSE })?;
        }
        Ok(())
    }

    pub fn read_symbol(&self, input: &mut dyn BitInputStream) -> Result<i32> {
        let mut node = &self.root;
        while !node.is_leaf() {
            let is_one = input.read_bit()?.value();
            let next = if is_one {
                node.one.as_deref()
            } else {
                node.zero.as_deref()
            };
            node = match next {
                Some(next) => next,
                None => {
                    return Err(DcpError::invalid_argument(
                        "Invalid canonical Huffman code in stream.",
                    ))
                }
            };
        }
        Ok(node.symbol)
    }
}

impl CanonicalHuffman {
    pub const MAXIMUM_CODE_BITS: usize = 62;

    pub fn build(symbols: &[i32], weights: &[i64], maximum_code_bits: usize) -> Result<Table> {
        if symbols.is_empty() || symbols.len() != weights.len() {
            return Err(DcpError::invalid_argument(
                "Huffman symbols and weights must be non-empty and equal.",
            ));
        }
        if !(1..=Self::MAXIMUM_CODE_BITS).contains(&maximum_code_bits) {
            return Err(DcpError::invalid_argument(
                "Invalid maximum Huffman code length.",
            ));
        }
        let mut position_by_symbol: HashMap<i32, usize> = HashMap::new();
        let mut queue: BinaryHeap<HeapItem> = BinaryHeap::new();
        for (index, &symbol) in symbols.iter().enumerate() {
            if weights[index] <= 0 {
                return Err(DcpError::invalid_argument(
                    "Huffman symbol weights must be positive.",
                ));
            }
            if position_by_symbol.insert(symbol, index).is_some() {
                return Err(DcpError::invalid_argument(format!(
                    "Duplicate Huffman symbol: {symbol}"
                )));
            }
            queue.push(HeapItem {
                weight: weights[index],
                min_symbol: symbol,
                tree: Box::new(MergeNode {
                    symbol: Some(symbol),
                    zero: None,
                    one: None,
                }),
            });
        }
        while queue.len() > 1 {
            let zero = queue.pop().expect("heap has at least two items");
            let one = queue.pop().expect("heap has at least two items");
            let weight = zero.weight.wrapping_add(one.weight);
            let min_symbol = zero.min_symbol.min(one.min_symbol);
            queue.push(HeapItem {
                weight,
                min_symbol,
                tree: Box::new(MergeNode {
                    symbol: None,
                    zero: Some(zero.tree),
                    one: Some(one.tree),
                }),
            });
        }
        let mut lengths = vec![0i32; symbols.len()];
        {
            let root = queue.peek().expect("heap has one item").tree.as_ref();
            Self::assign_lengths(root, 0, &mut lengths, &position_by_symbol)?;
        }
        let maximum_code_bits_i32 = maximum_code_bits as i32;
        for &length in &lengths {
            if length < 1 || length > maximum_code_bits_i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Huffman code length out of range: {length}"
                )));
            }
        }
        let mut order: Vec<usize> = (0..symbols.len()).collect();
        order.sort_by(|&first, &second| {
            lengths[first]
                .cmp(&lengths[second])
                .then_with(|| symbols[first].cmp(&symbols[second]))
        });
        let mut sorted_symbols = Vec::with_capacity(symbols.len());
        let mut sorted_lengths = Vec::with_capacity(symbols.len());
        for &original in &order {
            sorted_symbols.push(symbols[original]);
            sorted_lengths.push(lengths[original]);
        }
        Self::build_from_lengths(&sorted_symbols, &sorted_lengths, maximum_code_bits)
    }

    pub fn from_code_lengths(symbols: &[i32], lengths: &[i32]) -> Result<Table> {
        if symbols.is_empty() || symbols.len() != lengths.len() {
            return Err(DcpError::invalid_argument(
                "Huffman symbols and lengths must be non-empty and equal.",
            ));
        }
        let mut order: Vec<usize> = (0..symbols.len()).collect();
        order.sort_by(|&first, &second| {
            lengths[first]
                .cmp(&lengths[second])
                .then_with(|| symbols[first].cmp(&symbols[second]))
        });
        let mut sorted_symbols = Vec::with_capacity(symbols.len());
        let mut sorted_lengths = Vec::with_capacity(symbols.len());
        for &original in &order {
            if lengths[original] < 1 || lengths[original] > Self::MAXIMUM_CODE_BITS as i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid Huffman code length: {}",
                    lengths[original]
                )));
            }
            sorted_symbols.push(symbols[original]);
            sorted_lengths.push(lengths[original]);
        }
        Self::build_from_lengths(&sorted_symbols, &sorted_lengths, Self::MAXIMUM_CODE_BITS)
    }

    fn build_from_lengths(
        symbols: &[i32],
        lengths: &[i32],
        maximum_code_bits: usize,
    ) -> Result<Table> {
        let maximum_code_bits_i32 = maximum_code_bits as i32;
        let mut codes = vec![0i64; symbols.len()];
        let mut next_code: i64 = 0;
        let mut previous_length: i32 = 0;
        let mut maximum_length: i32 = 1;
        for (index, &length) in lengths.iter().enumerate() {
            if length < 1 || length > maximum_code_bits_i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Huffman code length out of range: {length}"
                )));
            }
            next_code = next_code.wrapping_shl((length - previous_length) as u32);
            codes[index] = next_code;
            if length < Self::MAXIMUM_CODE_BITS as i32 && next_code >= (1i64 << length) {
                return Err(DcpError::invalid_argument(
                    "Canonical Huffman table overflows.",
                ));
            }
            next_code = next_code.wrapping_add(1);
            previous_length = length;
            maximum_length = maximum_length.max(length);
        }
        let mut root = Node::new();
        for index in 0..symbols.len() {
            let mut node = &mut root;
            let code = codes[index];
            let length = lengths[index];
            for bit in (0..length).rev() {
                let one = ((code as u64 >> (bit as u32)) & 1) != 0;
                if node.is_leaf() {
                    return Err(DcpError::invalid_argument(
                        "Huffman table has a prefix conflict.",
                    ));
                }
                if one {
                    if node.one.is_none() {
                        node.one = Some(Box::new(Node::new()));
                    }
                    node = node.one.as_deref_mut().expect("child was just created");
                } else {
                    if node.zero.is_none() {
                        node.zero = Some(Box::new(Node::new()));
                    }
                    node = node.zero.as_deref_mut().expect("child was just created");
                }
            }
            if node.is_leaf() || node.zero.is_some() || node.one.is_some() {
                return Err(DcpError::invalid_argument(
                    "Huffman table has duplicate codes.",
                ));
            }
            node.symbol = symbols[index];
        }
        Ok(Table::new(
            symbols.to_vec(),
            lengths.to_vec(),
            codes,
            root,
            maximum_length,
        ))
    }

    fn assign_lengths(
        node: &MergeNode,
        depth: i32,
        lengths: &mut [i32],
        position_by_symbol: &HashMap<i32, usize>,
    ) -> Result<()> {
        match node.symbol {
            Some(symbol) => {
                let position = position_by_symbol
                    .get(&symbol)
                    .ok_or_else(|| DcpError::invalid_state("Missing Huffman symbol position."))?;
                lengths[*position] = depth.max(1);
                Ok(())
            }
            None => {
                if let Some(zero) = node.zero.as_deref() {
                    Self::assign_lengths(zero, depth + 1, lengths, position_by_symbol)?;
                }
                if let Some(one) = node.one.as_deref() {
                    Self::assign_lengths(one, depth + 1, lengths, position_by_symbol)?;
                }
                Ok(())
            }
        }
    }
}
