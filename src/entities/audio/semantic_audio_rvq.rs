use crate::entities::bit::{BitStreamSerializable, ProgressiveHint};
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

use super::factorized_rvq::FactorizedRvq;

const DIMENSION_BITS: usize = 16;
const TOKEN_BITS: usize = 16;
const COUNT_BITS: usize = 8;
const MAXIMUM_DIMENSION: i32 = (1 << DIMENSION_BITS) - 1;
const MAXIMUM_COUNT: i32 = (1 << COUNT_BITS) - 1;
const MAXIMUM_INDEX: i32 = SKIP_TOKEN - 1;

/// Semantic-first multi-scale audio RVQ frame coding.
pub struct SemanticAudioRvq;

/// A single semantic-first multi-scale RVQ frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    dimension: i32,
    semantic_index: i32,
    scale_indices: Vec<Vec<i32>>,
}

impl Frame {
    pub fn new(dimension: i32, semantic_index: i32, scale_indices: Vec<Vec<i32>>) -> Result<Self> {
        if dimension <= 0 || dimension > MAXIMUM_DIMENSION {
            return Err(DcpError::invalid_argument(format!(
                "Dimension must be in range 1-{MAXIMUM_DIMENSION}."
            )));
        }
        if semantic_index < 0 || semantic_index > MAXIMUM_INDEX {
            return Err(DcpError::invalid_argument(
                "Semantic index is out of range.",
            ));
        }
        if scale_indices.len() > MAXIMUM_COUNT as usize {
            return Err(DcpError::invalid_argument("Scale token list is invalid."));
        }
        for scale in &scale_indices {
            if scale.len() > MAXIMUM_COUNT as usize {
                return Err(DcpError::invalid_argument(
                    "Scale stage token list is invalid.",
                ));
            }
            for &token in scale {
                if token != FactorizedRvq::SKIP && !(0..=MAXIMUM_INDEX).contains(&token) {
                    return Err(DcpError::invalid_argument("Scale token is out of range."));
                }
            }
        }
        Ok(Self {
            dimension,
            semantic_index,
            scale_indices,
        })
    }

    pub fn dimension(&self) -> i32 {
        self.dimension
    }

    pub fn semantic_index(&self) -> i32 {
        self.semantic_index
    }

    pub fn scale_indices(&self) -> Vec<Vec<i32>> {
        self.scale_indices.clone()
    }
}

const SKIP_TOKEN: i32 = MAXIMUM_DIMENSION;

impl SemanticAudioRvq {
    pub const SKIP_TOKEN: i32 = SKIP_TOKEN;

    pub fn quantize_frame(
        vector: &[f32],
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
    ) -> Result<Frame> {
        validate_vector(vector)?;
        validate_semantic_codebook(vector.len(), semantic_codebook)?;
        validate_scale_codebooks(vector.len(), scale_codebooks)?;
        let semantic_index = nearest_semantic(vector, semantic_codebook)?;
        let mut residual = vector.to_vec();
        let semantic = &semantic_codebook[semantic_index];
        for axis in 0..vector.len() {
            residual[axis] -= semantic[axis];
        }
        let mut scale_indices = Vec::with_capacity(scale_codebooks.len());
        for scale_codebook in scale_codebooks {
            let result = FactorizedRvq::quantize(&residual, scale_codebook)?;
            scale_indices.push(result.indices());
            let reconstruction = result.reconstruction();
            for axis in 0..vector.len() {
                residual[axis] -= reconstruction[axis];
            }
        }
        let dimension = i32::try_from(vector.len())
            .map_err(|_| DcpError::invalid_argument("Vector dimension is out of range."))?;
        Frame::new(dimension, semantic_index as i32, scale_indices)
    }

    pub fn reconstruct(
        frame: &Frame,
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
    ) -> Result<Vec<f32>> {
        let prefixes = Self::progressive_reconstruction(frame, semantic_codebook, scale_codebooks)?;
        Ok(prefixes.last().cloned().unwrap_or_default())
    }

    pub fn reconstruct_with_hint(
        frame: &Frame,
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
        hint: &ProgressiveHint,
    ) -> Result<Vec<f32>> {
        let prefixes = Self::progressive_reconstruction_with_hint(
            frame,
            semantic_codebook,
            scale_codebooks,
            hint,
        )?;
        Ok(prefixes.last().cloned().unwrap_or_default())
    }

    pub fn progressive_reconstruction(
        frame: &Frame,
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
    ) -> Result<Vec<Vec<f32>>> {
        validate_frame_and_codebooks(frame, semantic_codebook, scale_codebooks)?;
        Self::progressive_reconstruction_up_to(
            frame,
            semantic_codebook,
            scale_codebooks,
            frame.scale_indices.len(),
        )
    }

