use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::arithmetic_coding_engine::ArithmeticCodingEngine;
use crate::entities::entropy::laplace_latent_entropy_model::LaplaceLatentEntropyModel;
use crate::entities::entropy::latent_entropy_model::LatentEntropyModel;
use crate::entities::entropy::latent_hyperprior::LatentHyperprior;
use crate::entities::primitives::{Decimal, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::ZigZagUtil;
use crate::{DcpError, Result};

/// Minimal VAE-style latent residual coder: prediction residuals are scalar-quantized, zigzag-mapped
/// and arithmetic coded with a pluggable latent entropy model. Hyperprior scale side information is
/// serialized before the residual stream.
pub struct LatentResidualCodec;

impl LatentResidualCodec {
    const DEFAULT_ALPHABET_SIZE: i32 = 256;
    const WEIGHT_SCALE: f64 = 1024.0;

    pub fn quantize_residuals(
        latents: &[f64],
        predictions: &[f64],
        step_size: f64,
    ) -> Result<Vec<i32>> {
        if latents.len() != predictions.len() {
            return Err(DcpError::invalid_argument(
                "Latents and predictions must have equal length.",
            ));
        }
        let mut residuals = Vec::with_capacity(latents.len());
        for index in 0..latents.len() {
            residuals.push(latents[index] - predictions[index]);
        }
        quantize(&residuals, step_size)
    }

    pub fn reconstruct(residuals: &[i32], predictions: &[f64], step_size: f64) -> Result<Vec<f64>> {
        if residuals.len() != predictions.len() {
            return Err(DcpError::invalid_argument(
                "Residuals and predictions must have equal length.",
            ));
        }
        let dequantized = dequantize(residuals, step_size)?;
        let mut result = Vec::with_capacity(residuals.len());
        for index in 0..residuals.len() {
            result.push(predictions[index] + dequantized[index]);
        }
        Ok(result)
    }

    pub fn write_to_with_hyperprior(
        output: &mut dyn BitOutputStream,
        latents: &[f64],
        predictions: &[f64],
        step_size: f64,
        hyperprior: &LatentHyperprior,
    ) -> Result<()> {
        validate_step_size(step_size)?;
        Decimal::from_f64(step_size)?.write_to(output)?;
        hyperprior.write_to(output)?;
        let residuals = Self::quantize_residuals(latents, predictions, step_size)?;
        let model = LaplaceLatentEntropyModel::with_hyperprior(
            Self::DEFAULT_ALPHABET_SIZE,
            Some(hyperprior),
        )?;
        Self::write_residuals(output, &residuals, &model)
    }

    pub fn write_to_with_model(
        output: &mut dyn BitOutputStream,
        latents: &[f64],
        predictions: &[f64],
        step_size: f64,
        model: &dyn LatentEntropyModel,
    ) -> Result<()> {
        validate_step_size(step_size)?;
        Decimal::from_f64(step_size)?.write_to(output)?;
        let residuals = Self::quantize_residuals(latents, predictions, step_size)?;
        Self::write_residuals(output, &residuals, model)
    }

    pub fn read_from(input: &mut dyn BitInputStream, predictions: &[f64]) -> Result<Vec<f64>> {
        let step_size = Decimal::default().read_from(input)?.double_value()?;
        let hyperprior = LatentHyperprior::new(1.0)?.read_from(input)?;
        let model = LaplaceLatentEntropyModel::with_hyperprior(
            Self::DEFAULT_ALPHABET_SIZE,
            Some(&hyperprior),
        )?;
        Self::read_predicted(input, predictions, step_size, &model)
    }

    pub fn read_from_with_model(
        input: &mut dyn BitInputStream,
        predictions: &[f64],
        model: &dyn LatentEntropyModel,
    ) -> Result<Vec<f64>> {
        let step_size = Decimal::default().read_from(input)?.double_value()?;
        Self::read_predicted(input, predictions, step_size, model)
    }

    fn read_predicted(
        input: &mut dyn BitInputStream,
        predictions: &[f64],
        step_size: f64,
        model: &dyn LatentEntropyModel,
    ) -> Result<Vec<f64>> {
        let residuals = Self::read_residuals(input, model)?;
        if residuals.len() != predictions.len() {
            return Err(DcpError::invalid_argument(
                "Latent residual count does not match predictions.",
            ));
        }
        Self::reconstruct(&residuals, predictions, step_size)
    }

    pub fn write_residuals(
        output: &mut dyn BitOutputStream,
        residuals: &[i32],
        model: &dyn LatentEntropyModel,
    ) -> Result<()> {
        let weights = Self::normalized_weights(model)?;
        let mut total = 0i64;
        for &weight in &weights {
            total = total.wrapping_add(weight);
        }
        UnsignedInteger::new(residuals.len() as i64, 32)?.write_to(output)?;
        let mut encoder = ArithmeticCodingEngine::Encoder::new(output);
        for &residual in residuals {
            let symbol = ZigZagUtil::zigzag_encode_int(residual);
            if symbol < 0 || symbol as usize >= weights.len() {
                return Err(DcpError::invalid_argument(format!(
                    "Latent residual outside model alphabet: {residual}"
                )));
            }
            let symbol_index = symbol as usize;
            let mut cumulative = 0i64;
            for index in 0..symbol_index {
                cumulative = cumulative.wrapping_add(weights[index]);
            }
            encoder.encode(
                cumulative,
                cumulative.wrapping_add(weights[symbol_index]),
                total,
            )?;
        }
        encoder.finish()?;
        UnsignedInteger::new(0, 32)?.write_to(output)?;
        Ok(())
    }

    pub fn read_residuals(
        input: &mut dyn BitInputStream,
        model: &dyn LatentEntropyModel,
    ) -> Result<Vec<i32>> {
        let count_long = UnsignedInteger::with_size(32)?.read_from(input)?.value();
        if count_long < 0 || count_long > i64::from(i32::MAX) {
            return Err(DcpError::invalid_argument(format!(
                "Latent count out of range: {count_long}"
            )));
        }
        let count = count_long as usize;
        if count == 0 {
            return Ok(Vec::new());
        }
        let weights = Self::normalized_weights(model)?;
        let mut total = 0i64;
        for &weight in &weights {
            total = total.wrapping_add(weight);
        }
        let mut decoder = ArithmeticCodingEngine::Decoder::new(input)?;
        let mut residuals = Vec::with_capacity(count);
        for _ in 0..count {
            let value = decoder.value(total)?;
            let mut cumulative = 0i64;
            let mut symbol: Option<usize> = None;
            for candidate in 0..weights.len() {
                let next = cumulative.wrapping_add(weights[candidate]);
                if value < next {
                    symbol = Some(candidate);
                    decoder.update(cumulative, next, total)?;
                    break;
                }
                cumulative = next;
            }
            let symbol = symbol.ok_or_else(|| {
                DcpError::invalid_argument("Latent entropy model failed to decode symbol.")
            })?;
            residuals.push(ZigZagUtil::zigzag_decode_int(symbol as i32));
        }
        Ok(residuals)
    }

    fn normalized_weights(model: &dyn LatentEntropyModel) -> Result<Vec<i64>> {
        let alphabet_size = model.alphabet_size();
        if alphabet_size < 1 || alphabet_size > (1 << 16) {
            return Err(DcpError::invalid_argument(format!(
                "Unsupported latent alphabet size: {alphabet_size}"
            )));
        }
        let mut weights = Vec::with_capacity(alphabet_size as usize);
        let mut total = 0i64;
        for symbol in 0..alphabet_size {
            let probability = model.probability(symbol);
            if probability.is_nan() || probability.is_infinite() || probability < 0.0 {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid latent probability for symbol: {symbol}"
                )));
            }
            let weight = java_round_i64(probability * Self::WEIGHT_SCALE).max(1);
            weights.push(weight);
            total = total.wrapping_add(weight);
        }
        if total <= 0 || total > (1i64 << 40) {
            return Err(DcpError::invalid_argument(
                "Latent model total weight out of range.",
            ));
        }
        Ok(weights)
    }
}

