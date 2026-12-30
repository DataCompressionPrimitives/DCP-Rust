use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::constants::BITS_IN_A_BYTE;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAGIC0: u8 = 0x28;
const MAGIC1: u8 = 0xB5;
const MAGIC2: u8 = 0x2F;
const MAGIC3: u8 = 0xFD;

const FRAME_HEADER_FCS_FLAG: i32 = 2;
const FRAME_HEADER_SINGLE_SEGMENT: i32 = 1;
const FRAME_HEADER_FCS_BYTES: usize = 4;
const MAXIMUM_FRAME_CONTENT_SIZE: i64 = 0xFFFF_FFFF;
const FRAME_HEADER_DESCRIPTOR: i32 =
    (FRAME_HEADER_FCS_FLAG << 6) | (FRAME_HEADER_SINGLE_SEGMENT << 5);
const FRAME_CONTENT_SIZE_TWO_BYTE_OFFSET: i64 = 256;

const BLOCK_HEADER_BYTES: usize = 3;
const BLOCK_LAST_FLAG_BITS: i32 = 1;
const BLOCK_TYPE_BITS: i32 = 2;
const BLOCK_TYPE_MASK: i32 = (1 << BLOCK_TYPE_BITS) - 1;
const BLOCK_SIZE_SHIFT: i32 = BLOCK_LAST_FLAG_BITS + BLOCK_TYPE_BITS;
const BLOCK_SIZE_BITS: i32 = (BLOCK_HEADER_BYTES * BITS_IN_A_BYTE) as i32 - BLOCK_SIZE_SHIFT;
const BLOCK_SIZE_MASK: i32 = (1 << BLOCK_SIZE_BITS) - 1;

const MAXIMUM_BLOCK_SIZE: i32 = 128 * 1024;
const ENCODE_BLOCK_SIZE: usize = (MAXIMUM_BLOCK_SIZE / 2) as usize;
const BLOCK_TYPE_RAW: i32 = 0;
const BLOCK_TYPE_RLE: i32 = 1;

/// Zstandard frame codec using the valid raw and RLE block subset.
///
/// Encodes and decodes standard frame headers and raw/RLE blocks directly over the supplied bit
/// streams without buffering the complete payload.
#[derive(Clone, Copy, Debug, Default)]
pub struct ZstandardCodec;

impl ZstandardCodec {
    pub fn new() -> Self {
        Self
    }

    fn write_block_header(
        output: &mut dyn BitOutputStream,
        last_block: bool,
        block_type: i32,
        block_size: i32,
    ) -> Result<()> {
        let header = (if last_block { 1 } else { 0 })
            | (block_type << BLOCK_LAST_FLAG_BITS)
            | (block_size << BLOCK_SIZE_SHIFT);
        output.write_byte((header & 0xFF) as u8)?;
        output.write_byte(((header >> 8) & 0xFF) as u8)?;
        output.write_byte(((header >> 16) & 0xFF) as u8)
    }
}

