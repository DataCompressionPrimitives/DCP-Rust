use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::primitives::EliasGammaInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Prefix-free variable-length codec for byte strings using varicode-style concatenated prefix
/// codes.
#[derive(Clone, Copy, Debug, Default)]
pub struct VaricodeCodec;

impl VaricodeCodec {
    pub fn new() -> Self {
        Self
    }
}

impl BitStreamCodec<Option<i64>> for VaricodeCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Varicode")?;
        for _ in 0..length {
            let value = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)?;
            EliasGammaInteger::new(value)?.write_to(bit_output_stream)?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "Varicode")?;
        for _ in 0..length {
            let value = EliasGammaInteger::default()
                .read_from(bit_input_stream)?
                .value();
            if !(0..=255).contains(&value) {
                return Err(DcpError::invalid_argument(format!(
                    "Varicode symbol out of range: {value}"
                )));
            }
            BitStreamCodecSupport::write_unsigned(bit_output_stream, value, 8)?;
        }
        Ok(())
    }
}
