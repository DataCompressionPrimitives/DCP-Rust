//! Simplified JPEG 2000-style grayscale image codec using DCP primitives.

use dcp::entities::bit::{BitStreamCodec, BitStreamSerializable};
use dcp::entities::codes::RangeCodec;
use dcp::entities::lossy::ScalarQuantizer;
use dcp::entities::primitives::{Base128Varint, Decimal, UnsignedInteger};
use dcp::entities::signal::DiscreteWaveletTransform;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result};

const MAGIC: [u8; 7] = *b"DCPJ2K\x01";

pub struct Jpeg2000Encoder;

impl Jpeg2000Encoder {
    pub fn encode(
        width: i32,
        height: i32,
        pixels: &[i32],
        levels: i32,
        quantization_step: f64,
    ) -> Result<Vec<u8>> {
        if width <= 0 || height <= 0 {
            return Err(DcpError::invalid_argument(
                "Invalid grayscale image dimensions.",
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| DcpError::invalid_argument("Invalid grayscale image dimensions."))?;
        if pixels.len() != expected {
            return Err(DcpError::invalid_argument(
                "Invalid grayscale image dimensions.",
            ));
        }
        if !(1..=4).contains(&levels) {
            return Err(DcpError::invalid_argument(
                "Wavelet levels must be in range 1-4.",
            ));
        }
        let padded_width = pad(width, levels);
        let padded_height = pad(height, levels);
        let padded_width_usize = padded_width as usize;
        let padded_height_usize = padded_height as usize;
        let mut coefficients = vec![0.0f64; padded_width_usize * padded_height_usize];
        for y in 0..padded_height_usize {
            for x in 0..padded_width_usize {
                coefficients[y * padded_width_usize + x] = f64::from(
                    pixels[(height as usize - 1).min(y) * width as usize
                        + (width as usize - 1).min(x)]
                        & 0xFF,
                );
            }
        }
        forward_levels(
            &mut coefficients,
            padded_width_usize,
            padded_height_usize,
            levels as usize,
        )?;
        let quantized = ScalarQuantizer::quantize_values(&coefficients, quantization_step)?;
        let varints = to_varints(&quantized)?;
        let compressed = encode_with_codec(&RangeCodec, &varints, Some(varints.len() as i64))?;
        let mut output = ByteArrayBitOutputStream::new();
        output.write_bytes(&MAGIC)?;
        UnsignedInteger::new(i64::from(width), 16)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(height), 16)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(levels), 8)?.write_to(&mut output)?;
        Decimal::from_f64(quantization_step)?.write_to(&mut output)?;
        UnsignedInteger::new(varints.len() as i64, 32)?.write_to(&mut output)?;
        UnsignedInteger::new(compressed.len() as i64, 32)?.write_to(&mut output)?;
        output.write_bytes(&compressed)?;
        output.into_bytes()
    }

    pub fn decode(encoded: &[u8]) -> Result<Vec<i32>> {
        let mut input = ByteArrayBitInputStream::new(encoded);
        let mut magic = [0u8; 7];
        input.read_bytes(&mut magic)?;
        if magic != MAGIC {
            return Err(DcpError::invalid_argument(
                "Invalid JPEG 2000 example stream.",
            ));
        }
        let width = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let height = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let levels = UnsignedInteger::read_with_size(&mut input, 8)?.value() as i32;
        let step = Decimal::default().read_from(&mut input)?.double_value()?;
        let varint_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        let compressed_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        if width < 1 || height < 1 || !(1..=4).contains(&levels) {
            return Err(DcpError::invalid_argument(
                "Invalid JPEG 2000 example header.",
            ));
        }
        if varint_length < 0 || compressed_length < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid JPEG 2000 example header.",
            ));
        }
        let mut compressed = vec![0u8; compressed_length as usize];
        input.read_bytes(&mut compressed)?;
        let varints = decode_with_codec(&RangeCodec, &compressed, Some(i64::from(varint_length)))?;
        let padded_width = pad(width, levels) as usize;
        let padded_height = pad(height, levels) as usize;
        let quantized = from_varints(&varints, padded_width * padded_height)?;
        let mut coefficients = ScalarQuantizer::dequantize_values(&quantized, step)?;
        inverse_levels(
            &mut coefficients,
            padded_width,
            padded_height,
            levels as usize,
        )?;
        let mut pixels = vec![0i32; (width as usize) * (height as usize)];
        for y in 0..height as usize {
            for x in 0..width as usize {
                pixels[y * width as usize + x] = clamp_pixel(coefficients[y * padded_width + x]);
            }
        }
        Ok(pixels)
    }
}

fn pad(size: i32, levels: i32) -> i32 {
    let multiple = 1i32 << levels;
    ((size + multiple - 1) / multiple) * multiple
}

fn forward_levels(data: &mut [f64], width: usize, height: usize, levels: usize) -> Result<()> {
    if levels == 0 {
        return Ok(());
    }
    forward_2d(data, width, height)?;
    let half_width = width / 2;
    let half_height = height / 2;
    let mut approximation = vec![0.0f64; half_width * half_height];
    for y in 0..half_height {
        approximation[y * half_width..(y + 1) * half_width]
            .copy_from_slice(&data[y * width..y * width + half_width]);
    }
    forward_levels(&mut approximation, half_width, half_height, levels - 1)?;
    for y in 0..half_height {
        data[y * width..y * width + half_width]
            .copy_from_slice(&approximation[y * half_width..(y + 1) * half_width]);
    }
    Ok(())
}

