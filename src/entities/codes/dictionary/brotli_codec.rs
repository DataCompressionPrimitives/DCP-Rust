use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{Bit, BitStreamCodec, BitStreamCodecSupport};
use crate::entities::codes::dictionary::lz77_match_finder::Lz77MatchFinder;
use crate::entities::constants::BITS_IN_A_BYTE;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const WINDOW_BITS: usize = 16;
const WINDOW_SIZE: usize = 1 << WINDOW_BITS;
const MAXIMUM_DISTANCE: i32 = WINDOW_SIZE as i32 - 1;
const MINIMUM_MATCH: usize = 3;
const MATCH_LENGTH_BITS: usize = 8;
const MAXIMUM_MATCH: i32 = MINIMUM_MATCH as i32 + (1 << MATCH_LENGTH_BITS) - 1;

/// Lightweight Brotli-style LZ77 codec for byte streams.
///
/// Tokens are a literal flag plus 8-bit byte, or a match flag plus a 12-bit backward distance
/// (1..4096) and 8-bit length minus three (3..258). The decoder keeps only a sliding window.
#[derive(Clone, Copy, Debug, Default)]
pub struct BrotliCodec;

impl BrotliCodec {
    pub fn new() -> Self {
        Self
    }
}

impl BufferingBitStreamCodec for BrotliCodec {}

impl BitStreamCodec<Option<i64>> for BrotliCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Brotli")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let mut finder = Lz77MatchFinder::with_default_chain_limit(
            &input,
            MAXIMUM_DISTANCE,
            MINIMUM_MATCH as i32,
            MAXIMUM_MATCH,
        )?;
        let mut position = 0usize;
        while position < input.len() {
            let found = finder.find_longest_match(position as i32)?;
            if found.found() {
                bit_output_stream.write_bit(Bit::TRUE)?;
                BitStreamCodecSupport::write_unsigned(
                    bit_output_stream,
                    found.distance as i64,
                    WINDOW_BITS,
                )?;
                BitStreamCodecSupport::write_unsigned(
                    bit_output_stream,
                    (found.length - MINIMUM_MATCH as i32) as i64,
                    MATCH_LENGTH_BITS,
                )?;
                for offset in 0..found.length as usize {
                    finder.insert((position + offset) as i32)?;
                }
                position += found.length as usize;
            } else {
                bit_output_stream.write_bit(Bit::FALSE)?;
                BitStreamCodecSupport::write_unsigned(
                    bit_output_stream,
                    (input[position] as i64) & 0xFF,
                    BITS_IN_A_BYTE,
                )?;
                finder.insert(position as i32)?;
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
        let length = BitStreamCodecSupport::checked_int_length(hint, "Brotli")?;
        let hint_length = length as i64;
        let mut window = vec![0u8; WINDOW_SIZE];
        let mut output_position: i64 = 0;
        while output_position < hint_length {
            let is_match = bit_input_stream.read_bit()?.value();
            if !is_match {
                let literal =
                    BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_BYTE)?;
                window[(output_position as usize) % WINDOW_SIZE] = literal as u8;
                bit_output_stream.write_byte(literal as u8)?;
                output_position += 1;
            } else {
                let distance = BitStreamCodecSupport::read_unsigned(bit_input_stream, WINDOW_BITS)?;
                let match_length =
                    BitStreamCodecSupport::read_unsigned(bit_input_stream, MATCH_LENGTH_BITS)?
                        + MINIMUM_MATCH as i64;
                if distance < 1 || distance > output_position {
                    return Err(DcpError::invalid_argument(format!(
                        "Invalid Brotli distance. Distance: {distance} Position: {output_position}"
                    )));
                }
                if output_position + match_length > hint_length {
                    return Err(DcpError::invalid_argument(
                        "Brotli match exceeds declared output length.",
                    ));
                }
                for _ in 0..match_length {
                    let value = window[((output_position - distance) as usize) % WINDOW_SIZE];
                    window[(output_position as usize) % WINDOW_SIZE] = value;
                    bit_output_stream.write_byte(value)?;
                    output_position += 1;
                }
            }
        }
        Ok(())
    }
}
