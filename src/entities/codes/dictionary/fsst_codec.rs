use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAXIMUM_SYMBOL_LENGTH: usize = 4;
const MAXIMUM_DICTIONARY_SIZE: usize = 255;
const ESCAPE_CODE: usize = 255;

/// Small educational FSST-style static symbol-table codec for byte/string columns.
///
/// Builds a compact dictionary of frequent 1-4 byte substrings from the input, stores the table
/// in the payload, then greedily substitutes longest matching symbols. Byte value 255 is the literal
/// escape code.
#[derive(Clone, Copy, Debug, Default)]
pub struct FsstCodec;

impl FsstCodec {
    pub fn new() -> Self {
        Self
    }

    fn key_at(input: &[u8], position: usize, length: usize) -> i64 {
        let mut value: i64 = 0;
        for index in 0..length {
            value = (value << 8) | (input[position + index] as i64 & 0xFF);
        }
        ((length as i64) << 32) | value
    }

    fn bytes_for_key(key: i64) -> Vec<u8> {
        let length = (key >> 32) as usize;
        let value = key & 0xFFFF_FFFF;
        let mut symbol = vec![0u8; length];
        for index in 0..length {
            symbol[index] = ((value >> (8 * (length - 1 - index))) & 0xFF) as u8;
        }
        symbol
    }

    fn train(input: &[u8]) -> Vec<Vec<u8>> {
        let mut counts: HashMap<i64, i64> = HashMap::new();
        for position in 0..input.len() {
            let maximum_length = MAXIMUM_SYMBOL_LENGTH.min(input.len() - position);
            for length in 1..=maximum_length {
                let key = Self::key_at(input, position, length);
                *counts.entry(key).or_insert(0) += 1;
            }
        }
        let mut candidates: Vec<i64> = counts.keys().copied().collect();
        candidates.sort_by(|&left, &right| {
            let left_score = -counts[&left] * ((left >> 32) as i64);
            let right_score = -counts[&right] * ((right >> 32) as i64);
            left_score.cmp(&right_score).then_with(|| right.cmp(&left))
        });
        let limit = MAXIMUM_DICTIONARY_SIZE.min(candidates.len());
        let mut dictionary = Vec::with_capacity(limit);
        for &key in candidates.iter().take(limit) {
            dictionary.push(Self::bytes_for_key(key));
        }
        dictionary
    }
}

impl BufferingBitStreamCodec for FsstCodec {}

impl BitStreamCodec<Option<i64>> for FsstCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let input_length = BitStreamCodecSupport::checked_int_length(hint, "FSST")?;
        if input_length == 0 {
            return Ok(());
        }
        let bytes = BitStreamCodecSupport::read_bytes(bit_input_stream, input_length)?;
        let dictionary = Self::train(&bytes);
        let mut code_by_symbol: HashMap<i64, i32> = HashMap::new();
        bit_output_stream.write_byte(dictionary.len() as u8)?;
        for (code, symbol) in dictionary.iter().enumerate() {
            code_by_symbol.insert(Self::key_at(symbol, 0, symbol.len()), code as i32);
            bit_output_stream.write_byte(symbol.len() as u8)?;
            bit_output_stream.write_bytes(symbol)?;
        }
        let mut position = 0usize;
        while position < bytes.len() {
            let mut best_length = 0usize;
            let mut best_code: i32 = -1;
            let maximum_length = MAXIMUM_SYMBOL_LENGTH.min(bytes.len() - position);
            for length in (1..=maximum_length).rev() {
                let key = Self::key_at(&bytes, position, length);
                if let Some(&code) = code_by_symbol.get(&key) {
                    best_length = length;
                    best_code = code;
                    break;
                }
            }
            if best_code >= 0 {
                bit_output_stream.write_byte(best_code as u8)?;
                position += best_length;
            } else {
                bit_output_stream.write_byte(ESCAPE_CODE as u8)?;
                bit_output_stream.write_byte(bytes[position])?;
                position += 1;
            }
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "FSST")?;
        if length == 0 {
            return Ok(());
        }
        let hint_length = length as i64;
        let dictionary_size = bit_input_stream.read_byte()? as usize;
        let mut dictionary: Vec<Vec<u8>> = Vec::with_capacity(dictionary_size);
        for _ in 0..dictionary_size {
            let symbol_length = bit_input_stream.read_byte()? as usize;
            if symbol_length < 1 || symbol_length > MAXIMUM_SYMBOL_LENGTH {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid FSST symbol length: {symbol_length}"
                )));
            }
            let symbol = BitStreamCodecSupport::read_bytes(bit_input_stream, symbol_length)?;
            dictionary.push(symbol);
        }
        let mut produced: i64 = 0;
        while produced < hint_length {
            let code = bit_input_stream.read_byte()? as usize;
            if code == ESCAPE_CODE {
                let literal = bit_input_stream.read_byte()?;
                bit_output_stream.write_byte(literal)?;
                produced += 1;
            } else if code < dictionary_size {
                let symbol = &dictionary[code];
                if produced + symbol.len() as i64 > hint_length {
                    return Err(DcpError::invalid_argument(
                        "FSST symbol exceeds hinted output.",
                    ));
                }
                bit_output_stream.write_bytes(symbol)?;
                produced += symbol.len() as i64;
            } else {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid FSST symbol code: {code}"
                )));
            }
        }
        Ok(())
    }
}