fn java_round_i64(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    const TWO_TO_THE_63: f64 = 9_223_372_036_854_775_808.0;
    if value >= TWO_TO_THE_63 {
        return i64::MAX;
    }
    if value <= -TWO_TO_THE_63 {
        return i64::MIN;
    }
    (value + 0.5).floor() as i64
}

fn validate_step_size(step_size: f64) -> Result<()> {
    if !(step_size > 0.0) || step_size.is_infinite() {
        return Err(DcpError::invalid_argument(
            "Step size must be positive and finite.",
        ));
    }
    Ok(())
}

fn quantize(values: &[f64], step_size: f64) -> Result<Vec<i32>> {
    validate_step_size(step_size)?;
    let mut result = Vec::with_capacity(values.len());
    for &value in values {
        result.push(quantize_value(value, step_size)?);
    }
    Ok(result)
}

fn quantize_value(value: f64, step_size: f64) -> Result<i32> {
    validate_step_size(step_size)?;
    if value.is_nan() || value.is_infinite() {
        return Err(DcpError::invalid_argument(format!(
            "Value must be finite: {value}"
        )));
    }
    let quantized = java_round_i64(value / step_size);
    if quantized < i64::from(i32::MIN) || quantized > i64::from(i32::MAX) {
        return Err(DcpError::invalid_argument(format!(
            "Quantized value out of range: {quantized}"
        )));
    }
    Ok(quantized as i32)
}

fn dequantize(quantized: &[i32], step_size: f64) -> Result<Vec<f64>> {
    validate_step_size(step_size)?;
    let mut result = Vec::with_capacity(quantized.len());
    for &value in quantized {
        result.push(f64::from(value) * step_size);
    }
    Ok(result)
}
