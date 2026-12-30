use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Dynamic Markov Compression (DMC) codec for byte arrays.
///
/// An adaptive finite-state bit model is cloned when a state becomes sufficiently frequent, and
/// bits are arithmetic coded using the state's zero/one counts.
pub struct DmcCodec;

impl DmcCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for DmcCodec {
    fn default() -> Self {
        Self::new()
    }
}

const CLONE_THRESHOLD: i32 = 1 << 9;
const MAXIMUM_STATES: i32 = 1 << 16;

struct State {
    zero_count: i32,
    one_count: i32,
    next_zero: i32,
    next_one: i32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            zero_count: 1,
            one_count: 1,
            next_zero: 0,
            next_one: 0,
        }
    }
}

struct Model {
    states: Vec<State>,
    current_state: i32,
    total_states: i32,
    #[allow(dead_code)]
    last_bit: i32,
}

impl Model {
    fn new() -> Self {
        Self {
            states: vec![State::default()],
            current_state: 0,
            total_states: 1,
            last_bit: 0,
        }
    }

    fn current(&self) -> &State {
        &self.states[self.current_state as usize]
    }

    fn after_bit(&mut self, bit: i32) {
        let previous_state = self.current_state;
        if bit == 0 {
            self.states[previous_state as usize].zero_count += 1;
        } else {
            self.states[previous_state as usize].one_count += 1;
        }
        let next_state_index = if bit == 0 {
            self.states[previous_state as usize].next_zero
        } else {
            self.states[previous_state as usize].next_one
        };
        self.current_state = next_state_index;
        let next_index = self.current_state as usize;
        let next_zero = self.states[next_index].zero_count;
        let next_one = self.states[next_index].one_count;
        if next_zero + next_one >= CLONE_THRESHOLD {
            if self.total_states < MAXIMUM_STATES {
                let clone_zero = 1.max(next_zero / 2);
                let clone_one = 1.max(next_one / 2);
                let clone_next_zero = self.states[next_index].next_zero;
                let clone_next_one = self.states[next_index].next_one;
                let remaining_zero = 1.max(next_zero - clone_zero);
                let remaining_one = 1.max(next_one - clone_one);
                self.states[next_index].zero_count = remaining_zero;
                self.states[next_index].one_count = remaining_one;
                self.states.push(State {
                    zero_count: clone_zero,
                    one_count: clone_one,
                    next_zero: clone_next_zero,
                    next_one: clone_next_one,
                });
                let clone_index = (self.states.len() - 1) as i32;
                self.total_states += 1;
                if bit == 0 {
                    self.states[previous_state as usize].next_zero = clone_index;
                } else {
                    self.states[previous_state as usize].next_one = clone_index;
                }
                self.current_state = clone_index;
            } else {
                self.states[next_index].zero_count = (next_zero + 1) >> 1;
                self.states[next_index].one_count = (next_one + 1) >> 1;
            }
        }
        self.last_bit = bit;
    }
}

impl BitStreamCodec<Option<i64>> for DmcCodec {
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
                    "DMC length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let mut model = Model::new();
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let input_byte = i32::from(bit_input_stream.read_byte()?);
                for bit_index in (0..=7i32).rev() {
                    let bit = (input_byte >> bit_index) & 1;
                    let (zero_count, total) = {
                        let state = model.current();
                        (
                            i64::from(state.zero_count),
                            i64::from(state.zero_count) + i64::from(state.one_count),
                        )
                    };
                    if bit == 0 {
                        encoder.encode(0, zero_count, total)?;
                    } else {
                        encoder.encode(zero_count, total, total)?;
                    }
                    model.after_bit(bit);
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
                    "DMC length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let mut model = Model::new();
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut byte_index: i64 = 0;
        while byte_index < hint {
            let mut value: i32 = 0;
            for _bit_index in (0..=7i32).rev() {
                let (zero_count, total) = {
                    let state = model.current();
                    (
                        i64::from(state.zero_count),
                        i64::from(state.zero_count) + i64::from(state.one_count),
                    )
                };
                let symbol_value = decoder.value(total)?;
                let bit: i32;
                if symbol_value < zero_count {
                    bit = 0;
                    decoder.update(0, zero_count, total)?;
                } else {
                    bit = 1;
                    decoder.update(zero_count, total, total)?;
                }
                model.after_bit(bit);
                value = (value << 1) | bit;
            }
            bit_output_stream.write_byte(value as u8)?;
            byte_index += 1;
        }
        Ok(())
    }
}
