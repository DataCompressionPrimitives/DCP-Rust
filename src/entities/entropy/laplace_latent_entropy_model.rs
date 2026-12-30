use crate::entities::entropy::latent_entropy_model::LatentEntropyModel;
use crate::entities::entropy::latent_hyperprior::LatentHyperprior;
use crate::{DcpError, Result};

/// Laplace-style latent entropy model whose scale comes from hyperprior side information.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaplaceLatentEntropyModel {
    alphabet_size: i32,
    scale: f64,
}

impl LaplaceLatentEntropyModel {
    pub fn new(alphabet_size: i32, scale: f64) -> Result<Self> {
        if alphabet_size < 1 {
            return Err(DcpError::invalid_argument(
                "Alphabet size must be positive.",
            ));
        }
        if !(scale > 0.0) || scale.is_infinite() || scale.is_nan() {
            return Err(DcpError::invalid_argument(
                "Scale must be positive and finite.",
            ));
        }
        Ok(Self {
            alphabet_size,
            scale,
        })
    }

    pub fn with_hyperprior(
        alphabet_size: i32,
        hyperprior: Option<&LatentHyperprior>,
    ) -> Result<Self> {
        let scale = hyperprior.map_or(f64::NAN, LatentHyperprior::scale);
        Self::new(alphabet_size, scale)
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }
}

impl LatentEntropyModel for LaplaceLatentEntropyModel {
    fn alphabet_size(&self) -> i32 {
        self.alphabet_size
    }

    fn probability(&self, symbol: i32) -> f64 {
        if symbol < 0 || symbol >= self.alphabet_size {
            return 0.0;
        }
        (-f64::from(symbol) / self.scale).exp()
    }
}
