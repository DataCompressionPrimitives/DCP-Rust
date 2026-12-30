use crate::{DcpError, Result};

/// 1D wavelet transforms using lifting schemes for even-length signals.
pub struct DiscreteWaveletTransform;

const CDF97_ALPHA: f64 = -1.586134342059924;
const CDF97_BETA: f64 = -0.052980118572961;
const CDF97_GAMMA: f64 = 0.882911075530934;
const CDF97_DELTA: f64 = 0.443506852043971;
const CDF97_K: f64 = 1.230174104914001;

impl DiscreteWaveletTransform {
    pub fn haar_forward(input: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(input)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = input[2 * index];
            odd[index] = input[2 * index + 1] - even[index];
            even[index] += 0.5 * odd[index];
        }
        Ok(pack_double(&even, &odd))
    }

    pub fn haar_inverse(transformed: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(transformed)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = transformed[index] - 0.5 * transformed[half + index];
            odd[index] = transformed[half + index] + even[index];
        }
        Ok(unpack_double(&even, &odd))
    }

    pub fn lift53_forward(input: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(input)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = input[2 * index];
            odd[index] = input[2 * index + 1];
        }
        for index in 0..half {
            odd[index] -= 0.5 * (even[index] + even[(index + 1) % half]);
        }
        for index in 0..half {
            even[index] += 0.25 * (odd[(index + half - 1) % half] + odd[index]);
        }
        Ok(pack_double(&even, &odd))
    }

    pub fn lift53_inverse(transformed: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(transformed)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = transformed[index];
            odd[index] = transformed[half + index];
        }
        for index in 0..half {
            even[index] -= 0.25 * (odd[(index + half - 1) % half] + odd[index]);
        }
        for index in 0..half {
            odd[index] += 0.5 * (even[index] + even[(index + 1) % half]);
        }
        Ok(unpack_double(&even, &odd))
    }

    pub fn lift97_forward(input: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(input)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = input[2 * index];
            odd[index] = input[2 * index + 1];
        }
        for index in 0..half {
            odd[index] += CDF97_ALPHA * (even[index] + even[(index + 1) % half]);
        }
        for index in 0..half {
            even[index] += CDF97_BETA * (odd[index] + odd[(index + half - 1) % half]);
        }
        for index in 0..half {
            odd[index] += CDF97_GAMMA * (even[index] + even[(index + 1) % half]);
        }
        for index in 0..half {
            even[index] += CDF97_DELTA * (odd[index] + odd[(index + half - 1) % half]);
        }
        for index in 0..half {
            even[index] /= CDF97_K;
            odd[index] *= CDF97_K;
        }
        Ok(pack_double(&even, &odd))
    }

    pub fn lift97_inverse(transformed: &[f64]) -> Result<Vec<f64>> {
        let half = validate_even(transformed)?;
        let mut even = vec![0.0; half];
        let mut odd = vec![0.0; half];
        for index in 0..half {
            even[index] = transformed[index] * CDF97_K;
            odd[index] = transformed[half + index] / CDF97_K;
        }
        for index in 0..half {
            even[index] -= CDF97_DELTA * (odd[index] + odd[(index + half - 1) % half]);
        }
        for index in 0..half {
            odd[index] -= CDF97_GAMMA * (even[index] + even[(index + 1) % half]);
        }
        for index in 0..half {
            even[index] -= CDF97_BETA * (odd[index] + odd[(index + half - 1) % half]);
        }
        for index in 0..half {
            odd[index] -= CDF97_ALPHA * (even[index] + even[(index + 1) % half]);
        }
        Ok(unpack_double(&even, &odd))
    }

    pub fn haar_forward_int(input: &[i32]) -> Result<Vec<i32>> {
        let half = validate_even_int(input)?;
        let mut even = vec![0; half];
        let mut odd = vec![0; half];
        for index in 0..half {
            even[index] = input[2 * index];
            odd[index] = input[2 * index + 1].wrapping_sub(even[index]);
            even[index] = even[index].wrapping_add(odd[index] >> 1);
        }
        Ok(pack_int(&even, &odd))
    }

    pub fn haar_inverse_int(transformed: &[i32]) -> Result<Vec<i32>> {
        let half = validate_even_int(transformed)?;
        let mut even = vec![0; half];
        let mut odd = vec![0; half];
        for index in 0..half {
            even[index] = transformed[index];
            odd[index] = transformed[half + index];
        }
        for index in 0..half {
            even[index] = even[index].wrapping_sub(odd[index] >> 1);
        }
        for index in 0..half {
            odd[index] = odd[index].wrapping_add(even[index]);
        }
        Ok(unpack_int(&even, &odd))
    }

    pub fn lift53_forward_int(input: &[i32]) -> Result<Vec<i32>> {
        let half = validate_even_int(input)?;
        let mut even = vec![0; half];
        let mut odd = vec![0; half];
        for index in 0..half {
            even[index] = input[2 * index];
            odd[index] = input[2 * index + 1];
        }
        for index in 0..half {
            let sum = even[index].wrapping_add(even[(index + 1) % half]);
            odd[index] = odd[index].wrapping_sub(sum >> 1);
        }
        for index in 0..half {
            let sum = odd[(index + half - 1) % half]
                .wrapping_add(odd[index])
                .wrapping_add(2);
            even[index] = even[index].wrapping_add(sum >> 2);
        }
        Ok(pack_int(&even, &odd))
    }

    pub fn lift53_inverse_int(transformed: &[i32]) -> Result<Vec<i32>> {
        let half = validate_even_int(transformed)?;
        let mut even = vec![0; half];
        let mut odd = vec![0; half];
        for index in 0..half {
            even[index] = transformed[index];
            odd[index] = transformed[half + index];
        }
        for index in 0..half {
            let sum = odd[(index + half - 1) % half]
                .wrapping_add(odd[index])
                .wrapping_add(2);
            even[index] = even[index].wrapping_sub(sum >> 2);
        }
        for index in 0..half {
            let sum = even[index].wrapping_add(even[(index + 1) % half]);
            odd[index] = odd[index].wrapping_add(sum >> 1);
        }
        Ok(unpack_int(&even, &odd))
    }
}

