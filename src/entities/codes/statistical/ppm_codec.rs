use std::collections::HashMap;

use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::constants::{BITS_IN_AN_INT, BITS_IN_A_BYTE, SYMBOL_COUNT};
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Prediction by Partial Matching (PPM) codec for byte streams.
///
/// Uses contexts up to order 5 with escape method C and a uniform order -1 model. The streaming
/// decoder needs only the hint of how many bytes to decode.
pub struct PpmCodec;

impl PpmCodec {
    const MAXIMUM_ORDER: i32 = 5;
    const RESCALE_THRESHOLD: i32 = 1 << 14;
    const HISTORY_MASK: i64 = (1i64 << (Self::MAXIMUM_ORDER * BITS_IN_A_BYTE as i32)) - 1;

    pub fn new() -> Self {
        Self
    }

    fn context_key(history: i64, order: i32) -> i64 {
        if order == 0 {
            return 0;
        }
        let mask = (1i64 << (order * 8)) - 1;
        (i64::from(order) << 56) | (history & mask)
    }

    fn update_contexts(
        contexts: &mut HashMap<i64, Context>,
        history: i64,
        history_length: i32,
        symbol: i32,
    ) {
        for order in 0..=Self::MAXIMUM_ORDER.min(history_length) {
            let key = Self::context_key(history, order);
            contexts
                .entry(key)
                .or_insert_with(Context::new)
                .increment(symbol as usize);
        }
    }
}

impl Default for PpmCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct Context {
    counts: [i32; SYMBOL_COUNT],
    total: i32,
    distinct: i32,
}

impl Context {
    fn new() -> Self {
        Self {
            counts: [0; SYMBOL_COUNT],
            total: 0,
            distinct: 0,
        }
    }

    fn increment(&mut self, symbol: usize) {
        if self.counts[symbol] == 0 {
            self.distinct += 1;
        }
        self.counts[symbol] += 1;
        self.total += 1;
        if self.total >= PpmCodec::RESCALE_THRESHOLD {
            self.total = 0;
            self.distinct = 0;
            for index in 0..SYMBOL_COUNT {
                if self.counts[index] > 0 {
                    self.counts[index] = (self.counts[index] + 1) >> 1;
                    self.total += self.counts[index];
                    self.distinct += 1;
                }
            }
        }
    }
}

impl BitStreamCodec<Option<i64>> for PpmCodec {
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
                    "PPM length hint must be non-negative.",
                ))
            }
        };
        let mut contexts: HashMap<i64, Context> = HashMap::new();
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let symbol = i32::from(bit_input_stream.read_byte()?);
                let mut found = false;
                let starting_order = Self::MAXIMUM_ORDER.min(history_length);
                let mut order = starting_order;
                while order >= 0 {
                    let key = Self::context_key(history, order);
                    if let Some(context) = contexts.get(&key) {
                        let escape_weight = i64::from(context.distinct);
                        let total_weight = i64::from(context.total) + escape_weight;
                        let symbol_count = i64::from(context.counts[symbol as usize]);
                        if symbol_count > 0 {
                            let mut cumulative: i64 = 0;
                            for candidate in 0..symbol {
                                cumulative += i64::from(context.counts[candidate as usize]);
                            }
                            encoder.encode(cumulative, cumulative + symbol_count, total_weight)?;
                            found = true;
                            break;
                        } else {
                            encoder.encode(i64::from(context.total), total_weight, total_weight)?;
                        }
                    }
                    order -= 1;
                }
                if !found {
                    encoder.encode(
                        i64::from(symbol),
                        i64::from(symbol) + 1,
                        SYMBOL_COUNT as i64,
                    )?;
                }
                Self::update_contexts(&mut contexts, history, history_length, symbol);
                history = ((history << 8) | i64::from(symbol)) & Self::HISTORY_MASK;
                if history_length < Self::MAXIMUM_ORDER {
                    history_length += 1;
                }
                index += 1;
            }
            encoder.finish()?;
        }
        UnsignedInteger::new(0, BITS_IN_AN_INT as usize)?.write_to(bit_output_stream)?;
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
                    "PPM length hint must be non-negative.",
                ))
            }
        };
        let mut contexts: HashMap<i64, Context> = HashMap::new();
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut history: i64 = 0;
        let mut history_length: i32 = 0;
        let mut index: i64 = 0;
        while index < hint {
            let mut symbol: i32 = -1;
            let starting_order = Self::MAXIMUM_ORDER.min(history_length);
            let mut order = starting_order;
            while order >= 0 {
                let key = Self::context_key(history, order);
                if let Some(context) = contexts.get(&key) {
                    let escape_weight = i64::from(context.distinct);
                    let total_weight = i64::from(context.total) + escape_weight;
                    let value = decoder.value(total_weight)?;
                    if value < i64::from(context.total) {
                        let mut cumulative: i64 = 0;
                        for candidate in 0..SYMBOL_COUNT {
                            let next = cumulative + i64::from(context.counts[candidate]);
                            if value < next {
                                symbol = candidate as i32;
                                decoder.update(cumulative, next, total_weight)?;
                                break;
                            }
                            cumulative = next;
                        }
                        if symbol < 0 {
                            return Err(DcpError::invalid_argument("PPM context decoding failed."));
                        }
                        break;
                    } else {
                        decoder.update(i64::from(context.total), total_weight, total_weight)?;
                    }
                }
                order -= 1;
            }
            if symbol < 0 {
                let value = decoder.value(SYMBOL_COUNT as i64)?;
                if !(0..SYMBOL_COUNT as i64).contains(&value) {
                    return Err(DcpError::invalid_argument(
                        "PPM order -1 value out of range.",
                    ));
                }
                symbol = value as i32;
                decoder.update(
                    i64::from(symbol),
                    i64::from(symbol) + 1,
                    SYMBOL_COUNT as i64,
                )?;
            }
            bit_output_stream.write_byte(symbol as u8)?;
            Self::update_contexts(&mut contexts, history, history_length, symbol);
            history = ((history << 8) | i64::from(symbol)) & Self::HISTORY_MASK;
            if history_length < Self::MAXIMUM_ORDER {
                history_length += 1;
            }
            index += 1;
        }
        Ok(())
    }
}
