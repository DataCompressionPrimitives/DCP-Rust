use crate::{DcpError, Result};

pub struct ColorFormatConvertor;

fn java_round(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

fn clamp(value: i32) -> u8 {
    if value < 0 {
        0
    } else if value > 255 {
        255
    } else {
        value as u8
    }
}

impl ColorFormatConvertor {
    pub fn rgb_to_ycbcr(rgb: &[u8]) -> Result<Vec<u8>> {
        if rgb.len() % 3 != 0 {
            return Err(DcpError::invalid_argument(
                "RGB data length must be a multiple of 3.",
            ));
        }
        let mut result = vec![0u8; rgb.len()];
        for index in (0..rgb.len()).step_by(3) {
            let red = rgb[index] as i32;
            let green = rgb[index + 1] as i32;
            let blue = rgb[index + 2] as i32;
            let y = 0.299 * red as f64 + 0.587 * green as f64 + 0.114 * blue as f64;
            let cb = 128.0 - 0.168736 * red as f64 - 0.331264 * green as f64 + 0.5 * blue as f64;
            let cr = 128.0 + 0.5 * red as f64 - 0.418688 * green as f64 - 0.081312 * blue as f64;
            result[index] = clamp(java_round(y));
            result[index + 1] = clamp(java_round(cb));
            result[index + 2] = clamp(java_round(cr));
        }
        Ok(result)
    }

    pub fn ycbcr_to_rgb(ycbcr: &[u8]) -> Result<Vec<u8>> {
        if ycbcr.len() % 3 != 0 {
            return Err(DcpError::invalid_argument(
                "YCbCr data length must be a multiple of 3.",
            ));
        }
        let mut result = vec![0u8; ycbcr.len()];
        for index in (0..ycbcr.len()).step_by(3) {
            let y = ycbcr[index] as f64;
            let cb = ycbcr[index + 1] as f64 - 128.0;
            let cr = ycbcr[index + 2] as f64 - 128.0;
            let red = y + 1.402 * cr;
            let green = y - 0.344136 * cb - 0.714136 * cr;
            let blue = y + 1.772 * cb;
            result[index] = clamp(java_round(red));
            result[index + 1] = clamp(java_round(green));
            result[index + 2] = clamp(java_round(blue));
        }
        Ok(result)
    }

    pub fn rgb_to_grayscale(rgb: &[u8]) -> Result<Vec<u8>> {
        if rgb.len() % 3 != 0 {
            return Err(DcpError::invalid_argument(
                "RGB data length must be a multiple of 3.",
            ));
        }
        let mut gray = vec![0u8; rgb.len() / 3];
        for pixel in 0..gray.len() {
            let red = rgb[pixel * 3] as i32;
            let green = rgb[pixel * 3 + 1] as i32;
            let blue = rgb[pixel * 3 + 2] as i32;
            gray[pixel] = clamp(java_round(
                0.299 * red as f64 + 0.587 * green as f64 + 0.114 * blue as f64,
            ));
        }
        Ok(gray)
    }
}
