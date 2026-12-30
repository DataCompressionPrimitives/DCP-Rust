use crate::entities::bit::Bit;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shared 32-bit arithmetic coding engine for multi-symbol and binary codecs.
#[allow(non_snake_case)]
pub mod ArithmeticCodingEngine {
    use super::*;

    pub const MASK: i64 = (1i64 << 32) - 1;
    pub const HALF: i64 = 1i64 << 31;
    pub const QUARTER: i64 = 1i64 << 30;
    pub const THREE_QUARTERS: i64 = QUARTER * 3;

    pub struct Encoder<'a> {
        bit_output_stream: &'a mut dyn BitOutputStream,
        low: i64,
        high: i64,
        pending_bits: i32,
    }

    impl<'a> Encoder<'a> {
        pub fn new(bit_output_stream: &'a mut dyn BitOutputStream) -> Self {
            Self {
                bit_output_stream,
                low: 0,
                high: MASK,
                pending_bits: 0,
            }
        }

        pub fn encode(&mut self, symbol_low: i64, symbol_high: i64, total: i64) -> Result<()> {
            if total <= 0 {
                return Err(DcpError::invalid_argument("Total must be positive."));
            }
            let range = self.high - self.low + 1;
            let new_low = self
                .low
                .wrapping_add(range.wrapping_mul(symbol_low) / total);
            let new_high = self
                .low
                .wrapping_add(range.wrapping_mul(symbol_high) / total)
                .wrapping_sub(1);
            self.low = new_low;
            self.high = new_high;
            loop {
                if self.high < HALF {
                    self.output_bit(false)?;
                    self.output_pending_bits(true)?;
                } else if self.low >= HALF {
                    self.output_bit(true)?;
                    self.output_pending_bits(false)?;
                    self.low -= HALF;
                    self.high -= HALF;
                } else if self.low >= QUARTER && self.high < THREE_QUARTERS {
                    self.pending_bits += 1;
                    self.low -= QUARTER;
                    self.high -= QUARTER;
                } else {
                    break;
                }
                self.low = (self.low << 1) & MASK;
                self.high = ((self.high << 1) | 1) & MASK;
            }
            Ok(())
        }

        pub fn finish(&mut self) -> Result<()> {
            self.pending_bits += 1;
            if self.low < QUARTER {
                self.output_bit(false)?;
                self.output_pending_bits(true)?;
            } else {
                self.output_bit(true)?;
                self.output_pending_bits(false)?;
            }
            Ok(())
        }

        fn output_pending_bits(&mut self, bit_value: bool) -> Result<()> {
            for _ in 0..self.pending_bits {
                self.output_bit(bit_value)?;
            }
            self.pending_bits = 0;
            Ok(())
        }

        fn output_bit(&mut self, bit_value: bool) -> Result<()> {
            self.bit_output_stream
                .write_bit(if bit_value { Bit::TRUE } else { Bit::FALSE })
        }
    }

    pub struct Decoder<'a> {
        bit_input_stream: &'a mut dyn BitInputStream,
        low: i64,
        high: i64,
        code: i64,
    }

    impl<'a> Decoder<'a> {
        pub fn new(bit_input_stream: &'a mut dyn BitInputStream) -> Result<Self> {
            let mut code = 0i64;
            for _ in 0..32 {
                code = ((code << 1) | bit_input_stream.read_bit()?.int_value()) & MASK;
            }
            Ok(Self {
                bit_input_stream,
                low: 0,
                high: MASK,
                code,
            })
        }

        pub fn value(&self, total: i64) -> Result<i64> {
            if total <= 0 {
                return Err(DcpError::invalid_argument("Total must be positive."));
            }
            let range = self.high - self.low + 1;
            Ok((self
                .code
                .wrapping_sub(self.low)
                .wrapping_add(1)
                .wrapping_mul(total)
                .wrapping_sub(1))
                / range)
        }

        pub fn update(&mut self, symbol_low: i64, symbol_high: i64, total: i64) -> Result<()> {
            if total <= 0 {
                return Err(DcpError::invalid_argument("Total must be positive."));
            }
            let range = self.high - self.low + 1;
            let new_low = self
                .low
                .wrapping_add(range.wrapping_mul(symbol_low) / total);
            let new_high = self
                .low
                .wrapping_add(range.wrapping_mul(symbol_high) / total)
                .wrapping_sub(1);
            self.low = new_low;
            self.high = new_high;
            loop {
                if self.high < HALF {
                    // No offset adjustment needed.
                } else if self.low >= HALF {
                    self.low -= HALF;
                    self.high -= HALF;
                    self.code -= HALF;
                } else if self.low >= QUARTER && self.high < THREE_QUARTERS {
                    self.low -= QUARTER;
                    self.high -= QUARTER;
                    self.code -= QUARTER;
                } else {
                    break;
                }
                self.low = (self.low << 1) & MASK;
                self.high = ((self.high << 1) | 1) & MASK;
                self.code =
                    ((self.code << 1) | self.bit_input_stream.read_bit()?.int_value()) & MASK;
            }
            Ok(())
        }
    }
}
