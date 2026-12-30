use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Streaming codec that transforms values between a bit input stream and a bit output stream.
///
/// The hint parameter carries the framing information a streaming codec needs instead of
/// embedding lengths in its output. Byte codecs use an optional byte-length hint; codecs that
/// need additional parameters can define a dedicated hint type.
pub trait BitStreamCodec<H> {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()>;

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: H,
    ) -> Result<()>;
}

/// Marker for codecs whose encoder buffers the hinted input (frequency tables, match finding).
pub trait BufferingBitStreamCodec {}
