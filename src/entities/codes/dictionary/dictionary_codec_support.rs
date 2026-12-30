use crate::entities::bit::{Bit, BitStreamCodec};
use crate::entities::codes::dictionary::shared_dictionary_hint::SharedDictionaryHint;
use crate::entities::integrity::Sha256;
use crate::io::impls::ByteArrayBitOutputStream;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shared header, dictionary-prefix and verification logic for RFC 9842 codecs.
#[derive(Clone, Copy, Debug, Default)]
pub struct DictionaryCodecSupport;

struct PrefixedBitInputStream<'a, 'b> {
    prefix: &'a [u8],
    prefix_byte: usize,
    prefix_bit: usize,
    remainder: &'b mut dyn BitInputStream,
}

impl<'a, 'b> PrefixedBitInputStream<'a, 'b> {
    fn new(prefix: &'a [u8], remainder: &'b mut dyn BitInputStream) -> Self {
        Self {
            prefix,
            prefix_byte: 0,
            prefix_bit: 0,
            remainder,
        }
    }
}

impl BitInputStream for PrefixedBitInputStream<'_, '_> {
    fn read_bit(&mut self) -> Result<Bit> {
        if self.prefix_byte < self.prefix.len() {
            let bit = (self.prefix[self.prefix_byte] >> (7 - self.prefix_bit)) & 1;
            self.prefix_bit += 1;
            if self.prefix_bit == 8 {
                self.prefix_bit = 0;
                self.prefix_byte += 1;
            }
            return Ok(Bit::value_of(bit != 0));
        }
        self.remainder.read_bit()
    }

    fn read_byte(&mut self) -> Result<u8> {
        if self.prefix_bit == 0 && self.prefix_byte < self.prefix.len() {
            let value = self.prefix[self.prefix_byte];
            self.prefix_byte += 1;
            return Ok(value);
        }
        if self.prefix_byte < self.prefix.len() {
            let mut value: u8 = 0;
            for _ in 0..8 {
                value = (value << 1) | u8::from(self.read_bit()?.value());
            }
            return Ok(value);
        }
        self.remainder.read_byte()
    }

    fn read_bytes(&mut self, destination: &mut [u8]) -> Result<()> {
        let mut remaining = destination.len();
        let mut destination_offset = 0usize;
        if self.prefix_bit == 0 && self.prefix_byte < self.prefix.len() {
            let prefix_copy = (self.prefix.len() - self.prefix_byte).min(remaining);
            destination[destination_offset..destination_offset + prefix_copy]
                .copy_from_slice(&self.prefix[self.prefix_byte..self.prefix_byte + prefix_copy]);
            self.prefix_byte += prefix_copy;
            destination_offset += prefix_copy;
            remaining -= prefix_copy;
        }
        while remaining > 0 && self.prefix_byte < self.prefix.len() {
            destination[destination_offset] = self.read_byte()?;
            destination_offset += 1;
            remaining -= 1;
        }
        if remaining > 0 {
            self.remainder
                .read_bytes(&mut destination[destination_offset..])?;
        }
        Ok(())
    }
}

impl DictionaryCodecSupport {
    pub fn encode(
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: &SharedDictionaryHint,
        delegate: &dyn BitStreamCodec<Option<i64>>,
        magic: &[u8],
    ) -> Result<()> {
        let total_length = hint.total_length()?;
        output.write_bytes(magic)?;
        output.write_bytes(hint.digest_internal())?;
        let mut prefixed = PrefixedBitInputStream::new(hint.dictionary_internal(), input);
        delegate.encode_to(output, &mut prefixed, Some(total_length))
    }

    pub fn decode(
        input: &mut dyn BitInputStream,
        output: &mut dyn BitOutputStream,
        hint: &SharedDictionaryHint,
        delegate: &dyn BitStreamCodec<Option<i64>>,
        magic: &[u8],
    ) -> Result<()> {
        let mut actual_magic = vec![0u8; magic.len()];
        input.read_bytes(&mut actual_magic)?;
        for index in 0..magic.len() {
            if actual_magic[index] != magic[index] {
                return Err(DcpError::invalid_argument(
                    "Invalid shared-dictionary stream magic.",
                ));
            }
        }
        let mut digest = vec![0u8; Sha256::DIGEST_BYTES];
        input.read_bytes(&mut digest)?;
        if !Sha256::matches(hint.digest_internal(), &digest) {
            return Err(DcpError::invalid_argument(
                "Shared-dictionary SHA-256 digest mismatch.",
            ));
        }
        let total_length = hint.total_length()?;
        let mut decoded_output = ByteArrayBitOutputStream::new();
        delegate.decode_from(input, &mut decoded_output, Some(total_length))?;
        let decoded = decoded_output.into_bytes()?;
        let dictionary = hint.dictionary_internal();
        if decoded.len() < dictionary.len() {
            return Err(DcpError::invalid_argument(
                "Shared-dictionary decoded prefix is truncated.",
            ));
        }
        for index in 0..dictionary.len() {
            if decoded[index] != dictionary[index] {
                return Err(DcpError::invalid_argument(
                    "Shared-dictionary decoded prefix does not match.",
                ));
            }
        }
        let content_length = decoded.len() - dictionary.len();
        if content_length as i64 != hint.content_length() {
            return Err(DcpError::invalid_argument(format!(
                "Shared-dictionary content length mismatch. Expected: {} Actual: {}",
                hint.content_length(),
                content_length
            )));
        }
        output.write_bytes(&decoded[dictionary.len()..])
    }
}
