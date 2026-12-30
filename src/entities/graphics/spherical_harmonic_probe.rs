use crate::{DcpError, Result};

/// Order-2 real spherical-harmonic lightmap probe with 9 immutable coefficients.
#[derive(Clone, Debug)]
pub struct SphericalHarmonicProbe {
    coefficients: Vec<f32>,
}

impl SphericalHarmonicProbe {
    pub const COEFFICIENT_COUNT: usize = 9;

    pub fn new(coefficients: &[f32]) -> Result<Self> {
        if coefficients.len() != Self::COEFFICIENT_COUNT {
            return Err(DcpError::invalid_argument(
                "Spherical-harmonic probe requires 9 coefficients.",
            ));
        }
        for &coefficient in coefficients {
            if !coefficient.is_finite() {
                return Err(DcpError::invalid_argument(
                    "Probe coefficients must be finite.",
                ));
            }
        }
        Ok(Self {
            coefficients: coefficients.to_vec(),
        })
    }

    pub fn coefficients(&self) -> Vec<f32> {
        self.coefficients.clone()
    }

    /// Evaluates irradiance along a direction; the direction is normalized internally.
    pub fn evaluate(&self, x: f32, y: f32, z: f32) -> Result<f64> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(DcpError::invalid_argument(
                "Probe direction must be finite.",
            ));
        }
        let length = (f64::from(x) * f64::from(x)
            + f64::from(y) * f64::from(y)
            + f64::from(z) * f64::from(z))
        .sqrt();
        if length == 0.0 {
            return Err(DcpError::invalid_argument(
                "Probe direction must be non-zero.",
            ));
        }
        let nx = f64::from(x) / length;
        let ny = f64::from(y) / length;
        let nz = f64::from(z) / length;
        let c = |index: usize| f64::from(self.coefficients[index]);
        let mut value = c(0) * 0.28209479177387814;
        value += c(1) * 0.4886025119029199 * ny;
        value += c(2) * 0.4886025119029199 * nz;
        value += c(3) * 0.4886025119029199 * nx;
        value += c(4) * 1.0925484305920792 * nx * ny;
        value += c(5) * 1.0925484305920792 * ny * nz;
        value += c(6) * 0.31539156525252005 * (3.0 * nz * nz - 1.0);
        value += c(7) * 1.0925484305920792 * nx * nz;
        value += c(8) * 0.5462742152960396 * (nx * nx - ny * ny);
        Ok(value)
    }
}
