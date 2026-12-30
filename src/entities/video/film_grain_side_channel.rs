use crate::entities::constants::MAXIMUM_SYMBOL_VALUE;
use crate::util::Mix64Util;
use crate::{DcpError, Result};

const SAMPLE_BIAS: i32 = 128;
const NOISE_SHIFT: u32 = 64 - 8;
const FIXED_POINT_SHIFT: u32 = 8;

/// Autoregressive film-grain parameter side-channel state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilmGrainSideChannel {
    intensity: i32,
    correlation: i32,
    seed: i64,
}

impl FilmGrainSideChannel {
    pub fn new(intensity: i32, correlation: i32, seed: i64) -> Result<Self> {
        let maximum_parameter = MAXIMUM_SYMBOL_VALUE as i32;
        if !(0..=maximum_parameter).contains(&intensity) {
            return Err(DcpError::invalid_argument(format!(
                "Intensity must be in range 0-{maximum_parameter}."
            )));
        }
        if !(0..=maximum_parameter).contains(&correlation) {
            return Err(DcpError::invalid_argument(format!(
                "Correlation must be in range 0-{maximum_parameter}."
            )));
        }
        Ok(Self {
            intensity,
            correlation,
            seed,
        })
    }

    pub fn intensity(&self) -> i32 {
        self.intensity
    }

    pub fn correlation(&self) -> i32 {
        self.correlation
    }

    pub fn seed(&self) -> i64 {
        self.seed
    }

    pub fn generate(&self, sample_count: i32) -> Result<Vec<i32>> {
        if sample_count < 0 {
            return Err(DcpError::invalid_argument(
                "Sample count must be non-negative.",
            ));
        }
        let maximum_parameter = MAXIMUM_SYMBOL_VALUE as i32;
        let count = sample_count as usize;
        let mut samples = vec![0i32; count];
        let mut state = if self.seed == 0 {
            Mix64Util::GAMMA
        } else {
            self.seed
        };
        let mut previous = 0i32;
        for sample in samples.iter_mut() {
            state = Mix64Util::mix(state);
            let noise = (((state as u64 >> NOISE_SHIFT) as i32) & maximum_parameter) - SAMPLE_BIAS;
            let correlated = (previous
                .wrapping_mul(self.correlation)
                .wrapping_add(noise.wrapping_mul(maximum_parameter - self.correlation)))
                >> FIXED_POINT_SHIFT;
            *sample = (SAMPLE_BIAS
                + ((correlated.wrapping_mul(self.intensity)) >> FIXED_POINT_SHIFT))
                .clamp(0, maximum_parameter);
            previous = correlated;
        }
        Ok(samples)
    }
}
