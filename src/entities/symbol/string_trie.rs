use std::collections::HashSet;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::entities::symbol::trie::Trie;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// String trie built on [`Trie`] with insertion-order binary SerDe.
///
/// Tokens are UTF-16 code units, matching Java's `Character` sequence for a `String`.
pub struct StringTrie {
    trie: Trie<u16>,
    words: Vec<String>,
    word_set: HashSet<String>,
}

impl StringTrie {
    pub fn new() -> Self {
        Self {
            trie: Trie::new(),
            words: Vec::new(),
            word_set: HashSet::new(),
        }
    }

    pub fn insert(&mut self, value: &str) {
        let characters: Vec<u16> = value.encode_utf16().collect();
        self.trie.insert(&characters);
        if self.word_set.insert(value.to_string()) {
            self.words.push(value.to_string());
        }
    }

    pub fn contains(&self, value: &str) -> bool {
        let characters: Vec<u16> = value.encode_utf16().collect();
        self.trie.contains(&characters)
    }

    pub fn starts_with(&self, prefix: &str) -> bool {
        let characters: Vec<u16> = prefix.encode_utf16().collect();
        self.trie.starts_with(&characters)
    }

    pub fn code_for(&self, value: &str, length: usize) -> i32 {
        let characters: Vec<u16> = value.encode_utf16().collect();
        self.trie.code_for(&characters, length)
    }

    pub fn longest_prefix_length(&self, value: &str, offset: usize) -> Result<usize> {
        let characters: Vec<u16> = value.encode_utf16().collect();
        self.trie.longest_prefix_length(&characters, offset)
    }

    pub fn clear(&mut self) {
        self.trie.clear();
        self.words.clear();
        self.word_set.clear();
    }

    pub fn size(&self) -> usize {
        self.trie.size()
    }

    pub fn trie(&self) -> &Trie<u16> {
        &self.trie
    }

    pub fn trie_mut(&mut self) -> &mut Trie<u16> {
        &mut self.trie
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }
}

impl Default for StringTrie {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamSerializable for StringTrie {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let count = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&count) {
            return Err(DcpError::invalid_argument(format!(
                "Trie word count out of range: {count}"
            )));
        }
        let mut trie = Self::new();
        for _ in 0..count {
            let byte_length = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
            if !(0..=i32::MAX as i64).contains(&byte_length) {
                return Err(DcpError::invalid_argument(format!(
                    "Trie word byte length out of range: {byte_length}"
                )));
            }
            let mut bytes = Vec::with_capacity(byte_length as usize);
            for _ in 0..byte_length {
                bytes.push(UnsignedInteger::read_with_size(bit_input_stream, 8)?.value() as u8);
            }
            trie.insert_owned(String::from_utf8_lossy(&bytes).into_owned());
        }
        Ok(trie)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(self.words.len() as i64, 32)?.write_to(bit_output_stream)?;
        for word in &self.words {
            let bytes = word.as_bytes();
            UnsignedInteger::new(bytes.len() as i64, 32)?.write_to(bit_output_stream)?;
            for &value in bytes {
                UnsignedInteger::new(i64::from(value), 8)?.write_to(bit_output_stream)?;
            }
        }
        Ok(())
    }
}

impl StringTrie {
    fn insert_owned(&mut self, value: String) {
        let characters: Vec<u16> = value.encode_utf16().collect();
        self.trie.insert(&characters);
        if self.word_set.insert(value.clone()) {
            self.words.push(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    #[test]
    fn string_trie_insert_lookup_and_roundtrip() {
        let mut trie = StringTrie::new();
        trie.insert("car");
        trie.insert("cat");
        trie.insert("cart");
        trie.insert("dog");
        assert_eq!(trie.size(), 4);
        assert!(trie.contains("car"));
        assert!(trie.contains("cart"));
        assert!(!trie.contains("ca"));
        assert!(trie.starts_with("ca"));
        assert!(trie.starts_with("do"));
        assert!(!trie.starts_with("dx"));
        trie.insert("car");
        assert_eq!(trie.size(), 4);

        let mut output = ByteArrayBitOutputStream::new();
        trie.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = StringTrie::new().read_from(&mut input).unwrap();
        assert_eq!(decoded.size(), 4);
        assert!(decoded.contains("car"));
        assert!(decoded.contains("cat"));
        assert!(decoded.contains("cart"));
        assert!(decoded.contains("dog"));
        assert!(!decoded.contains("ca"));
        assert_eq!(decoded.words(), &["car", "cat", "cart", "dog"]);
    }

    #[test]
    fn trie_codes_and_longest_prefix() {
        let mut trie = Trie::new();
        trie.insert_with_code(b"ab", 2, 7).unwrap();
        trie.insert_with_code(b"abcd", 4, 9).unwrap();
        assert_eq!(trie.code_for(b"ab", 2), 7);
        assert_eq!(trie.code_for(b"abc", 2), 7);
        assert_eq!(trie.code_for(b"zz", 2), -1);
        assert_eq!(trie.longest_prefix_length(b"abcde", 0).unwrap(), 4);
        assert_eq!(trie.longest_prefix_length(b"zab", 1).unwrap(), 2);
        assert!(trie.insert_with_length(b"ab", 3).is_err());
    }
}
