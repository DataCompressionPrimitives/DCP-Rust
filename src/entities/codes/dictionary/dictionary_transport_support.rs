use std::collections::HashSet;

use crate::entities::integrity::Sha256;
use crate::{DcpError, Result};

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

struct RollingHash {
    base: i64,
    base_power: i64,
    hash: i64,
}

impl RollingHash {
    fn new(window_size: usize, base: i64) -> Result<Self> {
        if window_size < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Window size must be positive: {window_size}"
            )));
        }
        if base <= 1 {
            return Err(DcpError::invalid_argument(format!(
                "Hash base must be greater than one: {base}"
            )));
        }
        let mut power: i64 = 1;
        for _ in 0..window_size.saturating_sub(1) {
            power = power.wrapping_mul(base);
        }
        Ok(Self {
            base,
            base_power: power,
            hash: 0,
        })
    }

    fn value(&self) -> i64 {
        self.hash
    }

    fn reset(&mut self) {
        self.hash = 0;
    }

    fn append(&mut self, value: u8) -> i64 {
        self.hash = self
            .hash
            .wrapping_mul(self.base)
            .wrapping_add(value as i64 & 0xFF);
        self.hash
    }

    fn slide(&mut self, outgoing: u8, incoming: u8) -> i64 {
        self.hash = self
            .hash
            .wrapping_sub((outgoing as i64 & 0xFF).wrapping_mul(self.base_power))
            .wrapping_mul(self.base)
            .wrapping_add(incoming as i64 & 0xFF);
        self.hash
    }
}

fn base64_encode(data: &[u8]) -> String {
    let mut result = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut index = 0usize;
    while index + 3 <= data.len() {
        let triple =
            ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8) | data[index + 2] as u32;
        result.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
        index += 3;
    }
    let remaining = data.len() - index;
    if remaining == 1 {
        let first = (data[index] as u32) << 16;
        result.push(BASE64_ALPHABET[((first >> 18) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[((first >> 12) & 0x3F) as usize] as char);
        result.push('=');
        result.push('=');
    } else if remaining == 2 {
        let pair = ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8);
        result.push(BASE64_ALPHABET[((pair >> 18) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[((pair >> 12) & 0x3F) as usize] as char);
        result.push(BASE64_ALPHABET[((pair >> 6) & 0x3F) as usize] as char);
        result.push('=');
    }
    result
}

fn base64_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
        b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    let mut result = Vec::with_capacity(bytes.len() / 4 * 3);
    let mut accumulator: u32 = 0;
    let mut bit_count: u32 = 0;
    let mut padding_count = 0usize;
    let data_length = bytes.len();
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'=' {
            padding_count += 1;
            if padding_count > 2 || index < 2 {
                return None;
            }
            continue;
        }
        if padding_count > 0 {
            return None;
        }
        let value = base64_value(byte)?;
        accumulator = (accumulator << 6) | value;
        bit_count += 6;
        if bit_count >= 8 {
            bit_count -= 8;
            result.push(((accumulator >> bit_count) & 0xFF) as u8);
        }
    }
    if padding_count > 0 && data_length % 4 != 0 {
        return None;
    }
    if bit_count >= 6 {
        return None;
    }
    if bit_count > 0 && (accumulator & ((1 << bit_count) - 1)) != 0 {
        return None;
    }
    Some(result)
}

/// HTTP header formatting, matching and rolling-hash coverage helpers for RFC 9842 shared
/// dictionaries.
#[derive(Clone, Copy, Debug, Default)]
pub struct DictionaryTransportSupport;

impl DictionaryTransportSupport {
    /// Builds the `Available-Dictionary` value `:base64(sha256(dictionary)):`.
    pub fn available_dictionary_header(dictionary: &[u8]) -> String {
        format!(":{}:", base64_encode(&Sha256::digest(dictionary)))
    }

    /// Returns whether an `Available-Dictionary` header carries the dictionary's digest.
    pub fn matches_available_dictionary(
        available_dictionary_header: &str,
        dictionary: &[u8],
    ) -> bool {
        let trimmed =
            available_dictionary_header.trim_matches(|character: char| character <= '\u{20}');
        if trimmed.len() < 2 || !trimmed.starts_with(':') || !trimmed.ends_with(':') {
            return false;
        }
        let encoded = &trimmed[1..trimmed.len() - 1];
        let advertised = match base64_decode(encoded) {
            Some(value) => value,
            None => return false,
        };
        Sha256::matches(&Sha256::digest(dictionary), &advertised)
    }

    /// Builds a simple `Use-As-Dictionary` header with a match pattern.
    pub fn use_as_dictionary_header(match_pattern: &str) -> Result<String> {
        if match_pattern.is_empty() {
            return Err(DcpError::invalid_argument(
                "Match pattern must not be null or empty.",
            ));
        }
        if match_pattern.contains('"') {
            return Err(DcpError::invalid_argument(
                "Match pattern must not contain quotes.",
            ));
        }
        Ok(format!("match=\"{match_pattern}\""))
    }

    /// Checks whether a `Use-As-Dictionary` header matches the requested path.
    pub fn use_as_dictionary_matches(use_as_dictionary_header: &str, request_path: &str) -> bool {
        let pattern = match Self::parse_match(use_as_dictionary_header) {
            Some(pattern) => pattern,
            None => return false,
        };
        if let Some(prefix) = pattern.strip_suffix('*') {
            return request_path.starts_with(prefix);
        }
        request_path == pattern
    }

    fn parse_match(header: &str) -> Option<&str> {
        let marker = "match=\"";
        let start = header.find(marker)?;
        let value_start = start + marker.len();
        let end = header[value_start..].find('"')? + value_start;
        Some(&header[value_start..end])
    }

    /// Estimates how much of `content` is covered by fixed-size rolling-hash windows present in
    /// `dictionary`.
    pub fn dictionary_match_ratio(dictionary: &[u8], content: &[u8]) -> f64 {
        let window_size = 32usize;
        if dictionary.len() < window_size || content.len() < window_size {
            return 0.0;
        }
        let mut dictionary_hashes: HashSet<i64> = HashSet::new();
        let mut rolling = RollingHash::new(window_size, 257).expect("valid rolling hash");
        for index in 0..window_size {
            rolling.append(dictionary[index]);
        }
        dictionary_hashes.insert(rolling.value());
        for index in window_size..dictionary.len() {
            dictionary_hashes
                .insert(rolling.slide(dictionary[index - window_size], dictionary[index]));
        }
        rolling.reset();
        for index in 0..window_size {
            rolling.append(content[index]);
        }
        let mut matched_windows: i64 = if dictionary_hashes.contains(&rolling.value()) {
            1
        } else {
            0
        };
        let mut total_windows: i64 = 1;
        for index in window_size..content.len() {
            if dictionary_hashes
                .contains(&rolling.slide(content[index - window_size], content[index]))
            {
                matched_windows += 1;
            }
            total_windows += 1;
        }
        matched_windows as f64 / total_windows as f64
    }
}