impl BitStreamCodec<Option<i64>> for ZstandardCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint_value = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "Zstandard length hint must be non-negative.",
                ))
            }
        };
        if hint_value > MAXIMUM_FRAME_CONTENT_SIZE {
            return Err(DcpError::invalid_argument(format!(
                "Zstandard content size out of range: {hint_value}"
            )));
        }
        bit_output_stream.write_byte(MAGIC0)?;
        bit_output_stream.write_byte(MAGIC1)?;
        bit_output_stream.write_byte(MAGIC2)?;
        bit_output_stream.write_byte(MAGIC3)?;
        bit_output_stream.write_byte(FRAME_HEADER_DESCRIPTOR as u8)?;
        BitStreamCodecSupport::write_little_endian(
            bit_output_stream,
            hint_value,
            FRAME_HEADER_FCS_BYTES,
        )?;
        if hint_value == 0 {
            return Self::write_block_header(bit_output_stream, true, BLOCK_TYPE_RAW, 0);
        }
        let mut chunk = vec![0u8; ENCODE_BLOCK_SIZE];
        let mut remaining = hint_value;
        while remaining > 0 {
            let chunk_size = (ENCODE_BLOCK_SIZE as i64).min(remaining) as usize;
            bit_input_stream.read_bytes(&mut chunk[..chunk_size])?;
            let last_block = chunk_size as i64 >= remaining;
            let first_byte = chunk[0];
            let mut uniform = true;
            for index in 1..chunk_size {
                if chunk[index] != first_byte {
                    uniform = false;
                    break;
                }
            }
            if uniform {
                Self::write_block_header(
                    bit_output_stream,
                    last_block,
                    BLOCK_TYPE_RLE,
                    chunk_size as i32,
                )?;
                bit_output_stream.write_byte(first_byte)?;
            } else {
                Self::write_block_header(
                    bit_output_stream,
                    last_block,
                    BLOCK_TYPE_RAW,
                    chunk_size as i32,
                )?;
                bit_output_stream.write_bytes(&chunk[..chunk_size])?;
            }
            remaining -= chunk_size as i64;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        if bit_input_stream.read_byte()? != MAGIC0
            || bit_input_stream.read_byte()? != MAGIC1
            || bit_input_stream.read_byte()? != MAGIC2
            || bit_input_stream.read_byte()? != MAGIC3
        {
            return Err(DcpError::invalid_argument(
                "Invalid Zstandard magic number.",
            ));
        }
        let descriptor = bit_input_stream.read_byte()? as i32;
        if descriptor & 0x08 != 0 {
            return Err(DcpError::invalid_argument(
                "Reserved Zstandard frame header bit is set.",
            ));
        }
        let fcs_flag = (descriptor >> 6) & 3;
        let single_segment = (descriptor >> 5) & 1 != 0;
        if (descriptor >> 2) & 1 != 0 {
            return Err(DcpError::invalid_argument(
                "Zstandard content checksum is not supported.",
            ));
        }
        let dictionary_flag = descriptor & 3;
        if !single_segment {
            bit_input_stream.read_byte()?;
        }
        let dictionary_bytes = match dictionary_flag {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        for _ in 0..dictionary_bytes {
            bit_input_stream.read_byte()?;
        }
        let fcs_bytes = match fcs_flag {
            0 => {
                if single_segment {
                    1
                } else {
                    0
                }
            }
            1 => 2,
            2 => 4,
            _ => 8,
        };
        let mut expected_length: i64 = -1;
        if fcs_bytes > 0 {
            expected_length =
                BitStreamCodecSupport::read_little_endian(bit_input_stream, fcs_bytes)?;
            if fcs_bytes == 2 {
                expected_length += FRAME_CONTENT_SIZE_TWO_BYTE_OFFSET;
            }
            if expected_length < 0 || expected_length > MAXIMUM_FRAME_CONTENT_SIZE {
                return Err(DcpError::invalid_argument(format!(
                    "Zstandard content size out of range: {expected_length}"
                )));
            }
        }
        let mut copy_buffer = vec![0u8; 8192];
        let mut rle_buffer = vec![0u8; 8192];
        let mut decoded_bytes: i64 = 0;
        let mut last_block = false;
        while !last_block {
            let block_header = (bit_input_stream.read_byte()? as i32)
                | ((bit_input_stream.read_byte()? as i32) << 8)
                | ((bit_input_stream.read_byte()? as i32) << 16);
            last_block = block_header & 1 != 0;
            let block_type = (block_header >> BLOCK_LAST_FLAG_BITS) & BLOCK_TYPE_MASK;
            let block_size = (block_header >> BLOCK_SIZE_SHIFT) & BLOCK_SIZE_MASK;
            if block_size > MAXIMUM_BLOCK_SIZE {
                return Err(DcpError::invalid_argument(format!(
                    "Zstandard block size exceeds maximum: {block_size}"
                )));
            }
            if block_type == BLOCK_TYPE_RAW {
                let mut remaining = block_size;
                while remaining > 0 {
                    let chunk_size = (copy_buffer.len() as i32).min(remaining) as usize;
                    bit_input_stream.read_bytes(&mut copy_buffer[..chunk_size])?;
                    bit_output_stream.write_bytes(&copy_buffer[..chunk_size])?;
                    remaining -= chunk_size as i32;
                    decoded_bytes += chunk_size as i64;
                }
            } else if block_type == BLOCK_TYPE_RLE {
                let value = bit_input_stream.read_byte()?;
                let fill_size = rle_buffer.len().min(block_size as usize);
                for index in 0..fill_size {
                    rle_buffer[index] = value;
                }
                let mut remaining = block_size;
                while remaining > 0 {
                    let chunk_size = fill_size.min(remaining as usize);
                    bit_output_stream.write_bytes(&rle_buffer[..chunk_size])?;
                    remaining -= chunk_size as i32;
                    decoded_bytes += chunk_size as i64;
                }
            } else if block_type == 2 {
                return Err(DcpError::invalid_argument(
                    "Compressed Zstandard blocks are not supported by this codec subset.",
                ));
            } else {
                return Err(DcpError::invalid_argument("Reserved Zstandard block type."));
            }
            if decoded_bytes > MAXIMUM_FRAME_CONTENT_SIZE {
                return Err(DcpError::invalid_argument("Zstandard output too large."));
            }
        }
        if expected_length >= 0 && decoded_bytes != expected_length {
            return Err(DcpError::invalid_argument(format!(
                "Zstandard content size mismatch. Expected: {expected_length} Actual: {decoded_bytes}"
            )));
        }
        if let Some(hint_value) = hint {
            if hint_value != decoded_bytes {
                return Err(DcpError::invalid_argument(format!(
                    "Zstandard length hint mismatch. Expected: {hint_value} Actual: {decoded_bytes}"
                )));
            }
        }
        Ok(())
    }
}
