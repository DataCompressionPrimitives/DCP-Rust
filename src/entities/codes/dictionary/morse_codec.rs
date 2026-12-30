use std::collections::HashMap;
use std::sync::OnceLock;

use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const DOT: i64 = 1;
const DASH: i64 = 2;
const WORD_SPACE: i64 = 3;
const END: i64 = 0;

static ENCODE_TABLE: OnceLock<HashMap<char, &'static str>> = OnceLock::new();
static DECODE_TABLE: OnceLock<HashMap<&'static str, char>> = OnceLock::new();

/// Morse codec for uppercase ASCII text.
///
/// Each Morse element is written as two bits: 1 = dot, 2 = dash, 3 = word space, 0 = end of
/// character. Decoding produces uppercase characters.
#[derive(Clone, Copy, Debug, Default)]
pub struct MorseCodec;

impl MorseCodec {
    pub fn new() -> Self {
        Self
    }

    fn encode_table() -> &'static HashMap<char, &'static str> {
        ENCODE_TABLE.get_or_init(|| {
            let mut table = HashMap::new();
            let letters = [
                ".-", "-...", "-.-.", "-..", ".", "..-.", "--.", "....", "..", ".---", "-.-",
                ".-..", "--", "-.", "---", ".--.", "--.-", ".-.", "...", "-", "..-", "...-", ".--",
                "-..-", "-.--", "--..",
            ];
            for (index, morse) in letters.iter().enumerate() {
                table.insert((b'A' + index as u8) as char, *morse);
            }
            let digits = [
                "-----", ".----", "..---", "...--", "....-", ".....", "-....", "--...", "---..",
                "----.",
            ];
            for (index, morse) in digits.iter().enumerate() {
                table.insert((b'0' + index as u8) as char, *morse);
            }
            table.insert('.', ".-.-.-");
            table.insert(',', "--..--");
            table.insert('?', "..--..");
            table.insert('\'', ".----.");
            table.insert('!', "-.-.--");
            table.insert('/', "-..-.");
            table.insert('(', "-.--.");
            table.insert(')', "-.--.-");
            table.insert('&', ".-...");
            table.insert(':', "---...");
            table.insert(';', "-.-.-.");
            table.insert('=', "-...-");
            table.insert('+', ".-.-.");
            table.insert('-', "-....-");
            table.insert('_', "..--.-");
            table.insert('"', ".-..-.");
            table.insert('$', "...-..-");
            table.insert('@', ".--.-.");
            table
        })
    }

    fn decode_table() -> &'static HashMap<&'static str, char> {
        DECODE_TABLE.get_or_init(|| {
            let mut table = HashMap::new();
            for (&character, &morse) in Self::encode_table().iter() {
                table.insert(morse, character);
            }
            table
        })
    }

    fn write_token(output: &mut dyn BitOutputStream, token: i64) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, token, 2)
    }
}

impl BitStreamCodec<Option<i64>> for MorseCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Morse")?;
        let encode_table = Self::encode_table();
        for _ in 0..length {
            let code = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as u8;
            let character = code as char;
            if character == ' ' {
                Self::write_token(bit_output_stream, WORD_SPACE)?;
                continue;
            }
            let morse = encode_table.get(&character).ok_or_else(|| {
                DcpError::invalid_argument(format!("Unsupported Morse character: '{character}'"))
            })?;
            for element in morse.chars() {
                Self::write_token(bit_output_stream, if element == '.' { DOT } else { DASH })?;
            }
            Self::write_token(bit_output_stream, END)?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Morse")?;
        let hint_length = length as i64;
        let decode_table = Self::decode_table();
        let mut current_morse = String::new();
        let mut produced: i64 = 0;
        while produced < hint_length {
            let token = BitStreamCodecSupport::read_unsigned(bit_input_stream, 2)?;
            if token == DOT {
                current_morse.push('.');
            } else if token == DASH {
                current_morse.push('-');
            } else if token == END {
                if current_morse.is_empty() {
                    return Err(DcpError::invalid_argument("Empty Morse character code."));
                }
                let character = decode_table.get(current_morse.as_str()).ok_or_else(|| {
                    DcpError::invalid_argument(format!("Unknown Morse code: {current_morse}"))
                })?;
                BitStreamCodecSupport::write_unsigned(bit_output_stream, *character as i64, 8)?;
                current_morse.clear();
                produced += 1;
            } else if token == WORD_SPACE {
                if !current_morse.is_empty() {
                    return Err(DcpError::invalid_argument(
                        "Word space inside Morse character.",
                    ));
                }
                BitStreamCodecSupport::write_unsigned(bit_output_stream, ' ' as i64, 8)?;
                produced += 1;
            } else {
                return Err(DcpError::invalid_argument(format!(
                    "Unknown Morse token: {token}"
                )));
            }
        }
        Ok(())
    }
}
