use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::{AdaptiveFrequencyModel, ArithmeticCodingEngine};
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Adaptive order-0 arithmetic codec for byte arrays.
///
/// Uses a 32-bit interval coder and a synchronously adapting frequency model initialized with
/// count 1 for every byte value. Encoded data stores the original length followed by arithmetic
/// coded bits and zero padding for decoder look-ahead.
pub struct ArithmeticCodec;

impl ArithmeticCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ArithmeticCodec {
    fn default() -> Self {
        Self::new()
    }
}

fn validated_hint(hint: Option<i64>) -> Result<i64> {
    match hint {
        Some(value) if value >= 0 => Ok(value),
        _ => Err(DcpError::invalid_argument(
            "Arithmetic length hint must be non-negative.",
        )),
    }
}

impl BitStreamCodec<Option<i64>> for ArithmeticCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = validated_hint(hint)?;
        if hint == 0 {
            return Ok(());
        }
        let mut model = AdaptiveFrequencyModel::new();
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let symbol = bit_input_stream.read_byte()? as usize;
                let symbol_low = model.cumulative(symbol)?;
                let symbol_high = symbol_low + i64::from(model.frequency(symbol)?);
                encoder.encode(symbol_low, symbol_high, model.total())?;
                model.update(symbol)?;
                index += 1;
            }
            encoder.finish()?;
        }
        UnsignedInteger::new(0, 32)?.write_to(bit_output_stream)?;
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = validated_hint(hint)?;
        if hint == 0 {
            return Ok(());
        }
        let mut model = AdaptiveFrequencyModel::new();
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut index: i64 = 0;
        while index < hint {
            let value = decoder.value(model.total())?;
            let symbol = model.symbol_for_value(value)?;
            let symbol_low = model.cumulative(symbol)?;
            let symbol_high = symbol_low + i64::from(model.frequency(symbol)?);
            decoder.update(symbol_low, symbol_high, model.total())?;
            model.update(symbol)?;
            bit_output_stream.write_byte(symbol as u8)?;
            index += 1;
        }
        Ok(())
    }
}
