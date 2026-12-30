//! Simplified VVC-style intra frame codec using DCP primitives.

use dcp::entities::bit::{BitStreamCodec, BitStreamSerializable};
use dcp::entities::codes::RangeCodec;
use dcp::entities::lossy::ScalarQuantizer;
use dcp::entities::primitives::{Decimal, UnsignedInteger};
use dcp::entities::signal::DiscreteCosineTransform;
use dcp::entities::specialized::quadtree::{self, Block};
use dcp::entities::specialized::{IntraPredictor, LoopFilter};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result};

use crate::image::jpeg2000_encoder::{read_varint, write_varint};

const MAGIC: [u8; 7] = *b"DCPVVC\x01";
const MINIMUM_BLOCK: i32 = 4;
const MAXIMUM_BLOCK: i32 = 16;
const LOOP_FILTER_THRESHOLD: i32 = 8;

pub struct VvcFrameCodec;

impl VvcFrameCodec {
    pub fn encode(
        width: i32,
        height: i32,
        pixels: &[i32],
        quantization_step: f64,
    ) -> Result<Vec<u8>> {
        validate(width, height, pixels)?;
        if !(quantization_step > 0.0) || quantization_step.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Quantization step must be positive and finite.",
            ));
        }
        let padded_width = pad(width);
        let padded_height = pad(height);
        let original = pad_frame(width, height, pixels, padded_width, padded_height);
        let mut reconstructed = vec![128i32; (padded_width * padded_height) as usize];
        let blocks = quadtree::partition(
            padded_width,
            padded_height,
            MINIMUM_BLOCK,
            MAXIMUM_BLOCK,
            |block| block_variance(&original, padded_width, block) > 120.0,
        )?;
        let mut varints = Vec::new();
        write_varint(&mut varints, blocks.len() as i32)?;
        for block in &blocks {
            let mut best_mode = IntraPredictor::DC;
            let mut best_sad = i64::MAX;
            for mode in 0..IntraPredictor::MODE_COUNT {
                let prediction = IntraPredictor::predict(
                    &reconstructed,
                    padded_width,
                    padded_height,
                    block.x,
                    block.y,
                    block.size,
                    mode,
                    128,
                )?;
                let mut sad = 0i64;
                for row in 0..block.size as usize {
                    for column in 0..block.size as usize {
                        let target = original[((block.y as usize + row) * padded_width as usize)
                            + block.x as usize
                            + column];
                        sad += i64::from(
                            (target - prediction[row * block.size as usize + column]).abs(),
                        );
                    }
                }
                if sad < best_sad {
                    best_sad = sad;
                    best_mode = mode;
                }
            }
            let prediction = IntraPredictor::predict(
                &reconstructed,
                padded_width,
                padded_height,
                block.x,
                block.y,
                block.size,
                best_mode,
                128,
            )?;
            let size_usize = block.size as usize;
            let mut residual = vec![0.0f64; size_usize * size_usize];
            for row in 0..size_usize {
                for column in 0..size_usize {
                    let target = original[((block.y as usize + row) * padded_width as usize)
                        + block.x as usize
                        + column];
                    let predicted = prediction[row * size_usize + column];
                    residual[row * size_usize + column] = f64::from(target - predicted);
                }
            }
            let transformed = DiscreteCosineTransform::forward_2d(&residual, block.size)?;
            let quantized = ScalarQuantizer::quantize_values(&transformed, quantization_step)?;
            write_varint(&mut varints, block.x)?;
            write_varint(&mut varints, block.y)?;
            write_varint(&mut varints, block.size)?;
            write_varint(&mut varints, best_mode)?;
            for &coefficient in &quantized {
                write_varint(&mut varints, coefficient)?;
            }
            reconstruct_block(
                &mut reconstructed,
                padded_width,
                padded_height,
                block.x,
                block.y,
                block.size,
                best_mode,
                &quantized,
                quantization_step,
            )?;
        }
        let compressed = encode_with_codec(&RangeCodec, &varints, Some(varints.len() as i64))?;
        let mut output = ByteArrayBitOutputStream::new();
        output.write_bytes(&MAGIC)?;
        UnsignedInteger::new(i64::from(width), 16)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(height), 16)?.write_to(&mut output)?;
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
            return Err(DcpError::invalid_argument("Invalid VVC example stream."));
        }
        let width = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let height = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let quantization_step = Decimal::default().read_from(&mut input)?.double_value()?;
        let varint_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        let compressed_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        if width <= 0 || height <= 0 {
            return Err(DcpError::invalid_argument(
                "Invalid VVC example dimensions.",
            ));
        }
        if varint_length < 0 || compressed_length < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid VVC example dimensions.",
            ));
        }
        let mut compressed = vec![0u8; compressed_length as usize];
        input.read_bytes(&mut compressed)?;
        let varint_data =
            decode_with_codec(&RangeCodec, &compressed, Some(i64::from(varint_length)))?;
        let padded_width = pad(width);
        let padded_height = pad(height);
        let mut reconstructed = vec![128i32; (padded_width * padded_height) as usize];
        let mut position = 0usize;
        let block_count = read_varint(&varint_data, &mut position)?;
        if block_count < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid VVC example block count.",
            ));
        }
        for _ in 0..block_count {
            let x = read_varint(&varint_data, &mut position)?;
            let y = read_varint(&varint_data, &mut position)?;
            let size = read_varint(&varint_data, &mut position)?;
            let mode = read_varint(&varint_data, &mut position)?;
            if size <= 0 {
                return Err(DcpError::invalid_argument(
                    "Invalid VVC example block size.",
                ));
            }
            let mut quantized = vec![0i32; (size * size) as usize];
            for coefficient in quantized.iter_mut() {
                *coefficient = read_varint(&varint_data, &mut position)?;
            }
            reconstruct_block(
                &mut reconstructed,
                padded_width,
                padded_height,
                x,
                y,
                size,
                mode,
                &quantized,
                quantization_step,
            )?;
        }
        LoopFilter::deblock(
            &mut reconstructed,
            padded_width,
            padded_height,
            MINIMUM_BLOCK,
            LOOP_FILTER_THRESHOLD,
        )?;
        let mut pixels = vec![0i32; (width * height) as usize];
        for y in 0..height as usize {
            let source_start = y * padded_width as usize;
            pixels[y * width as usize..(y + 1) * width as usize]
                .copy_from_slice(&reconstructed[source_start..source_start + width as usize]);
        }
        Ok(pixels)
    }
}

