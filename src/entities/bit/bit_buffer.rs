use crate::entities::bit::{size_in_segments, Bit};
use crate::entities::constants::BITS_IN_A_SEGMENT;
use crate::{DcpError, Result};

/// Fixed-size bit buffer backed by 64-bit segments; use for arbitrary bit lengths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitBuffer {
    bit_segments: Vec<u64>,
    size_in_bits: usize,
}

impl BitBuffer {
    pub fn new(size_in_bits: usize) -> Result<Self> {
        if size_in_bits == 0 {
            return Err(DcpError::invalid_argument(format!(
                "Size should be >0. Size: {size_in_bits}\n"
            )));
        }
        let size_in_segments = size_in_segments(size_in_bits);
        Ok(Self {
            bit_segments: vec![0; size_in_segments],
            size_in_bits,
        })
    }

    pub fn from_bits(bits: &[Bit], size_in_bits: usize) -> Result<Self> {
        let mut buffer = Self::new(size_in_bits)?;
        for (index, &bit) in bits.iter().take(size_in_bits).enumerate() {
            buffer.set_bit(index, bit)?;
        }
        Ok(buffer)
    }

    pub fn from_bit_string(bit_string: &str) -> Result<Self> {
        let bits: Vec<Bit> = bit_string
            .chars()
            .map(Bit::value_of_char)
            .collect::<Result<Vec<_>>>()?;
        Self::from_bits(&bits, bit_string.chars().count())
    }

    const fn segment(index: usize) -> usize {
        index / BITS_IN_A_SEGMENT
    }

    const fn bit_index_in_segment(index: usize) -> usize {
        BITS_IN_A_SEGMENT - 1 - (index % BITS_IN_A_SEGMENT)
    }

    pub fn get_bit(&self, index: usize) -> Result<Bit> {
        if index >= self.size_in_bits {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of bounds. Index: {index}, Size: {}\n",
                self.size_in_bits
            )));
        }
        let segment_index = Self::segment(index);
        let segment_bit_index = Self::bit_index_in_segment(index);
        if segment_index >= self.bit_segments.len() {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of bounds. Segment Index: {segment_index}, Segment Size: {}\n",
                self.bit_segments.len()
            )));
        }
        let value = (self.bit_segments[segment_index] >> segment_bit_index) & 1;
        Ok(Bit::value_of(value != 0))
    }

    pub fn set_bit(&mut self, index: usize, value: Bit) -> Result<()> {
        if index >= self.size_in_bits {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of bounds. Index: {index}, Size: {}\n",
                self.size_in_bits
            )));
        }
        let segment_index = Self::segment(index);
        let segment_bit_index = Self::bit_index_in_segment(index);
        if segment_index >= self.bit_segments.len() {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of bounds. Segment Index: {segment_index}, Segment Size: {}\n",
                self.bit_segments.len()
            )));
        }
        let mask = 1u64 << segment_bit_index;
        if value.value() {
            self.bit_segments[segment_index] |= mask;
        } else {
            self.bit_segments[segment_index] &= !mask;
        }
        Ok(())
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }

    pub fn sub_buffer(&self, start_index: usize, end_index_exclusive: usize) -> Result<Self> {
        if end_index_exclusive > self.size_in_bits {
            return Err(DcpError::index_out_of_bounds(format!(
                "End Index out of bounds. EndIndex: {end_index_exclusive}\n"
            )));
        }
        if start_index > end_index_exclusive {
            return Err(DcpError::index_out_of_bounds(format!(
                "Start Index out of bounds. StartIndex: {start_index}\n"
            )));
        }
        let bit_size = end_index_exclusive - start_index;
        let digits = self.bits_in_range(start_index, end_index_exclusive)?;
        Self::from_bits(&digits, bit_size)
    }

    pub fn sub_buffer_from(&self, start_index: usize) -> Result<Self> {
        self.sub_buffer(start_index, self.size_in_bits)
    }

    /// Returns a copy of bits in `[start_index, end_index_exclusive)`.
    pub fn bits_in_range(
        &self,
        start_index: usize,
        end_index_exclusive: usize,
    ) -> Result<Vec<Bit>> {
        if end_index_exclusive > self.size_in_bits {
            return Err(DcpError::index_out_of_bounds(format!(
                "End Index out of bounds. EndIndex: {end_index_exclusive}\n"
            )));
        }
        if start_index > end_index_exclusive {
            return Err(DcpError::index_out_of_bounds(format!(
                "Start Index out of bounds. StartIndex: {start_index}\n"
            )));
        }
        let mut bits = Vec::with_capacity(end_index_exclusive - start_index);
        for index in start_index..end_index_exclusive {
            bits.push(self.get_bit(index)?);
        }
        Ok(bits)
    }

    pub fn iter(&self) -> BitBufferIter<'_> {
        BitBufferIter {
            buffer: self,
            index: 0,
            end: self.size_in_bits,
        }
    }

    pub fn append_bits(&self, append_bits: &[Bit], append_size_in_bits: usize) -> Result<Self> {
        let new_size_in_bits = self.size_in_bits + append_size_in_bits;
        let mut bit_buffer_new = Self::new(new_size_in_bits)?;
        for index in 0..self.size_in_bits {
            bit_buffer_new.set_bit(index, self.get_bit(index)?)?;
        }
        let mut bit_iter = self.size_in_bits;
        for &bit in append_bits {
            if bit_iter >= new_size_in_bits {
                break;
            }
            bit_buffer_new.set_bit(bit_iter, bit)?;
            bit_iter += 1;
        }
        Ok(bit_buffer_new)
    }

    pub fn append(&self, other: &BitBuffer) -> Result<Self> {
        let bits = other.bits_in_range(0, other.size_in_bits)?;
        self.append_bits(&bits, other.size_in_bits)
    }
}

impl std::fmt::Display for BitBuffer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for bit in self.iter() {
            write!(formatter, "{bit}")?;
        }
        Ok(())
    }
}

pub struct BitBufferIter<'a> {
    buffer: &'a BitBuffer,
    index: usize,
    end: usize,
}

impl Iterator for BitBufferIter<'_> {
    type Item = Bit;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.end {
            return None;
        }
        let bit = self.buffer.get_bit(self.index).ok()?;
        self.index += 1;
        Some(bit)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.end.saturating_sub(self.index);
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for BitBufferIter<'_> {}
