//! Runs the simplified VVC-style intra frame codec.

use dcp::Result;

use crate::image::jpeg2000_example::psnr_value;
use crate::image::jpeg_encoding_example::JpegEncodingExample;

use super::vvc_frame_codec::VvcFrameCodec;

pub struct VvcFrameExample;

pub struct Summary {
    pub width: i32,
    pub height: i32,
    pub encoded_bytes: usize,
    pub raw_bytes: usize,
    pub psnr: f64,
}

impl VvcFrameExample {
    pub fn psnr(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
        psnr_value(original, reconstructed)
    }

    pub fn run() -> Result<Summary> {
        let width = 64;
        let height = 48;
        let pixels = JpegEncodingExample::sample_grayscale(width, height);
        let encoded = VvcFrameCodec::encode(width, height, &pixels, 6.0)?;
        let decoded = VvcFrameCodec::decode(&encoded)?;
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
