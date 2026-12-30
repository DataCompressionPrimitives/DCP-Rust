use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Bit-stream serializable boolean primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Boolean {
    value: bool,
}

impl Boolean {
    pub const fn new(value: bool) -> Self {
        Self { value }
    }

    pub const fn from_bit(bit_value: Bit) -> Self {
        Self {
            value: bit_value.value(),
        }
    }

    pub const fn value(&self) -> bool {
        self.value
    }
}

impl Default for Boolean {
    fn default() -> Self {
        Self::new(false)
    }
}

impl From<bool> for Boolean {
    fn from(value: bool) -> Self {
        Self::new(value)
    }
}

impl From<Bit> for Boolean {
    fn from(bit: Bit) -> Self {
        Self::from_bit(bit)
    }
}

impl BitStreamSerializable for Boolean {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        Ok(Self::new(bit_input_stream.read_bit()?.value()))
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        bit_output_stream.write_bit(Bit::value_of(self.value))
    }
}

impl std::fmt::Display for Boolean {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value)
    }
}
