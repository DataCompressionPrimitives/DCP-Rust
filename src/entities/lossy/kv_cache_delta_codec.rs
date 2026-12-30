use super::java_max_f32;
use crate::DcpError;
use crate::Result as DcpResult;

const MAXIMUM_QUANTIZED: i32 = 7;

/// Sequence-axis KV-cache delta coding with per-channel int4 quantization and sparse outlier
/// escape lanes.
pub struct KvCacheDeltaCodec;

/// Immutable cache configuration.
#[derive(Clone, Copy, Debug)]
pub struct Hint {
    channels: usize,
    outlier_limit: usize,
}

impl Hint {
    pub fn new(channels: i32, outlier_limit: i32) -> DcpResult<Self> {
        if channels <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Channels must be positive: {channels}"
            )));
        }
        if outlier_limit < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Outlier limit must be non-negative: {outlier_limit}"
            )));
        }
        Ok(Self {
            channels: channels as usize,
            outlier_limit: outlier_limit as usize,
        })
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn outlier_limit(&self) -> usize {
        self.outlier_limit
    }
}

/// Immutable delta-coded cache result.
#[derive(Clone, Debug)]
pub struct Result {
    sequence_length: usize,
    channels: usize,
    outlier_limit: usize,
    channel_scales: Vec<f32>,
    codes: Vec<u8>,
    outlier_counts: Vec<usize>,
    outlier_indices: Vec<usize>,
    outlier_values: Vec<f32>,
}

impl Result {
    #[allow(clippy::too_many_arguments)]
    fn new(
        sequence_length: usize,
        channels: usize,
        outlier_limit: usize,
        channel_scales: Vec<f32>,
        codes: Vec<u8>,
        outlier_counts: Vec<usize>,
        outlier_indices: Vec<usize>,
        outlier_values: Vec<f32>,
    ) -> Self {
        Self {
            sequence_length,
            channels,
            outlier_limit,
            channel_scales,
            codes,
            outlier_counts,
            outlier_indices,
            outlier_values,
        }
    }

    pub fn sequence_length(&self) -> usize {
        self.sequence_length
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn outlier_limit(&self) -> usize {
        self.outlier_limit
    }

    pub fn channel_scales(&self) -> Vec<f32> {
        self.channel_scales.clone()
    }

    pub fn codes(&self) -> Vec<u8> {
        self.codes.clone()
    }

    pub fn outlier_counts(&self) -> Vec<usize> {
        self.outlier_counts.clone()
    }

    pub fn outlier_indices(&self) -> Vec<usize> {
        self.outlier_indices.clone()
    }

    pub fn outlier_values(&self) -> Vec<f32> {
        self.outlier_values.clone()
    }
}

impl KvCacheDeltaCodec {
    pub fn encode(values: &[f32], hint: &Hint) -> DcpResult<Result> {
        let channels = hint.channels();
        if values.len() % channels != 0 {
            return Err(DcpError::invalid_argument(
                "Value count must be a multiple of channels.",
            ));
        }
        let sequence_length = values.len() / channels;
        let outlier_limit = hint.outlier_limit();
        let mut deltas = vec![0.0f32; values.len()];
        for token in 0..sequence_length {
            for channel in 0..channels {
                let index = token * channels + channel;
                let previous = if token == 0 {
                    0.0f32
                } else {
                    values[index - channels]
                };
                deltas[index] = values[index] - previous;
            }
        }
        let mut outlier_counts = vec![0usize; sequence_length];
        let outlier_slots = sequence_length * outlier_limit;
        let mut outlier_indices = vec![0usize; outlier_slots];
        let mut outlier_values = vec![0.0f32; outlier_slots];
        let mut is_outlier = vec![false; values.len()];
        for token in 0..sequence_length {
            let base = token * channels;
            let mut found = 0usize;
            for _ in 0..outlier_limit.min(channels) {
                let mut best: Option<usize> = None;
                let mut best_abs = 0.0f32;
                for channel in 0..channels {
                    let index = base + channel;
                    if is_outlier[index] {
                        continue;
                    }
                    let magnitude = deltas[index].abs();
                    if magnitude > best_abs {
                        best_abs = magnitude;
                        best = Some(index);
                    }
                }
                let Some(best) = best else {
                    break;
                };
                if best_abs == 0.0f32 {
                    break;
                }
                is_outlier[best] = true;
                let slot = token * outlier_limit + found;
                outlier_indices[slot] = best;
                outlier_values[slot] = values[best];
                found += 1;
            }
            outlier_counts[token] = found;
        }
        let mut scales = vec![0.0f32; channels];
        for channel in 0..channels {
            let mut maximum = 0.0f32;
            for token in 0..sequence_length {
                let index = token * channels + channel;
                if !is_outlier[index] {
                    maximum = java_max_f32(maximum, deltas[index].abs());
                }
            }
            scales[channel] = maximum / MAXIMUM_QUANTIZED as f32;
        }
        let mut codes = vec![0u8; values.len()];
        for token in 0..sequence_length {
            for channel in 0..channels {
                let index = token * channels + channel;
                if is_outlier[index] {
                    continue;
                }
                let scale = scales[channel];
                if scale == 0.0f32 {
                    continue;
                }
                let quantized = (-MAXIMUM_QUANTIZED)
                    .max(MAXIMUM_QUANTIZED.min(super::java_round_float(deltas[index] / scale)));
                codes[index] = (quantized as i8) as u8;
            }
        }
        Ok(Result::new(
            sequence_length,
            channels,
            outlier_limit,
            scales,
            codes,
            outlier_counts,
            outlier_indices,
            outlier_values,
        ))
    }

    pub fn decode(result: &Result) -> Vec<f32> {
        let channels = result.channels;
        let mut restored = vec![0.0f32; result.sequence_length * channels];
        for token in 0..result.sequence_length {
            for channel in 0..channels {
                let index = token * channels + channel;
                let delta = (result.codes[index] as i8) as f32 * result.channel_scales[channel];
                restored[index] = (if token == 0 {
                    0.0f32
                } else {
                    restored[index - channels]
                }) + delta;
            }
            for entry in 0..result.outlier_counts[token] {
                let slot = token * result.outlier_limit + entry;
                let index = result.outlier_indices[slot];
                restored[index] = result.outlier_values[slot];
            }
        }
        restored
    }
}

/// Free-function entry point for path-style use as `KvCacheDeltaCodec::encode`.
pub fn encode(values: &[f32], hint: &Hint) -> DcpResult<Result> {
    KvCacheDeltaCodec::encode(values, hint)
}

/// Free-function entry point for path-style use as `KvCacheDeltaCodec::decode`.
pub fn decode(result: &Result) -> Vec<f32> {
    KvCacheDeltaCodec::decode(result)
}
