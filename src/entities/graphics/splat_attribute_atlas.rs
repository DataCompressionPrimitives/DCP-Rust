use crate::entities::signal::DiscreteWaveletTransform;
use crate::{DcpError, Result};

use super::gaussian_splat_lod::Splat;

/// Immutable 2D splat attribute atlas with per-channel wavelet forward/inverse transforms.
#[derive(Clone, Debug)]
pub struct SplatAttributeAtlas {
    width: i32,
    height: i32,
    channels: i32,
    planes: Vec<Vec<f32>>,
}

impl SplatAttributeAtlas {
    pub fn new(width: i32, height: i32, channels: i32, planes: &[Vec<f32>]) -> Result<Self> {
        if width <= 0 || height <= 0 {
            return Err(DcpError::invalid_argument(
                "Atlas dimensions must be positive.",
            ));
        }
        if channels <= 0 {
            return Err(DcpError::invalid_argument(
                "Atlas channel count must be positive.",
            ));
        }
        if planes.len() != channels as usize {
            return Err(DcpError::invalid_argument(
                "Atlas plane count must match channels.",
            ));
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| DcpError::invalid_argument("Atlas dimensions are too large."))?;
        let mut copied = Vec::with_capacity(channels as usize);
        for plane in planes {
            if plane.len() != pixels {
                return Err(DcpError::invalid_argument(
                    "Atlas plane has invalid length.",
                ));
            }
            copied.push(plane.clone());
        }
        Ok(Self {
            width,
            height,
            channels,
            planes: copied,
        })
    }

    pub fn from_splats(splats: &[Splat]) -> Result<Self> {
        let mut width = 1usize;
        while width * width < splats.len().max(1) {
            width <<= 1;
        }
        let height = ((splats.len() + width - 1) / width).max(1);
        let pixels = width * height;
        let mut planes = vec![vec![0.0f32; pixels]; 10];
        for (index, splat) in splats.iter().enumerate() {
            let position = splat.position();
            let scale = splat.scale();
            let harmonics = splat.spherical_harmonics();
            for axis in 0..3 {
                planes[axis][index] = position[axis];
                planes[3 + axis][index] = scale[axis];
            }
            planes[6][index] = splat.opacity();
            for harmonic in 0..3.min(harmonics.len()) {
                planes[7 + harmonic][index] = harmonics[harmonic];
            }
        }
        Self::new(width as i32, height as i32, 10, &planes)
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn channels(&self) -> i32 {
        self.channels
    }

    pub fn plane(&self, channel: i32) -> Result<Vec<f32>> {
        if channel < 0 || channel >= self.channels {
            return Err(DcpError::index_out_of_bounds(format!(
                "Atlas channel out of range: {channel}"
            )));
        }
        Ok(self.planes[channel as usize].clone())
    }

    pub fn wavelet_forward(&self) -> Result<Self> {
        self.transform(true)
    }

    pub fn wavelet_inverse(&self) -> Result<Self> {
        self.transform(false)
    }

    fn transform(&self, forward: bool) -> Result<Self> {
        let mut result = vec![vec![0.0f32; 0]; self.channels as usize];
        for channel in 0..self.channels as usize {
            let plane = &self.planes[channel];
            if plane.len() % 2 != 0 {
                result[channel] = plane.clone();
                continue;
            }
            let input: Vec<f64> = plane.iter().map(|&value| f64::from(value)).collect();
            let transformed = if forward {
                DiscreteWaveletTransform::lift53_forward(&input)?
            } else {
                DiscreteWaveletTransform::lift53_inverse(&input)?
            };
            let mut output = vec![0.0f32; plane.len()];
            for index in 0..plane.len() {
                output[index] = transformed[index] as f32;
            }
            result[channel] = output;
        }
        Self::new(self.width, self.height, self.channels, &result)
    }
}
