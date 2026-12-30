use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::constants::BITS_IN_AN_INT;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Bloom filter membership quantizer with serde of its bit table.
pub struct BloomFilterQuantizer {
    bit_count: usize,
    hash_count: usize,
    bits: Vec<u8>,
}

impl BloomFilterQuantizer {
    pub fn new(bit_count: i32, hash_count: i32) -> Result<Self> {
        if bit_count < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Bit count must be positive: {bit_count}"
            )));
        }
        if hash_count < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Hash count must be positive: {hash_count}"
            )));
        }
        let bit_count = bit_count as usize;
        Ok(Self {
            bit_count,
            hash_count: hash_count as usize,
            bits: vec![0; (bit_count + 7) / 8],
        })
    }

    pub fn add(&mut self, value: i64) {
        for hash_iter in 0..self.hash_count {
            let position = self.position(value, hash_iter);
            self.bits[position >> 3] |= 1u8 << (position & 7);
        }
    }

    pub fn might_contain(&self, value: i64) -> bool {
        for hash_iter in 0..self.hash_count {
            let position = self.position(value, hash_iter);
            if (self.bits[position >> 3] & (1u8 << (position & 7))) == 0 {
                return false;
            }
        }
        true
    }

    fn position(&self, value: i64, hash_iter: usize) -> usize {
        let mut mixed = value
            .wrapping_add((hash_iter as i64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15u64 as i64));
        mixed ^= (mixed as u64 >> 33) as i64;
        mixed = mixed.wrapping_mul(0xFF51_AFD7_ED55_8CCDu64 as i64);
        mixed ^= (mixed as u64 >> 33) as i64;
        ((mixed as u64) % (self.bit_count as u64)) as usize
    }

    pub fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(
            bit_output_stream,
            self.bit_count as i64,
            BITS_IN_AN_INT,
        )?;
        BitStreamCodecSupport::write_unsigned(
            bit_output_stream,
            self.hash_count as i64,
            BITS_IN_AN_INT,
        )?;
        for bit_index in 0..self.bit_count {
            let bit_value = (self.bits[bit_index >> 3] & (1u8 << (bit_index & 7))) != 0;
            bit_output_stream.write_bit(crate::entities::bit::Bit::value_of(bit_value))?;
        }
        Ok(())
    }

    pub fn read_from(bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let bit_count_long =
            BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_AN_INT)?;
        let hash_count_long =
            BitStreamCodecSupport::read_unsigned(bit_input_stream, BITS_IN_AN_INT)?;
        if bit_count_long <= 0 || bit_count_long > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Invalid Bloom filter bit count: {bit_count_long}"
            )));
        }
        if hash_count_long <= 0 || hash_count_long > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Invalid Bloom filter hash count: {hash_count_long}"
            )));
        }
        let bit_count = bit_count_long as i32;
        let hash_count = hash_count_long as i32;
        let mut decoded = Self::new(bit_count, hash_count)?;
        for bit_index in 0..decoded.bit_count {
            if bit_input_stream.read_bit()?.value() {
                decoded.bits[bit_index >> 3] |= 1u8 << (bit_index & 7);
            }
        }
        Ok(decoded)
    }

    pub fn bits(&self) -> Vec<u8> {
        self.bits.clone()
    }
}
