//! Decodes a real PNG image exercising all PNG scanline filters.

use dcp::Result;

use super::png_decoder::PngDecoder;
use super::png_writer::PngWriter;

pub struct PngDecodingExample;

pub struct Summary {
    pub width: i32,
    pub height: i32,
    pub png_bytes: usize,
    pub pixels_match: bool,
}

impl PngDecodingExample {
    pub fn sample_image(width: i32, height: i32) -> Vec<i32> {
        let mut pixels = vec![0i32; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let r = (x * 255) / (width - 1).max(1);
                let g = (y * 255) / (height - 1).max(1);
                let b = ((x + y) * 255) / (width + height - 2).max(1);
                pixels[(y * width + x) as usize] = (r << 16) | (g << 8) | b;
            }
        }
        pixels
    }

    pub fn run() -> Result<Summary> {
        let width = 16;
        let height = 12;
        let pixels = Self::sample_image(width, height);
        let png = PngWriter::write_rgb(width, height, &pixels, Some(&[0, 1, 2, 3, 4]))?;
        let decoded = PngDecoder::decode(&png)?;
        let mut pixels_match = decoded.width == width && decoded.height == height;
        let mut index = 0usize;
        while pixels_match && index < pixels.len() {
            pixels_match = (decoded.argb[index] & 0xFFFFFF) == pixels[index];
            index += 1;
        }
        Ok(Summary {
            width: decoded.width,
            height: decoded.height,
            png_bytes: png.len(),
            pixels_match,
        })
    }
}
