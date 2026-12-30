use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::Decimal;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Lightweight hyperprior side information: the scale of a Laplace latent residual model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatentHyperprior {
    scale: f64,
}

impl LatentHyperprior {
    pub fn new(scale: f64) -> Result<Self> {
        if !(scale > 0.0) || scale.is_infinite() || scale.is_nan() {
            return Err(DcpError::invalid_argument(
                "Hyperprior scale must be positive and finite.",
            ));
        }
        Ok(Self { scale })
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }
}

impl BitStreamSerializable for LatentHyperprior {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let scale = Decimal::default()
            .read_from(bit_input_stream)?
            .double_value()?;
        Self::new(scale)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        Decimal::from_f64(self.scale)?.write_to(bit_output_stream)
    }
}
