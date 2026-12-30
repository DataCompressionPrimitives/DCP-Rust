use std::fmt;

use crate::entities::bit::BitStreamCodec;
use crate::entities::constants::{BYTES_IN_AN_INT, BYTES_IN_A_LONG};
use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAGIC: [u8; 4] = *b"DCK1";
const VERSION: u8 = 1;
const MAGIC_BYTES: usize = MAGIC.len();
const VERSION_BYTES: usize = 1;
const HEADER_BYTES: usize =
    MAGIC_BYTES + VERSION_BYTES + BYTES_IN_AN_INT + BYTES_IN_AN_INT + BYTES_IN_A_LONG;
const OFFSET_BYTES: usize = BYTES_IN_A_LONG;

/// Independent-chunk container wrapping any [`BitStreamCodec`] with byte-length hints.
///
/// The container stores a fixed header, a `chunk_count + 1` offset table and independently
/// encoded chunks. Because chunks do not share codec state, callers can random-access a single
/// chunk with [`decode_chunk`](Self::decode_chunk).
pub struct SeekableChunkCodec {
    delegate: Box<dyn BitStreamCodec<Option<i64>>>,
}

impl SeekableChunkCodec {
    pub fn new<C>(delegate: C) -> Self
    where
        C: BitStreamCodec<Option<i64>> + 'static,
    {
        Self {
            delegate: Box::new(delegate),
        }
    }

    pub fn delegate(&self) -> &dyn BitStreamCodec<Option<i64>> {
        self.delegate.as_ref()
    }

    /// Encodes all chunks sequentially.
    pub fn encode(&self, data: &[u8], chunk_size: i32) -> Result<Vec<u8>> {
        if chunk_size <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Chunk size must be positive: {chunk_size}"
            )));
        }
        if data.len() > i32::MAX as usize {
            return Err(DcpError::invalid_argument(format!(
                "Seekable chunk container exceeds array limit: {}",
                data.len()
            )));
        }
        let chunk_count = chunk_count_for(data.len() as i64, chunk_size)?;
        let mut encoded_chunks = Vec::with_capacity(chunk_count as usize);
        for index in 0..chunk_count {
            encoded_chunks.push(self.encode_single_chunk(data, index, chunk_size)?);
        }
        build_container(data.len() as i64, chunk_size, chunk_count, &encoded_chunks)
    }

    /// Decodes all chunks sequentially.
    pub fn decode(&self, container: &[u8]) -> Result<Vec<u8>> {
        let layout = parse(container)?;
        if layout.total_length > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Seekable chunk decode length exceeds array limit: {}",
                layout.total_length
            )));
        }
        let mut result = vec![0u8; layout.total_length as usize];
        if layout.chunk_count == 0 {
            return Ok(result);
        }
        for index in 0..layout.chunk_count {
            let decoded = self.decode_chunk_internal(container, &layout, index)?;
            let raw_offset = chunk_raw_offset(layout.chunk_size, index) as usize;
            result[raw_offset..raw_offset + decoded.len()].copy_from_slice(&decoded);
        }
        Ok(result)
    }

    /// Decodes one independently encoded chunk at `chunk_index`.
    pub fn decode_chunk(&self, container: &[u8], chunk_index: i32) -> Result<Vec<u8>> {
        let layout = parse(container)?;
        self.decode_chunk_internal(container, &layout, chunk_index)
    }

    pub fn chunk_count(&self, container: &[u8]) -> Result<i32> {
        Ok(parse(container)?.chunk_count)
    }

    pub fn chunk_size(&self, container: &[u8]) -> Result<i32> {
        Ok(parse(container)?.chunk_size)
    }

    pub fn total_length(&self, container: &[u8]) -> Result<i64> {
        Ok(parse(container)?.total_length)
    }

    fn encode_single_chunk(
        &self,
        data: &[u8],
        chunk_index: i32,
        chunk_size: i32,
    ) -> Result<Vec<u8>> {
        let raw_offset = chunk_raw_offset(chunk_size, chunk_index) as usize;
        let raw_length = (i64::from(chunk_size))
            .min(data.len() as i64 - raw_offset as i64)
            .max(0) as usize;
        let mut output = ByteArrayBitOutputStream::new();
        {
            let mut input =
                ByteArrayBitInputStream::new(&data[raw_offset..raw_offset + raw_length]);
            self.delegate
                .encode_to(&mut output, &mut input, Some(raw_length as i64))?;
        }
        output.into_bytes()
    }

    fn decode_chunk_internal(
        &self,
        container: &[u8],
        layout: &Layout,
        chunk_index: i32,
    ) -> Result<Vec<u8>> {
        if chunk_index < 0 || chunk_index >= layout.chunk_count {
            return Err(DcpError::index_out_of_bounds(format!(
                "Chunk index out of range. Index: {chunk_index} Chunk count: {}",
                layout.chunk_count
            )));
        }
        let encoded_offset_long =
            layout.payload_start as i64 + layout.offsets[chunk_index as usize];
        let encoded_length_long =
            layout.offsets[chunk_index as usize + 1] - layout.offsets[chunk_index as usize];
        if encoded_offset_long < 0
            || encoded_offset_long > container.len() as i64
            || encoded_length_long < 0
            || encoded_length_long > i32::MAX as i64
        {
            return Err(DcpError::invalid_argument(
                "Seekable chunk offset table is invalid.",
            ));
        }
        let encoded_offset = encoded_offset_long as usize;
        let encoded_length = encoded_length_long as usize;
        let raw_length = raw_chunk_length(
            layout.total_length,
            layout.chunk_size,
            layout.chunk_count,
            chunk_index,
        );
        self.decode_chunk_bytes(container, encoded_offset, encoded_length, raw_length)
    }

    fn decode_chunk_bytes(
        &self,
        encoded: &[u8],
        encoded_offset: usize,
        encoded_length: usize,
        expected_raw_length: i32,
    ) -> Result<Vec<u8>> {
        if encoded_offset > encoded.len() || encoded_length > encoded.len() - encoded_offset {
            return Err(DcpError::invalid_argument(
                "Seekable chunk offset table is invalid.",
            ));
        }
        let mut output = ByteArrayBitOutputStream::new();
        {
            let mut input =
                ByteArrayBitInputStream::with_range(encoded, encoded_offset, encoded_length);
            if let Err(error) = self.delegate.decode_from(
                &mut input,
                &mut output,
                Some(i64::from(expected_raw_length)),
            ) {
                return Err(match error {
                    DcpError::InvalidState(_) => {
                        DcpError::invalid_argument("Truncated seekable chunk payload.")
                    }
                    other => other,
                });
            }
        }
        let decoded = output.into_bytes()?;
        if decoded.len() != expected_raw_length as usize {
            return Err(DcpError::invalid_argument(format!(
                "Seekable chunk raw length mismatch. Expected: {expected_raw_length} Actual: {}",
                decoded.len()
            )));
        }
        Ok(decoded)
    }
}