    pub fn progressive_reconstruction_with_hint(
        frame: &Frame,
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
        hint: &ProgressiveHint,
    ) -> Result<Vec<Vec<f32>>> {
        validate_frame_and_codebooks(frame, semantic_codebook, scale_codebooks)?;
        let scale_limit = allowed_scale_count(frame.scale_indices.len(), hint)?;
        Self::progressive_reconstruction_up_to(
            frame,
            semantic_codebook,
            scale_codebooks,
            scale_limit,
        )
    }

    pub fn write_frame(output: &mut dyn BitOutputStream, frame: &Frame) -> Result<()> {
        Self::write_frame_up_to(output, frame, frame.scale_indices.len())
    }

    pub fn write_frame_with_hint(
        output: &mut dyn BitOutputStream,
        frame: &Frame,
        hint: &ProgressiveHint,
    ) -> Result<()> {
        let scale_limit = allowed_scale_count(frame.scale_indices.len(), hint)?;
        Self::write_frame_up_to(output, frame, scale_limit)
    }

    pub fn read_frame(input: &mut dyn BitInputStream) -> Result<Frame> {
        Self::read_frame_up_to(input, None)
    }

    pub fn read_frame_with_hint(
        input: &mut dyn BitInputStream,
        hint: &ProgressiveHint,
    ) -> Result<Frame> {
        Self::read_frame_up_to(input, Some(hint))
    }

    fn progressive_reconstruction_up_to(
        frame: &Frame,
        semantic_codebook: &[Vec<f32>],
        scale_codebooks: &[Vec<Vec<Vec<f32>>>],
        scale_limit: usize,
    ) -> Result<Vec<Vec<f32>>> {
        let mut prefixes = Vec::with_capacity(scale_limit + 1);
        prefixes.push(semantic_codebook[frame.semantic_index as usize].clone());
        for scale in 0..scale_limit {
            let decoded =
                FactorizedRvq::reconstruct(&frame.scale_indices[scale], &scale_codebooks[scale])?;
            let mut cumulative = prefixes[scale].clone();
            for axis in 0..cumulative.len() {
                cumulative[axis] += decoded[axis];
            }
            prefixes.push(cumulative);
        }
        Ok(prefixes)
    }

    fn write_frame_up_to(
        output: &mut dyn BitOutputStream,
        frame: &Frame,
        scale_limit: usize,
    ) -> Result<()> {
        write_unsigned(output, frame.dimension as i64, DIMENSION_BITS)?;
        write_unsigned(output, frame.semantic_index as i64, TOKEN_BITS)?;
        write_unsigned(output, scale_limit as i64, COUNT_BITS)?;
        for scale in 0..scale_limit {
            let stage_indices = &frame.scale_indices[scale];
            write_unsigned(output, stage_indices.len() as i64, COUNT_BITS)?;
            for &token in stage_indices {
                let encoded = if token == FactorizedRvq::SKIP {
                    SKIP_TOKEN
                } else {
                    token
                };
                write_unsigned(output, encoded as i64, TOKEN_BITS)?;
            }
        }
        Ok(())
    }

    fn read_frame_up_to(
        input: &mut dyn BitInputStream,
        hint: Option<&ProgressiveHint>,
    ) -> Result<Frame> {
        let dimension = read_unsigned(input, DIMENSION_BITS)? as i32;
        let semantic_index = read_unsigned(input, TOKEN_BITS)? as i32;
        let scale_count = read_unsigned(input, COUNT_BITS)? as usize;
        let scale_limit = match hint {
            Some(hint) => allowed_scale_count(scale_count, hint)?,
            None => scale_count,
        };
        let mut scale_indices = Vec::with_capacity(scale_limit);
        for _ in 0..scale_limit {
            let stage_count = read_unsigned(input, COUNT_BITS)? as usize;
            let mut stage_indices = Vec::with_capacity(stage_count);
            for _ in 0..stage_count {
                let token = read_unsigned(input, TOKEN_BITS)? as i32;
                if token == SKIP_TOKEN {
                    stage_indices.push(FactorizedRvq::SKIP);
                } else if token > MAXIMUM_INDEX {
                    return Err(DcpError::invalid_argument(
                        "Encoded RVQ token is out of range.",
                    ));
                } else {
                    stage_indices.push(token);
                }
            }
            scale_indices.push(stage_indices);
        }
        Frame::new(dimension, semantic_index, scale_indices)
    }
}

fn write_unsigned(output: &mut dyn BitOutputStream, value: i64, size_in_bits: usize) -> Result<()> {
    UnsignedInteger::new(value, size_in_bits)?.write_to(output)
}

