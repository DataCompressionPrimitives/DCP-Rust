use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::entities::constants::{BITS_IN_AN_INT, BITS_IN_A_BYTE};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::Mix64Util;
use crate::{DcpError, Result};

const DEGREE_ONE_THRESHOLD: f64 = 0.20;
const DEGREE_TWO_THRESHOLD: f64 = 0.50;
const DEGREE_THREE_THRESHOLD: f64 = 0.75;
const MAXIMUM_RANDOM_DEGREE: usize = 8;
const DEGREE_ONE: i32 = 1;
const DEGREE_TWO: i32 = 2;
const DEGREE_THREE: i32 = 3;
const DEGREE_FOUR: i32 = 4;
const SEED_MASK: u64 = 0x7FFF_FFFF;
const SEED_SHIFT: u32 = 33;
const SEED_MIX_MASK: u32 = 0xFFFF_FFFF;

/// Systematic LT-style XOR fountain code with a Raptor-like systematic prefix.
pub struct XorFountainCodec;

/// A single fountain symbol: its seed and XOR payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    seed: i32,
    data: Vec<u8>,
}

impl Symbol {
    pub fn new(seed: i32, data: impl Into<Vec<u8>>) -> Result<Self> {
        Ok(Self {
            seed,
            data: data.into(),
        })
    }

    pub fn seed(&self) -> i32 {
        self.seed
    }

    pub fn data(&self) -> Vec<u8> {
        self.data.clone()
    }

    pub fn data_ref(&self) -> &[u8] {
        &self.data
    }
}

/// Incremental Gaussian-elimination fountain decoder.
pub struct Decoder {
    block_count: usize,
    block_size: usize,
    pivot_present: Vec<bool>,
    pivot_coefficients: Vec<Vec<bool>>,
    pivot_data: Vec<Vec<u8>>,
    rank: usize,
}

impl Decoder {
    pub fn new(block_count: usize, block_size: usize) -> Result<Self> {
        if block_count == 0 {
            return Err(DcpError::invalid_argument("Block count must be positive."));
        }
        if block_size == 0 {
            return Err(DcpError::invalid_argument("Block size must be positive."));
        }
        Ok(Self {
            block_count,
            block_size,
            pivot_present: vec![false; block_count],
            pivot_coefficients: vec![vec![false; block_count]; block_count],
            pivot_data: vec![vec![0u8; block_size]; block_count],
            rank: 0,
        })
    }

    pub fn block_count(&self) -> usize {
        self.block_count
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn rank(&self) -> usize {
        self.rank
    }

    pub fn is_complete(&self) -> bool {
        self.rank == self.block_count
    }

    pub fn add_symbol(&mut self, symbol: &Symbol) -> Result<bool> {
        let mut data = symbol.data.clone();
        if data.len() != self.block_size {
            return Err(DcpError::invalid_argument(
                "Symbol size does not match block size.",
            ));
        }
        let mut coefficients = XorFountainCodec::subset_for_symbol(self.block_count, symbol.seed)?;
        let mut column = next_set_bit(&coefficients, 0);
        while let Some(column_index) = column {
            if !self.pivot_present[column_index] {
                self.pivot_coefficients[column_index] = coefficients;
                self.pivot_data[column_index] = data;
                self.pivot_present[column_index] = true;
                self.rank += 1;
                return Ok(true);
            }
            xor_bools(&mut coefficients, &self.pivot_coefficients[column_index]);
            xor_bytes(&mut data, &self.pivot_data[column_index]);
            column = next_set_bit(&coefficients, column_index + 1);
        }
        if !is_zero(&data) {
            return Err(DcpError::invalid_argument("Inconsistent fountain symbols."));
        }
        Ok(false)
    }

    /// Reconstructs source blocks recoverable so far; unrecoverable positions are `None`.
    pub fn decode_partial(&self) -> Vec<Option<Vec<u8>>> {
        let mut blocks: Vec<Option<Vec<u8>>> = vec![None; self.block_count];
        for column in (0..self.block_count).rev() {
            if !self.pivot_present[column] {
                continue;
            }
            let mut data = self.pivot_data[column].clone();
            let mut solvable = true;
            for other in (column + 1)..self.block_count {
                if self.pivot_coefficients[column][other] {
                    match &blocks[other] {
                        Some(other_data) => xor_bytes(&mut data, other_data),
                        None => {
                            solvable = false;
                            break;
                        }
                    }
                }
            }
            if solvable {
                blocks[column] = Some(data);
            }
        }
        blocks
    }

    pub fn decode(&self) -> Result<Vec<Vec<u8>>> {
        if !self.is_complete() {
            return Err(DcpError::invalid_state(
                "Not enough independent fountain symbols.",
            ));
        }
        let blocks = self.decode_partial();
        let mut result = Vec::with_capacity(self.block_count);
        for block in blocks {
            match block {
                Some(data) => result.push(data),
                None => {
                    return Err(DcpError::invalid_state(
                        "Not enough independent fountain symbols.",
                    ))
                }
            }
        }
        Ok(result)
    }

    pub fn decode_with_length(&self, original_length: usize) -> Result<Vec<u8>> {
        if original_length > self.block_count * self.block_size {
            return Err(DcpError::invalid_argument(
                "Original length is out of range.",
            ));
        }
        let blocks = self.decode()?;
        let mut joined = Vec::with_capacity(self.block_count * self.block_size);
        for block in blocks {
            joined.extend_from_slice(&block);
        }
        joined.truncate(original_length);
        Ok(joined)
    }
}

/// Immutable hint for [`StreamCodec`]; parameters are validated at construction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hint {
    block_size: usize,
    original_length: usize,
    symbol_count: usize,
    seed: i64,
    block_count: usize,
}

