use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::codes::dictionary::lz77_match_finder::Lz77MatchFinder;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const WINDOW_SIZE: usize = 1 << 16;
const WINDOW_MASK: i64 = WINDOW_SIZE as i64 - 1;

/// Snappy block-format codec for byte streams.
///
/// The encoder buffers its hinted input to find matches and writes Snappy literal/copy elements
/// directly. The decoder uses a fixed 64 KiB history window and writes decoded bytes as they are
/// reconstructed.
#[derive(Clone, Copy, Debug, Default)]
pub struct SnappyCodec;

impl SnappyCodec {
    pub fn new() -> Self {
        Self
    }

    fn emit_literal(
        output: &mut dyn BitOutputStream,
        input: &[u8],
        start: usize,
        length: usize,
    ) -> Result<()> {
        if length == 0 {
            return Ok(());
        }
        let length_minus_one = length - 1;
        if length_minus_one < 60 {
            output.write_byte((length_minus_one << 2) as u8)?;
        } else {
            let length_bytes = if length_minus_one <= 0xFF {
                1
            } else if length_minus_one <= 0xFFFF {
                2
            } else if length_minus_one <= 0xFF_FFFF {
                3
            } else {
                4
            };
            output.write_byte(((59 + length_bytes) << 2) as u8)?;
            for byte_iter in 0..length_bytes {
                output.write_byte(((length_minus_one >> (8 * byte_iter)) & 0xFF) as u8)?;
            }
        }
        output.write_bytes(&input[start..start + length])
    }

    fn emit_copy(output: &mut dyn BitOutputStream, offset: i32, mut length: i32) -> Result<()> {
        while length > 0 {
            let chunk_length = length.min(64);
            output.write_byte((((chunk_length - 1) << 2) | 2) as u8)?;
            output.write_byte((offset & 0xFF) as u8)?;
            output.write_byte(((offset >> 8) & 0xFF) as u8)?;
            length -= chunk_length;
        }
        Ok(())
    }

    fn write_varint(output: &mut dyn BitOutputStream, value: u32) -> Result<()> {
        let mut value = value;
        while value & !0x7F != 0 {
            output.write_byte(((value & 0x7F) | 0x80) as u8)?;
            value >>= 7;
        }
        output.write_byte(value as u8)
    }

    fn read_varint(input: &mut dyn BitInputStream) -> Result<i64> {
        let mut value: i64 = 0;
        let mut shift: i32 = 0;
        loop {
            let current_byte = input.read_byte()? as i64 & 0xFF;
            value |= (current_byte & 0x7F) << shift;
            if current_byte & 0x80 == 0 {
                return Ok(value);
            }
            shift += 7;
            if shift > 35 {
                return Err(DcpError::invalid_argument("Snappy varint too long."));
            }
        }
    }
}

impl BufferingBitStreamCodec for SnappyCodec {}

impl BitStreamCodec<Option<i64>> for SnappyCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Snappy")?;
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        Self::write_varint(bit_output_stream, input.len() as u32)?;
        if input.is_empty() {
            return Ok(());
        }
        let mut finder = Lz77MatchFinder::with_default_chain_limit(&input, 65535, 4, 256)?;
        let mut position = 0usize;
        let mut literal_start = 0usize;
        while position < input.len() {
            let found = finder.find_longest_match(position as i32)?;
            finder.insert(position as i32)?;
            if found.found() {
                Self::emit_literal(
                    bit_output_stream,
                    &input,
                    literal_start,
                    position - literal_start,
                )?;
                Self::emit_copy(bit_output_stream, found.distance, found.length)?;
                for offset in 1..found.length as usize {
                    finder.insert((position + offset) as i32)?;
                }
                position += found.length as usize;
                literal_start = position;
            } else {
                position += 1;
            }
        }
        Self::emit_literal(
            bit_output_stream,
            &input,
            literal_start,
            input.len() - literal_start,
        )
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        _hint: Option<i64>,
    ) -> Result<()> {
        let uncompressed_length = Self::read_varint(bit_input_stream)?;
        if uncompressed_length < 0 || uncompressed_length > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Snappy length out of range. Length: {uncompressed_length}"
            )));
        }
        if uncompressed_length == 0 {
            return Ok(());
        }
        let mut window = vec![0u8; WINDOW_SIZE];
        let mut output_position: i64 = 0;
        while output_position < uncompressed_length {
            let tag = bit_input_stream.read_byte()? as i32 & 0xFF;
            let tag_type = tag & 3;
            if tag_type == 0 {
                let code = tag >> 2;
                let literal_length: i64;
                if code < 60 {
                    literal_length = code as i64 + 1;
                } else {
                    let length_bytes = code - 59;
                    let mut value: i64 = 0;
                    for byte_iter in 0..length_bytes {
                        value |= (bit_input_stream.read_byte()? as i64 & 0xFF) << (8 * byte_iter);
                    }
                    literal_length = value + 1;
                }
                if literal_length < 0 || literal_length > uncompressed_length - output_position {
                    return Err(DcpError::invalid_argument(
                        "Snappy literal length out of range.",
                    ));
                }
                for _ in 0..literal_length {
                    let value = bit_input_stream.read_byte()?;
                    bit_output_stream.write_byte(value)?;
                    let index = (output_position & WINDOW_MASK) as usize;
                    window[index] = value;
                    output_position += 1;
                }
            } else {
                let length: i64;
                let offset: i64;
                if tag_type == 1 {
                    length = 4 + ((tag >> 2) & 0x7) as i64;
                    offset = (((tag >> 5) & 0x7) as i64) << 8
                        | (bit_input_stream.read_byte()? as i64 & 0xFF);
                } else if tag_type == 2 {
                    length = 1 + (tag >> 2) as i64;
                    let low = bit_input_stream.read_byte()? as i64 & 0xFF;
                    let high = bit_input_stream.read_byte()? as i64 & 0xFF;
                    offset = low | (high << 8);
                } else {
                    length = 1 + (tag >> 2) as i64;
                    offset = BitStreamCodecSupport::read_little_endian(bit_input_stream, 4)?;
                }
                if offset < 1 || offset > output_position || offset > WINDOW_SIZE as i64 {
                    return Err(DcpError::invalid_argument(format!(
                        "Snappy copy offset invalid. Offset: {offset} Position: {output_position}"
                    )));
                }
                if length > uncompressed_length - output_position {
                    return Err(DcpError::invalid_argument(
                        "Snappy copy length exceeds output length.",
                    ));
                }
                for _ in 0..length {
                    let read_index = ((output_position - offset) & WINDOW_MASK) as usize;
                    let value = window[read_index];
                    bit_output_stream.write_byte(value)?;
                    let write_index = (output_position & WINDOW_MASK) as usize;
                    window[write_index] = value;
                    output_position += 1;
                }
            }
        }
        Ok(())
    }
}
