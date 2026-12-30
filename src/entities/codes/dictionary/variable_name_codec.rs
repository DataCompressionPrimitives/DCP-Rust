use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::constants::{BITS_IN_A_BYTE, BITS_IN_A_SHORT};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const RECORD_LITERAL: i64 = 0;
const RECORD_NAME_DEFINITION: i64 = 1;
const RECORD_NAME_REFERENCE: i64 = 2;

/// Variable-name coded string codec.
///
/// Alphanumeric identifiers are interned in a local name table. A first occurrence writes a
/// definition record; later occurrences write a name reference. Non-identifier bytes are written as
/// literal records.
#[derive(Clone, Copy, Debug, Default)]
pub struct VariableNameCodec;

impl VariableNameCodec {
    pub fn new() -> Self {
        Self
    }

    fn is_name_character(value: u8) -> bool {
        value.is_ascii_lowercase()
            || value.is_ascii_uppercase()
            || value.is_ascii_digit()
            || value == b'_'
    }

    fn encode_records(output: &mut dyn BitOutputStream, input: &[u8]) -> Result<()> {
        let mut names: HashMap<String, i32> = HashMap::new();
        let mut position = 0usize;
        while position < input.len() {
            if Self::is_name_character(input[position]) {
                let mut end = position + 1;
                while end < input.len() && Self::is_name_character(input[end]) {
                    end += 1;
                }
                let name = std::str::from_utf8(&input[position..end])
                    .map_err(|_| DcpError::invalid_argument("Invalid variable name bytes."))?
                    .to_string();
                if let Some(&existing) = names.get(&name) {
                    BitStreamCodecSupport::write_unsigned(
                        output,
                        RECORD_NAME_REFERENCE,
                        BITS_IN_A_BYTE,
                    )?;
                    BitStreamCodecSupport::write_unsigned(
                        output,
                        existing as i64,
                        BITS_IN_A_SHORT,
                    )?;
                } else {
                    let code = names.len() as i64;
                    if code > 0xFFFF {
                        return Err(DcpError::invalid_argument(
                            "Too many variable names to encode.",
                        ));
                    }
                    names.insert(name.clone(), code as i32);
                    let name_bytes = name.as_bytes();
                    if name_bytes.len() > 0xFFFF {
                        return Err(DcpError::invalid_argument("Variable name too long."));
                    }
                    BitStreamCodecSupport::write_unsigned(
                        output,
                        RECORD_NAME_DEFINITION,
                        BITS_IN_A_BYTE,
                    )?;
                    BitStreamCodecSupport::write_unsigned(
                        output,
                        name_bytes.len() as i64,
                        BITS_IN_A_SHORT,
                    )?;
                    output.write_bytes(name_bytes)?;
                }
                position = end;
            } else {
                BitStreamCodecSupport::write_unsigned(output, RECORD_LITERAL, BITS_IN_A_BYTE)?;
                BitStreamCodecSupport::write_unsigned(
                    output,
                    input[position] as i64 & 0xFF,
                    BITS_IN_A_BYTE,
                )?;
                position += 1;
            }
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for VariableNameCodec {}

impl BitStreamCodec<Option<i64>> for VariableNameCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Variable-name")?;
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        Self::encode_records(bit_output_stream, &input)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Variable-name")?;
        let hint_length = length as i64;
        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut produced: i64 = 0;
        while produced < hint_length {
            let record = BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_BYTE)?;
            if record == RECORD_LITERAL {
                let value = BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_BYTE)?;
                bit_output_stream.write_byte(value as u8)?;
                produced += 1;
            } else if record == RECORD_NAME_DEFINITION {
                let name_length =
                    BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_SHORT)?
                        as usize;
                if produced + name_length as i64 > hint_length {
                    return Err(DcpError::invalid_argument(
                        "Name definition exceeds hinted output length.",
                    ));
                }
                let name = BitStreamCodecSupport::read_bytes(bit_input_stream, name_length)?;
                bit_output_stream.write_bytes(&name)?;
                names.push(name);
                produced += name_length as i64;
            } else if record == RECORD_NAME_REFERENCE {
                let index = BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_SHORT)?
                    as usize;
                if index >= names.len() {
                    return Err(DcpError::invalid_argument(format!(
                        "Name reference out of range: {index}"
                    )));
                }
                let name = &names[index];
                if produced + name.len() as i64 > hint_length {
                    return Err(DcpError::invalid_argument(
                        "Name reference exceeds hinted output length.",
                    ));
                }
                bit_output_stream.write_bytes(name)?;
                produced += name.len() as i64;
            } else {
                return Err(DcpError::invalid_argument(format!(
                    "Unknown record type: {record}"
                )));
            }
        }
        Ok(())
    }
}
