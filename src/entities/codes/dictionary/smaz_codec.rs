use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const LITERAL_ESCAPE: i64 = 254;
const MAXIMUM_LITERAL_RUN: usize = 255;

const DICTIONARY: &[&[u8]] = &[
    b"the ",
    b"and ",
    b"ing",
    b"ion",
    b"tion",
    b" that",
    b" of",
    b" to",
    b" in",
    b" a",
    b" is",
    b" for",
    b" on",
    b" with",
    b" as",
    b" by",
    b" at",
    b"this",
    b"be",
    b"or",
    b"an",
    b"er",
    b"in",
    b"re",
    b"on",
    b"at",
    b"en",
    b"nd",
    b"ti",
    b"es",
    b"te",
    b"al",
    b"ar",
    b"st",
    b"it",
    b"le",
    b"is",
    b"ou",
    b"it",
    b"he",
    b"se",
    b"ha",
    b"as",
    b"to",
    b"of",
    b"th",
    b"e ",
    b"s ",
    b"d ",
    b"n ",
    b"r ",
    b"t ",
    b"y ",
    b"data",
    b"compress",
    b"primitive",
    b"string",
    b"code",
    b"common",
    b"shared",
    b"header",
];

/// Smaz-style dictionary codec for short text strings.
///
/// Uses a small built-in dictionary of common byte substrings (codes below 254). Code 254 is
/// followed by a one-byte literal run length and the raw literal bytes.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmazCodec;

impl SmazCodec {
    pub fn new() -> Self {
        Self
    }

    fn matches(input: &[u8], position: usize, entry: &[u8]) -> bool {
        position + entry.len() <= input.len() && &input[position..position + entry.len()] == entry
    }

    fn encode_records(output: &mut dyn BitOutputStream, input: &[u8]) -> Result<()> {
        let mut position = 0usize;
        while position < input.len() {
            let mut best_code: i32 = -1;
            let mut best_length = 0usize;
            for (code, entry) in DICTIONARY.iter().enumerate() {
                if entry.len() > best_length && Self::matches(input, position, entry) {
                    best_code = code as i32;
                    best_length = entry.len();
                }
            }
            if best_code >= 0 {
                BitStreamCodecSupport::write_unsigned(output, best_code as i64, 8)?;
                position += best_length;
            } else {
                let run_start = position;
                let mut run_length = 0usize;
                while position < input.len() && run_length < MAXIMUM_LITERAL_RUN {
                    let mut dictionary_hit = false;
                    for entry in DICTIONARY.iter() {
                        if Self::matches(input, position, entry) {
                            dictionary_hit = true;
                            break;
                        }
                    }
                    if dictionary_hit {
                        break;
                    }
                    position += 1;
                    run_length += 1;
                }
                if run_length == 0 {
                    run_length = 1;
                    position += 1;
                }
                BitStreamCodecSupport::write_unsigned(output, LITERAL_ESCAPE, 8)?;
                BitStreamCodecSupport::write_unsigned(output, run_length as i64, 8)?;
                output.write_bytes(&input[run_start..run_start + run_length])?;
            }
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for SmazCodec {}

impl BitStreamCodec<Option<i64>> for SmazCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Smaz")?;
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        Self::encode_records(bit_output_stream, &input)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Smaz")?;
        let hint_length = length as i64;
        let mut produced: i64 = 0;
        while produced < hint_length {
            let code = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)?;
            if (code as usize) < DICTIONARY.len() {
                let entry = DICTIONARY[code as usize];
                if produced + entry.len() as i64 > hint_length {
                    return Err(DcpError::invalid_argument(
                        "Smaz dictionary entry exceeds hinted output.",
                    ));
                }
                bit_output_stream.write_bytes(entry)?;
                produced += entry.len() as i64;
            } else if code == LITERAL_ESCAPE {
                let literal_length =
                    BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as usize;
                if produced + literal_length as i64 > hint_length {
                    return Err(DcpError::invalid_argument(
                        "Smaz literal exceeds hinted output.",
                    ));
                }
                let literal = BitStreamCodecSupport::read_bytes(bit_input_stream, literal_length)?;
                bit_output_stream.write_bytes(&literal)?;
                produced += literal_length as i64;
            } else {
                return Err(DcpError::invalid_argument(format!(
                    "Unknown Smaz code: {code}"
                )));
            }
        }
        Ok(())
    }
}
