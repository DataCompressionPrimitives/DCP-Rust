use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::symbol::Trie;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const CODE_BITS: usize = 12;
const CLEAR_CODE: i32 = 256;
const END_CODE: i32 = 257;
const FIRST_CODE: i32 = 258;
const MAXIMUM_CODE: i32 = 1 << CODE_BITS;

/// Lempel-Ziv-Welch (LZW) codec for byte streams using a [`Trie`] dictionary.
///
/// Fixed 12-bit codes cover literal bytes 0-255, CLEAR 256, END 257 and dictionary phrases
/// 258-4095. When the dictionary fills, the encoder emits CLEAR and both sides reset.
#[derive(Clone, Copy, Debug, Default)]
pub struct LzwCodec;

impl LzwCodec {
    pub fn new() -> Self {
        Self
    }

    fn initialize_dictionary(dictionary: &mut Trie<u8>) -> Result<()> {
        for value in 0..256i32 {
            let token = [value as u8];
            dictionary.insert_with_code(&token, 1, value)?;
        }
        Ok(())
    }

    fn initialize_decode_dictionary() -> Vec<Option<Vec<u8>>> {
        let mut dictionary: Vec<Option<Vec<u8>>> = Vec::with_capacity(MAXIMUM_CODE as usize);
        for value in 0..256usize {
            dictionary.push(Some(vec![value as u8]));
        }
        dictionary.push(None);
        dictionary.push(None);
        dictionary
    }

    fn write_code(output: &mut dyn BitOutputStream, code: i32) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, code as i64, CODE_BITS)
    }

    fn read_code(input: &mut dyn BitInputStream) -> Result<i32> {
        Ok(BitStreamCodecSupport::read_unsigned(input, CODE_BITS)? as i32)
    }
}

impl BufferingBitStreamCodec for LzwCodec {}

impl BitStreamCodec<Option<i64>> for LzwCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "LZW")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let mut dictionary: Trie<u8> = Trie::new();
        Self::initialize_dictionary(&mut dictionary)?;
        let mut next_code: i32 = FIRST_CODE;
        let mut current_code: i32 = -1;
        let mut phrase_length = 0usize;
        let mut phrase = vec![0u8; length];
        for &value in &input {
            let next_byte = value as i32;
            phrase[phrase_length] = value;
            let found = dictionary.code_for(&phrase[..length], phrase_length + 1);
            if found >= 0 {
                phrase_length += 1;
                current_code = found;
                continue;
            }
            Self::write_code(bit_output_stream, current_code)?;
            if next_code < MAXIMUM_CODE {
                dictionary.insert_with_code(&phrase[..length], phrase_length + 1, next_code)?;
                next_code += 1;
            } else {
                Self::write_code(bit_output_stream, CLEAR_CODE)?;
                dictionary.clear();
                Self::initialize_dictionary(&mut dictionary)?;
                next_code = FIRST_CODE;
            }
            phrase[0] = value;
            phrase_length = 1;
            current_code = next_byte;
        }
        if phrase_length > 0 {
            Self::write_code(bit_output_stream, current_code)?;
        }
        Self::write_code(bit_output_stream, END_CODE)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "LZW")?;
        let hint_length = length as i64;
        if hint_length == 0 {
            return Ok(());
        }
        let mut dictionary = Self::initialize_decode_dictionary();
        let mut next_code: i32 = FIRST_CODE;
        let mut previous_code: i32 = -1;
        let mut produced: i64 = 0;
        loop {
            let code = Self::read_code(bit_input_stream)?;
            if code == CLEAR_CODE {
                dictionary = Self::initialize_decode_dictionary();
                next_code = FIRST_CODE;
                previous_code = -1;
                continue;
            }
            if code == END_CODE {
                break;
            }
            if code < 0 || code > next_code {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid LZW code: {code}"
                )));
            }
            let entry: Vec<u8>;
            let code_index = code as usize;
            if code_index < dictionary.len() && dictionary[code_index].is_some() {
                entry = dictionary[code_index].as_ref().unwrap().clone();
            } else if code == next_code && previous_code >= 0 {
                let previous = dictionary
                    .get(previous_code as usize)
                    .and_then(|entry| entry.as_ref())
                    .ok_or_else(|| {
                        DcpError::invalid_argument(format!("Invalid LZW dictionary code: {code}"))
                    })?;
                let mut expanded = previous.clone();
                expanded.push(previous[0]);
                entry = expanded;
            } else {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid LZW dictionary code: {code}"
                )));
            }
            if produced + entry.len() as i64 > hint_length {
                return Err(DcpError::invalid_argument(
                    "LZW output exceeds hinted length.",
                ));
            }
            bit_output_stream.write_bytes(&entry)?;
            produced += entry.len() as i64;
            if previous_code >= 0 && next_code < MAXIMUM_CODE {
                let previous = dictionary
                    .get(previous_code as usize)
                    .and_then(|entry| entry.as_ref())
                    .ok_or_else(|| {
                        DcpError::invalid_argument(format!(
                            "Invalid LZW dictionary code: {previous_code}"
                        ))
                    })?;
                let mut added = previous.clone();
                added.push(entry[0]);
                let index = next_code as usize;
                while dictionary.len() < index {
                    dictionary.push(None);
                }
                if dictionary.len() > index {
                    dictionary[index] = Some(added);
                } else {
                    dictionary.push(Some(added));
                }
                next_code += 1;
            }
            previous_code = code;
        }
        if produced != hint_length {
            return Err(DcpError::invalid_argument(format!(
                "LZW length mismatch. Hint: {hint_length} Actual: {produced}"
            )));
        }
        Ok(())
    }
}
