use std::io::Read;

use crate::entities::bit::Bit;
use crate::io::{BitInputStream, BitStreamMetrics};
use crate::{DcpError, Result};

const FIRST_BIT: u8 = 128;
const LAST_BIT: u8 = 1;
const READ_BUFFER_SIZE: usize = 8192;

/// Buffered reader-backed bit input stream with aligned byte fast paths.
pub struct ChannelBitInputStream<R: Read> {
    byte_channel: R,
    buffer: Vec<u8>,
    buffer_position: usize,
    buffer_length: usize,
    mask: u8,
    current: u8,
    metrics: BitStreamMetrics,
}

impl<R: Read> ChannelBitInputStream<R> {
    pub fn new(byte_channel: R) -> Self {
        Self {
            byte_channel,
            buffer: vec![0; READ_BUFFER_SIZE],
            buffer_position: 0,
            buffer_length: 0,
            mask: FIRST_BIT,
            current: 0,
            metrics: BitStreamMetrics::new(),
        }
    }

    fn read_channel_byte(&mut self) -> Result<u8> {
        if self.buffer_position >= self.buffer_length {
            let count = self.byte_channel.read(&mut self.buffer)?;
            if count < 1 {
                return Err(DcpError::invalid_state(
                    "Unable to read from ReadableByteChannel.",
                ));
            }
            self.buffer_position = 0;
            self.buffer_length = count;
        }
        let value = self.buffer[self.buffer_position];
        self.buffer_position += 1;
        Ok(value)
    }
}

impl<R: Read> BitInputStream for ChannelBitInputStream<R> {
    fn read_bit(&mut self) -> Result<Bit> {
        self.metrics.record_bit_read();
        if self.mask == FIRST_BIT {
            self.current = self.read_channel_byte()?;
        }
        let read_bit = Bit::value_of((self.current & self.mask) != 0);
        if self.mask != LAST_BIT {
            self.mask >>= 1;
        } else {
            self.mask = FIRST_BIT;
        }
        Ok(read_bit)
    }

    fn read_byte(&mut self) -> Result<u8> {
        if self.mask == FIRST_BIT {
            let value = self.read_channel_byte()?;
            self.metrics.record_byte_read();
            return Ok(value);
        }
        let mut value: u8 = 0;
        for _ in 0..8 {
            value = (value << 1) | u8::from(self.read_bit()?.value());
        }
        Ok(value)
    }

    fn read_bytes(&mut self, destination: &mut [u8]) -> Result<()> {
        if self.mask != FIRST_BIT {
            for byte in destination.iter_mut() {
                *byte = self.read_byte()?;
            }
            return Ok(());
        }
        let mut destination_offset = 0;
        let mut remaining = destination.len();
        while remaining > 0 {
            if self.buffer_position >= self.buffer_length {
                let count = self.byte_channel.read(&mut self.buffer)?;
                if count < 1 {
                    return Err(DcpError::invalid_state(
                        "Unable to read from ReadableByteChannel.",
                    ));
                }
                self.buffer_position = 0;
                self.buffer_length = count;
            }
            let chunk = remaining.min(self.buffer_length - self.buffer_position);
            destination[destination_offset..destination_offset + chunk].copy_from_slice(
                &self.buffer[self.buffer_position..self.buffer_position + chunk],
            );
            self.buffer_position += chunk;
            self.metrics.record_bytes_read(chunk as u64);
            destination_offset += chunk;
            remaining -= chunk;
        }
        Ok(())
    }

    fn metrics(&self) -> &BitStreamMetrics {
        &self.metrics
    }
}
