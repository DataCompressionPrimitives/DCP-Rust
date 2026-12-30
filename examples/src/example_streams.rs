//! Small shared in-memory adapters used by examples.

use dcp::entities::bit::BitStreamCodec;
use dcp::entities::primitives::Base128Varint;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::BitInputStream;
use dcp::{DcpError, Result};

const MAXIMUM_INT_VARINT_BYTES: u64 = 5;

pub struct ExampleStreams;

impl ExampleStreams {
    pub fn encode<C>(codec: &C, input: &[u8]) -> Result<Vec<u8>>
    where
        C: BitStreamCodec<Option<i64>> + ?Sized,
    {
        encode(codec, input)
    }

    pub fn encode_with_hint<C, H>(codec: &C, hint: H, input: &[u8]) -> Result<Vec<u8>>
    where
        C: BitStreamCodec<H> + ?Sized,
    {
        encode_with_hint(codec, hint, input)
    }

    pub fn decode<C>(codec: &C, encoded: &[u8], length: i64) -> Result<Vec<u8>>
    where
        C: BitStreamCodec<Option<i64>> + ?Sized,
    {
        decode(codec, encoded, length)
    }

    pub fn decode_with_hint<C, H>(codec: &C, hint: H, encoded: &[u8]) -> Result<Vec<u8>>
    where
        C: BitStreamCodec<H> + ?Sized,
    {
        decode_with_hint(codec, hint, encoded)
    }

    pub fn to_varints(values: &[i32]) -> Result<Vec<u8>> {
        to_varints(values)
    }

    pub fn from_varints(data: &[u8], count: i32) -> Result<Vec<i32>> {
        from_varints(data, count)
    }

    pub fn write_varint(output: &mut Vec<u8>, value: i32) -> Result<()> {
        write_varint(output, value)
    }

    pub fn read_varint(data: &[u8], position: &mut usize) -> Result<i32> {
        read_varint(data, position)
    }
}

pub fn encode<C>(codec: &C, input: &[u8]) -> Result<Vec<u8>>
where
    C: BitStreamCodec<Option<i64>> + ?Sized,
{
    encode_with_hint(codec, Some(input.len() as i64), input)
}

pub fn encode_with_hint<C, H>(codec: &C, hint: H, input: &[u8]) -> Result<Vec<u8>>
where
    C: BitStreamCodec<H> + ?Sized,
{
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec.encode_to(&mut output, &mut input_stream, hint)?;
    output.into_bytes()
}

pub fn decode<C>(codec: &C, encoded: &[u8], length: i64) -> Result<Vec<u8>>
where
    C: BitStreamCodec<Option<i64>> + ?Sized,
{
    decode_with_hint(codec, Some(length), encoded)
}

pub fn decode_with_hint<C, H>(codec: &C, hint: H, encoded: &[u8]) -> Result<Vec<u8>>
where
    C: BitStreamCodec<H> + ?Sized,
{
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input, &mut output, hint)?;
    output.into_bytes()
}

pub fn to_varints(values: &[i32]) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    for &value in values {
        Base128Varint::write_signed(&mut output, i64::from(value))?;
    }
    output.into_bytes()
}

pub fn from_varints(data: &[u8], count: i32) -> Result<Vec<i32>> {
    if count < 0 {
        return Err(DcpError::invalid_argument("Count must be non-negative."));
    }
    let mut values = Vec::with_capacity(count as usize);
    let mut input = ByteArrayBitInputStream::new(data);
    for _ in 0..count {
        values.push(read_int_varint(&mut input)?);
    }
    Ok(values)
}

pub fn write_varint(output: &mut Vec<u8>, value: i32) -> Result<()> {
    let mut encoded_output = ByteArrayBitOutputStream::new();
    Base128Varint::write_signed(&mut encoded_output, i64::from(value))?;
    let encoded = encoded_output.into_bytes()?;
    output.extend_from_slice(&encoded);
    Ok(())
}

pub fn read_varint(data: &[u8], position: &mut usize) -> Result<i32> {
    if *position >= data.len() {
        return Err(DcpError::invalid_argument("Truncated varint stream."));
    }
    let start = *position;
    let mut input = ByteArrayBitInputStream::with_range(data, start, data.len() - start);
    let value = read_int_varint(&mut input)?;
    *position = start + input.metrics().bytes_read() as usize;
    Ok(value)
}

fn read_int_varint(input: &mut ByteArrayBitInputStream<'_>) -> Result<i32> {
    let before_bytes = input.metrics().bytes_read();
    let decoded = match Base128Varint::read_signed(input) {
        Ok(value) => value,
        Err(DcpError::InvalidState(_)) => {
            return Err(DcpError::invalid_argument("Truncated varint stream."))
        }
        Err(error) => return Err(error),
    };
    if input.metrics().bytes_read() - before_bytes > MAXIMUM_INT_VARINT_BYTES {
        return Err(DcpError::invalid_argument("Varint too long."));
    }
    if decoded < i64::from(i32::MIN) || decoded > i64::from(i32::MAX) {
        return Err(DcpError::invalid_argument(
            "Varint value is out of int range.",
        ));
    }
    Ok(decoded as i32)
}