impl SeekableChunkCodec {
    fn encode_to_impl(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<Hint>,
    ) -> Result<()> {
        let hint = hint
            .ok_or_else(|| DcpError::invalid_argument("Seekable chunk hint must not be null."))?;
        if hint.total_length > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Seekable chunk encode length exceeds array limit: {}",
                hint.total_length
            )));
        }
        let length = hint.total_length as usize;
        let mut data = vec![0u8; length];
        bit_input_stream.read_bytes(&mut data)?;
        let container = self.encode(&data, hint.chunk_size)?;
        bit_output_stream.write_bytes(&container)
    }

    fn decode_from_impl(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<Hint>,
    ) -> Result<()> {
        let mut magic = [0u8; MAGIC_BYTES];
        bit_input_stream.read_bytes(&mut magic)?;
        validate_magic(&magic)?;
        let version = bit_input_stream.read_byte()? as i32;
        if version != i32::from(VERSION) {
            return Err(DcpError::invalid_argument(format!(
                "Unsupported seekable chunk container version: {version}"
            )));
        }
        let chunk_size = read_int_from_stream(bit_input_stream)?;
        let chunk_count = read_int_from_stream(bit_input_stream)?;
        let total_length = read_long_from_stream(bit_input_stream)?;
        validate_header(chunk_size, chunk_count, total_length)?;
        let expected_chunk_count = chunk_count_for(total_length, chunk_size)?;
        if chunk_count != expected_chunk_count {
            return Err(DcpError::invalid_argument(
                "Seekable chunk count does not match container lengths.",
            ));
        }
        if let Some(hint) = hint {
            if hint.total_length != total_length || hint.chunk_size != chunk_size {
                return Err(DcpError::invalid_argument(
                    "Seekable chunk hint does not match container header.",
                ));
            }
        }
        let mut offsets = Vec::with_capacity(chunk_count as usize + 1);
        for _ in 0..=chunk_count {
            offsets.push(read_long_from_stream(bit_input_stream)?);
        }
        validate_offsets(&offsets)?;
        let mut decoded_total = 0i64;
        for index in 0..chunk_count {
            let encoded_length_long = offsets[index as usize + 1] - offsets[index as usize];
            if !(0..=i32::MAX as i64).contains(&encoded_length_long) {
                return Err(DcpError::invalid_argument(
                    "Seekable chunk encoded length out of range.",
                ));
            }
            let encoded_length = encoded_length_long as usize;
            let mut encoded = vec![0u8; encoded_length];
            if let Err(error) = bit_input_stream.read_bytes(&mut encoded) {
                return Err(match error {
                    DcpError::InvalidState(_) => {
                        DcpError::invalid_argument("Truncated seekable chunk container.")
                    }
                    other => other,
                });
            }
            let raw_length = raw_chunk_length(total_length, chunk_size, chunk_count, index);
            let decoded = self.decode_chunk_bytes(&encoded, 0, encoded_length, raw_length)?;
            bit_output_stream.write_bytes(&decoded)?;
            decoded_total += decoded.len() as i64;
        }
        if decoded_total != total_length {
            return Err(DcpError::invalid_argument(format!(
                "Seekable chunk decoded length mismatch. Expected: {total_length} Actual: {decoded_total}"
            )));
        }
        Ok(())
    }
}

