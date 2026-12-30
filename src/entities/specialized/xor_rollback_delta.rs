use crate::{DcpError, Result};

pub struct XorRollbackDelta;

impl XorRollbackDelta {
    pub fn delta(base: &[u8], current: &[u8]) -> Result<Vec<u8>> {
        if base.len() != current.len() {
            return Err(DcpError::invalid_argument(
                "Rollback state arrays must have equal lengths.",
            ));
        }
        let mut delta = vec![0u8; base.len()];
        for index in 0..base.len() {
            delta[index] = base[index] ^ current[index];
        }
        Ok(delta)
    }

    pub fn apply(base: &[u8], delta: &[u8]) -> Result<Vec<u8>> {
        Self::delta(base, delta)
    }
}
