use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::BitStreamCodec;
use crate::entities::codes::dictionary::brotli_codec::BrotliCodec;
use crate::entities::codes::dictionary::dictionary_codec_support::DictionaryCodecSupport;
use crate::entities::codes::dictionary::shared_dictionary_hint::SharedDictionaryHint;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAGIC: [u8; 4] = [0xFF, 0x44, 0x43, 0x42];

/// RFC 9842 `dcb` Dictionary-Compressed Brotli framing codec.
///
/// Writes the 36-byte fixed header (magic `FF 44 43 42` plus the 32-byte dictionary SHA-256)
/// followed by a Brotli stream over the dictionary prefix and input content. Decoding verifies the
/// digest and dictionary prefix before emitting content.
#[derive(Clone, Copy, Debug, Default)]
pub struct DcbCodec;

impl DcbCodec {
    pub fn new() -> Self {
        Self
    }

    fn require_hint(hint: Option<SharedDictionaryHint>) -> Result<SharedDictionaryHint> {
        hint.ok_or_else(|| DcpError::invalid_argument("Shared-dictionary hint must not be null."))
    }
}

impl BufferingBitStreamCodec for DcbCodec {}

impl BitStreamCodec<SharedDictionaryHint> for DcbCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: SharedDictionaryHint,
    ) -> Result<()> {
        let delegate = BrotliCodec::new();
        DictionaryCodecSupport::encode(
            bit_output_stream,
            bit_input_stream,
            &hint,
            &delegate,
            &MAGIC,
        )
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: SharedDictionaryHint,
    ) -> Result<()> {
        let delegate = BrotliCodec::new();
        DictionaryCodecSupport::decode(
            bit_input_stream,
            bit_output_stream,
            &hint,
            &delegate,
            &MAGIC,
        )
    }
}

impl BitStreamCodec<Option<SharedDictionaryHint>> for DcbCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<SharedDictionaryHint>,
    ) -> Result<()> {
        let hint = Self::require_hint(hint)?;
        <Self as BitStreamCodec<SharedDictionaryHint>>::encode_to(
            self,
            bit_output_stream,
            bit_input_stream,
            hint,
        )
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<SharedDictionaryHint>,
    ) -> Result<()> {
        let hint = Self::require_hint(hint)?;
        <Self as BitStreamCodec<SharedDictionaryHint>>::decode_from(
            self,
            bit_input_stream,
            bit_output_stream,
            hint,
        )
    }
}