impl BitStreamCodec<Hint> for SeekableChunkCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Hint,
    ) -> Result<()> {
        self.encode_to_impl(bit_output_stream, bit_input_stream, Some(hint))
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Hint,
    ) -> Result<()> {
        self.decode_from_impl(bit_input_stream, bit_output_stream, Some(hint))
    }
}

impl BitStreamCodec<Option<Hint>> for SeekableChunkCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<Hint>,
    ) -> Result<()> {
        self.encode_to_impl(bit_output_stream, bit_input_stream, hint)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<Hint>,
    ) -> Result<()> {
        self.decode_from_impl(bit_input_stream, bit_output_stream, hint)
    }
}

/// Immutable container hint: total logical bytes and chunk size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hint {
    total_length: i64,
    chunk_size: i32,
}

impl Hint {
    pub fn new(total_length: i64, chunk_size: i32) -> Result<Self> {
        if total_length < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Total length must be non-negative: {total_length}"
            )));
        }
        if chunk_size <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Chunk size must be positive: {chunk_size}"
            )));
        }
        Ok(Self {
            total_length,
            chunk_size,
        })
    }

    pub const fn total_length(&self) -> i64 {
        self.total_length
    }

    pub const fn chunk_size(&self) -> i32 {
        self.chunk_size
    }
}

pub type SeekableChunkHint = Hint;

impl<H, C: BitStreamCodec<H> + ?Sized> BitStreamCodec<H> for Box<C> {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()> {
        self.as_ref()
            .encode_to(bit_output_stream, bit_input_stream, hint)
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: H,
    ) -> Result<()> {
        self.as_ref()
            .decode_from(bit_input_stream, bit_output_stream, hint)
    }
}

impl fmt::Display for Hint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "SeekableChunkCodec.Hint{{totalLength={}, chunkSize={}}}",
            self.total_length, self.chunk_size
        )
    }
}

struct Layout {
    chunk_size: i32,
    chunk_count: i32,
    total_length: i64,
    payload_start: usize,
    offsets: Vec<i64>,
}

fn build_container(
    total_length: i64,
    chunk_size: i32,
    chunk_count: i32,
    encoded_chunks: &[Vec<u8>],
) -> Result<Vec<u8>> {
    let table_bytes = (i64::from(chunk_count) + 1) * OFFSET_BYTES as i64;
    let mut total_bytes = HEADER_BYTES as i64 + table_bytes;
    for chunk in encoded_chunks {
        total_bytes = total_bytes
            .checked_add(chunk.len() as i64)
            .ok_or_else(|| DcpError::invalid_argument("Seekable chunk container too large."))?;
    }
    if total_bytes > i32::MAX as i64 {
        return Err(DcpError::invalid_argument(format!(
            "Seekable chunk container exceeds array limit: {total_bytes}"
        )));
    }
    let mut container = Vec::with_capacity(total_bytes as usize);
    container.extend_from_slice(&MAGIC);
    container.push(VERSION);
    container.extend_from_slice(&chunk_size.to_be_bytes());
    container.extend_from_slice(&chunk_count.to_be_bytes());
    container.extend_from_slice(&total_length.to_be_bytes());
    let mut offset = 0i64;
    for index in 0..=chunk_count as usize {
        container.extend_from_slice(&offset.to_be_bytes());
        if index < chunk_count as usize {
            offset += encoded_chunks[index].len() as i64;
        }
    }
    for chunk in encoded_chunks {
        container.extend_from_slice(chunk);
    }
    Ok(container)
}

