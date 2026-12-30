use crate::{DcpError, Result};

/// Radix-2 Cooley-Tukey Fast Fourier Transform for power-of-two real/imaginary arrays.
pub struct FastFourierTransform;

impl FastFourierTransform {
    pub fn forward(real: &mut [f64], imaginary: &mut [f64]) -> Result<()> {
        Self::transform(real, imaginary, false)
    }

    pub fn inverse(real: &mut [f64], imaginary: &mut [f64]) -> Result<()> {
        Self::transform(real, imaginary, true)
    }

    fn transform(real: &mut [f64], imaginary: &mut [f64], inverse: bool) -> Result<()> {
        if real.len() != imaginary.len() {
            return Err(DcpError::invalid_argument(
                "Real and imaginary arrays must have the same length.",
            ));
        }
        let length = real.len();
        if length == 0 {
            return Ok(());
        }
        if length & (length - 1) != 0 {
            return Err(DcpError::invalid_argument(format!(
                "FFT length must be a power of two: {length}"
            )));
        }
        let mut reversed: usize = 0;
        for index in 0..length {
            if index < reversed {
                real.swap(index, reversed);
                imaginary.swap(index, reversed);
            }
            let mut bit = length >> 1;
            while bit > 0 && (reversed & bit) != 0 {
                reversed ^= bit;
                bit >>= 1;
            }
            reversed ^= bit;
        }
        let half_length = length >> 1;
        let mut cosine = vec![0.0; half_length];
        let mut sine = vec![0.0; half_length];
        let direction = if inverse { 2.0 } else { -2.0 };
        for index in 0..half_length {
            let angle = direction * std::f64::consts::PI * index as f64 / length as f64;
            cosine[index] = angle.cos();
            sine[index] = angle.sin();
        }
        let mut span = 2;
        while span <= length {
            let half = span >> 1;
            let twiddle_step = length / span;
            let mut offset = 0;
            while offset < length {
                for butterfly in 0..half {
                    let even = offset + butterfly;
                    let odd = even + half;
                    let table_index = butterfly * twiddle_step;
                    let twiddle_real = cosine[table_index];
                    let twiddle_imaginary = sine[table_index];
                    let odd_real = real[odd] * twiddle_real - imaginary[odd] * twiddle_imaginary;
                    let odd_imaginary =
                        real[odd] * twiddle_imaginary + imaginary[odd] * twiddle_real;
                    real[odd] = real[even] - odd_real;
                    imaginary[odd] = imaginary[even] - odd_imaginary;
                    real[even] += odd_real;
                    imaginary[even] += odd_imaginary;
                }
                offset += span;
            }
            span <<= 1;
        }
        if inverse {
            for index in 0..length {
                real[index] /= length as f64;
                imaginary[index] /= length as f64;
            }
        }
        Ok(())
    }
}
