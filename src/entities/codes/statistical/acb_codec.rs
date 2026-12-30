use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::primitives::{UnaryInteger, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Associative context coder (ACB style) for byte arrays.
///
/// For each position the previous four bytes form a context. Each context stores a move-to-front
/// list of following symbols. A hit codes the list index with a unary code; a miss codes an escape
/// bit plus the literal byte.
pub struct AcbCodec;

impl AcbCodec {
    const CONTEXT_ORDER: i32 = 4;
    const CONTEXT_MASK: i64 = 0xFFFF_FFFF;

    pub fn new() -> Self {
        Self
    }

    fn context_key(history: i64, history_length: i32) -> i64 {
        let bounded_length = i64::from(Self::CONTEXT_ORDER.min(history_length));
        (bounded_length << 32) | (history & Self::CONTEXT_MASK)
    }
}

impl Default for AcbCodec {
    fn default() -> Self {
        Self::new()
    }
}

fn validated_hint(hint: Option<i64>) -> Result<i64> {
    match hint {
        Some(value) if value >= 0 => Ok(value),
        _ => Err(DcpError::invalid_argument(
            "ACB length hint must be non-negative.",
        )),
    }
}

impl BitStreamCodec<Option<i64>> for AcbCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = validated_hint(hint)?;
        let mut contexts: HashMap<i64, Vec<i32>> = HashMap::new();
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        let mut index: i64 = 0;
        while index < hint {
            let symbol = i32::from(bit_input_stream.read_byte()?);
            let key = Self::context_key(history, history_length);
            let position = contexts
                .get(&key)
                .and_then(|predictions| {
                    predictions
                        .iter()
                        .position(|&candidate| candidate == symbol)
                })
                .map(|position| position as i64)
                .unwrap_or(-1);
            if position >= 0 {
                bit_output_stream.write_bit(Bit::TRUE)?;
                UnaryInteger::new(position)?.write_to(bit_output_stream)?;
                let predictions = contexts.get_mut(&key).expect("context exists");
                predictions.remove(position as usize);
                predictions.insert(0, symbol);
            } else {
                bit_output_stream.write_bit(Bit::FALSE)?;
                UnsignedInteger::new(i64::from(symbol), 8)?.write_to(bit_output_stream)?;
                let predictions = contexts.entry(key).or_insert_with(Vec::new);
                if !predictions.contains(&symbol) {
                    predictions.insert(0, symbol);
                }
            }
            history = ((history << 8) | i64::from(symbol)) & Self::CONTEXT_MASK;
            history_length += 1;
            index += 1;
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
        let mut contexts: HashMap<i64, Vec<i32>> = HashMap::new();
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        let mut index: i64 = 0;
        while index < hint {
            let key = Self::context_key(history, history_length);
            let symbol: i32;
            if bit_input_stream.read_bit()?.value() {
                let predictions = match contexts.get_mut(&key) {
                    Some(predictions) if !predictions.is_empty() => predictions,
                    _ => {
                        return Err(DcpError::invalid_argument(
                            "ACB hit in empty prediction list.",
                        ))
                    }
                };
                let position_long = UnaryInteger::default().read_from(bit_input_stream)?.value();
                if position_long < 0 || position_long as usize >= predictions.len() {
                    return Err(DcpError::invalid_argument(format!(
                        "ACB index out of range. Index: {position_long}"
                    )));
                }
                let position = position_long as usize;
                symbol = predictions.remove(position);
                predictions.insert(0, symbol);
            } else {
                symbol = UnsignedInteger::with_size(8)?
                    .read_from(bit_input_stream)?
                    .value() as i32;
                let predictions = contexts.entry(key).or_insert_with(Vec::new);
                if !predictions.contains(&symbol) {
                    predictions.insert(0, symbol);
                }
            }
            bit_output_stream.write_byte(symbol as u8)?;
            history = ((history << 8) | i64::from(symbol)) & Self::CONTEXT_MASK;
            history_length += 1;
            index += 1;
        }
        Ok(())
    }
}
