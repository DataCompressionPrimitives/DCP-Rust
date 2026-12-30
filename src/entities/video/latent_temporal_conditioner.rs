use crate::entities::lossy::java_round_double;
use crate::{DcpError, Result};

const TEMPORAL_SCALE: i32 = 8;

/// Deterministic integer temporal latent conditioning at 1/8 frame rate and blended intra/inter
/// refresh block selection.
pub struct LatentTemporalConditioner;

impl LatentTemporalConditioner {
    /// Downsamples 8-frame groups to 1/8-rate latents using integer arithmetic.
    pub fn downsample8(frames: &[i16], frame_length: i32) -> Result<Vec<i32>> {
        if frame_length <= 0 {
            return Err(DcpError::invalid_argument(
                "Frames and frame length must be valid.",
            ));
        }
        let frame_length_usize = frame_length as usize;
        let group_length = frame_length_usize
            .checked_mul(TEMPORAL_SCALE as usize)
            .ok_or_else(|| DcpError::invalid_argument("Frame length is too large."))?;
        if frames.len() % group_length != 0 {
            return Err(DcpError::invalid_argument(
                "Frame count must be a multiple of eight.",
            ));
        }
        let output_frames = frames.len() / group_length;
        let mut latent = vec![0i32; output_frames * frame_length_usize];
        for frame in 0..output_frames {
            for pixel in 0..frame_length_usize {
                let mut sum = 0i64;
                for sample in 0..TEMPORAL_SCALE as usize {
                    sum += i64::from(
                        frames[(frame * TEMPORAL_SCALE as usize + sample) * frame_length_usize
                            + pixel],
                    );
                }
                latent[frame * frame_length_usize + pixel] =
                    java_round_double(sum as f64 / TEMPORAL_SCALE as f64) as i32;
            }
        }
        Ok(latent)
    }

    /// Repeats each latent frame eight times for deterministic 1/8-scale expansion.
    pub fn upsample8(
        latent: &[i32],
        output_frame_count: i32,
        frame_length: i32,
    ) -> Result<Vec<i16>> {
        if output_frame_count < 0 || frame_length <= 0 {
            return Err(DcpError::invalid_argument(
                "Invalid latent expansion arguments.",
            ));
        }
        let frame_length_usize = frame_length as usize;
        if latent.len() % frame_length_usize != 0 {
            return Err(DcpError::invalid_argument(
                "Invalid latent expansion arguments.",
            ));
        }
        let latent_frames = latent.len() / frame_length_usize;
        if latent_frames == 0 && output_frame_count > 0 {
            return Err(DcpError::invalid_argument(
                "Empty latent cannot expand to frames.",
            ));
        }
        let output_frame_count = output_frame_count as usize;
        let mut frames = vec![0i16; output_frame_count * frame_length_usize];
        for frame in 0..output_frame_count {
            let latent_frame = (latent_frames - 1).min(frame / TEMPORAL_SCALE as usize);
            for pixel in 0..frame_length_usize {
                let value = latent[latent_frame * frame_length_usize + pixel];
                frames[frame * frame_length_usize + pixel] =
                    value.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            }
        }
        Ok(frames)
    }

    /// Selects intra samples for refreshed blocks and inter samples otherwise.
    pub fn blend_refresh(
        inter: &[i16],
        intra: &[i16],
        block_size: i32,
        refreshed_blocks: &[bool],
    ) -> Result<Vec<i16>> {
        if block_size <= 0
            || inter.len() != intra.len()
            || inter.len() % block_size as usize != 0
            || refreshed_blocks.len() != inter.len() / block_size as usize
        {
            return Err(DcpError::invalid_argument(
                "Invalid refresh block dimensions.",
            ));
        }
        let block_size = block_size as usize;
        let mut result = vec![0i16; inter.len()];
        for (block, &refreshed) in refreshed_blocks.iter().enumerate() {
            let start = block * block_size;
            let source = if refreshed { intra } else { inter };
            result[start..start + block_size].copy_from_slice(&source[start..start + block_size]);
        }
        Ok(result)
    }
}
