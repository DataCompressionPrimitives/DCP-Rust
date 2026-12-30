//! Minimal 8-bit RGB PNG writer for decoding examples and tests.

use std::io::Write;

use dcp::entities::specialized::PredictiveFilter;
use dcp::{DcpError, Result};

pub struct PngWriter;

impl PngWriter {
    pub fn write_rgb(
        width: i32,
        height: i32,
        rgb: &[i32],
        row_filters: Option<&[i32]>,
    ) -> Result<Vec<u8>> {
        if width <= 0 || height <= 0 {
            return Err(DcpError::invalid_argument("Invalid RGB image dimensions."));
        }
        let width_usize = width as usize;
        let height_usize = height as usize;
        let pixel_count = width_usize
            .checked_mul(height_usize)
            .ok_or_else(|| DcpError::invalid_argument("Invalid RGB image dimensions."))?;
        if rgb.len() != pixel_count {
            return Err(DcpError::invalid_argument("Invalid RGB image dimensions."));
        }
        let mut png = Vec::new();
        png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let mut ihdr = Vec::with_capacity(13);
        write_int(&mut ihdr, width);
        write_int(&mut ihdr, height);
        ihdr.push(8);
        ihdr.push(2);
        ihdr.push(0);
        ihdr.push(0);
        ihdr.push(0);
        write_chunk(&mut png, b"IHDR", &ihdr);
        let mut raw = vec![0u8; height_usize * (1 + width_usize * 3)];
        let mut raw_position = 0usize;
        for y in 0..height_usize {
            let filter = match row_filters {
                Some(filters) if !filters.is_empty() => filters[y % filters.len()],
                _ => 0,
            };
            raw[raw_position] = filter as u8;
            raw_position += 1;
            for x in 0..width_usize {
                let pixel = rgb[y * width_usize + x];
                let r = (pixel >> 16) & 0xFF;
                let g = (pixel >> 8) & 0xFF;
                let b = pixel & 0xFF;
                let left = if x > 0 {
                    rgb[y * width_usize + x - 1]
                } else {
                    0
                };
                let up = if y > 0 {
                    rgb[(y - 1) * width_usize + x]
                } else {
                    0
                };
                let up_left = if x > 0 && y > 0 {
                    rgb[(y - 1) * width_usize + x - 1]
                } else {
                    0
                };
                let left_r = (left >> 16) & 0xFF;
                let left_g = (left >> 8) & 0xFF;
                let left_b = left & 0xFF;
                let up_r = (up >> 16) & 0xFF;
                let up_g = (up >> 8) & 0xFF;
                let up_b = up & 0xFF;
                let up_left_r = (up_left >> 16) & 0xFF;
                let up_left_g = (up_left >> 8) & 0xFF;
                let up_left_b = up_left & 0xFF;
                raw[raw_position] =
                    PredictiveFilter::encode(filter, r, left_r, up_r, up_left_r)? as u8;
                raw[raw_position + 1] =
                    PredictiveFilter::encode(filter, g, left_g, up_g, up_left_g)? as u8;
                raw[raw_position + 2] =
                    PredictiveFilter::encode(filter, b, left_b, up_b, up_left_b)? as u8;
                raw_position += 3;
            }
        }
        let compressed = deflate(&raw)?;
        write_chunk(&mut png, b"IDAT", &compressed);
        write_chunk(&mut png, b"IEND", &[]);
        Ok(png)
    }
}

fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder
        .write_all(data)
        .map_err(|error| DcpError::invalid_argument(format!("PNG DEFLATE failed: {error}")))?;
    encoder
        .finish()
        .map_err(|error| DcpError::invalid_argument(format!("PNG DEFLATE failed: {error}")))
}

fn write_chunk(png: &mut Vec<u8>, chunk_type: &[u8], data: &[u8]) {
    write_int(png, data.len() as i32);
    png.extend_from_slice(chunk_type);
    png.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(chunk_type.len() + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    write_int(png, crc32(&crc_input) as i32);
}

fn write_int(output: &mut Vec<u8>, value: i32) {
    output.extend_from_slice(&value.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
