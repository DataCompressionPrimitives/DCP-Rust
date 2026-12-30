use crate::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use crate::entities::bit::BitStreamCodec;
use crate::entities::codes::dictionary::dictionary_codec_support::DictionaryCodecSupport;
use crate::entities::codes::dictionary::shared_dictionary_hint::SharedDictionaryHint;
use crate::entities::codes::dictionary::zstandard_codec::ZstandardCodec;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAGIC: [u8; 8] = [0x5E, 0x2A, 0x4D, 0x18, 0x20, 0x00, 0x00, 0x00];

/// RFC 9842 `dcz` Dictionary-Compressed Zstandard framing codec.
///
/// Writes the 40-byte fixed header (Zstandard skippable-frame magic
/// `5E 2A 4D 18 20 00 00 00` plus the 32-byte dictionary SHA-256) followed by a Zstandard stream
/// over the dictionary prefix and input content. Decoding verifies the digest and dictionary
/// prefix before emitting content.
#[derive(Clone, Copy, Debug, Default)]
pub struct DczCodec;

impl DczCodec {
    pub fn new() -> Self {
        Self
    }

    fn require_hint(hint: Option<SharedDictionaryHint>) -> Result<SharedDictionaryHint> {
        hint.ok_or_else(|| DcpError::invalid_argument("Shared-dictionary hint must not be null."))
    }
}

impl BufferingBitStreamCodec for DczCodec {}

impl BitStreamCodec<SharedDictionaryHint> for DczCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: SharedDictionaryHint,
    ) -> Result<()> {
        let delegate = ZstandardCodec::new();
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
        let delegate = ZstandardCodec::new();
        DictionaryCodecSupport::decode(
            bit_input_stream,
            bit_output_stream,
            &hint,
            &delegate,
            &MAGIC,
        )
    }
}

impl BitStreamCodec<Option<SharedDictionaryHint>> for DczCodec {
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
