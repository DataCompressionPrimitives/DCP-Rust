//! Minimal real PNG decoder for non-interlaced 8-bit grayscale, RGB and RGBA images.

use std::io::Read;

use dcp::entities::specialized::PredictiveFilter;
use dcp::{DcpError, Result};

pub struct Image {
    pub width: i32,
    pub height: i32,
    pub argb: Vec<i32>,
}

pub struct PngDecoder;

impl PngDecoder {
    pub fn decode(png: &[u8]) -> Result<Image> {
        if png.len() < 8 {
            return Err(DcpError::invalid_argument("PNG data is too short."));
        }
        let signature = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        if png[..8] != signature {
            return Err(DcpError::invalid_argument("Invalid PNG signature."));
        }
        let mut width: i32 = 0;
        let mut height: i32 = 0;
        let mut color_type: i32 = -1;
        let mut idat: Vec<u8> = Vec::new();
        let mut position = 8usize;
        while position + 12 <= png.len() {
            let length = read_int(png, position);
            if length < 0 || position as i64 + 12 + i64::from(length) > png.len() as i64 {
                return Err(DcpError::invalid_argument("PNG chunk length out of range."));
            }
            let chunk_type = &png[position + 4..position + 8];
            let data_start = position + 8;
            let data_length = length as usize;
            if chunk_type == b"IHDR" {
                if length != 13 {
                    return Err(DcpError::invalid_argument("Invalid IHDR length."));
                }
                width = read_int(png, data_start);
                height = read_int(png, data_start + 4);
                let bit_depth = png[data_start + 8] as i32;
                color_type = png[data_start + 9] as i32;
                let compression = png[data_start + 10] as i32;
                let filter = png[data_start + 11] as i32;
                let interlace = png[data_start + 12] as i32;
                if width <= 0
                    || height <= 0
                    || bit_depth != 8
                    || compression != 0
                    || filter != 0
                    || interlace != 0
                {
                    return Err(DcpError::invalid_argument("Unsupported PNG header."));
                }
                if color_type != 0 && color_type != 2 && color_type != 6 {
                    return Err(DcpError::invalid_argument(format!(
                        "Unsupported PNG color type: {color_type}"
                    )));
                }
            } else if chunk_type == b"IDAT" {
                idat.extend_from_slice(&png[data_start..data_start + data_length]);
            } else if chunk_type == b"IEND" {
                break;
            }
            let crc_input = &png[position + 4..position + 8 + data_length];
            let stored_crc = read_int(png, data_start + data_length);
            if crc32(crc_input) as i32 != stored_crc {
                return Err(DcpError::invalid_argument("PNG chunk CRC mismatch."));
            }
            position += 12 + data_length;
        }
        if width == 0 || height == 0 {
            return Err(DcpError::invalid_argument("PNG missing IHDR."));
        }
        let channels: usize = if color_type == 0 {
            1
        } else if color_type == 2 {
            3
        } else {
            4
        };
        let width_usize = width as usize;
        let height_usize = height as usize;
        let scanline_bytes = width_usize
            .checked_mul(channels)
            .ok_or_else(|| DcpError::invalid_argument("PNG dimensions are too large."))?;
        let expected_size = height_usize
            .checked_mul(scanline_bytes + 1)
            .ok_or_else(|| DcpError::invalid_argument("PNG dimensions are too large."))?;
        let inflated = inflate(&idat, expected_size)?;
        let mut pixels = vec![0u8; height_usize * scanline_bytes];
        for y in 0..height_usize {
            let source = y * (scanline_bytes + 1);
            let filter = i32::from(inflated[source]);
            let row_start = y * scanline_bytes;
            for x in 0..scanline_bytes {
                let value = i32::from(inflated[source + 1 + x]);
                let left = if x >= channels {
                    i32::from(pixels[row_start + x - channels])
                } else {
                    0
                };
                let up = if y > 0 {
                    i32::from(pixels[row_start - scanline_bytes + x])
                } else {
                    0
                };
                let up_left = if x >= channels && y > 0 {
                    i32::from(pixels[row_start - scanline_bytes + x - channels])
                } else {
                    0
                };
                pixels[row_start + x] =
                    PredictiveFilter::decode(filter, value, left, up, up_left)? as u8;
            }
        }
        let mut argb = vec![0i32; width_usize * height_usize];
        for (index, slot) in argb.iter_mut().enumerate() {
            if channels == 1 {
                let gray = i32::from(pixels[index]);
                *slot =
                    (0xFF00_0000u32 | ((gray as u32) << 16) | ((gray as u32) << 8) | gray as u32)
                        as i32;
            } else if channels == 3 {
                let p = index * 3;
                *slot = (0xFF00_0000u32
                    | ((u32::from(pixels[p])) << 16)
                    | ((u32::from(pixels[p + 1])) << 8)
                    | u32::from(pixels[p + 2])) as i32;
            } else {
                let p = index * 4;
                *slot = ((u32::from(pixels[p + 3])) << 24
                    | ((u32::from(pixels[p])) << 16)
                    | ((u32::from(pixels[p + 1])) << 8)
                    | u32::from(pixels[p + 2])) as i32;
            }
        }
        Ok(Image {
            width,
            height,
            argb,
        })
    }
}

fn inflate(compressed: &[u8], expected_size: usize) -> Result<Vec<u8>> {
    let mut decoder = flate2::read::ZlibDecoder::new(compressed);
    let mut result = Vec::with_capacity(expected_size);
    decoder.read_to_end(&mut result).map_err(|error| {
        DcpError::invalid_argument(format!("Invalid PNG DEFLATE stream: {error}"))
    })?;
    if result.len() != expected_size {
        return Err(DcpError::invalid_argument("PNG inflated size mismatch."));
    }
    Ok(result)
}

fn read_int(data: &[u8], offset: usize) -> i32 {
    i32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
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
