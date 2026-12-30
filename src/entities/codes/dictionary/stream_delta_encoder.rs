use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Streaming byte delta encoder/decoder using modulo-256 differences.
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamDeltaEncoder;

impl StreamDeltaEncoder {
    pub fn new() -> Self {
        Self
    }
}

impl BitStreamCodec<Option<i64>> for StreamDeltaEncoder {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Stream delta")?;
        let mut previous: i32 = 0;
        for _ in 0..length {
            let current = bit_input_stream.read_byte()? as i32 & 0xFF;
            bit_output_stream.write_byte(((current - previous) & 0xFF) as u8)?;
            previous = current;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Stream delta")?;
        let mut previous: i32 = 0;
        for _ in 0..length {
            previous = (previous + (bit_input_stream.read_byte()? as i32 & 0xFF)) & 0xFF;
            bit_output_stream.write_byte(previous as u8)?;
        }
        Ok(())
    }
}
