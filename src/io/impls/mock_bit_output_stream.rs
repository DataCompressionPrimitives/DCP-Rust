use crate::entities::bit::Bit;
use crate::entities::constants::BITS_IN_A_BYTE;
use crate::io::BitOutputStream;
use crate::Result;

/// Bit output stream recording written bits as a string.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MockBitOutputStream {
    bit_string: String,
}

impl MockBitOutputStream {
    pub fn new(size: usize) -> Self {
        Self {
            bit_string: String::with_capacity(size),
        }
    }

    pub fn bit_string(&self) -> &str {
        &self.bit_string
    }
}

impl BitOutputStream for MockBitOutputStream {
    fn write_bit(&mut self, bit: Bit) -> Result<()> {
        self.bit_string.push(if bit.value() { '1' } else { '0' });
        Ok(())
    }

    fn flush_bits(&mut self) -> Result<()> {
        let remaining = self.bit_string.len() % BITS_IN_A_BYTE;
        if remaining == 0 {
            return Ok(());
        }
        for _ in 0..(BITS_IN_A_BYTE - remaining) {
            self.write_bit(Bit::FALSE)?;
        }
        Ok(())
    }
}

impl std::fmt::Display for MockBitOutputStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.bit_string)
    }
}