impl Hint {
    pub fn new(
        block_size: usize,
        original_length: usize,
        symbol_count: usize,
        seed: i64,
    ) -> Result<Self> {
        if block_size == 0 {
            return Err(DcpError::invalid_argument("Block size must be positive."));
        }
        if original_length == 0 {
            return Err(DcpError::invalid_argument(
                "Original length must be positive.",
            ));
        }
        let blocks = compute_block_count(original_length, block_size);
        if symbol_count < blocks {
            return Err(DcpError::invalid_argument(
                "Need at least one symbol per source block.",
            ));
        }
        Ok(Self {
            block_size,
            original_length,
            symbol_count,
            seed,
            block_count: blocks,
        })
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn original_length(&self) -> usize {
        self.original_length
    }

    pub fn symbol_count(&self) -> usize {
        self.symbol_count
    }

    pub fn seed(&self) -> i64 {
        self.seed
    }

    pub fn block_count(&self) -> usize {
        self.block_count
    }
}

/// Streaming adapter for fountain symbols parameterized by an immutable [`Hint`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamCodec;

impl StreamCodec {
    const MAGIC: &'static [u8] = b"DCPFOUNT";
    const VERSION: i64 = 1;

    pub fn new() -> Self {
        Self
    }
}

impl BitStreamCodec<Hint> for StreamCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Hint,
    ) -> Result<()> {
        let data = BitStreamCodecSupport::read_bytes(bit_input_stream, hint.original_length)?;
        let symbols =
            XorFountainCodec::encode(&data, hint.block_size, hint.symbol_count, hint.seed)?;
        bit_output_stream.write_bytes(Self::MAGIC)?;
        BitStreamCodecSupport::write_unsigned(bit_output_stream, Self::VERSION, BITS_IN_A_BYTE)?;
        for symbol in &symbols {
            BitStreamCodecSupport::write_unsigned(
                bit_output_stream,
                symbol.seed as i64,
                BITS_IN_AN_INT,
            )?;
            bit_output_stream.write_bytes(&symbol.data)?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Hint,
    ) -> Result<()> {
        let mut magic = vec![0u8; Self::MAGIC.len()];
        bit_input_stream.read_bytes(&mut magic)?;
        if magic.as_slice() != Self::MAGIC {
            return Err(DcpError::invalid_argument("Invalid fountain stream magic."));
        }
        let version =
            BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_A_BYTE)? as i32;
        if version != Self::VERSION as i32 {
            return Err(DcpError::invalid_argument(format!(
                "Unsupported fountain stream version: {version}"
            )));
        }
        let mut decoder = Decoder::new(hint.block_count, hint.block_size)?;
        for _ in 0..hint.symbol_count {
            let seed =
                BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_AN_INT)? as i32;
            let payload = BitStreamCodecSupport::read_bytes(bit_input_stream, hint.block_size)?;
            decoder.add_symbol(&Symbol {
                seed,
                data: payload,
            })?;
        }
        let decoded = decoder.decode_with_length(hint.original_length)?;
        bit_output_stream.write_bytes(&decoded)?;
        Ok(())
    }
}

