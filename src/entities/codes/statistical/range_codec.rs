use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::entropy::AdaptiveFrequencyModel;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Adaptive order-0 range codec for byte arrays.
///
/// Uses a 32-bit range coder with byte renormalization and an adapting frequency model shared
/// with the encoder and decoder.
pub struct RangeCodec;

impl RangeCodec {
    const TOP: i64 = 1i64 << 24;
    const BOT: i64 = 1i64 << 16;
    const MASK: i64 = 0xFFFF_FFFF;

    pub fn new() -> Self {
        Self
    }
}

impl Default for RangeCodec {
    fn default() -> Self {
        Self::new()
    }
}

fn validated_hint(hint: Option<i64>) -> Result<i64> {
    match hint {
        Some(value) if value >= 0 => Ok(value),
        _ => Err(DcpError::invalid_argument(
            "Range length hint must be non-negative.",
        )),
    }
}

impl BitStreamCodec<Option<i64>> for RangeCodec {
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
        let mut low: i64 = 0;
        let mut range: i64 = Self::MASK;
        let mut index: i64 = 0;
        while index < hint {
            let symbol = bit_input_stream.read_byte()? as usize;
            let symbol_low = model.cumulative(symbol)?;
            let symbol_high = symbol_low + i64::from(model.frequency(symbol)?);
            range /= model.total();
            low = (low + symbol_low * range) & Self::MASK;
            range = (range * (symbol_high - symbol_low)) & Self::MASK;
            loop {
                let shifted_range = (low + range) & Self::MASK;
                let top_bits = (low ^ shifted_range) & Self::MASK;
                if top_bits < Self::TOP {
                    // Normalize.
                } else if range < Self::BOT {
                    range = (-low) & (Self::BOT - 1);
                } else {
                    break;
                }
                bit_output_stream.write_byte(((low as u64 >> 24) & 0xFF) as u8)?;
                range = (range << 8) & Self::MASK;
                low = (low << 8) & Self::MASK;
            }
            model.update(symbol)?;
            index += 1;
        }
        for _ in 0..4 {
            bit_output_stream.write_byte(((low as u64 >> 24) & 0xFF) as u8)?;
            low = (low << 8) & Self::MASK;
        }
        for _ in 0..4 {
            bit_output_stream.write_byte(0)?;
        }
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
        let mut code: i64 = 0;
        for _ in 0..4 {
            code = ((code << 8) | i64::from(bit_input_stream.read_byte()?)) & Self::MASK;
        }
        let mut low: i64 = 0;
        let mut range: i64 = Self::MASK;
        let mut index: i64 = 0;
        while index < hint {
            range /= model.total();
            let offset = (code - low) & Self::MASK;
            let value = offset / range;
            let symbol = model.symbol_for_value(value)?;
            let symbol_low = model.cumulative(symbol)?;
            let symbol_high = symbol_low + i64::from(model.frequency(symbol)?);
            low = (low + symbol_low * range) & Self::MASK;
            range = (range * (symbol_high - symbol_low)) & Self::MASK;
            loop {
                let shifted_range = (low + range) & Self::MASK;
                let top_bits = (low ^ shifted_range) & Self::MASK;
                if top_bits < Self::TOP {
                    // Normalize.
                } else if range < Self::BOT {
                    range = (-low) & (Self::BOT - 1);
                } else {
                    break;
                }
                code = ((code << 8) | i64::from(bit_input_stream.read_byte()?)) & Self::MASK;
                range = (range << 8) & Self::MASK;
                low = (low << 8) & Self::MASK;
            }
            bit_output_stream.write_byte(symbol as u8)?;
            model.update(symbol)?;
            index += 1;
        }
        Ok(())
    }
}
