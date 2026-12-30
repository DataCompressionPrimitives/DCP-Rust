use std::collections::HashMap;
use std::hash::Hash;

use crate::{DcpError, Result};

/// Generic token trie supporting insertion, exact lookup, prefix lookup and longest-prefix search.
///
/// Tokens can be any hashable/equality-comparable type, such as `char` for text or `u8` for binary
/// string matching. Terminal entries can optionally carry an integer code.
pub struct Trie<T> {
    root: Node<T>,
    size: usize,
}

struct Node<T> {
    children: HashMap<T, Node<T>>,
    terminal: bool,
    value: i32,
}

impl<T> Node<T> {
    fn new() -> Self {
        Self {
            children: HashMap::new(),
            terminal: false,
            value: -1,
        }
    }
}

impl<T: Eq + Hash + Clone> Trie<T> {
    pub fn new() -> Self {
        Self {
            root: Node::new(),
            size: 0,
        }
    }

    pub fn insert(&mut self, value: &[T]) {
        self.insert_with_code(value, value.len(), -1)
            .expect("slice length is always a valid length");
    }

    pub fn insert_with_length(&mut self, value: &[T], length: usize) -> Result<()> {
        self.insert_with_code(value, length, -1)
    }

    pub fn insert_with_code(&mut self, value: &[T], length: usize, code: i32) -> Result<()> {
        if length > value.len() {
            return Err(DcpError::invalid_argument(format!(
                "Invalid sequence length: {length}"
            )));
        }
        let mut node = &mut self.root;
        for token in &value[..length] {
            if !node.children.contains_key(token) {
                node.children.insert(token.clone(), Node::new());
            }
            node = node
                .children
                .get_mut(token)
                .expect("child was just inserted");
        }
        if !node.terminal {
            node.terminal = true;
            self.size += 1;
        }
        node.value = code;
        Ok(())
    }

    pub fn contains(&self, value: &[T]) -> bool {
        match self.find_node(value, value.len()) {
            Some(node) => node.terminal,
            None => false,
        }
    }

    pub fn starts_with(&self, prefix: &[T]) -> bool {
        self.find_node(prefix, prefix.len()).is_some()
    }

    pub fn code_for(&self, value: &[T], length: usize) -> i32 {
        match self.find_node(value, length) {
            Some(node) if node.terminal => node.value,
            _ => -1,
        }
    }

    pub fn longest_prefix_length(&self, input: &[T], offset: usize) -> Result<usize> {
        if offset > input.len() {
            return Err(DcpError::invalid_argument("Invalid input or offset."));
        }
        let mut node = &self.root;
        let mut length = 0usize;
        while offset + length < input.len() {
            let token = &input[offset + length];
            match node.children.get(token) {
                Some(child) => {
                    node = child;
                    length += 1;
                }
                None => break,
            }
        }
        Ok(length)
    }

    fn find_node(&self, value: &[T], length: usize) -> Option<&Node<T>> {
        if length > value.len() {
            return None;
        }
        let mut node = &self.root;
        for token in &value[..length] {
            node = node.children.get(token)?;
        }
        Some(node)
    }

    pub fn clear(&mut self) {
        self.root.children.clear();
        self.size = 0;
    }

    pub fn size(&self) -> usize {
        self.size
    }
}

impl<T: Eq + Hash + Clone> Default for Trie<T> {
    fn default() -> Self {
        Self::new()
    }
}
