//! Streaming bit and byte input/output abstractions.

pub mod impls;

use crate::entities::bit::Bit;
use crate::Result;

/// Live counters describing traffic through a bit stream implementation.
#[derive(Debug)]
pub struct BitStreamMetrics {
    bits_read: std::sync::atomic::AtomicU64,
    bits_written: std::sync::atomic::AtomicU64,
    bytes_read: std::sync::atomic::AtomicU64,
    bytes_written: std::sync::atomic::AtomicU64,
    flushes: std::sync::atomic::AtomicU64,
}

impl BitStreamMetrics {
    /// An all-zero metrics instance. Implementations that do not meter traffic return this.
    pub const EMPTY: BitStreamMetrics = BitStreamMetrics::new();

    pub const fn new() -> Self {
        Self {
            bits_read: std::sync::atomic::AtomicU64::new(0),
            bits_written: std::sync::atomic::AtomicU64::new(0),
            bytes_read: std::sync::atomic::AtomicU64::new(0),
            bytes_written: std::sync::atomic::AtomicU64::new(0),
            flushes: std::sync::atomic::AtomicU64::new(0),
        }
    }

    pub fn bits_read(&self) -> u64 {
        self.bits_read.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn bits_written(&self) -> u64 {
        self.bits_written.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn bytes_read(&self) -> u64 {
        self.bytes_read.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn bytes_written(&self) -> u64 {
        self.bytes_written
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn flushes(&self) -> u64 {
        self.flushes.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn record_bit_read(&self) {
        self.bits_read
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_bits_read(&self, count: u64) {
        self.bits_read
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_byte_read(&self) {
        self.bytes_read
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.bits_read
            .fetch_add(8, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_bytes_read(&self, count: u64) {
        self.bytes_read
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
        self.bits_read.fetch_add(
            count.saturating_mul(8),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    pub fn record_bit_write(&self) {
        self.bits_written
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_bits_written(&self, count: u64) {
        self.bits_written
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_byte_write(&self) {
        self.bytes_written
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.bits_written
            .fetch_add(8, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn record_bytes_written(&self, count: u64) {
        self.bytes_written
            .fetch_add(count, std::sync::atomic::Ordering::Relaxed);
        self.bits_written.fetch_add(
            count.saturating_mul(8),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    pub fn record_flush(&self) {
        self.flushes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn reset(&self) {
        use std::sync::atomic::Ordering;
        self.bits_read.store(0, Ordering::Relaxed);
        self.bits_written.store(0, Ordering::Relaxed);
        self.bytes_read.store(0, Ordering::Relaxed);
        self.bytes_written.store(0, Ordering::Relaxed);
        self.flushes.store(0, Ordering::Relaxed);
    }
}

impl Default for BitStreamMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for BitStreamMetrics {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "bitsRead={} bitsWritten={} bytesRead={} bytesWritten={} flushes={}",
            self.bits_read(),
            self.bits_written(),
            self.bytes_read(),
            self.bytes_written(),
            self.flushes()
        )
    }
}

static EMPTY_METRICS: BitStreamMetrics = BitStreamMetrics::new();

/// Streaming bit and byte input abstraction with metrics.
pub trait BitInputStream {
    fn read_bit(&mut self) -> Result<Bit>;

    fn read_byte(&mut self) -> Result<u8> {
        let mut value: u8 = 0;
        for _ in 0..8 {
            value = (value << 1) | u8::from(self.read_bit()?.value());
        }
        Ok(value)
    }

    fn read_bytes(&mut self, destination: &mut [u8]) -> Result<()> {
        for byte in destination.iter_mut() {
            *byte = self.read_byte()?;
        }
        Ok(())
    }

    fn read_bits(&mut self, count: usize) -> Result<Vec<Bit>> {
        let mut bits = Vec::with_capacity(count);
        for _ in 0..count {
            bits.push(self.read_bit()?);
        }
        Ok(bits)
    }

    fn skip_bits(&mut self, count: usize) -> Result<()> {
        for _ in 0..count {
            self.read_bit()?;
        }
        Ok(())
    }

    fn metrics(&self) -> &BitStreamMetrics {
        &EMPTY_METRICS
    }
}

/// Streaming bit and byte output abstraction with metrics.
pub trait BitOutputStream {
    fn write_bit(&mut self, bit: Bit) -> Result<()>;

    fn write_byte(&mut self, value: u8) -> Result<()> {
        for bit_iter in (0..8).rev() {
            self.write_bit(Bit::value_of(((value >> bit_iter) & 1) != 0))?;
        }
        Ok(())
    }

    fn write_bytes(&mut self, data: &[u8]) -> Result<()> {
        for &byte in data {
            self.write_byte(byte)?;
        }
        Ok(())
    }

    fn write_bits(&mut self, bits: &[Bit]) -> Result<()> {
        for &bit in bits {
            self.write_bit(bit)?;
        }
        Ok(())
    }

    fn flush_bits(&mut self) -> Result<()>;

    fn metrics(&self) -> &BitStreamMetrics {
        &EMPTY_METRICS
    }
}
