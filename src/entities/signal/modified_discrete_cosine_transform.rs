use super::FastFourierTransform;
use crate::{DcpError, Result};

/// Modified Discrete Cosine Transform (MDCT) and inverse MDCT for lapped audio blocks.
pub struct ModifiedDiscreteCosineTransform;

impl ModifiedDiscreteCosineTransform {
    pub fn forward_fast(frame: &[f64]) -> Result<Vec<f64>> {
        let coefficients = validate_frame(frame)?;
        if coefficients & (coefficients - 1) != 0 {
            return Self::forward(frame);
        }
        let transform_length = 4 * coefficients;
        let mut real = vec![0.0; transform_length];
        let mut imaginary = vec![0.0; transform_length];
        real[..frame.len()].copy_from_slice(frame);
        FastFourierTransform::forward(&mut real, &mut imaginary)?;
        let mut spectrum = vec![0.0; coefficients];
        for k in 0..coefficients {
            let bin = 2 * k + 1;
            let phase = std::f64::consts::PI * (coefficients + 1) as f64 * bin as f64
                / (4.0 * coefficients as f64);
            spectrum[k] = real[bin] * phase.cos() + imaginary[bin] * phase.sin();
        }
        Ok(spectrum)
    }

    pub fn inverse_fast(spectrum: &[f64]) -> Result<Vec<f64>> {
        let coefficients = validate_spectrum(spectrum)?;
        if coefficients & (coefficients - 1) != 0 {
            return Self::inverse(spectrum);
        }
        let transform_length = 4 * coefficients;
        let mut real = vec![0.0; transform_length];
        let mut imaginary = vec![0.0; transform_length];
        for k in 0..coefficients {
            let bin = 2 * k + 1;
            let phase = std::f64::consts::PI * (coefficients + 1) as f64 * bin as f64
                / (4.0 * coefficients as f64);
            let scaled = 4.0 * spectrum[k];
            let cosine = phase.cos();
            let sine = phase.sin();
            real[bin] = scaled * cosine;
            imaginary[bin] = scaled * sine;
            real[transform_length - bin] = scaled * cosine;
            imaginary[transform_length - bin] = -scaled * sine;
        }
        FastFourierTransform::inverse(&mut real, &mut imaginary)?;
        let frame_length = 2 * coefficients;
        let mut frame = vec![0.0; frame_length];
        frame.copy_from_slice(&real[..frame_length]);
        Ok(frame)
    }

    pub fn forward(frame: &[f64]) -> Result<Vec<f64>> {
        let coefficients = validate_frame(frame)?;
        let mut spectrum = vec![0.0; coefficients];
        let scale = std::f64::consts::PI / coefficients as f64;
        for k in 0..coefficients {
            let mut sum = 0.0;
            for (n, &value) in frame.iter().enumerate() {
                sum += value
                    * (scale * (n as f64 + 0.5 + coefficients as f64 / 2.0) * (k as f64 + 0.5))
                        .cos();
            }
            spectrum[k] = sum;
        }
        Ok(spectrum)
    }

    pub fn inverse(spectrum: &[f64]) -> Result<Vec<f64>> {
        let coefficients = validate_spectrum(spectrum)?;
        let mut frame = vec![0.0; 2 * coefficients];
        let scale = std::f64::consts::PI / coefficients as f64;
        let normalization = 2.0 / coefficients as f64;
        for n in 0..frame.len() {
            let mut sum = 0.0;
            for (k, &coefficient) in spectrum.iter().enumerate() {
                sum += coefficient
                    * (scale * (n as f64 + 0.5 + coefficients as f64 / 2.0) * (k as f64 + 0.5))
                        .cos();
            }
            frame[n] = normalization * sum;
        }
        Ok(frame)
    }

    pub fn sine_window(frame_length: i32) -> Result<Vec<f64>> {
        if frame_length <= 0 {
            return Err(DcpError::invalid_argument(
                "Window length must be positive.",
            ));
        }
        let frame_length = frame_length as usize;
        let mut window = vec![0.0; frame_length];
        for (index, value) in window.iter_mut().enumerate() {
            *value = (std::f64::consts::PI / frame_length as f64 * (index as f64 + 0.5)).sin();
        }
        Ok(window)
    }
}

fn validate_frame(frame: &[f64]) -> Result<usize> {
    if frame.len() & 1 != 0 || frame.is_empty() {
        return Err(DcpError::invalid_argument(
            "MDCT frame length must be a positive even number.",
        ));
    }
    Ok(frame.len() / 2)
}

fn validate_spectrum(spectrum: &[f64]) -> Result<usize> {
    if spectrum.is_empty() {
        return Err(DcpError::invalid_argument(
            "MDCT spectrum must not be empty.",
        ));
    }
    Ok(spectrum.len())
}
