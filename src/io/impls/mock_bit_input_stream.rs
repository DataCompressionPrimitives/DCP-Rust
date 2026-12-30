use crate::entities::bit::Bit;
use crate::io::BitInputStream;
use crate::{DcpError, Result};

/// Bit input stream backed by an in-memory test bit string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MockBitInputStream {
    bit_string: String,
    bit_iter: usize,
}

impl MockBitInputStream {
    pub fn new(bit_string: impl Into<String>) -> Self {
        Self {
            bit_string: bit_string.into(),
            bit_iter: 0,
        }
    }

    pub fn bit_string(&self) -> &str {
        &self.bit_string
    }
}

impl BitInputStream for MockBitInputStream {
    fn read_bit(&mut self) -> Result<Bit> {
        let read_char = self
            .bit_string
            .chars()
            .nth(self.bit_iter)
            .ok_or_else(|| DcpError::invalid_state("No more bits to read."))?;
        self.bit_iter += 1;
        Bit::value_of_char(read_char)
    }
}

impl std::fmt::Display for MockBitInputStream {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.bit_string)
    }
}
