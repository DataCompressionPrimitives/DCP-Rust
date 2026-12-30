use crate::entities::bit::Bit;
use crate::io::{BitOutputStream, BitStreamMetrics};
use crate::Result;

const FIRST_BIT: u8 = 128;
const LAST_BIT: u8 = 1;
const INITIAL_CAPACITY: usize = 256;

/// In-memory bit output stream backed directly by a growable byte array.
#[derive(Debug)]
pub struct ByteArrayBitOutputStream {
    buffer: Vec<u8>,
    mask: u8,
    current: u8,
    metrics: BitStreamMetrics,
}

impl ByteArrayBitOutputStream {
    pub fn new() -> Self {
        Self::with_capacity(INITIAL_CAPACITY)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            buffer: Vec::with_capacity(capacity),
            mask: FIRST_BIT,
            current: 0,
            metrics: BitStreamMetrics::new(),
        }
    }

    /// Number of complete bytes currently in the buffer.
    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty() && self.mask == FIRST_BIT
    }

    /// Flushes any partial byte and returns a copy of the buffer.
    pub fn to_byte_array(&mut self) -> Result<Vec<u8>> {
        if self.mask != FIRST_BIT {
            self.flush_bits()?;
        }
        Ok(self.buffer.clone())
    }

    /// Consumes the stream, flushes any partial byte, and returns the buffer.
    pub fn into_bytes(mut self) -> Result<Vec<u8>> {
        if self.mask != FIRST_BIT {
            self.flush_bits()?;
        }
        Ok(self.buffer)
    }

    /// Returns the complete bytes written so far without flushing a partial byte.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }
}

impl Default for ByteArrayBitOutputStream {
    fn default() -> Self {
        Self::new()
    }
}

impl BitOutputStream for ByteArrayBitOutputStream {
    fn write_bit(&mut self, bit: Bit) -> Result<()> {
        self.metrics.record_bit_write();
        if bit.value() {
            self.current |= self.mask;
        }
        if self.mask != LAST_BIT {
            self.mask >>= 1;
        } else {
            self.buffer.push(self.current);
            self.mask = FIRST_BIT;
            self.current = 0;
        }
        Ok(())
    }

    fn write_byte(&mut self, value: u8) -> Result<()> {
        if self.mask == FIRST_BIT {
            self.buffer.push(value);
            self.metrics.record_byte_write();
            return Ok(());
        }
        for bit_iter in (0..8).rev() {
            self.write_bit(Bit::value_of(((value >> bit_iter) & 1) != 0))?;
        }
        Ok(())
    }

    fn write_bytes(&mut self, data: &[u8]) -> Result<()> {
        if self.mask != FIRST_BIT {
            for &byte in data {
                self.write_byte(byte)?;
            }
            return Ok(());
        }
        self.buffer.extend_from_slice(data);
        self.metrics.record_bytes_written(data.len() as u64);
        Ok(())
    }

    fn flush_bits(&mut self) -> Result<()> {
        if self.mask != FIRST_BIT {
            self.buffer.push(self.current);
            self.mask = FIRST_BIT;
            self.current = 0;
        }
        self.metrics.record_flush();
        Ok(())
    }

    fn metrics(&self) -> &BitStreamMetrics {
        &self.metrics
    }
}
