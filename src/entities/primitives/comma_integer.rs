use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Comma coded non-negative integer using fixed `chunk_size_in_bits`-bit chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommaInteger {
    integral_value: i64,
    chunk_size_in_bits: usize,
}

impl CommaInteger {
    pub fn new(integral_value: i64, chunk_size_in_bits: usize) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if !(1..=63).contains(&chunk_size_in_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Chunk size must be in range 1-63. ChunkSize: {chunk_size_in_bits}"
            )));
        }
        Ok(Self {
            integral_value,
            chunk_size_in_bits,
        })
    }

    pub fn with_default_chunk(integral_value: i64) -> Result<Self> {
        Self::new(integral_value, 2)
    }

    pub fn size_in_bits_for_value(value: i64, chunk_size_in_bits: usize) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        if !(1..=63).contains(&chunk_size_in_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Chunk size must be in range 1-63. ChunkSize: {chunk_size_in_bits}"
            )));
        }
        if chunk_size_in_bits == 1 {
            return value
                .checked_add(1)
                .ok_or_else(|| DcpError::invalid_argument("Comma size out of range."));
        }
        let base = (1i64 << chunk_size_in_bits) - 1;
        let mut digits: i64 = 0;
        let mut remaining = value;
        while remaining > 0 {
            remaining /= base;
            digits += 1;
        }
        (digits + 1)
            .checked_mul(chunk_size_in_bits as i64)
            .ok_or_else(|| DcpError::invalid_argument("Comma size out of range."))
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn chunk_size_in_bits(&self) -> usize {
        self.chunk_size_in_bits
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value, self.chunk_size_in_bits)
    }

    const fn comma_value(&self) -> i64 {
        (1i64 << self.chunk_size_in_bits) - 1
    }

    const fn base_value(&self) -> i64 {
        self.comma_value()
    }

    fn number_of_digits(&self, value: i64) -> usize {
        let base = self.base_value();
        let mut digits = 0;
        let mut remaining = value;
        while remaining > 0 {
            remaining /= base;
            digits += 1;
        }
        digits
    }
}

impl Default for CommaInteger {
    fn default() -> Self {
        Self {
            integral_value: 0,
            chunk_size_in_bits: 2,
        }
    }
}

impl BitStreamSerializable for CommaInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        if self.chunk_size_in_bits == 1 {
            let mut count: i64 = 0;
            while !bit_input_stream.read_bit()?.value() {
                count = count
                    .checked_add(1)
                    .ok_or_else(|| DcpError::invalid_argument("Comma value out of range."))?;
            }
            return Self::new(count, self.chunk_size_in_bits);
        }
        let comma = self.comma_value();
        let base = self.base_value();
        let mut value: i64 = 0;
        loop {
            let chunk = BitUtil::read_unsigned_long(bit_input_stream, self.chunk_size_in_bits)?;
            if chunk == comma {
                break;
            }
            if value > (i64::MAX - chunk) / base {
                return Err(DcpError::invalid_argument(
                    "Comma decoded value out of range.",
                ));
            }
            value = value * base + chunk;
        }
        Self::new(value, self.chunk_size_in_bits)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        if self.chunk_size_in_bits == 1 {
            for _ in 0..self.integral_value {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
            return bit_output_stream.write_bit(Bit::TRUE);
        }
        let comma = self.comma_value();
        let base = self.base_value();
        if self.integral_value == 0 {
            return BitUtil::write_unsigned_long(
                bit_output_stream,
                comma,
                self.chunk_size_in_bits,
            );
        }
        let mut remaining = self.integral_value;
        let mut digits = vec![0i64; self.number_of_digits(self.integral_value)];
        for digit in digits.iter_mut() {
            *digit = remaining % base;
            remaining /= base;
        }
        for digit in digits.iter().rev() {
            BitUtil::write_unsigned_long(bit_output_stream, *digit, self.chunk_size_in_bits)?;
        }
        BitUtil::write_unsigned_long(bit_output_stream, comma, self.chunk_size_in_bits)
    }
}

impl std::fmt::Display for CommaInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}

