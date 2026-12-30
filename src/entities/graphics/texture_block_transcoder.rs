use crate::{DcpError, Result};

/// Target texture block family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Bc7,
    Astc,
    Etc2,
}

impl Format {
    pub const BC7: Self = Self::Bc7;
    pub const ASTC: Self = Self::Astc;
    pub const ETC2: Self = Self::Etc2;

    pub fn tag(self) -> i32 {
        match self {
            Self::Bc7 => 1,
            Self::Astc => 2,
            Self::Etc2 => 3,
        }
    }

    pub fn from_tag(tag: i32) -> Result<Self> {
        match tag {
            1 => Ok(Self::Bc7),
            2 => Ok(Self::Astc),
            3 => Ok(Self::Etc2),
            _ => Err(DcpError::invalid_argument(format!(
                "Unknown texture block format tag: {tag}"
            ))),
        }
    }
}

/// Intermediate block-texture endpoint/selector representation with transcoding headers for BC7,
/// ASTC and ETC2-style consumers.
#[derive(Clone, Debug)]
pub struct TextureBlockTranscoder {
    endpoint0: i32,
    endpoint1: i32,
    selectors: Vec<i32>,
}

impl TextureBlockTranscoder {
    pub fn new(endpoint0: i32, endpoint1: i32, selectors: &[i32]) -> Result<Self> {
        if (endpoint0 & !0xFFFF) != 0 || (endpoint1 & !0xFFFF) != 0 {
            return Err(DcpError::invalid_argument(
                "RGB565 endpoints must fit in 16 bits.",
            ));
        }
        if selectors.len() != 16 {
            return Err(DcpError::invalid_argument(
                "Texture block requires 16 selectors.",
            ));
        }
        for &selector in selectors {
            if !(0..=3).contains(&selector) {
                return Err(DcpError::invalid_argument(
                    "Selectors must be in range 0-3.",
                ));
            }
        }
        Ok(Self {
            endpoint0,
            endpoint1,
            selectors: selectors.to_vec(),
        })
    }

    pub fn endpoint0(&self) -> i32 {
        self.endpoint0
    }

    pub fn endpoint1(&self) -> i32 {
        self.endpoint1
    }

    pub fn selectors(&self) -> Vec<i32> {
        self.selectors.clone()
    }

    pub fn transcode(&self, format: Format) -> Vec<u8> {
        let mut payload = vec![0u8; 9];
        payload[0] = format.tag() as u8;
        payload[1] = ((self.endpoint0 >> 8) & 0xFF) as u8;
        payload[2] = (self.endpoint0 & 0xFF) as u8;
        payload[3] = ((self.endpoint1 >> 8) & 0xFF) as u8;
        payload[4] = (self.endpoint1 & 0xFF) as u8;
        let mut packed = 0i32;
        for index in 0..16usize {
            packed |= self.selectors[index] << (index * 2);
        }
        payload[5] = ((packed as u32 >> 24) & 0xFF) as u8;
        payload[6] = ((packed as u32 >> 16) & 0xFF) as u8;
        payload[7] = ((packed as u32 >> 8) & 0xFF) as u8;
        payload[8] = (packed & 0xFF) as u8;
        payload
    }

    pub fn from_transcoded(payload: &[u8]) -> Result<Self> {
        if payload.len() != 9 {
            return Err(DcpError::invalid_argument(
                "Transcoded texture block must contain 9 bytes.",
            ));
        }
        let tag = payload[0] as i32;
        if !(1..=3).contains(&tag) {
            return Err(DcpError::invalid_argument(format!(
                "Unknown texture block format tag: {tag}"
            )));
        }
        let e0 = (i32::from(payload[1]) << 8) | i32::from(payload[2]);
        let e1 = (i32::from(payload[3]) << 8) | i32::from(payload[4]);
        let packed = (i32::from(payload[5]) << 24)
            | (i32::from(payload[6]) << 16)
            | (i32::from(payload[7]) << 8)
            | i32::from(payload[8]);
        let mut selectors = vec![0i32; 16];
        for index in 0..16usize {
            selectors[index] = ((packed as u32 >> (index * 2)) & 3) as i32;
        }
        Self::new(e0, e1, &selectors)
    }
}