fn parse(container: &[u8]) -> Result<Layout> {
    if container.len() < HEADER_BYTES {
        return Err(DcpError::invalid_argument(
            "Truncated seekable chunk container header.",
        ));
    }
    validate_magic(&container[..MAGIC_BYTES])?;
    let version = i32::from(container[MAGIC_BYTES]);
    if version != i32::from(VERSION) {
        return Err(DcpError::invalid_argument(format!(
            "Unsupported seekable chunk container version: {version}"
        )));
    }
    let mut position = MAGIC_BYTES + VERSION_BYTES;
    let chunk_size = read_int(container, position)?;
    position += BYTES_IN_AN_INT;
    let chunk_count = read_int(container, position)?;
    position += BYTES_IN_AN_INT;
    let total_length = read_long(container, position)?;
    position += BYTES_IN_A_LONG;
    validate_header(chunk_size, chunk_count, total_length)?;
    let expected_chunk_count = chunk_count_for(total_length, chunk_size)?;
    if chunk_count != expected_chunk_count {
        return Err(DcpError::invalid_argument(
            "Seekable chunk count does not match container lengths.",
        ));
    }
    let table_bytes = (i64::from(chunk_count) + 1) * OFFSET_BYTES as i64;
    let payload_start_long = HEADER_BYTES as i64 + table_bytes;
    if payload_start_long > container.len() as i64 {
        return Err(DcpError::invalid_argument(
            "Truncated seekable chunk offset table.",
        ));
    }
    let mut offsets = Vec::with_capacity(chunk_count as usize + 1);
    for _ in 0..=chunk_count {
        offsets.push(read_long(container, position)?);
        position += OFFSET_BYTES;
    }
    validate_offsets(&offsets)?;
    let payload_start = payload_start_long as usize;
    if offsets[chunk_count as usize] > (container.len() - payload_start) as i64 {
        return Err(DcpError::invalid_argument(
            "Truncated seekable chunk payload.",
        ));
    }
    if payload_start as i64 + offsets[chunk_count as usize] != container.len() as i64 {
        return Err(DcpError::invalid_argument(
            "Seekable chunk container has trailing bytes.",
        ));
    }
    Ok(Layout {
        chunk_size,
        chunk_count,
        total_length,
        payload_start,
        offsets,
    })
}

fn validate_header(chunk_size: i32, chunk_count: i32, total_length: i64) -> Result<()> {
    if chunk_size <= 0 {
        return Err(DcpError::invalid_argument(format!(
            "Chunk size must be positive: {chunk_size}"
        )));
    }
    if chunk_count < 0 {
        return Err(DcpError::invalid_argument(format!(
            "Chunk count must be non-negative: {chunk_count}"
        )));
    }
    if total_length < 0 {
        return Err(DcpError::invalid_argument(format!(
            "Total length must be non-negative: {total_length}"
        )));
    }
    Ok(())
}

fn validate_offsets(offsets: &[i64]) -> Result<()> {
    if offsets.is_empty() || offsets[0] != 0 {
        return Err(DcpError::invalid_argument(
            "Seekable chunk offset table must start at zero.",
        ));
    }
    for index in 1..offsets.len() {
        if offsets[index] < offsets[index - 1] {
            return Err(DcpError::invalid_argument(
                "Seekable chunk offsets must be non-decreasing.",
            ));
        }
        let length = offsets[index] - offsets[index - 1];
        if length > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(
                "Seekable chunk encoded length out of range.",
            ));
        }
    }
    Ok(())
}

fn validate_magic(magic: &[u8]) -> Result<()> {
    for index in 0..MAGIC_BYTES {
        if magic.get(index).copied() != Some(MAGIC[index]) {
            return Err(DcpError::invalid_argument(
                "Invalid seekable chunk container magic.",
            ));
        }
    }
    Ok(())
}

