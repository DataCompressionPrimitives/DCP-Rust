use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::constants::{BITS_IN_A_BYTE, BITS_IN_A_SHORT, SYMBOL_COUNT};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const BASE_TOKEN_COUNT: usize = SYMBOL_COUNT;
const SMALL_TOKEN_BITS: usize = BITS_IN_A_BYTE;
const LARGE_TOKEN_BITS: usize = BITS_IN_A_SHORT;
const SMALL_TOKEN_CAPACITY: usize = 1 << SMALL_TOKEN_BITS;
const LARGE_TOKEN_CAPACITY: usize = 1 << LARGE_TOKEN_BITS;
const TUNED_MAXIMUM_MERGES: usize = 256;
const MAXIMUM_MERGES: usize = if TUNED_MAXIMUM_MERGES < LARGE_TOKEN_CAPACITY - BASE_TOKEN_COUNT {
    TUNED_MAXIMUM_MERGES
} else {
    LARGE_TOKEN_CAPACITY - BASE_TOKEN_COUNT
};
const MAXIMUM_EXPANSION_BYTES: usize = 4 * 1024 * 1024;

/// Byte-level Byte Pair Encoding (BPE) codec for byte arrays.
///
/// Iteratively merges the most frequent adjacent token pair (ties broken by lexicographically
/// smaller token pair) until no pair repeats or a maximum merge count is reached. The merge table
/// and token stream are serialized in the header.
#[derive(Clone, Copy, Debug, Default)]
pub struct BpeCodec;

impl BpeCodec {
    pub fn new() -> Self {
        Self
    }
}

impl BufferingBitStreamCodec for BpeCodec {}

impl BitStreamCodec<Option<i64>> for BpeCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "BPE")?;
        if length == 0 {
            BitStreamCodecSupport::write_unsigned(bit_output_stream, 0, 32)?;
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let mut sequence: Vec<i32> = input.iter().map(|&value| value as i32).collect();
        let mut merges: Vec<[i32; 2]> = Vec::new();
        while merges.len() < MAXIMUM_MERGES {
            let mut pair_counts: HashMap<i64, i32> = HashMap::new();
            let mut best_pair_key: i64 = -1;
            let mut best_count: i32 = 0;
            for index in 0..sequence.len().saturating_sub(1) {
                let pair_key =
                    ((sequence[index] as i64) << 32) | ((sequence[index + 1] as i64) & 0xFFFF_FFFF);
                let count = *pair_counts.get(&pair_key).unwrap_or(&0) + 1;
                pair_counts.insert(pair_key, count);
                if count > best_count
                    || (count == best_count && (best_pair_key == -1 || pair_key < best_pair_key))
                {
                    best_count = count;
                    best_pair_key = pair_key;
                }
            }
            if best_count < 2 {
                break;
            }
            let left = (best_pair_key >> 32) as i32;
            let right = best_pair_key as i32;
            let new_token = (BASE_TOKEN_COUNT + merges.len()) as i32;
            merges.push([left, right]);
            let mut next_sequence: Vec<i32> = Vec::with_capacity(sequence.len());
            let mut index = 0usize;
            while index < sequence.len() {
                if index + 1 < sequence.len()
                    && sequence[index] == left
                    && sequence[index + 1] == right
                {
                    next_sequence.push(new_token);
                    index += 2;
                } else {
                    next_sequence.push(sequence[index]);
                    index += 1;
                }
            }
            sequence = next_sequence;
        }
        BitStreamCodecSupport::write_unsigned(bit_output_stream, sequence.len() as i64, 32)?;
        let token_bits = if BASE_TOKEN_COUNT + merges.len() > SMALL_TOKEN_CAPACITY {
            LARGE_TOKEN_BITS
        } else {
            SMALL_TOKEN_BITS
        };
        BitStreamCodecSupport::write_unsigned(
            bit_output_stream,
            token_bits as i64,
            BITS_IN_A_BYTE,
        )?;
        BitStreamCodecSupport::write_unsigned(
            bit_output_stream,
            merges.len() as i64,
            BITS_IN_A_SHORT,
        )?;
        for merge in &merges {
            BitStreamCodecSupport::write_unsigned(
                bit_output_stream,
                merge[0] as i64,
                BITS_IN_A_SHORT,
            )?;
            BitStreamCodecSupport::write_unsigned(
                bit_output_stream,
                merge[1] as i64,
                BITS_IN_A_SHORT,
            )?;
        }
        for &token in &sequence {
            BitStreamCodecSupport::write_unsigned(bit_output_stream, token as i64, token_bits)?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        _hint: Option<i64>,
    ) -> Result<()> {
        let token_count = BitStreamCodecSupport::read_unsigned(bit_input_stream, 32)?;
        if token_count < 0 || token_count > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Encoded token count out of range. Count: {token_count}"
            )));
        }
        if token_count == 0 {
            return Ok(());
        }
        let token_bits =
            BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_BYTE)? as usize;
        if token_bits != SMALL_TOKEN_BITS && token_bits != LARGE_TOKEN_BITS {
            return Err(DcpError::invalid_argument(format!(
                "Unsupported token width: {token_bits}"
            )));
        }
        let merge_count =
            BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_SHORT)? as usize;
        let mut merges: Vec<[i32; 2]> = Vec::with_capacity(merge_count);
        for _ in 0..merge_count {
            let left =
                BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_SHORT)? as i32;
            let right =
                BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_SHORT)? as i32;
            merges.push([left, right]);
        }
        let total_tokens = BASE_TOKEN_COUNT + merge_count;
        let mut expansions: Vec<Option<Vec<u8>>> = vec![None; total_tokens];
        for (symbol, expansion) in expansions.iter_mut().enumerate().take(BASE_TOKEN_COUNT) {
            *expansion = Some(vec![symbol as u8]);
        }
        for (merge_iter, merge) in merges.iter().enumerate() {
            let left_token = merge[0];
            let right_token = merge[1];
            let new_token = BASE_TOKEN_COUNT + merge_iter;
            if left_token < 0
                || left_token as usize >= new_token
                || right_token < 0
                || right_token as usize >= new_token
            {
                return Err(DcpError::invalid_argument(
                    "BPE merge references invalid token.",
                ));
            }
            let left = expansions[left_token as usize]
                .as_ref()
                .ok_or_else(|| DcpError::invalid_argument("BPE merge references invalid token."))?;
            let right = expansions[right_token as usize]
                .as_ref()
                .ok_or_else(|| DcpError::invalid_argument("BPE merge references invalid token."))?;
            if left.len() + right.len() > MAXIMUM_EXPANSION_BYTES {
                return Err(DcpError::invalid_argument("BPE expansion too large."));
            }
            let mut combined = Vec::with_capacity(left.len() + right.len());
            combined.extend_from_slice(left);
            combined.extend_from_slice(right);
            expansions[new_token] = Some(combined);
        }
        let mut expanded_size: i64 = 0;
        for _ in 0..token_count {
            let token = BitStreamCodecSupport::read_unsigned(bit_input_stream, token_bits)?;
            if token < 0 || token as usize >= total_tokens {
                return Err(DcpError::invalid_argument(format!(
                    "Token out of range. Token: {token}"
                )));
            }
            let expansion = expansions[token as usize]
                .as_ref()
                .ok_or_else(|| DcpError::invalid_argument("Token has no BPE expansion."))?;
            expanded_size += expansion.len() as i64;
            if expanded_size > i32::MAX as i64 - 8 {
                return Err(DcpError::invalid_argument("BPE decoded output too large."));
            }
            bit_output_stream.write_bytes(expansion)?;
        }
        Ok(())
    }
}
