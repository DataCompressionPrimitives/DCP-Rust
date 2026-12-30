use super::{java_max_f32, java_round_float};
use crate::{DcpError, Result};

/// Group-wise tensor quantization with int4, int3 and normal-float (NF4) formats plus sparse
/// outlier escape lanes.
pub struct GroupWiseQuantizer;

const NF4_LEVELS: [f32; 16] = [
    -1.0,
    -0.6961928009986877,
    -0.5250730514526367,
    -0.39491748809814453,
    -0.28444138169288635,
    -0.18477343022823334,
    -0.09105003625154495,
    0.0,
    0.07958029955625534,
    0.16093020141124725,
    0.24611230194568634,
    0.33791524171829224,
    0.44070982933044434,
    0.5626170039176941,
    0.7229568362236023,
    1.0,
];

/// Quantization grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Uniform signed 4-bit levels -7..7.
    Int4,
    /// Uniform signed 3-bit levels -3..3.
    Int3,
    /// 4-bit normal-float lookup levels in [-1, 1], scaled per group.
    Nf4,
}

impl Format {
    pub const INT4: Self = Self::Int4;
    pub const INT3: Self = Self::Int3;
    pub const NF4: Self = Self::Nf4;
}

/// Immutable quantized representation.
#[derive(Clone, Debug)]
pub struct Quantized {
    value_count: usize,
    group_size: usize,
    format: Format,
    outlier_limit: i32,
    scales: Vec<f32>,
    codes: Vec<u8>,
    outlier_counts: Vec<usize>,
    outlier_indices: Vec<usize>,
    outlier_values: Vec<f32>,
}

impl Quantized {
    fn new(
        value_count: usize,
        group_size: usize,
        format: Format,
        outlier_limit: i32,
        scales: Vec<f32>,
        codes: Vec<u8>,
        outlier_counts: Vec<usize>,
        outlier_indices: Vec<usize>,
        outlier_values: Vec<f32>,
    ) -> Self {
        Self {
            value_count,
            group_size,
            format,
            outlier_limit,
            scales,
            codes,
            outlier_counts,
            outlier_indices,
            outlier_values,
        }
    }

    pub fn value_count(&self) -> usize {
        self.value_count
    }

    pub fn group_size(&self) -> usize {
        self.group_size
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn outlier_limit(&self) -> i32 {
        self.outlier_limit
    }

    pub fn group_count(&self) -> usize {
        self.scales.len()
    }

    pub fn scales(&self) -> Vec<f32> {
        self.scales.clone()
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

impl GroupWiseQuantizer {
    pub fn quantize(
        values: &[f32],
        group_size: i32,
        format: Format,
        outlier_limit: i32,
    ) -> Result<Quantized> {
        if group_size <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Group size must be positive: {group_size}"
            )));
        }
        if outlier_limit < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Outlier limit must be non-negative: {outlier_limit}"
            )));
        }
        let group_size = group_size as usize;
        let group_count = if values.is_empty() {
            0
        } else {
            values.len() / group_size + usize::from(values.len() % group_size != 0)
        };
        let mut scales = vec![0.0f32; group_count];
        let mut codes = vec![0u8; values.len()];
        let mut outlier_counts = vec![0usize; group_count];
        let mut outlier_indices = vec![0usize; values.len()];
        let mut outlier_values = vec![0.0f32; values.len()];
        let maximum_quantized: i32 = match format {
            Format::Int3 => 3,
            Format::Int4 | Format::Nf4 => 7,
        };
        for group in 0..group_count {
            let start = group * group_size;
            let end = values.len().min(start + group_size);
            let length = end - start;
            let mut is_outlier = vec![false; length];
            let mut outlier_position = 0usize;
            let selection_count = (outlier_limit as usize).min(length);
            for _ in 0..selection_count {
                let mut best: Option<usize> = None;
                let mut best_abs = 0.0f32;
                for index in 0..length {
                    if is_outlier[index] {
                        continue;
                    }
                    let magnitude = values[start + index].abs();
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
                let flat = start + best;
                outlier_indices[start + outlier_position] = flat;
                outlier_values[start + outlier_position] = values[flat];
                outlier_position += 1;
            }
            outlier_counts[group] = outlier_position;
            let mut maximum = 0.0f32;
            for index in 0..length {
                if !is_outlier[index] {
                    maximum = java_max_f32(maximum, values[start + index].abs());
                }
            }
            if format == Format::Nf4 {
                scales[group] = maximum;
                for index in 0..length {
                    if is_outlier[index] {
                        continue;
                    }
                    let normalized = if maximum == 0.0 {
                        0.0
                    } else {
                        values[start + index] / maximum
                    };
                    codes[start + index] = Self::nearest_nf4_index(normalized) as u8;
                }
            } else {
                let scale = if maximum == 0.0 {
                    0.0
                } else {
                    maximum / maximum_quantized as f32
                };
                scales[group] = scale;
                for index in 0..length {
                    if is_outlier[index] {
                        continue;
                    }
                    let quantized = if scale == 0.0 {
                        0
                    } else {
                        let rounded = java_round_float(values[start + index] / scale);
                        (-maximum_quantized).max(maximum_quantized.min(rounded))
                    };
                    codes[start + index] = (quantized as i8) as u8;
                }
            }
        }
        Ok(Quantized::new(
            values.len(),
            group_size,
            format,
            outlier_limit,
            scales,
            codes,
            outlier_counts,
            outlier_indices,
            outlier_values,
        ))
    }

    pub fn dequantize(quantized: &Quantized) -> Vec<f32> {
        let mut result = vec![0.0f32; quantized.value_count];
        for group in 0..quantized.group_count() {
            let start = group * quantized.group_size;
            let end = quantized.value_count.min(start + quantized.group_size);
            let scale = quantized.scales[group];
            for index in start..end {
                if quantized.format == Format::Nf4 {
                    result[index] = NF4_LEVELS[(quantized.codes[index] & 0xFF) as usize] * scale;
                } else {
                    result[index] = (quantized.codes[index] as i8) as f32 * scale;
                }
            }
            let outlier_count = quantized.outlier_counts[group];
            for entry in 0..outlier_count {
                let flat = start + entry;
                result[quantized.outlier_indices[flat]] = quantized.outlier_values[flat];
            }
        }
        result
    }

    fn nearest_nf4_index(value: f32) -> usize {
        let mut best = 0usize;
        let mut best_distance = f32::MAX;
        for (index, &level) in NF4_LEVELS.iter().enumerate() {
            let distance = (value - level).abs();
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        best
    }
}

/// Free-function entry points for path-style use as `GroupWiseQuantizer::quantize`.
pub fn quantize(
    values: &[f32],
    group_size: i32,
    format: Format,
    outlier_limit: i32,
) -> Result<Quantized> {
    GroupWiseQuantizer::quantize(values, group_size, format, outlier_limit)
}

/// Free-function entry point for path-style use as `GroupWiseQuantizer::dequantize`.
pub fn dequantize(quantized: &Quantized) -> Vec<f32> {
    GroupWiseQuantizer::dequantize(quantized)
}
