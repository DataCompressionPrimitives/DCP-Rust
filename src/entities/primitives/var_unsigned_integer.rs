use crate::entities::bit::{Bit, BitBuffer, BitStreamSerializable};
use crate::entities::constants::BITS_IN_A_BYTE;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Variable-width unsigned integer using continuation buckets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VarUnsignedInteger {
    value: UnsignedInteger,
    size_in_bits: usize,
    chunk_size_in_bits: usize,
    chunk_value_bits: usize,
}

impl VarUnsignedInteger {
    pub fn new(value: UnsignedInteger, chunk_size_in_bits: usize) -> Result<Self> {
        if chunk_size_in_bits < 2 {
            return Err(DcpError::invalid_argument(format!(
                "Given ChunkSize is Lesser than Absolute Minimum: 2. ChunkSize: {chunk_size_in_bits}"
            )));
        }
        if chunk_size_in_bits < BITS_IN_A_BYTE {
            return Err(DcpError::invalid_argument(format!(
                "Given ChunkSize is Lesser than Optimum: {BITS_IN_A_BYTE}. Consider Fixed Length. ChunkSize: {chunk_size_in_bits}"
            )));
        }
        let size_in_bits = value.size_in_bits();
        if chunk_size_in_bits == size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Given ChunkSize is Equal to ValueSize: {size_in_bits}. Consider Fixed Length."
            )));
        }
        if chunk_size_in_bits > size_in_bits {
            return Err(DcpError::invalid_argument(format!(
                "Given ChunkSize is Greater Size: {size_in_bits}. ChunkSize: {chunk_size_in_bits}"
            )));
        }
        Ok(Self {
            value,
            size_in_bits,
            chunk_size_in_bits,
            chunk_value_bits: chunk_size_in_bits - 1,
        })
    }

    pub const fn value(&self) -> i64 {
        self.value.value()
    }

    pub const fn size_in_bits(&self) -> usize {
        self.size_in_bits
    }

    pub const fn chunk_size_in_bits(&self) -> usize {
        self.chunk_size_in_bits
    }
}

impl BitStreamSerializable for VarUnsignedInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let size_in_bits = self.size_in_bits;
        let chunk_value_bits = self.chunk_value_bits;
        let number_of_chunks = size_in_bits / chunk_value_bits;
        let left_over_bits = size_in_bits % chunk_value_bits;
        let padded_bits = if left_over_bits == 0 {
            0
        } else {
            chunk_value_bits - left_over_bits
        };
        let total_number_of_chunks = number_of_chunks + usize::from(padded_bits > 0);
        let total_number_of_bits = total_number_of_chunks * chunk_value_bits;
        let mut total_bits = BitBuffer::new(total_number_of_bits)?;

        let mut read_bits = 0;
        let mut chunk_iter = total_number_of_chunks;
        while chunk_iter > 0 {
            chunk_iter -= 1;
            let sentinel_bit = bit_input_stream.read_bit()?;
            if chunk_iter == 0 && sentinel_bit.value() {
                return Err(DcpError::invalid_argument(format!(
                    "Did not get End Sentinel in TotalChunks: {total_number_of_chunks}. Size: {size_in_bits}"
                )));
            }
            for _ in 0..chunk_value_bits {
                let read_bit = bit_input_stream.read_bit()?;
                total_bits.set_bit(read_bits, read_bit)?;
                read_bits += 1;
            }
            if !sentinel_bit.value() {
                break;
            }
        }

        let read_integer_bits = if size_in_bits == read_bits {
            total_bits.sub_buffer(0, read_bits)?
        } else if read_bits < size_in_bits {
            let bits_to_pad_left = size_in_bits - read_bits;
            let prefix = vec![Bit::FALSE; bits_to_pad_left];
            let suffix = total_bits.bits_in_range(0, read_bits)?;
            let mut bits = prefix;
            bits.extend(suffix);
            BitBuffer::from_bits(&bits, bits_to_pad_left + read_bits)?
        } else {
            let bits_to_unpad = read_bits - size_in_bits;
            total_bits.sub_buffer(bits_to_unpad, read_bits)?
        };

        let bits = read_integer_bits.bits_in_range(0, size_in_bits)?;
        let unsigned_integer = UnsignedInteger::from_bits(&bits, size_in_bits)?;
        Self::new(unsigned_integer, self.chunk_size_in_bits)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let size_in_bits = self.size_in_bits;
        let chunk_value_bits = self.chunk_value_bits;
        let number_of_chunks = size_in_bits / chunk_value_bits;
        let left_over_bits = size_in_bits % chunk_value_bits;
        let padded_bits = if left_over_bits == 0 {
            0
        } else {
            chunk_value_bits - left_over_bits
        };
        let total_number_of_chunks = number_of_chunks + usize::from(padded_bits > 0);
        let total_bits = if padded_bits > 0 {
            let mut bits = vec![Bit::FALSE; padded_bits];
            bits.extend(self.value.bits());
            BitBuffer::from_bits(&bits, padded_bits + size_in_bits)?
        } else {
            BitBuffer::from_bits(&self.value.bits(), size_in_bits)?
        };

        for current_chunk in 0..total_number_of_chunks {
            let next_chunk = current_chunk + 1;
            let start_index = current_chunk * chunk_value_bits;
            let end_index = next_chunk * chunk_value_bits;
            bit_output_stream.write_bit(Bit::value_of(next_chunk < total_number_of_chunks))?;
            bit_output_stream.write_bits(&total_bits.bits_in_range(start_index, end_index)?)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for VarUnsignedInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value())
    }
}