fn chunk_count_for(total_length: i64, chunk_size: i32) -> Result<i32> {
    if chunk_size <= 0 {
        return Err(DcpError::invalid_argument(format!(
            "Chunk size must be positive: {chunk_size}"
        )));
    }
    if total_length == 0 {
        return Ok(0);
    }
    let chunk_size = i64::from(chunk_size);
    let count = total_length / chunk_size + if total_length % chunk_size == 0 { 0 } else { 1 };
    if count > i32::MAX as i64 {
        return Err(DcpError::invalid_argument(format!(
            "Seekable chunk count exceeds array limit: {count}"
        )));
    }
    Ok(count as i32)
}

fn raw_chunk_length(total_length: i64, chunk_size: i32, chunk_count: i32, index: i32) -> i32 {
    if index < chunk_count - 1 {
        return chunk_size;
    }
    (total_length - i64::from(chunk_count - 1) * i64::from(chunk_size)) as i32
}

fn chunk_raw_offset(chunk_size: i32, index: i32) -> i64 {
    i64::from(index) * i64::from(chunk_size)
}

fn read_int(source: &[u8], offset: usize) -> Result<i32> {
    let end = offset
        .checked_add(BYTES_IN_AN_INT)
        .ok_or_else(|| DcpError::invalid_argument("Truncated seekable chunk container header."))?;
    let bytes: [u8; 4] = source
        .get(offset..end)
        .ok_or_else(|| DcpError::invalid_argument("Truncated seekable chunk container header."))?
        .try_into()
        .expect("slice length is four");
    Ok(i32::from_be_bytes(bytes))
}

fn read_long(source: &[u8], offset: usize) -> Result<i64> {
    let end = offset
        .checked_add(BYTES_IN_A_LONG)
        .ok_or_else(|| DcpError::invalid_argument("Truncated seekable chunk container header."))?;
    let bytes: [u8; 8] = source
        .get(offset..end)
        .ok_or_else(|| DcpError::invalid_argument("Truncated seekable chunk container header."))?
        .try_into()
        .expect("slice length is eight");
    Ok(i64::from_be_bytes(bytes))
}

fn read_int_from_stream(input: &mut dyn BitInputStream) -> Result<i32> {
    let mut value = 0u32;
    for _ in 0..BYTES_IN_AN_INT {
        value = (value << 8) | u32::from(input.read_byte()?);
    }
    Ok(value as i32)
}

