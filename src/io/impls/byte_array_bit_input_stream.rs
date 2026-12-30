use crate::entities::bit::Bit;
use crate::io::{BitInputStream, BitStreamMetrics};
use crate::{DcpError, Result};

const FIRST_BIT: u8 = 128;
const LAST_BIT: u8 = 1;

/// In-memory bit input stream backed directly by a byte slice.
#[derive(Debug)]
pub struct ByteArrayBitInputStream<'a> {
    data: &'a [u8],
    end: usize,
    position: usize,
    mask: u8,
    current: u8,
    metrics: BitStreamMetrics,
}

impl<'a> ByteArrayBitInputStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self::with_range(data, 0, data.len())
    }

    pub fn with_range(data: &'a [u8], offset: usize, length: usize) -> Self {
        if offset > data.len() || length > data.len() - offset {
            panic!("Invalid data range.");
        }
        Self {
            data,
            end: offset + length,
            position: offset,
            mask: FIRST_BIT,
            current: 0,
            metrics: BitStreamMetrics::new(),
        }
    }

    /// Number of whole bytes not yet consumed.
    pub fn available(&self) -> usize {
        self.end.saturating_sub(self.position)
    }
}

impl BitInputStream for ByteArrayBitInputStream<'_> {
    fn read_bit(&mut self) -> Result<Bit> {
        self.metrics.record_bit_read();
        if self.mask == FIRST_BIT {
            if self.position >= self.end {
                return Err(DcpError::invalid_state("No more bytes to read."));
            }
            self.current = self.data[self.position];
            self.position += 1;
        }
        let result = Bit::value_of((self.current & self.mask) != 0);
        if self.mask != LAST_BIT {
            self.mask >>= 1;
        } else {
            self.mask = FIRST_BIT;
        }
        Ok(result)
    }

    fn read_byte(&mut self) -> Result<u8> {
        if self.mask == FIRST_BIT {
            if self.position >= self.end {
                return Err(DcpError::invalid_state("No more bytes to read."));
            }
            let value = self.data[self.position];
            self.position += 1;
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
        if self.position + destination.len() > self.end {
            return Err(DcpError::invalid_state("No more bytes to read."));
        }
        destination.copy_from_slice(&self.data[self.position..self.position + destination.len()]);
        self.position += destination.len();
        self.metrics.record_bytes_read(destination.len() as u64);
        Ok(())
    }

    fn metrics(&self) -> &BitStreamMetrics {
        &self.metrics
    }
}

impl<'a> TryFrom<&'a [u8]> for ByteArrayBitInputStream<'a> {
    type Error = DcpError;

    fn try_from(data: &'a [u8]) -> Result<Self> {
        Ok(Self::new(data))
    }
}
