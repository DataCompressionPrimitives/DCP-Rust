use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Contract for values serialized to and from DCP bit streams.
pub trait BitStreamSerializable: Sized {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self>;

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()>;
}