fn read_long_from_stream(input: &mut dyn BitInputStream) -> Result<i64> {
    let mut value = 0u64;
    for _ in 0..BYTES_IN_A_LONG {
        value = (value << 8) | u64::from(input.read_byte()?);
    }
    Ok(value as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::bit::BitStreamCodecSupport;

    struct CopyCodec;

    impl BitStreamCodec<Option<i64>> for CopyCodec {
        fn encode_to(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "CopyCodec")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?)?;
            }
            Ok(())
        }

        fn decode_from(
            &self,
            input: &mut dyn BitInputStream,
            output: &mut dyn BitOutputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "CopyCodec")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?)?;
            }
            Ok(())
        }
    }

    fn sample_inputs() -> Vec<Vec<u8>> {
        let mut skewed = vec![0u8; 129];
        for (index, value) in skewed.iter_mut().enumerate() {
            *value = if index % 11 == 0 { 3 } else { 0 };
        }
        let uniform: Vec<u8> = (0..90).map(|index| (index & 0xFF) as u8).collect();
        vec![vec![], vec![77], skewed, uniform]
    }

    fn expected_chunk_count(length: usize, chunk_size: usize) -> usize {
        if length == 0 {
            0
        } else {
            (length + chunk_size - 1) / chunk_size
        }
    }

    #[test]
    fn array_roundtrip_and_random_access() {
        let codec = SeekableChunkCodec::new(CopyCodec);
        for input in sample_inputs() {
            for chunk_size in [1, 7, 64, 1000] {
                let container = codec.encode(&input, chunk_size).unwrap();
                assert_eq!(
                    codec.chunk_count(&container).unwrap() as usize,
                    expected_chunk_count(input.len(), chunk_size as usize)
                );
                assert_eq!(codec.chunk_size(&container).unwrap(), chunk_size);
                assert_eq!(codec.total_length(&container).unwrap(), input.len() as i64);
                assert_eq!(codec.decode(&container).unwrap(), input);
                for chunk_index in 0..codec.chunk_count(&container).unwrap() {
                    let begin = chunk_index as usize * chunk_size as usize;
                    let end = input.len().min(begin + chunk_size as usize);
                    assert_eq!(
                        codec.decode_chunk(&container, chunk_index).unwrap(),
                        input[begin..end]
                    );
                }
            }
        }
    }

    #[test]
    fn streaming_encode_decode_and_hint_validation() {
        let codec = SeekableChunkCodec::new(CopyCodec);
        let input = b"streamed independent chunks 0123456789".to_vec();
        let mut output = ByteArrayBitOutputStream::new();
        codec
            .encode_to(
                &mut output,
                &mut ByteArrayBitInputStream::new(&input),
                Some(Hint::new(input.len() as i64, 5).unwrap()),
            )
            .unwrap();
        let container = output.into_bytes().unwrap();
        let mut decoded = ByteArrayBitOutputStream::new();
        codec
            .decode_from(
                &mut ByteArrayBitInputStream::new(&container),
                &mut decoded,
                None,
            )
            .unwrap();
        assert_eq!(decoded.into_bytes().unwrap(), input);

        let mut decoded = ByteArrayBitOutputStream::new();
        codec
            .decode_from(
                &mut ByteArrayBitInputStream::new(&container),
                &mut decoded,
                Some(Hint::new(input.len() as i64, 5).unwrap()),
            )
            .unwrap();
        assert_eq!(decoded.into_bytes().unwrap(), input);

        let mut decoded = ByteArrayBitOutputStream::new();
        assert!(codec
            .decode_from(
                &mut ByteArrayBitInputStream::new(&container),
                &mut decoded,
                Some(Hint::new(input.len() as i64, 6).unwrap())
            )
            .is_err());
    }

    #[test]
    fn corruption_and_argument_validation() {
        let codec = SeekableChunkCodec::new(CopyCodec);
        let input = b"corruption checks".to_vec();
        let container = codec.encode(&input, 4).unwrap();

        let mut bad_magic = container.clone();
        bad_magic[0] ^= 0x01;
        assert!(codec.decode(&bad_magic).is_err());
        let mut bad_version = container.clone();
        bad_version[4] = 2;
        assert!(codec.decode(&bad_version).is_err());
        let mut zero_chunk_size = container.clone();
        zero_chunk_size[5] = 0;
        zero_chunk_size[6] = 0;
        zero_chunk_size[7] = 0;
        zero_chunk_size[8] = 0;
        assert!(codec.decode(&zero_chunk_size).is_err());
        assert!(codec.decode(&container[..3]).is_err());
        assert!(codec.decode(&container[..container.len() - 1]).is_err());
        let mut extended = container.clone();
        extended.push(0);
        assert!(codec.decode(&extended).is_err());

        assert!(Hint::new(-1, 4).is_err());
        assert!(Hint::new(4, 0).is_err());
        assert!(codec.encode(&[1, 2, 3], 0).is_err());
        assert!(codec.decode_chunk(&container, -1).is_err());
        assert!(codec
            .decode_chunk(&container, codec.chunk_count(&container).unwrap())
            .is_err());

        let oversized = Hint::new(i64::from(i32::MAX) + 1, 4).unwrap();
        let mut output = ByteArrayBitOutputStream::new();
        assert!(codec
            .encode_to(
                &mut output,
                &mut ByteArrayBitInputStream::new(&[]),
                Some(oversized)
            )
            .is_err());
        let mut output = ByteArrayBitOutputStream::new();
        assert!(codec
            .encode_to(&mut output, &mut ByteArrayBitInputStream::new(&[]), None)
            .is_err());

        let empty = codec.encode(&[], 8).unwrap();
        assert_eq!(codec.chunk_count(&empty).unwrap(), 0);
        assert_eq!(codec.decode(&empty).unwrap(), Vec::<u8>::new());
        let mut output = ByteArrayBitOutputStream::new();
        codec
            .encode_to(
                &mut output,
                &mut ByteArrayBitInputStream::new(&[]),
                Some(Hint::new(0, 8).unwrap()),
            )
            .unwrap();
        assert_eq!(output.into_bytes().unwrap(), empty);
    }
}
