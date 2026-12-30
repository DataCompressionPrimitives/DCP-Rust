//! Grayscale image compression using an adaptive LVQ codebook scheme.

use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::primitives::UnsignedInteger;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::{DcpError, Result};

use super::jpeg2000_example::psnr_value;

pub struct LvqImageExample;

pub struct Summary {
    pub width: i32,
    pub height: i32,
    pub encoded_bytes: usize,
    pub raw_bytes: usize,
    pub psnr: f64,
}

impl LvqImageExample {
    pub fn sample_image(width: i32, height: i32) -> Vec<i32> {
        let mut pixels = vec![0i32; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let dx = x - width / 2;
                let dy = y - height / 2;
                let ring = if (dx * dx + dy * dy - 100).abs() < 40 {
                    90
                } else {
                    0
                };
                let value = 30 + (x * 120) / width + (y * 80) / height + ring;
                pixels[(y * width + x) as usize] = value.max(0).min(255);
            }
        }
        pixels
    }

    pub fn encode(
        width: i32,
        height: i32,
        pixels: &[i32],
        block_size: i32,
        code_count: i32,
        passes: i32,
    ) -> Result<Vec<u8>> {
        if width <= 0
            || height <= 0
            || block_size <= 0
            || width % block_size != 0
            || height % block_size != 0
        {
            return Err(DcpError::invalid_argument(
                "Image dimensions must be multiples of block size.",
            ));
        }
        let expected = width as usize * height as usize;
        if pixels.len() != expected {
            return Err(DcpError::invalid_argument("Invalid LVQ image pixels."));
        }
        let blocks_h = height / block_size;
        let blocks_w = width / block_size;
        let block_count = blocks_h * blocks_w;
        let dimension = block_size * block_size;
        if !(1..=256).contains(&code_count) || block_count < 1 {
            return Err(DcpError::invalid_argument("Invalid LVQ parameters."));
        }
        let dimension_usize = dimension as usize;
        let mut blocks = vec![vec![0.0f64; dimension_usize]; block_count as usize];
        for by in 0..blocks_h {
            for bx in 0..blocks_w {
                let block_index = (by * blocks_w + bx) as usize;
                for y in 0..block_size {
                    for x in 0..block_size {
                        blocks[block_index][(y * block_size + x) as usize] = f64::from(
                            pixels[((by * block_size + y) * width + bx * block_size + x) as usize],
                        );
                    }
                }
            }
        }
        let actual_codes = code_count.min(block_count);
        let mut codebook = vec![vec![0.0f64; dimension_usize]; actual_codes as usize];
        for code in 0..actual_codes {
            let sample =
                (i64::from(code) * i64::from(block_count) / i64::from(actual_codes)) as usize;
            codebook[code as usize].copy_from_slice(&blocks[sample]);
        }
        let learning_rate = 0.15f64;
        for _ in 0..passes {
            for block_index in 0..block_count as usize {
                let block = &blocks[block_index];
                let winner = nearest_code(block, &codebook);
                let weights = &mut codebook[winner];
                for dim in 0..dimension_usize {
                    let difference = block[dim] - weights[dim];
                    weights[dim] +=
                        learning_rate * difference / (1.0 + 0.5 * difference.abs() / 255.0);
                }
            }
        }
        let bits_per_index = bits_per_index(actual_codes);
        let mut output = ByteArrayBitOutputStream::new();
        UnsignedInteger::new(i64::from(width), 16)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(height), 16)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(block_size), 8)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(actual_codes), 8)?.write_to(&mut output)?;
        for vector in &codebook {
            for &value in vector {
                UnsignedInteger::new(i64::from(clamp(value)), 8)?.write_to(&mut output)?;
            }
        }
        for block in &blocks {
            let winner = nearest_code(block, &codebook) as i64;
            UnsignedInteger::new(winner, bits_per_index)?.write_to(&mut output)?;
        }
        output.into_bytes()
    }

    pub fn decode(encoded: &[u8]) -> Result<Vec<i32>> {
        let mut input = ByteArrayBitInputStream::new(encoded);
        let width = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let height = UnsignedInteger::read_with_size(&mut input, 16)?.value() as i32;
        let block_size = UnsignedInteger::read_with_size(&mut input, 8)?.value() as i32;
        let code_count = UnsignedInteger::read_with_size(&mut input, 8)?.value() as i32;
        if code_count < 1
            || block_size < 1
            || width <= 0
            || height <= 0
            || width % block_size != 0
            || height % block_size != 0
        {
            return Err(DcpError::invalid_argument("Invalid LVQ header."));
        }
        let dimension = (block_size * block_size) as usize;
        let mut codebook = vec![vec![0.0f64; dimension]; code_count as usize];
        for vector in codebook.iter_mut() {
            for value in vector.iter_mut() {
                *value = UnsignedInteger::read_with_size(&mut input, 8)?.value() as f64;
            }
        }
        let bits_per_index = bits_per_index(code_count);
        let blocks_w = width / block_size;
        let blocks_h = height / block_size;
        let mut pixels = vec![0i32; (width * height) as usize];
        for by in 0..blocks_h {
            for bx in 0..blocks_w {
                let code =
                    UnsignedInteger::read_with_size(&mut input, bits_per_index)?.value() as i32;
                if code >= code_count {
                    return Err(DcpError::invalid_argument("LVQ index out of range."));
                }
                let vector = &codebook[code as usize];
                for y in 0..block_size {
                    for x in 0..block_size {
                        pixels[((by * block_size + y) * width + bx * block_size + x) as usize] =
                            java_round(vector[(y * block_size + x) as usize]) as i32;
                    }
                }
            }
        }
        Ok(pixels)
    }

    pub fn psnr(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
        psnr_value(original, reconstructed)
    }

    pub fn run() -> Result<Summary> {
        let width = 64;
        let height = 48;
        let pixels = Self::sample_image(width, height);
        let encoded = Self::encode(width, height, &pixels, 4, 32, 4)?;
        let decoded = Self::decode(&encoded)?;
        let psnr = Self::psnr(&pixels, &decoded)?;
        Ok(Summary {
            width,
            height,
            encoded_bytes: encoded.len(),
            raw_bytes: pixels.len(),
            psnr,
        })
    }
}

fn nearest_code(block: &[f64], codebook: &[Vec<f64>]) -> usize {
    let mut winner = 0usize;
    let mut best_distance = distance(block, &codebook[0]);
    for (code, vector) in codebook.iter().enumerate().skip(1) {
        let candidate = distance(block, vector);
        if candidate < best_distance {
            best_distance = candidate;
            winner = code;
        }
    }
    winner
}

fn distance(first: &[f64], second: &[f64]) -> f64 {
    let mut sum = 0.0f64;
    for index in 0..first.len() {
        let difference = first[index] - second[index];
        sum += difference * difference;
    }
    sum.sqrt()
}

fn bits_per_index(code_count: i32) -> usize {
    if code_count <= 1 {
        1
    } else {
        32 - ((code_count - 1) as u32).leading_zeros() as usize
    }
}

fn clamp(value: f64) -> i32 {
    java_round(value).max(0).min(255) as i32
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
