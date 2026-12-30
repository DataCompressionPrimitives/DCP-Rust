use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

const MAXIMUM_RUN_LENGTH: i64 = 65535;

/// Run-length encoding codec for byte arrays.
///
/// The encoded form is a sequence of triples: one byte symbol followed by a big-endian 16-bit run
/// length (1..65535). Runs longer than 65535 are split into multiple triples.
#[derive(Clone, Copy, Debug, Default)]
pub struct RunLengthCodec;

impl RunLengthCodec {
    pub fn new() -> Self {
        Self
    }

    fn emit_run(output: &mut dyn BitOutputStream, symbol: i32, run_length: i64) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, symbol as i64, 8)?;
        BitStreamCodecSupport::write_unsigned(output, run_length, 16)
    }
}

impl BitStreamCodec<Option<i64>> for RunLengthCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Run-length")?;
        let mut remaining = length as i64;
        if remaining == 0 {
            return Ok(());
        }
        let mut current_symbol = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
        let mut run_length: i64 = 1;
        remaining -= 1;
        while remaining > 0 {
            let next_symbol = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
            remaining -= 1;
            if next_symbol == current_symbol && run_length < MAXIMUM_RUN_LENGTH {
                run_length += 1;
            } else {
                Self::emit_run(bit_output_stream, current_symbol, run_length)?;
                current_symbol = next_symbol;
                run_length = 1;
            }
        }
        Self::emit_run(bit_output_stream, current_symbol, run_length)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Run-length")?;
        let hint_length = length as i64;
        let mut produced: i64 = 0;
        while produced < hint_length {
            let symbol = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)?;
            let run_length = BitStreamCodecSupport::read_unsigned(bit_input_stream, 16)?;
            if run_length < 1 {
                return Err(crate::DcpError::invalid_argument(
                    "Run length zero is invalid.",
                ));
            }
            if produced + run_length > hint_length {
                return Err(crate::DcpError::invalid_argument(
                    "Run length exceeds hinted output size.",
                ));
            }
            for _ in 0..run_length {
                bit_output_stream.write_byte(symbol as u8)?;
            }
            produced += run_length;
        }
        Ok(())
    }
}