impl XorFountainCodec {
    pub fn encode(
        data: &[u8],
        block_size: usize,
        symbol_count: usize,
        seed: i64,
    ) -> Result<Vec<Symbol>> {
        if data.is_empty() {
            return Err(DcpError::invalid_argument(
                "Data must not be null or empty.",
            ));
        }
        if block_size == 0 {
            return Err(DcpError::invalid_argument("Block size must be positive."));
        }
        let block_count = compute_block_count(data.len(), block_size);
        if block_count > i32::MAX as usize {
            return Err(DcpError::invalid_argument("Block count is too large."));
        }
        if symbol_count < block_count {
            return Err(DcpError::invalid_argument(
                "Need at least one symbol per source block.",
            ));
        }
        let mut blocks = vec![vec![0u8; block_size]; block_count];
        for block in 0..block_count {
            let offset = block * block_size;
            let length = block_size.min(data.len().saturating_sub(offset));
            blocks[block][..length].copy_from_slice(&data[offset..offset + length]);
        }
        let mut symbols = Vec::with_capacity(symbol_count);
        for index in 0..symbol_count {
            let symbol_seed = if index < block_count {
                index as i32
            } else {
                random_seed(block_count, seed, index)?
            };
            let coefficients = Self::subset_for_symbol(block_count, symbol_seed)?;
            let mut payload = vec![0u8; block_size];
            for block in 0..block_count {
                if coefficients[block] {
                    xor_bytes(&mut payload, &blocks[block]);
                }
            }
            symbols.push(Symbol {
                seed: symbol_seed,
                data: payload,
            });
        }
        Ok(symbols)
    }

    pub fn subset_for_symbol(block_count: usize, symbol_seed: i32) -> Result<Vec<bool>> {
        if block_count == 0 {
            return Err(DcpError::invalid_argument("Block count must be positive."));
        }
        if block_count > i32::MAX as usize {
            return Err(DcpError::invalid_argument("Block count is too large."));
        }
        if symbol_seed >= 0 && (symbol_seed as usize) < block_count {
            let mut systematic = vec![false; block_count];
            systematic[symbol_seed as usize] = true;
            return Ok(systematic);
        }
        let seed_bits = (symbol_seed as i64) & (SEED_MIX_MASK as i64);
        let mut state = Mix64Util::mix(seed_bits ^ Mix64Util::GAMMA);
        let mut indices: Vec<usize> = (0..block_count).collect();
        let selector = Mix64Util::unit_double(state);
        state = Mix64Util::mix(state.wrapping_add(1));
        let mut degree: i32;
        if selector < DEGREE_ONE_THRESHOLD {
            degree = DEGREE_ONE;
        } else if selector < DEGREE_TWO_THRESHOLD {
            degree = DEGREE_TWO;
        } else if selector < DEGREE_THREE_THRESHOLD {
            degree = DEGREE_THREE;
        } else {
            let maximum = block_count.min(MAXIMUM_RANDOM_DEGREE) as i32;
            let extra = if maximum > DEGREE_FOUR {
                Mix64Util::bounded_int(state, maximum - DEGREE_THREE)?
            } else {
                0
            };
            degree = DEGREE_FOUR + extra;
        }
        degree = degree.max(DEGREE_ONE).min(block_count as i32);
        for selected in 0..degree as usize {
            let remaining = block_count - selected;
            let mix_state = Mix64Util::mix(state.wrapping_add(selected as i64).wrapping_add(1));
            let swap = selected + Mix64Util::bounded_int(mix_state, remaining as i32)? as usize;
            indices.swap(selected, swap);
        }
        let mut result = vec![false; block_count];
        for &index in indices.iter().take(degree as usize) {
            result[index] = true;
        }
        Ok(result)
    }
}

fn compute_block_count(original_length: usize, block_size: usize) -> usize {
    (((original_length as u128) + (block_size as u128) - 1) / (block_size as u128)) as usize
}

fn random_seed(block_count: usize, seed: i64, index: usize) -> Result<i32> {
    let mixed = Mix64Util::mix(seed.wrapping_add((index as i64).wrapping_mul(Mix64Util::GAMMA)));
    let candidate = (((mixed as u64) >> SEED_SHIFT) & SEED_MASK) as i32;
    let range = (i32::MAX as i64) - (block_count as i64);
    if range <= 0 {
        return Ok(std::cmp::max(block_count as i32, candidate));
    }
    let adjusted = (block_count as i64) + ((candidate as i64) % range);
    Ok(adjusted as i32)
}

fn next_set_bit(coefficients: &[bool], start: usize) -> Option<usize> {
    (start..coefficients.len()).find(|&column| coefficients[column])
}

fn xor_bools(target: &mut [bool], source: &[bool]) {
    for (target_value, &source_value) in target.iter_mut().zip(source.iter()) {
        *target_value ^= source_value;
    }
}

fn xor_bytes(target: &mut [u8], source: &[u8]) {
    for (target_value, &source_value) in target.iter_mut().zip(source.iter()) {
        *target_value ^= source_value;
    }
}

