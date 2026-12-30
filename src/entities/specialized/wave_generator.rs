use crate::{DcpError, Result};

pub struct WaveGenerator;

impl WaveGenerator {
    pub fn generate_sine(
        samples: i32,
        frequency: f64,
        sample_rate: f64,
        amplitude: f64,
    ) -> Result<Vec<f64>> {
        Self::validate(samples, frequency, sample_rate)?;
        let mut result = vec![0.0; samples as usize];
        for index in 0..samples {
            result[index as usize] = amplitude
                * (2.0 * std::f64::consts::PI * frequency * index as f64 / sample_rate).sin();
        }
        Ok(result)
    }

    pub fn generate_square(
        samples: i32,
        frequency: f64,
        sample_rate: f64,
        amplitude: f64,
    ) -> Result<Vec<f64>> {
        Self::validate(samples, frequency, sample_rate)?;
        let mut result = vec![0.0; samples as usize];
        for index in 0..samples {
            let raw = frequency * index as f64 / sample_rate;
            let phase = raw - raw.floor();
            result[index as usize] = if phase < 0.5 { amplitude } else { -amplitude };
        }
        Ok(result)
    }

    pub fn generate_triangle(
        samples: i32,
        frequency: f64,
        sample_rate: f64,
        amplitude: f64,
    ) -> Result<Vec<f64>> {
        Self::validate(samples, frequency, sample_rate)?;
        let mut result = vec![0.0; samples as usize];
        for index in 0..samples {
            let mut phase = (frequency * index as f64 / sample_rate) % 1.0;
            if phase < 0.0 {
                phase += 1.0;
            }
            result[index as usize] = amplitude
                * if phase < 0.5 {
                    4.0 * phase - 1.0
                } else {
                    3.0 - 4.0 * phase
                };
        }
        Ok(result)
    }

    fn validate(samples: i32, frequency: f64, sample_rate: f64) -> Result<()> {
        if samples < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Samples cannot be negative: {samples}"
            )));
        }
        if !(sample_rate > 0.0) || sample_rate.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Sample rate must be positive and finite.",
            ));
        }
        if frequency.is_nan() || frequency.is_infinite() {
            return Err(DcpError::invalid_argument("Frequency must be finite."));
        }
        Ok(())
    }
}
