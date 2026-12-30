use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::constants::SYMBOL_COUNT;
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Fixed-order N-gram (order-N Markov context) codec for byte streams.
///
/// Each context of up to `order` preceding bytes maintains smoothed symbol counts (count + 1 for
/// every symbol 0..255). Symbols are arithmetic coded and the decoder needs only the hint of how
/// many bytes to decode.
pub struct NgramCodec {
    order: i32,
}

impl NgramCodec {
    const MAXIMUM_ORDER: i32 = 6;
    const DEFAULT_ORDER: i32 = 4;
    const RESCALE_THRESHOLD: i32 = 1 << 14;

    pub fn new() -> Self {
        Self {
            order: Self::DEFAULT_ORDER,
        }
    }

    pub fn with_order(order: i32) -> Result<Self> {
        if !(1..=Self::MAXIMUM_ORDER).contains(&order) {
            return Err(DcpError::invalid_argument(format!(
                "N-gram order must be in range 1-6. Order: {order}"
            )));
        }
        Ok(Self { order })
    }

    pub fn new_with_order(order: i32) -> Result<Self> {
        Self::with_order(order)
    }

    pub fn order(&self) -> i32 {
        self.order
    }

    fn context_key(history: i64, history_length: i32, order: i32) -> i64 {
        let bounded_length = order.min(history_length);
        if bounded_length == 0 {
            return 0;
        }
        let mask = (1i64 << (bounded_length * 8)) - 1;
        (i64::from(bounded_length) << 56) | (history & mask)
    }
}

impl Default for NgramCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct Context {
    counts: [i32; SYMBOL_COUNT],
    total: i32,
}

impl Context {
    fn new() -> Self {
        Self {
            counts: [0; SYMBOL_COUNT],
            total: 0,
        }
    }

    fn increment(&mut self, symbol: usize) {
        self.counts[symbol] += 1;
        self.total += 1;
        if self.total >= NgramCodec::RESCALE_THRESHOLD {
            self.total = 0;
            for index in 0..SYMBOL_COUNT {
                self.counts[index] = (self.counts[index] + 1) >> 1;
                self.total += self.counts[index];
            }
        }
    }
}

impl BitStreamCodec<Option<i64>> for NgramCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "N-gram length hint must be non-negative.",
                ))
            }
        };
        UnsignedInteger::new(i64::from(self.order), 8)?.write_to(bit_output_stream)?;
        let mut contexts: HashMap<i64, Context> = HashMap::new();
        let history_mask = (1i64 << (Self::MAXIMUM_ORDER * 8)) - 1;
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let symbol = usize::from(bit_input_stream.read_byte()?);
                let key = Self::context_key(history, history_length, self.order);
                let context = contexts.entry(key).or_insert_with(Context::new);
                let total_weight = i64::from(context.total) + SYMBOL_COUNT as i64;
                let mut cumulative: i64 = 0;
                for candidate in 0..symbol {
                    cumulative += i64::from(context.counts[candidate]) + 1;
                }
                let weight = i64::from(context.counts[symbol]) + 1;
                encoder.encode(cumulative, cumulative + weight, total_weight)?;
                context.increment(symbol);
                history = ((history << 8) | symbol as i64) & history_mask;
                if history_length < Self::MAXIMUM_ORDER {
                    history_length += 1;
                }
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
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "N-gram length hint must be non-negative.",
                ))
            }
        };
        let decoded_order = UnsignedInteger::with_size(8)?
            .read_from(bit_input_stream)?
            .value() as i32;
        if !(1..=Self::MAXIMUM_ORDER).contains(&decoded_order) {
            return Err(DcpError::invalid_argument(format!(
                "N-gram order out of range. Order: {decoded_order}"
            )));
        }
        let mut contexts: HashMap<i64, Context> = HashMap::new();
        let history_mask = (1i64 << (Self::MAXIMUM_ORDER * 8)) - 1;
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut index: i64 = 0;
        while index < hint {
            let key = Self::context_key(history, history_length, decoded_order);
            let context = contexts.entry(key).or_insert_with(Context::new);
            let total_weight = i64::from(context.total) + SYMBOL_COUNT as i64;
            let value = decoder.value(total_weight)?;
            let mut cumulative: i64 = 0;
            let mut symbol = -1i32;
            for candidate in 0..SYMBOL_COUNT {
                let weight = i64::from(context.counts[candidate]) + 1;
                if value < cumulative + weight {
                    symbol = candidate as i32;
                    decoder.update(cumulative, cumulative + weight, total_weight)?;
                    break;
                }
                cumulative += weight;
            }
            if symbol < 0 {
                return Err(DcpError::invalid_argument(
                    "N-gram decoded symbol out of range.",
                ));
            }
            let symbol_index = symbol as usize;
            context.increment(symbol_index);
            bit_output_stream.write_byte(symbol as u8)?;
            history = ((history << 8) | i64::from(symbol)) & history_mask;
            if history_length < Self::MAXIMUM_ORDER {
                history_length += 1;
            }
            index += 1;
        }
        Ok(())
    }
}
