use std::rc::Rc;

use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const SCALE_BITS: u32 = 12;
const TOTAL: i64 = 1 << SCALE_BITS;

/// Caller-supplied token probability model.
pub trait TokenDistribution {
    /// Returns the unnormalized probability of `token` at sequence `position`.
    ///
    /// Values must be finite and non-negative; all-zero distributions are rejected.
    fn probability(&self, position: i64, token: i32) -> f64;
}

/// Immutable token coding hint.
#[derive(Clone)]
pub struct Hint {
    token_count: i64,
    alphabet_size: i32,
    distribution: Rc<dyn TokenDistribution>,
}

impl Hint {
    pub fn new<T: TokenDistribution + 'static>(
        token_count: i64,
        alphabet_size: i32,
        distribution: T,
    ) -> Result<Self> {
        Self::from_rc(token_count, alphabet_size, Some(Rc::new(distribution)))
    }

    pub fn from_rc(
        token_count: i64,
        alphabet_size: i32,
        distribution: Option<Rc<dyn TokenDistribution>>,
    ) -> Result<Self> {
        if token_count < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Token count must be non-negative: {token_count}"
            )));
        }
        if !(1..=256).contains(&alphabet_size) {
            return Err(DcpError::invalid_argument(format!(
                "Alphabet size must be in range 1-256: {alphabet_size}"
            )));
        }
        let distribution = match distribution {
            Some(distribution) => distribution,
            None => {
                return Err(DcpError::invalid_argument(
                    "Token distribution must not be null.",
                ))
            }
        };
        Ok(Self {
            token_count,
            alphabet_size,
            distribution,
        })
    }

    pub fn token_count(&self) -> i64 {
        self.token_count
    }

    pub fn alphabet_size(&self) -> i32 {
        self.alphabet_size
    }

    pub fn distribution(&self) -> &dyn TokenDistribution {
        self.distribution.as_ref()
    }
}

pub type TokenArithmeticHint = Hint;

/// Arithmetic token coder accepting caller-supplied per-position probability distributions.
///
/// The immutable hint supplies the number of tokens, alphabet size (at most 256 byte symbols) and
/// a stateless [`TokenDistribution`]. Distributions are normalized per position to a 4096-unit
/// frequency table with non-zero support for every positive-probability token.
pub struct TokenArithmeticCodec;

impl TokenArithmeticCodec {
    pub fn new() -> Self {
        Self
    }

    fn build_table(hint: &Hint, position: i64) -> Result<(Vec<i64>, Vec<i64>)> {
        let alphabet_size = hint.alphabet_size() as usize;
        let mut probabilities = vec![0.0f64; alphabet_size];
        let mut sum = 0.0f64;
        for token in 0..alphabet_size {
            let probability = hint.distribution().probability(position, token as i32);
            if !probability.is_finite() || probability < 0.0 {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid token probability at position {position} token {token}: {}",
                    format_java_double(probability)
                )));
            }
            probabilities[token] = probability;
            sum += probability;
        }
        if !(sum > 0.0) {
            return Err(DcpError::invalid_argument(
                "Token distribution has zero total mass.",
            ));
        }
        let mut frequencies = vec![0i64; alphabet_size];
        let mut total: i64 = 0;
        for token in 0..alphabet_size {
            if probabilities[token] > 0.0 {
                let raw = probabilities[token] / sum * TOTAL as f64;
                let rounded = raw.round() as i64;
                let frequency = 1.max(rounded);
                frequencies[token] = frequency;
                total = total.wrapping_add(frequency);
            }
        }
        while total > TOTAL {
            let mut largest = 0usize;
            for token in 1..alphabet_size {
                if frequencies[token] > frequencies[largest] {
                    largest = token;
                }
            }
            if frequencies[largest] <= 1 {
                return Err(DcpError::invalid_argument(
                    "Unable to normalize token distribution.",
                ));
            }
            frequencies[largest] -= 1;
            total -= 1;
        }
        while total < TOTAL {
            let mut largest = 0usize;
            for token in 1..alphabet_size {
                if frequencies[token] > frequencies[largest] {
                    largest = token;
                }
            }
            if frequencies[largest] == 0 {
                frequencies[largest] = 1;
            } else {
                frequencies[largest] += 1;
            }
            total += 1;
        }
        let mut cumulative = vec![0i64; alphabet_size];
        let mut running: i64 = 0;
        for token in 0..alphabet_size {
            cumulative[token] = running;
            running += frequencies[token];
        }
        Ok((cumulative, frequencies))
    }
}

impl Default for TokenArithmeticCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Hint> for TokenArithmeticCodec {
    fn encode_to(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Hint,
    ) -> Result<()> {
        if hint.token_count() == 0 {
            return Ok(());
        }
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *output);
            let mut position: i64 = 0;
            while position < hint.token_count() {
                let token = i32::from(input.read_byte()?);
                if token >= hint.alphabet_size() {
                    return Err(DcpError::invalid_argument(format!(
                        "Token {token} exceeds alphabet size {}",
                        hint.alphabet_size()
                    )));
                }
                let (cumulative, frequencies) = Self::build_table(&hint, position)?;
                let token_index = token as usize;
                if frequencies[token_index] == 0 {
                    return Err(DcpError::invalid_argument(format!(
                        "Token {token} has zero probability at position {position}"
                    )));
                }
                encoder.encode(
                    cumulative[token_index],
                    cumulative[token_index] + frequencies[token_index],
                    TOTAL,
                )?;
                position += 1;
            }
            encoder.finish()?;
        }
        UnsignedInteger::new(0, 32)?.write_to(output)?;
        Ok(())
    }

    fn decode_from(
        &self,
        input: &mut dyn BitInputStream,
        output: &mut dyn BitOutputStream,
        hint: Hint,
    ) -> Result<()> {
        if hint.token_count() == 0 {
            return Ok(());
        }
        let mut decoder = ArithmeticCodingEngine::Decoder::new(input)?;
        let mut position: i64 = 0;
        while position < hint.token_count() {
            let (cumulative, frequencies) = Self::build_table(&hint, position)?;
            let value = decoder.value(TOTAL)?;
            let alphabet_size = hint.alphabet_size() as usize;
            let mut token = 0usize;
            while token < alphabet_size - 1 && value >= cumulative[token] + frequencies[token] {
                token += 1;
            }
            if frequencies[token] == 0 {
                return Err(DcpError::invalid_argument(
                    "Token arithmetic table has no symbol for value.",
                ));
            }
            decoder.update(
                cumulative[token],
                cumulative[token] + frequencies[token],
                TOTAL,
            )?;
            output.write_byte(token as u8)?;
            position += 1;
        }
        Ok(())
    }
}

fn format_java_double(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value == f64::INFINITY {
        "Infinity".to_string()
    } else if value == f64::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        format!("{value}")
    }
}
