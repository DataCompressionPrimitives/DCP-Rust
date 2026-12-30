use crate::{DcpError, Result};

/// XOR mip-level deltas for virtual-texture pages.
pub struct VirtualTextureMipDelta;

impl VirtualTextureMipDelta {
    pub fn delta(parent_mip: &[u8], child_mip: &[u8]) -> Result<Vec<u8>> {
        validate(parent_mip, child_mip)?;
        let mut delta = vec![0u8; parent_mip.len()];
        for index in 0..parent_mip.len() {
            delta[index] = parent_mip[index] ^ child_mip[index];
        }
        Ok(delta)
    }

    pub fn apply(parent_mip: &[u8], delta: &[u8]) -> Result<Vec<u8>> {
        Self::delta(parent_mip, delta)
    }
}

fn validate(first: &[u8], second: &[u8]) -> Result<()> {
    if first.len() != second.len() {
        return Err(DcpError::invalid_argument(
            "Mip arrays must have equal lengths.",
        ));
    }
    Ok(())
}
