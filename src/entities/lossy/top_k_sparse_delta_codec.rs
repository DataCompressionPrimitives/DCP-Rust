use crate::DcpError;
use crate::Result as DcpResult;

/// Top-k sparse delta encoding with error feedback residual.
pub struct TopKSparseDeltaCodec;

/// Immutable sparse update plus dense residual.
#[derive(Clone, Debug)]
pub struct Result {
    length: usize,
    indices: Vec<usize>,
    values: Vec<f32>,
    residual: Vec<f32>,
}

impl Result {
    fn new(length: usize, indices: Vec<usize>, values: Vec<f32>, residual: Vec<f32>) -> Self {
        Self {
            length,
            indices,
            values,
            residual,
        }
    }

    pub fn length(&self) -> usize {
        self.length
    }

    pub fn indices(&self) -> Vec<usize> {
        self.indices.clone()
    }

    pub fn values(&self) -> Vec<f32> {
        self.values.clone()
    }

    pub fn residual(&self) -> Vec<f32> {
        self.residual.clone()
    }
}

impl TopKSparseDeltaCodec {
    pub fn encode(gradient: &[f32], top_k: i32) -> DcpResult<Result> {
        if top_k < 0 || top_k as usize > gradient.len() {
            return Err(DcpError::invalid_argument(format!(
                "Top-k out of range. k: {top_k} Size: {}",
                gradient.len()
            )));
        }
        let top_k = top_k as usize;
        let mut residual = gradient.to_vec();
        let mut indices = vec![0usize; top_k];
        let mut values = vec![0.0f32; top_k];
        let mut selected = vec![false; gradient.len()];
        for slot in 0..top_k {
            let mut best: Option<usize> = None;
            let mut best_abs = 0.0f32;
            for (index, &value) in gradient.iter().enumerate() {
                if selected[index] {
                    continue;
                }
                let magnitude = value.abs();
                if best.is_none() || magnitude > best_abs {
                    best_abs = magnitude;
                    best = Some(index);
                }
            }
            let best = best.ok_or_else(|| {
                DcpError::invalid_argument("Top-k selection could not find an entry.")
            })?;
            selected[best] = true;
            indices[slot] = best;
            values[slot] = gradient[best];
            residual[best] = 0.0f32;
        }
        Ok(Result::new(gradient.len(), indices, values, residual))
    }

    pub fn decode(result: &Result) -> Vec<f32> {
        let mut dense = vec![0.0f32; result.length];
        for slot in 0..result.indices.len() {
            dense[result.indices[slot]] = result.values[slot];
        }
        dense
    }
}

/// Free-function entry point for path-style use as `TopKSparseDeltaCodec::encode`.
pub fn encode(gradient: &[f32], top_k: i32) -> DcpResult<Result> {
    TopKSparseDeltaCodec::encode(gradient, top_k)
}

/// Free-function entry point for path-style use as `TopKSparseDeltaCodec::decode`.
pub fn decode(result: &Result) -> Vec<f32> {
    TopKSparseDeltaCodec::decode(result)
}
