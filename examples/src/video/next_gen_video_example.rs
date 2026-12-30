//! Next-generation video example combining MP4-style GOPs, VVC-style intra coding,
//! temporal latents, blended refresh and film-grain parameters.

use dcp::entities::video::{FilmGrainSideChannel, LatentTemporalConditioner};

use crate::image::jpeg2000_example::psnr_value;

use super::mp4_bp_frame_example::Mp4BpFrameExample;
use super::vvc_frame_codec::VvcFrameCodec;

const FRAME_WIDTH: i32 = 32;
const FRAME_HEIGHT: i32 = 32;
const FRAME_SIZE: usize = (FRAME_WIDTH * FRAME_HEIGHT) as usize;

pub struct NextGenVideoExample;

pub struct Result {
    pub frame_count: i32,
    pub mp4_bytes: i32,
    pub mp4_exact: bool,
    pub latent_values: i32,
    pub latent_max_error: i32,
    pub grain_samples: i32,
    pub vvc_psnr: f64,
}

impl NextGenVideoExample {
    pub fn run() -> dcp::Result<Result> {
        let mut frames = Vec::new();
        for frame in 0..8 {
            frames.push(Mp4BpFrameExample::sample_frame(frame));
        }
        let mp4_encoded = Mp4BpFrameExample::encode(&frames)?;
        let mp4_decoded = Mp4BpFrameExample::decode(&mp4_encoded)?;
        let mut exact = mp4_decoded.len() == frames.len();
        for index in 0..frames.len() {
            if !exact {
                break;
            }
            exact = frames[index] == mp4_decoded[index];
        }
        let mut temporal_frames = vec![0i16; frames.len() * FRAME_SIZE];
        for frame in 0..frames.len() {
            for pixel in 0..FRAME_SIZE {
                temporal_frames[frame * FRAME_SIZE + pixel] = (frames[frame][pixel] & 0xFF) as i16;
            }
        }
        let latent = LatentTemporalConditioner::downsample8(&temporal_frames, FRAME_SIZE as i32)?;
        let expanded =
            LatentTemporalConditioner::upsample8(&latent, frames.len() as i32, FRAME_SIZE as i32)?;
        let mut max_error = 0i32;
        for index in 0..temporal_frames.len() {
            let difference = i32::from(temporal_frames[index]) - i32::from(expanded[index]);
            max_error = max_error.max(difference.abs());
        }
        let mut inter = vec![0i16; FRAME_SIZE];
        let mut intra = vec![0i16; FRAME_SIZE];
        for pixel in 0..FRAME_SIZE {
            inter[pixel] = temporal_frames[pixel];
            intra[pixel] = temporal_frames[FRAME_SIZE + pixel];
        }
        let mut refreshed_blocks = vec![false; FRAME_SIZE / 4];
        for (block, refreshed) in refreshed_blocks.iter_mut().enumerate() {
            *refreshed = block % 3 == 0;
        }
        let _blended =
            LatentTemporalConditioner::blend_refresh(&inter, &intra, 4, &refreshed_blocks)?;
        let grain = FilmGrainSideChannel::new(32, 96, 0x5EED)?.generate(FRAME_SIZE as i32)?;
        let mut pixels = vec![0i32; FRAME_SIZE];
        for index in 0..FRAME_SIZE {
            pixels[index] = i32::from(frames[0][index] & 0xFF);
        }
        let vvc_encoded = VvcFrameCodec::encode(FRAME_WIDTH, FRAME_HEIGHT, &pixels, 8.0)?;
        let vvc_decoded = VvcFrameCodec::decode(&vvc_encoded)?;
        let vvc_psnr = psnr_value(&pixels, &vvc_decoded)?;
        Ok(Result {
            frame_count: frames.len() as i32,
            mp4_bytes: mp4_encoded.len() as i32,
            mp4_exact: exact,
            latent_values: latent.len() as i32,
            latent_max_error: max_error,
            grain_samples: grain.len() as i32,
            vvc_psnr,
        })
    }
}