fn reconstruct_block(
    reconstructed: &mut [i32],
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    size: i32,
    mode: i32,
    quantized: &[i32],
    quantization_step: f64,
) -> Result<()> {
    let prediction = IntraPredictor::predict(reconstructed, width, height, x, y, size, mode, 128)?;
    let coefficients = ScalarQuantizer::dequantize_values(quantized, quantization_step)?;
    let residual = DiscreteCosineTransform::inverse_2d(&coefficients, size)?;
    let size_usize = size as usize;
    for row in 0..size_usize {
        for column in 0..size_usize {
            let index = row * size_usize + column;
            let rounded = java_round(f64::from(prediction[index]) + residual[index]);
            let value = rounded.max(0).min(255) as i32;
            reconstructed[((y as usize + row) * width as usize) + x as usize + column] = value;
        }
    }
    Ok(())
}

fn block_variance(frame: &[i32], width: i32, block: &Block) -> f64 {
    let mut sum = 0.0f64;
    let mut sum_squares = 0.0f64;
    let count = f64::from(block.size * block.size);
    for row in 0..block.size as usize {
        for column in 0..block.size as usize {
            let value = f64::from(
                frame[((block.y as usize + row) * width as usize) + block.x as usize + column],
            );
            sum += value;
            sum_squares += value * value;
        }
    }
    let mean = sum / count;
    sum_squares / count - mean * mean
}

fn pad_frame(
    width: i32,
    height: i32,
    pixels: &[i32],
    padded_width: i32,
    padded_height: i32,
) -> Vec<i32> {
    let mut result = vec![0i32; (padded_width * padded_height) as usize];
    for y in 0..padded_height as usize {
        for x in 0..padded_width as usize {
            let sx = (width as usize - 1).min(x);
            let sy = (height as usize - 1).min(y);
            result[y * padded_width as usize + x] = pixels[sy * width as usize + sx];
        }
    }
    result
}

fn pad(size: i32) -> i32 {
    ((size + MAXIMUM_BLOCK - 1) / MAXIMUM_BLOCK) * MAXIMUM_BLOCK
}

fn validate(width: i32, height: i32, pixels: &[i32]) -> Result<()> {
    if width <= 0 || height <= 0 {
        return Err(DcpError::invalid_argument(
            "Invalid VVC example image dimensions.",
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| DcpError::invalid_argument("Invalid VVC example image dimensions."))?;
    if pixels.len() != expected {
        return Err(DcpError::invalid_argument(
            "Invalid VVC example image dimensions.",
        ));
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
