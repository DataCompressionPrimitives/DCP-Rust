use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Context-Adaptive Binary Arithmetic Coding (CABAC) style codec for byte arrays.
///
/// Each byte is binarized as eight bits MSB-first. Every bit uses an adaptive binary context
/// indexed by its bit position within the byte and the previously coded bit.
pub struct CabacCodec;

impl CabacCodec {
    const CONTEXT_COUNT: usize = 16;
    const RESCALE_THRESHOLD: i32 = 1 << 15;

    pub fn new() -> Self {
        Self
    }
}

impl Default for CabacCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct BinaryModel {
    zero_counts: [i32; CabacCodec::CONTEXT_COUNT],
    one_counts: [i32; CabacCodec::CONTEXT_COUNT],
}

impl BinaryModel {
    fn new() -> Self {
        Self {
            zero_counts: [1; CabacCodec::CONTEXT_COUNT],
            one_counts: [1; CabacCodec::CONTEXT_COUNT],
        }
    }

    fn zero_count(&self, context: usize) -> i64 {
        i64::from(self.zero_counts[context])
    }

    fn total_count(&self, context: usize) -> i64 {
        i64::from(self.zero_counts[context]) + i64::from(self.one_counts[context])
    }

    fn update(&mut self, context: usize, bit: i32) {
        if bit == 0 {
            self.zero_counts[context] += 1;
        } else {
            self.one_counts[context] += 1;
        }
        if self.zero_counts[context] + self.one_counts[context] >= CabacCodec::RESCALE_THRESHOLD {
            self.zero_counts[context] = (self.zero_counts[context] + 1) >> 1;
            self.one_counts[context] = (self.one_counts[context] + 1) >> 1;
        }
    }
}

impl BitStreamCodec<Option<i64>> for CabacCodec {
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
                    "CABAC length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let mut model = BinaryModel::new();
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let input_byte = i32::from(bit_input_stream.read_byte()?);
                let mut previous_bit: i32 = 0;
                for bit_index in (0..=7i32).rev() {
                    let bit = (input_byte >> bit_index) & 1;
                    let context = ((bit_index << 1) | previous_bit) as usize;
                    let zero_count = model.zero_count(context);
                    let total = model.total_count(context);
                    if bit == 0 {
                        encoder.encode(0, zero_count, total)?;
                    } else {
                        encoder.encode(zero_count, total, total)?;
                    }
                    model.update(context, bit);
                    previous_bit = bit;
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
                    "CABAC length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let mut model = BinaryModel::new();
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut byte_index: i64 = 0;
        while byte_index < hint {
            let mut previous_bit: i32 = 0;
            let mut value: i32 = 0;
            for bit_index in (0..=7i32).rev() {
                let context = ((bit_index << 1) | previous_bit) as usize;
                let zero_count = model.zero_count(context);
                let total = model.total_count(context);
                let symbol_value = decoder.value(total)?;
                let bit: i32;
                if symbol_value < zero_count {
                    bit = 0;
                    decoder.update(0, zero_count, total)?;
                } else {
                    bit = 1;
                    decoder.update(zero_count, total, total)?;
                }
                model.update(context, bit);
                previous_bit = bit;
                value = (value << 1) | bit;
            }
            bit_output_stream.write_byte(value as u8)?;
            byte_index += 1;
        }
        Ok(())
    }
}