fn inverse_levels(data: &mut [f64], width: usize, height: usize, levels: usize) -> Result<()> {
    if levels == 0 {
        return Ok(());
    }
    let half_width = width / 2;
    let half_height = height / 2;
    let mut approximation = vec![0.0f64; half_width * half_height];
    for y in 0..half_height {
        approximation[y * half_width..(y + 1) * half_width]
            .copy_from_slice(&data[y * width..y * width + half_width]);
    }
    inverse_levels(&mut approximation, half_width, half_height, levels - 1)?;
    for y in 0..half_height {
        data[y * width..y * width + half_width]
            .copy_from_slice(&approximation[y * half_width..(y + 1) * half_width]);
    }
    inverse_2d(data, width, height)
}

fn forward_2d(data: &mut [f64], width: usize, height: usize) -> Result<()> {
    for y in 0..height {
        let row = data[y * width..(y + 1) * width].to_vec();
        let transformed = DiscreteWaveletTransform::lift97_forward(&row)?;
        data[y * width..(y + 1) * width].copy_from_slice(&transformed);
    }
    let mut column = vec![0.0f64; height];
    for x in 0..width {
        for y in 0..height {
            column[y] = data[y * width + x];
        }
        let transformed = DiscreteWaveletTransform::lift97_forward(&column)?;
        for y in 0..height {
            data[y * width + x] = transformed[y];
        }
    }
    Ok(())
}

fn inverse_2d(data: &mut [f64], width: usize, height: usize) -> Result<()> {
    let mut column = vec![0.0f64; height];
    for x in 0..width {
        for y in 0..height {
            column[y] = data[y * width + x];
        }
        let inverse = DiscreteWaveletTransform::lift97_inverse(&column)?;
        for y in 0..height {
            data[y * width + x] = inverse[y];
        }
    }
    for y in 0..height {
        let row = data[y * width..(y + 1) * width].to_vec();
        let inverse = DiscreteWaveletTransform::lift97_inverse(&row)?;
        data[y * width..(y + 1) * width].copy_from_slice(&inverse);
    }
    Ok(())
}

fn encode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    input: &[u8],
    hint: Option<i64>,
) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec.encode_to(&mut output, &mut input_stream, hint)?;
    output.into_bytes()
}

fn decode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    encoded: &[u8],
    hint: Option<i64>,
) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input_stream, &mut output, hint)?;
    output.into_bytes()
}

pub(crate) fn to_varints(values: &[i32]) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    for &value in values {
        Base128Varint::write_signed(&mut output, i64::from(value))?;
    }
    output.into_bytes()
}

pub(crate) fn from_varints(data: &[u8], count: usize) -> Result<Vec<i32>> {
    let mut values = Vec::with_capacity(count);
    let mut input = ByteArrayBitInputStream::new(data);
    for _ in 0..count {
        let before = input.metrics().bytes_read();
        let decoded = Base128Varint::read_signed(&mut input).map_err(|error| {
            DcpError::invalid_argument(format!("Truncated varint stream: {error}"))
        })?;
        if input.metrics().bytes_read() - before > 5 {
            return Err(DcpError::invalid_argument("Varint too long."));
        }
        if decoded < i64::from(i32::MIN) || decoded > i64::from(i32::MAX) {
            return Err(DcpError::invalid_argument(
                "Varint value is out of int range.",
            ));
        }
        values.push(decoded as i32);
    }
    Ok(values)
}

pub(crate) fn write_varint(output: &mut Vec<u8>, value: i32) -> Result<()> {
    let mut encoded_output = ByteArrayBitOutputStream::new();
    Base128Varint::write_signed(&mut encoded_output, i64::from(value))?;
    let encoded = encoded_output.into_bytes()?;
    output.extend_from_slice(&encoded);
    Ok(())
}

pub(crate) fn read_varint(data: &[u8], position: &mut usize) -> Result<i32> {
    if *position >= data.len() {
        return Err(DcpError::invalid_argument("Truncated varint stream."));
    }
    let start = *position;
    let mut input = ByteArrayBitInputStream::with_range(data, start, data.len() - start);
    let before = input.metrics().bytes_read();
    let decoded = Base128Varint::read_signed(&mut input)
        .map_err(|error| DcpError::invalid_argument(format!("Truncated varint stream: {error}")))?;
    let read = input.metrics().bytes_read();
    if read - before > 5 {
        return Err(DcpError::invalid_argument("Varint too long."));
    }
    if decoded < i64::from(i32::MIN) || decoded > i64::from(i32::MAX) {
        return Err(DcpError::invalid_argument(
            "Varint value is out of int range.",
        ));
    }
    *position = start + read as usize;
    Ok(decoded as i32)
}

fn clamp_pixel(value: f64) -> i32 {
    let rounded = java_round(value);
    rounded.max(0).min(255) as i32
}

fn java_round(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            i64::MAX
        } else {
            i64::MIN
        };
    }
    (value + 0.5).floor() as i64
}