fn read_unsigned(input: &mut dyn BitInputStream, size_in_bits: usize) -> Result<i64> {
    Ok(UnsignedInteger::with_size(size_in_bits)?
        .read_from(input)?
        .value())
}

fn allowed_scale_count(scale_count: usize, hint: &ProgressiveHint) -> Result<usize> {
    let mut allowed = 0usize;
    for scale in 0..scale_count {
        if hint.allows_quality_layer((scale + 1) as i32)? {
            allowed += 1;
        } else {
            break;
        }
    }
    Ok(allowed)
}

fn validate_frame_and_codebooks(
    frame: &Frame,
    semantic_codebook: &[Vec<f32>],
    scale_codebooks: &[Vec<Vec<Vec<f32>>>],
) -> Result<()> {
    validate_semantic_codebook(frame.dimension as usize, semantic_codebook)?;
    validate_scale_codebooks(frame.dimension as usize, scale_codebooks)?;
    if frame.scale_indices.len() > scale_codebooks.len() {
        return Err(DcpError::invalid_argument(
            "Frame scale count exceeds available codebooks.",
        ));
    }
    if frame.semantic_index < 0 || frame.semantic_index as usize >= semantic_codebook.len() {
        return Err(DcpError::invalid_argument(
            "Semantic token is outside its codebook.",
        ));
    }
    for (scale, stage_indices) in frame.scale_indices.iter().enumerate() {
        if stage_indices.len() != scale_codebooks[scale].len() {
            return Err(DcpError::invalid_argument(
                "Frame scale stage count does not match codebooks.",
            ));
        }
    }
    Ok(())
}

fn nearest_semantic(vector: &[f32], codebook: &[Vec<f32>]) -> Result<usize> {
    let mut best: i32 = -1;
    let mut best_distance = f64::MAX;
    for (entry, candidate) in codebook.iter().enumerate() {
        let mut distance = 0.0f64;
        for axis in 0..vector.len() {
            let difference = (vector[axis] - candidate[axis]) as f64;
            distance += difference * difference;
        }
        if distance < best_distance {
            best_distance = distance;
            best = entry as i32;
        }
    }
    usize::try_from(best).map_err(|_| DcpError::invalid_argument("Semantic index is out of range."))
}

fn validate_vector(vector: &[f32]) -> Result<()> {
    if vector.is_empty() {
        return Err(DcpError::invalid_argument(
            "Vector must not be null or empty.",
        ));
    }
    for &value in vector {
        if !value.is_finite() {
            return Err(DcpError::invalid_argument("Vector values must be finite."));
        }
    }
    Ok(())
}

fn validate_semantic_codebook(dimension: usize, semantic_codebook: &[Vec<f32>]) -> Result<()> {
    if semantic_codebook.is_empty() {
        return Err(DcpError::invalid_argument(
            "Semantic codebook must not be null or empty.",
        ));
    }
    for entry in semantic_codebook {
        validate_entry(dimension, entry)?;
    }
    Ok(())
}

fn validate_scale_codebooks(
    dimension: usize,
    scale_codebooks: &[Vec<Vec<Vec<f32>>>],
) -> Result<()> {
    for stages in scale_codebooks {
        if stages.is_empty() {
            return Err(DcpError::invalid_argument(
                "Scale stage list must not be null or empty.",
            ));
        }
        for stage in stages {
            if stage.is_empty() {
                return Err(DcpError::invalid_argument(
                    "Scale codebook stage must not be null or empty.",
                ));
            }
            for entry in stage {
                validate_entry(dimension, entry)?;
            }
        }
    }
    Ok(())
}

