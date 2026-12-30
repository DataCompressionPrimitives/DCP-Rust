//! Shared reconstruction quality metrics used by runnable coding examples.

use dcp::{DcpError, Result};

pub struct ExampleMetrics;

impl ExampleMetrics {
    pub fn psnr(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
        psnr(original, reconstructed)
    }

    pub fn snr(original: &[i16], reconstructed: &[i16]) -> Result<f64> {
        snr(original, reconstructed)
    }

    pub fn relative_error(expected: &[f32], actual: &[f32]) -> Result<f64> {
        relative_error(expected, actual)
    }
}

pub fn psnr(original: &[i32], reconstructed: &[i32]) -> Result<f64> {
    if original.len() != reconstructed.len() {
        return Err(DcpError::invalid_argument("Image sizes must match."));
    }
    let mut error = 0.0f64;
    for (&original_value, &reconstructed_value) in original.iter().zip(reconstructed.iter()) {
        let difference = original_value.wrapping_sub(reconstructed_value) as f64;
        error += difference * difference;
    }
    let mean_squared_error = error / original.len() as f64;
    if mean_squared_error == 0.0 {
        Ok(f64::INFINITY)
    } else {
        Ok(10.0 * ((255.0 * 255.0) / mean_squared_error).log10())
    }
}

pub fn snr(original: &[i16], reconstructed: &[i16]) -> Result<f64> {
    if original.len() != reconstructed.len() {
        return Err(DcpError::invalid_argument("Audio sizes must match."));
    }
    let mut signal = 0.0f64;
    let mut noise = 0.0f64;
    for (&original_value, &reconstructed_value) in original.iter().zip(reconstructed.iter()) {
        signal += (original_value as f64) * (original_value as f64);
        let difference = (original_value as i32 - reconstructed_value as i32) as f64;
        noise += difference * difference;
    }
    if noise == 0.0 {
        Ok(f64::INFINITY)
    } else {
        Ok(10.0 * (signal / noise).log10())
    }
}

pub fn relative_error(expected: &[f32], actual: &[f32]) -> Result<f64> {
    if expected.len() != actual.len() {
        return Err(DcpError::invalid_argument("Vector sizes must match."));
    }
    let mut error_squared = 0.0f64;
    let mut signal_squared = 0.0f64;
    for (&expected_value, &actual_value) in expected.iter().zip(actual.iter()) {
        let difference = (expected_value - actual_value) as f64;
        error_squared += difference * difference;
        signal_squared += (expected_value as f64) * (expected_value as f64);
    }
    if signal_squared == 0.0 {
        Ok(0.0)
    } else {
        Ok((error_squared / signal_squared).sqrt())
    }
}