fn pack_double(even: &[f64], odd: &[f64]) -> Vec<f64> {
    let mut result = Vec::with_capacity(even.len() + odd.len());
    result.extend_from_slice(even);
    result.extend_from_slice(odd);
    result
}

fn unpack_double(even: &[f64], odd: &[f64]) -> Vec<f64> {
    let mut result = vec![0.0; even.len() + odd.len()];
    for index in 0..even.len() {
        result[2 * index] = even[index];
        result[2 * index + 1] = odd[index];
    }
    result
}

fn pack_int(even: &[i32], odd: &[i32]) -> Vec<i32> {
    let mut result = Vec::with_capacity(even.len() + odd.len());
    result.extend_from_slice(even);
    result.extend_from_slice(odd);
    result
}

fn unpack_int(even: &[i32], odd: &[i32]) -> Vec<i32> {
    let mut result = vec![0; even.len() + odd.len()];
    for index in 0..even.len() {
        result[2 * index] = even[index];
        result[2 * index + 1] = odd[index];
    }
    result
}

fn validate_even(input: &[f64]) -> Result<usize> {
    if input.len() % 2 != 0 {
        return Err(DcpError::invalid_argument(format!(
            "Wavelet transform length must be even: {}",
            input.len()
        )));
    }
    Ok(input.len() / 2)
}

fn validate_even_int(input: &[i32]) -> Result<usize> {
    if input.len() % 2 != 0 {
        return Err(DcpError::invalid_argument(format!(
            "Wavelet transform length must be even: {}",
            input.len()
        )));
    }
    Ok(input.len() / 2)
}