fn validate_entry(dimension: usize, entry: &[f32]) -> Result<()> {
    if entry.len() != dimension {
        return Err(DcpError::invalid_argument(
            "Codebook entry dimension mismatch.",
        ));
    }
    for &value in entry {
        if !value.is_finite() {
            return Err(DcpError::invalid_argument(
                "Codebook values must be finite.",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    fn semantic() -> Vec<Vec<f32>> {
        vec![vec![1.0, 0.0], vec![0.0, 1.0]]
    }

    fn scales() -> Vec<Vec<Vec<Vec<f32>>>> {
        vec![vec![vec![vec![0.5, 0.5]]], vec![vec![vec![0.25, 0.25]]]]
    }

    #[test]
    fn semantic_first_multi_scale_framing() {
        let semantic_codebook = semantic();
        let scale_codebooks = scales();
        let vector = [1.75f32, 0.75f32];
        let frame = SemanticAudioRvq::quantize_frame(&vector, &semantic_codebook, &scale_codebooks)
            .unwrap();
        assert_eq!(frame.dimension(), 2);
        assert_eq!(frame.semantic_index(), 0);
        assert_eq!(frame.scale_indices(), vec![vec![0], vec![0]]);
        let prefixes = SemanticAudioRvq::progressive_reconstruction(
            &frame,
            &semantic_codebook,
            &scale_codebooks,
        )
        .unwrap();
        assert_eq!(prefixes.len(), 3);
        assert_eq!(prefixes[0], vec![1.0, 0.0]);
        assert_eq!(prefixes[1], vec![1.5, 0.5]);
        assert_eq!(prefixes[2], vec![1.75, 0.75]);
        let reconstruction =
            SemanticAudioRvq::reconstruct(&frame, &semantic_codebook, &scale_codebooks).unwrap();
        assert_eq!(reconstruction, vector);

        let mut output = ByteArrayBitOutputStream::new();
        SemanticAudioRvq::write_frame(&mut output, &frame).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = SemanticAudioRvq::read_frame(&mut input).unwrap();
        assert_eq!(decoded, frame);

        let exact =
            SemanticAudioRvq::quantize_frame(&[1.0, 0.0], &semantic_codebook, &scale_codebooks)
                .unwrap();
        assert_eq!(
            exact.scale_indices(),
            vec![vec![FactorizedRvq::SKIP], vec![FactorizedRvq::SKIP]]
        );
        assert_eq!(
            SemanticAudioRvq::reconstruct(&exact, &semantic_codebook, &scale_codebooks).unwrap(),
            vec![1.0, 0.0]
        );
    }

    #[test]
    fn progressive_hint_quality_layers_and_prefix_frames() {
        let semantic_codebook = semantic();
        let scale_codebooks = scales();
        let full =
            SemanticAudioRvq::quantize_frame(&[1.75, 0.75], &semantic_codebook, &scale_codebooks)
                .unwrap();
        let all_prefixes = SemanticAudioRvq::progressive_reconstruction(
            &full,
            &semantic_codebook,
            &scale_codebooks,
        )
        .unwrap();
        let semantic_only = ProgressiveHint::with_limits(2, None, Some(0)).unwrap();
        let prefixes = SemanticAudioRvq::progressive_reconstruction_with_hint(
            &full,
            &semantic_codebook,
            &scale_codebooks,
            &semantic_only,
        )
        .unwrap();
        assert_eq!(prefixes.len(), 1);
        assert_eq!(prefixes[0], all_prefixes[0]);

        let first_scale = ProgressiveHint::with_limits(2, None, Some(1)).unwrap();
        let prefixes = SemanticAudioRvq::progressive_reconstruction_with_hint(
            &full,
            &semantic_codebook,
            &scale_codebooks,
            &first_scale,
        )
        .unwrap();
        assert_eq!(prefixes.len(), 2);
        assert_eq!(prefixes[1], all_prefixes[1]);

        let mut output = ByteArrayBitOutputStream::new();
        SemanticAudioRvq::write_frame(&mut output, &full).unwrap();
        let full_bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&full_bytes);
        let prefix = SemanticAudioRvq::read_frame_with_hint(&mut input, &first_scale).unwrap();
        assert_eq!(prefix.scale_indices().len(), 1);
        assert_eq!(prefix.scale_indices()[0], vec![0]);

        let mut output = ByteArrayBitOutputStream::new();
        SemanticAudioRvq::write_frame_with_hint(&mut output, &full, &first_scale).unwrap();
        let prefix_bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&prefix_bytes);
        let written = SemanticAudioRvq::read_frame(&mut input).unwrap();
        assert_eq!(written.scale_indices().len(), 1);

        let mut output = ByteArrayBitOutputStream::new();
        SemanticAudioRvq::write_frame_with_hint(&mut output, &full, &semantic_only).unwrap();
        let semantic_bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&semantic_bytes);
        let semantic_frame = SemanticAudioRvq::read_frame(&mut input).unwrap();
        assert_eq!(semantic_frame.scale_indices().len(), 0);
    }

    #[test]
    fn validation_errors() {
        assert!(SemanticAudioRvq::quantize_frame(&[], &semantic(), &scales()).is_err());
        assert!(
            SemanticAudioRvq::quantize_frame(&[f32::NAN, 0.0], &semantic(), &scales()).is_err()
        );
        assert!(Frame::new(0, 0, vec![]).is_err());
        assert!(Frame::new(2, -1, vec![]).is_err());
        assert!(Frame::new(2, 0, vec![vec![65535]]).is_err());
        assert!(Frame::new(2, 0, vec![vec![FactorizedRvq::SKIP]]).is_ok());
    }
}
