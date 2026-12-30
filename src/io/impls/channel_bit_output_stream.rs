use std::io::Write;

use crate::entities::bit::Bit;
use crate::io::{BitOutputStream, BitStreamMetrics};
use crate::Result;

const FIRST_BIT: u8 = 128;
const LAST_BIT: u8 = 1;
const WRITE_BUFFER_SIZE: usize = 8192;

/// Buffered writer-backed bit output stream with aligned byte fast paths.
pub struct ChannelBitOutputStream<W: Write> {
    byte_channel: W,
    buffer: Vec<u8>,
    mask: u8,
    current: u8,
    metrics: BitStreamMetrics,
}

impl<W: Write> ChannelBitOutputStream<W> {
    pub fn new(byte_channel: W) -> Self {
        Self {
            byte_channel,
            buffer: Vec::with_capacity(WRITE_BUFFER_SIZE),
            mask: FIRST_BIT,
            current: 0,
            metrics: BitStreamMetrics::new(),
        }
    }

    fn flush_buffer(&mut self) -> Result<()> {
        if !self.buffer.is_empty() {
            self.byte_channel.write_all(&self.buffer)?;
            self.buffer.clear();
        }
        Ok(())
    }

    fn write_channel_byte(&mut self, byte_write: u8) -> Result<()> {
        if self.buffer.len() == WRITE_BUFFER_SIZE {
            self.flush_buffer()?;
        }
        self.buffer.push(byte_write);
        Ok(())
    }

    pub fn into_inner(mut self) -> Result<W> {
        self.flush_bits()?;
        Ok(self.byte_channel)
    }
}

impl<W: Write> BitOutputStream for ChannelBitOutputStream<W> {
    fn write_bit(&mut self, bit: Bit) -> Result<()> {
        self.metrics.record_bit_write();
        if bit.value() {
            self.current |= self.mask;
        }
        if self.mask != LAST_BIT {
            self.mask >>= 1;
        } else {
            self.write_channel_byte(self.current)?;
            self.mask = FIRST_BIT;
            self.current = 0;
        }
        Ok(())
    }

    fn write_byte(&mut self, value: u8) -> Result<()> {
        if self.mask == FIRST_BIT {
            self.write_channel_byte(value)?;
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
        let mut data_offset = 0;
        let mut remaining = data.len();
        while remaining > 0 {
            if self.buffer.len() == WRITE_BUFFER_SIZE {
                self.flush_buffer()?;
            }
            let chunk = remaining.min(WRITE_BUFFER_SIZE - self.buffer.len());
            self.buffer
                .extend_from_slice(&data[data_offset..data_offset + chunk]);
            self.metrics.record_bytes_written(chunk as u64);
            data_offset += chunk;
            remaining -= chunk;
        }
        Ok(())
    }

    fn flush_bits(&mut self) -> Result<()> {
        if self.mask != FIRST_BIT {
            self.write_channel_byte(self.current)?;
            self.mask = FIRST_BIT;
            self.current = 0;
        }
        self.flush_buffer()?;
        self.metrics.record_flush();
        Ok(())
    }

    fn metrics(&self) -> &BitStreamMetrics {
        &self.metrics
    }
}
