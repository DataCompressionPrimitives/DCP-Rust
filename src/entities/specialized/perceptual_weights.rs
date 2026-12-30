use crate::{DcpError, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct PerceptualWeights {
    weights: Vec<f64>,
}

impl PerceptualWeights {
    pub fn new(weights: &[f64]) -> Result<Self> {
        if weights.is_empty() {
            return Err(DcpError::invalid_argument(
                "Weights must not be null or empty.",
            ));
        }
        let mut copy = vec![0.0; weights.len()];
        for index in 0..weights.len() {
            let weight = weights[index];
            if !(weight > 0.0) || weight.is_infinite() || weight.is_nan() {
                return Err(DcpError::invalid_argument(
                    "Perceptual weights must be positive and finite.",
                ));
            }
            copy[index] = weight;
        }
        Ok(Self { weights: copy })
    }

    pub fn linear(
        bin_count: i32,
        low_frequency_weight: f64,
        high_frequency_weight: f64,
    ) -> Result<Self> {
        if bin_count < 1 {
            return Err(DcpError::invalid_argument("Bin count must be positive."));
        }
        if !(low_frequency_weight > 0.0)
            || !(high_frequency_weight > 0.0)
            || low_frequency_weight.is_infinite()
            || high_frequency_weight.is_infinite()
            || low_frequency_weight.is_nan()
            || high_frequency_weight.is_nan()
        {
            return Err(DcpError::invalid_argument(
                "Endpoint weights must be positive and finite.",
            ));
        }
        let count = bin_count as usize;
        let mut weights = vec![0.0; count];
        for bin in 0..count {
            let fraction = if count == 1 {
                0.0
            } else {
                bin as f64 / (count - 1) as f64
            };
            weights[bin] =
                low_frequency_weight + fraction * (high_frequency_weight - low_frequency_weight);
        }
        Self::new(&weights)
    }

    pub fn size(&self) -> usize {
        self.weights.len()
    }

    pub fn weight(&self, bin: i32) -> Result<f64> {
        if bin < 0 || bin as usize >= self.weights.len() {
            return Err(DcpError::index_out_of_bounds(format!(
                "Perceptual bin out of range: {bin}"
            )));
        }
        Ok(self.weights[bin as usize])
    }

    pub fn masking_threshold(&self, bin: i32, base_threshold: f64) -> Result<f64> {
        Ok(base_threshold / self.weight(bin)?)
    }

    pub fn apply(&self, coefficients: &[f64]) -> Result<Vec<f64>> {
        if coefficients.len() != self.weights.len() {
            return Err(DcpError::invalid_argument(
                "Coefficient count does not match perceptual weights.",
            ));
        }
        let mut result = vec![0.0; coefficients.len()];
        for index in 0..coefficients.len() {
            result[index] = coefficients[index] * self.weights[index];
        }
        Ok(result)
    }

    pub fn inverse(&self, weighted_coefficients: &[f64]) -> Result<Vec<f64>> {
        if weighted_coefficients.len() != self.weights.len() {
            return Err(DcpError::invalid_argument(
                "Coefficient count does not match perceptual weights.",
            ));
        }
        let mut result = vec![0.0; weighted_coefficients.len()];
        for index in 0..weighted_coefficients.len() {
            result[index] = weighted_coefficients[index] / self.weights[index];
        }
        Ok(result)
    }
}
