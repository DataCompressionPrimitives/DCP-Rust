use crate::{DcpError, Result};

/// Mutual-exclusion validation and enforcement for blendshape bitmasks.
pub struct BlendshapeMask;

const MASK_BITS: usize = 32;
const MAXIMUM_BLENDSHAPE_COUNT: i32 = (MASK_BITS - 1) as i32;

impl BlendshapeMask {
    pub fn is_valid(mask: i32, exclusive_groups: &[Vec<i32>]) -> Result<bool> {
        Self::validate(mask, exclusive_groups)?;
        for group in exclusive_groups {
            let mut active = 0;
            for &index in group {
                if (mask & (1i32 << index)) != 0 {
                    active += 1;
                }
            }
            if active > 1 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Clears conflicting higher-index blendshapes within each mutual-exclusion group.
    pub fn enforce(mask: i32, exclusive_groups: &[Vec<i32>]) -> Result<i32> {
        Self::validate(mask, exclusive_groups)?;
        let mut result = mask;
        for group in exclusive_groups {
            let mut selected = -1;
            for &index in group {
                if (result & (1i32 << index)) != 0 {
                    if selected == -1 {
                        selected = index;
                    } else {
                        result &= !(1i32 << index);
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn combine(
        first_mask: i32,
        second_mask: i32,
        exclusive_groups: &[Vec<i32>],
    ) -> Result<i32> {
        if first_mask < 0 || second_mask < 0 {
            return Err(DcpError::invalid_argument("Masks must be non-negative."));
        }
        Self::enforce(first_mask | second_mask, exclusive_groups)
    }

    fn validate(mask: i32, exclusive_groups: &[Vec<i32>]) -> Result<()> {
        if mask < 0 {
            return Err(DcpError::invalid_argument("Mask must be non-negative."));
        }
        for group in exclusive_groups {
            if group.is_empty() {
                return Err(DcpError::invalid_argument(
                    "Exclusive group must be non-empty.",
                ));
            }
            let mut seen = [false; MASK_BITS];
            for &index in group {
                if index < 0 || index >= MAXIMUM_BLENDSHAPE_COUNT {
                    return Err(DcpError::invalid_argument(format!(
                        "Blendshape index out of range: {index}"
                    )));
                }
                let slot = index as usize;
                if seen[slot] {
                    return Err(DcpError::invalid_argument(format!(
                        "Duplicate index in exclusive group: {index}"
                    )));
                }
                seen[slot] = true;
            }
        }
        Ok(())
    }
}
