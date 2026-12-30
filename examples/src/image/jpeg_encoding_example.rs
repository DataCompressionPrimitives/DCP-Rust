//! Encodes a grayscale test image as a baseline JPEG.

use dcp::Result;

use super::jpeg_encoder::JpegEncoder;

pub struct JpegEncodingExample;

pub struct Summary {
    pub width: i32,
    pub height: i32,
    pub jpeg_bytes: usize,
    pub raw_bytes: usize,
}

impl JpegEncodingExample {
    pub fn sample_grayscale(width: i32, height: i32) -> Vec<i32> {
        let mut pixels = vec![0i32; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let dx = x - width / 2;
                let dy = y - height / 2;
                let circle = if dx * dx + dy * dy < 64 { 80 } else { 0 };
                let value = 60 + (x * 160) / width + (y * 60) / height + circle;
                pixels[(y * width + x) as usize] = value.max(0).min(255);
            }
        }
        pixels
    }

    pub fn run() -> Result<Summary> {
        let width = 64;
        let height = 48;
        let pixels = Self::sample_grayscale(width, height);
        let jpeg = JpegEncoder::encode(width, height, &pixels)?;
        Ok(Summary {
            width,
            height,
            jpeg_bytes: jpeg.len(),
            raw_bytes: pixels.len(),
        })
    }
}