fn is_zero(data: &[u8]) -> bool {
    data.iter().all(|&value| value == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    #[test]
    fn partial_decode_before_full_rank() {
        let data = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let symbols = XorFountainCodec::encode(&data, 4, 4, 7).unwrap();
        let mut decoder = Decoder::new(3, 4).unwrap();
        assert!(decoder.add_symbol(&symbols[0]).unwrap());
        assert!(decoder.add_symbol(&symbols[1]).unwrap());
        let partial = decoder.decode_partial();
        assert_eq!(partial.len(), 3);
        assert_eq!(partial[0].as_deref(), Some(symbols[0].data().as_slice()));
        assert_eq!(partial[1].as_deref(), Some(symbols[1].data().as_slice()));
        assert!(partial[2].is_none());
        assert!(decoder.add_symbol(&symbols[2]).unwrap());
        let complete = decoder.decode_partial();
        assert!(complete.iter().all(|block| block.is_some()));
        assert_eq!(decoder.decode_with_length(data.len()).unwrap(), data);
    }

    #[test]
    fn stream_codec_with_hint() {
        let mut data = vec![0u8; 1500];
        for (index, byte) in data.iter_mut().enumerate() {
            *byte = ((index * 31 + 7) & 0xFF) as u8;
        }
        let block_size = 64usize;
        let hint = Hint::new(block_size, data.len(), 25 * 5, 12345).unwrap();
        let codec = StreamCodec::new();
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&data);
        codec.encode_to(&mut output, &mut input, hint).unwrap();
        let encoded = output.into_bytes().unwrap();
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&encoded);
        codec.decode_from(&mut input, &mut output, hint).unwrap();
        assert_eq!(output.into_bytes().unwrap(), data);

        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&bad_magic);
        assert!(codec.decode_from(&mut input, &mut output, hint).is_err());

        let mut bad_version = encoded.clone();
        bad_version[8] = 2;
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&bad_version);
        assert!(codec.decode_from(&mut input, &mut output, hint).is_err());

        assert!(Hint::new(0, data.len(), 10, 1).is_err());
        assert!(Hint::new(block_size, 0, 10, 1).is_err());
        assert!(Hint::new(block_size, data.len(), 23, 1).is_err());
    }

    #[test]
    fn systematic_and_lt_decode() {
        let mut data = vec![0u8; 1000];
        for (index, byte) in data.iter_mut().enumerate() {
            *byte = ((index * 31 + 7) & 0xFF) as u8;
        }
        let block_size = 64usize;
        let block_count = (data.len() + block_size - 1) / block_size;
        let symbols = XorFountainCodec::encode(&data, block_size, block_count * 5, 12345).unwrap();
        assert_eq!(symbols.len(), block_count * 5);
        let mut systematic = Decoder::new(block_count, block_size).unwrap();
        for symbol in symbols.iter().take(block_count) {
            assert!(systematic.add_symbol(symbol).unwrap());
        }
        assert!(systematic.is_complete());
        assert_eq!(systematic.rank(), block_count);
        assert_eq!(systematic.decode_with_length(data.len()).unwrap(), data);
        let mut lt = Decoder::new(block_count, block_size).unwrap();
        for symbol in symbols.iter().skip(block_count) {
            lt.add_symbol(symbol).unwrap();
        }
        assert!(lt.is_complete());
        assert_eq!(lt.decode_with_length(data.len()).unwrap(), data);
        assert!(
            XorFountainCodec::subset_for_symbol(3, 1)
                .unwrap()
                .iter()
                .filter(|&&selected| selected)
                .count()
                >= 1
        );
        assert_eq!(
            XorFountainCodec::subset_for_symbol(3, 1).unwrap(),
            vec![false, true, false]
        );
        assert!(XorFountainCodec::subset_for_symbol(0, 1).is_err());
    }

    #[test]
    fn duplicate_and_conflicting_symbols() {
        let data = [1u8, 2, 3, 4, 5];
        let symbols = XorFountainCodec::encode(&data, 4, 4, 7).unwrap();
        let mut decoder = Decoder::new(2, 4).unwrap();
        assert!(decoder.add_symbol(&symbols[0]).unwrap());
        let rank = decoder.rank();
        assert!(!decoder.add_symbol(&symbols[0]).unwrap());
        assert_eq!(decoder.rank(), rank);

        assert!(XorFountainCodec::encode(&[], 8, 2, 1).is_err());
        assert!(XorFountainCodec::encode(&data, 0, 2, 1).is_err());
        assert!(Decoder::new(0, 4).is_err());
        assert!(Decoder::new(1, 0).is_err());
        let incomplete = Decoder::new(2, 4).unwrap();
        assert!(incomplete.decode().is_err());
        let mut incomplete = incomplete;
        assert!(incomplete
            .add_symbol(&Symbol::new(0, vec![0u8; 3]).unwrap())
            .is_err());
        assert!(Decoder::new(1, 2).unwrap().decode_with_length(3).is_err());
        let mut conflicting = Decoder::new(1, 2).unwrap();
        assert!(conflicting
            .add_symbol(&Symbol::new(0, vec![1, 2]).unwrap())
            .unwrap());
        assert!(conflicting
            .add_symbol(&Symbol::new(5, vec![3, 4]).unwrap())
            .is_err());
    }
}
