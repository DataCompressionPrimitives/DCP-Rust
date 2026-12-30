use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::{BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::constants::{BITS_IN_AN_INT, SYMBOL_COUNT};
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Burrows-Wheeler Transform (regular cyclic rotations) and inverse, with binary serialization.
pub struct BurrowsWheelerCodec;

/// Result of the forward Burrows-Wheeler transform.
pub struct BurrowsWheelerResult {
    pub last_column: Vec<u8>,
    pub primary_index: i32,
}

pub type BwtResult = BurrowsWheelerResult;

impl BurrowsWheelerCodec {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BurrowsWheelerCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for BurrowsWheelerCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "BWT")?;
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let result = Self::forward(&input)?;
        UnsignedInteger::new(i64::from(result.primary_index), BITS_IN_AN_INT)?
            .write_to(bit_output_stream)?;
        BitStreamCodecSupport::write_bytes(bit_output_stream, &result.last_column)?;
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "BWT")?;
        let primary_index = UnsignedInteger::with_size(BITS_IN_AN_INT)?
            .read_from(bit_input_stream)?
            .value();
        let last_column = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let decoded = Self::inverse(&last_column, primary_index as i32)?;
        BitStreamCodecSupport::write_bytes(bit_output_stream, &decoded)?;
        Ok(())
    }
}

impl BufferingBitStreamCodec for BurrowsWheelerCodec {}

impl BurrowsWheelerCodec {
    pub fn forward(input: &[u8]) -> Result<BurrowsWheelerResult> {
        let length = input.len();
        if length == 0 {
            return Ok(BurrowsWheelerResult {
                last_column: Vec::new(),
                primary_index: 0,
            });
        }
        let order = Self::sorted_rotation_starts(input);
        let mut last_column = vec![0u8; length];
        let mut primary_index: i32 = 0;
        for row in 0..length {
            let start = order[row];
            last_column[row] = input[(start + length - 1) % length];
            if start == 0 {
                primary_index = row as i32;
            }
        }
        Ok(BurrowsWheelerResult {
            last_column,
            primary_index,
        })
    }

    pub fn inverse(last_column: &[u8], primary_index: i32) -> Result<Vec<u8>> {
        let length = last_column.len();
        if length == 0 {
            return Ok(Vec::new());
        }
        if primary_index < 0 || primary_index as usize >= length {
            return Err(DcpError::invalid_argument(format!(
                "Primary index out of range. Index: {primary_index} Length: {length}"
            )));
        }
        let mut counts = vec![0usize; SYMBOL_COUNT];
        for &symbol in last_column {
            counts[symbol as usize] += 1;
        }
        let mut starts = vec![0usize; SYMBOL_COUNT];
        let mut cumulative = 0usize;
        for symbol in 0..SYMBOL_COUNT {
            starts[symbol] = cumulative;
            cumulative += counts[symbol];
        }
        let mut next_row = vec![0usize; length];
        let mut occurrences = vec![0usize; SYMBOL_COUNT];
        for row in 0..length {
            let symbol = last_column[row] as usize;
            next_row[row] = starts[symbol] + occurrences[symbol];
            occurrences[symbol] += 1;
        }
        let mut result = vec![0u8; length];
        let mut row = primary_index as usize;
        let mut position = length;
        while position > 0 {
            position -= 1;
            result[position] = last_column[row];
            row = next_row[row];
        }
        Ok(result)
    }

    fn sorted_rotation_starts(input: &[u8]) -> Vec<usize> {
        let length = input.len();
        let mut order = vec![0usize; length];
        let mut classes = vec![0usize; length];
        let mut counts = vec![0usize; SYMBOL_COUNT];
        for &symbol in input {
            counts[symbol as usize] += 1;
        }
        for symbol in 1..SYMBOL_COUNT {
            counts[symbol] += counts[symbol - 1];
        }
        let mut index = length;
        while index > 0 {
            index -= 1;
            let symbol = input[index] as usize;
            counts[symbol] -= 1;
            order[counts[symbol]] = index;
        }
        let mut class_count = 1usize;
        classes[order[0]] = 0;
        for index in 1..length {
            if (input[order[index]] & 0xFF) != (input[order[index - 1]] & 0xFF) {
                class_count += 1;
            }
            classes[order[index]] = class_count - 1;
        }
        let mut shift = 1usize;
        while shift < length && class_count < length {
            let mut new_order = vec![0usize; length];
            for index in 0..length {
                let mut shifted = order[index] as i64 - shift as i64;
                if shifted < 0 {
                    shifted += length as i64;
                }
                new_order[index] = shifted as usize;
            }
            let mut class_counts = vec![0usize; class_count];
            for index in 0..length {
                class_counts[classes[new_order[index]]] += 1;
            }
            for index in 1..class_count {
                class_counts[index] += class_counts[index - 1];
            }
            let mut index = length;
            while index > 0 {
                index -= 1;
                let start = new_order[index];
                let clazz = classes[start];
                class_counts[clazz] -= 1;
                order[class_counts[clazz]] = start;
            }
            let mut new_classes = vec![0usize; length];
            let mut new_class_count = 1usize;
            new_classes[order[0]] = 0;
            for index in 1..length {
                let current = order[index];
                let previous = order[index - 1];
                let current_pair1 = classes[current];
                let current_pair2 = classes[(current + shift) % length];
                let previous_pair1 = classes[previous];
                let previous_pair2 = classes[(previous + shift) % length];
                if current_pair1 != previous_pair1 || current_pair2 != previous_pair2 {
                    new_class_count += 1;
                }
                new_classes[current] = new_class_count - 1;
            }
            classes = new_classes;
            class_count = new_class_count;
            shift <<= 1;
        }
        order
    }
}
