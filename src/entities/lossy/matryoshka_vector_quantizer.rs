use crate::entities::bit::ProgressiveHint;
use crate::{DcpError, Result};

/// Matryoshka ordered-prefix vector quantization honoring [`ProgressiveHint`] quality layers.
pub struct MatryoshkaVectorQuantizer;

impl MatryoshkaVectorQuantizer {
    pub fn quantize(
        vector: &[f32],
        prefix_dimensions: &[i32],
        hint: &ProgressiveHint,
    ) -> Result<Vec<Vec<f32>>> {
        if prefix_dimensions.is_empty() {
            return Err(DcpError::invalid_argument(
                "Prefix dimensions must not be null or empty.",
            ));
        }
        let mut previous = 0i32;
        let mut allowed_layers = 0usize;
        for (layer, &dimension) in prefix_dimensions.iter().enumerate() {
            if dimension <= previous || dimension as usize > vector.len() {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid prefix dimension at layer {layer}: {dimension}"
                )));
            }
            previous = dimension;
            if hint.allows_quality_layer(layer as i32)? {
                allowed_layers += 1;
            }
        }
        let mut result = Vec::with_capacity(allowed_layers);
        for layer in 0..allowed_layers {
            let dimension = prefix_dimensions[layer] as usize;
            let prefix = &vector[..dimension];
            let quantized = super::group_wise_quantizer::GroupWiseQuantizer::quantize(
                prefix,
                dimension.min(64) as i32,
                super::group_wise_quantizer::Format::Int4,
                0,
            )?;
            result.push(super::group_wise_quantizer::GroupWiseQuantizer::dequantize(
                &quantized,
            ));
        }
        Ok(result)
    }
}
