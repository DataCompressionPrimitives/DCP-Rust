use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::constants::{BITS_IN_A_BYTE, MAXIMUM_SYMBOL_VALUE, SYMBOL_COUNT};
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shared prefix-tree encoding helpers used by [`crate::entities::codes::statistical::HuffmanCodec`]
/// and [`crate::entities::codes::statistical::ShannonFanoCodec`].
pub struct PrefixCodecSupport;

const MAXIMUM_TREE_DEPTH: i32 = SYMBOL_COUNT as i32;

/// Immutable node of a prefix-code tree.
#[derive(Clone, Debug)]
pub struct Node {
    pub symbol: i32,
    pub weight: i64,
    pub min_symbol: i32,
    pub left: Option<Box<Node>>,
    pub right: Option<Box<Node>>,
}

impl Node {
    pub fn leaf(symbol: i32, weight: i64) -> Self {
        Self {
            symbol,
            weight,
            min_symbol: symbol,
            left: None,
            right: None,
        }
    }

    pub fn internal(left: Node, right: Node) -> Self {
        let weight = left.weight.wrapping_add(right.weight);
        let min_symbol = left.min_symbol.min(right.min_symbol);
        Self {
            symbol: -1,
            weight,
            min_symbol,
            left: Some(Box::new(left)),
            right: Some(Box::new(right)),
        }
    }

    pub fn is_leaf(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }
}

impl PrefixCodecSupport {
    pub fn encode_payload(
        bit_output_stream: &mut dyn BitOutputStream,
        input: &[u8],
        root: Option<&Node>,
    ) -> Result<()> {
        if input.is_empty() {
            return Ok(());
        }
        let root = match root {
            Some(root) => root,
            None => {
                return Err(DcpError::invalid_argument(
                    "Tree must not be null for non-empty input.",
                ))
            }
        };
        Self::write_tree(bit_output_stream, root, 0)?;
        let code_paths = Self::build_code_paths(root)?;
        for &symbol in input {
            let symbol_value = i32::from(symbol);
            let code_path = match &code_paths[symbol_value as usize] {
                Some(code_path) => code_path,
                None => {
                    return Err(DcpError::invalid_argument(format!(
                        "Symbol not present in code table. Symbol: {symbol_value}"
                    )))
                }
            };
            for path_char in code_path.chars() {
                bit_output_stream.write_bit(if path_char == '1' {
                    Bit::TRUE
                } else {
                    Bit::FALSE
                })?;
            }
        }
        Ok(())
    }

    pub fn decode_payload(
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        length: i64,
    ) -> Result<()> {
        if length == 0 {
            return Ok(());
        }
        let root = Self::read_tree(bit_input_stream, 0)?;
        let mut index: i64 = 0;
        while index < length {
            let symbol = Self::decode_symbol(bit_input_stream, &root)?;
            bit_output_stream.write_byte(symbol as u8)?;
            index += 1;
        }
        Ok(())
    }

    fn write_tree(
        bit_output_stream: &mut dyn BitOutputStream,
        node: &Node,
        depth: i32,
    ) -> Result<()> {
        if depth > MAXIMUM_TREE_DEPTH {
            return Err(DcpError::invalid_argument("Prefix tree is too deep."));
        }
        if node.is_leaf() {
            bit_output_stream.write_bit(Bit::FALSE)?;
            UnsignedInteger::new(i64::from(node.symbol), BITS_IN_A_BYTE)?
                .write_to(bit_output_stream)?;
        } else {
            bit_output_stream.write_bit(Bit::TRUE)?;
            let left = node.left.as_deref().ok_or_else(|| {
                DcpError::invalid_argument("Prefix tree internal node is missing a child.")
            })?;
            let right = node.right.as_deref().ok_or_else(|| {
                DcpError::invalid_argument("Prefix tree internal node is missing a child.")
            })?;
            Self::write_tree(bit_output_stream, left, depth + 1)?;
            Self::write_tree(bit_output_stream, right, depth + 1)?;
        }
        Ok(())
    }

    fn read_tree(bit_input_stream: &mut dyn BitInputStream, depth: i32) -> Result<Node> {
        if depth > MAXIMUM_TREE_DEPTH {
            return Err(DcpError::invalid_argument("Prefix tree is too deep."));
        }
        let is_internal = bit_input_stream.read_bit()?.value();
        if !is_internal {
            let symbol = UnsignedInteger::with_size(BITS_IN_A_BYTE)?
                .read_from(bit_input_stream)?
                .value() as i32;
            return Ok(Node::leaf(symbol, 0));
        }
        let left = Self::read_tree(bit_input_stream, depth + 1)?;
        let right = Self::read_tree(bit_input_stream, depth + 1)?;
        Ok(Node::internal(left, right))
    }

    fn build_code_paths(root: &Node) -> Result<Vec<Option<String>>> {
        let mut code_paths: Vec<Option<String>> = vec![None; SYMBOL_COUNT];
        let mut prefix = String::new();
        Self::build_code_paths_recursive(root, &mut prefix, &mut code_paths)?;
        Ok(code_paths)
    }

    fn build_code_paths_recursive(
        node: &Node,
        prefix: &mut String,
        code_paths: &mut [Option<String>],
    ) -> Result<()> {
        if node.is_leaf() {
            if node.symbol < 0 || node.symbol > MAXIMUM_SYMBOL_VALUE as i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Symbol out of range. Symbol: {}",
                    node.symbol
                )));
            }
            code_paths[node.symbol as usize] = Some(prefix.clone());
            return Ok(());
        }
        let left = node.left.as_deref().ok_or_else(|| {
            DcpError::invalid_argument("Prefix tree internal node is missing a child.")
        })?;
        let right = node.right.as_deref().ok_or_else(|| {
            DcpError::invalid_argument("Prefix tree internal node is missing a child.")
        })?;
        prefix.push('0');
        Self::build_code_paths_recursive(left, prefix, code_paths)?;
        prefix.pop();
        prefix.push('1');
        Self::build_code_paths_recursive(right, prefix, code_paths)?;
        prefix.pop();
        Ok(())
    }

    fn decode_symbol(bit_input_stream: &mut dyn BitInputStream, root: &Node) -> Result<i32> {
        let mut node = root;
        while !node.is_leaf() {
            let is_one = bit_input_stream.read_bit()?.value();
            let next = if is_one {
                node.right.as_deref()
            } else {
                node.left.as_deref()
            };
            node = match next {
                Some(next) => next,
                None => return Err(DcpError::invalid_argument("Invalid prefix code in stream.")),
            };
        }
        Ok(node.symbol)
    }
}

pub type PrefixCodecNode = Node;
