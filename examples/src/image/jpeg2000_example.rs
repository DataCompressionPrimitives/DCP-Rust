//! Runs the simplified JPEG 2000-style wavelet image encoder.

use dcp::{DcpError, Result};

use super::jpeg2000_encoder::Jpeg2000Encoder;
use super::jpeg_encoding_example::JpegEncodingExample;

pub struct Jpeg2000Example;

pub struct Summary {
    pub width: i32,
    pub height: i32,
    pub encoded_bytes: usize,
    pub raw_bytes: usize,
    pub psnr: f64,
}

impl Jpeg2000Example {
    pub fn psnr(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
        psnr_value(original, reconstructed)
    }

    pub fn run() -> Result<Summary> {
        let width = 64;
        let height = 48;
        let pixels = JpegEncodingExample::sample_grayscale(width, height);
        let encoded = Jpeg2000Encoder::encode(width, height, &pixels, 3, 6.0)?;
        let decoded = Jpeg2000Encoder::decode(&encoded)?;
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

pub(crate) fn psnr_value(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
    if original.len() != reconstructed.len() {
        return Err(DcpError::invalid_argument("Image sizes must match."));
    }
    let mut error = 0.0f64;
    for index in 0..original.len() {
        let difference = f64::from(original[index] - reconstructed[index]);
        error += difference * difference;
    }
    let mean_squared_error = error / original.len() as f64;
    if mean_squared_error == 0.0 {
        Ok(f64::INFINITY)
    } else {
        Ok(10.0 * ((255.0 * 255.0) / mean_squared_error).log10())
    }
}
