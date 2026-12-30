use crate::{DcpError, Result};

/// Immutable hint for progressive decoders: logical unit count plus optional bit and quality-layer
/// cutoffs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProgressiveHint {
    logical_unit_count: i64,
    max_bits_to_read: i64,
    max_quality_layer: i32,
}

impl ProgressiveHint {
    pub const UNBOUNDED_BITS: i64 = -1;
    pub const UNBOUNDED_QUALITY_LAYER: i32 = -1;

    pub fn new(logical_unit_count: i64) -> Result<Self> {
        Self::with_limits(logical_unit_count, None, None)
    }

    pub fn with_limits(
        logical_unit_count: i64,
        max_bits_to_read: Option<i64>,
        max_quality_layer: Option<i32>,
    ) -> Result<Self> {
        if logical_unit_count < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Logical unit count must be non-negative: {logical_unit_count}"
            )));
        }
        if let Some(max_bits) = max_bits_to_read {
            if max_bits < 0 {
                return Err(DcpError::invalid_argument(format!(
                    "Max bits to read must be non-negative: {max_bits}"
                )));
            }
        }
        if let Some(max_layer) = max_quality_layer {
            if max_layer < 0 {
                return Err(DcpError::invalid_argument(format!(
                    "Max quality layer must be non-negative: {max_layer}"
                )));
            }
        }
        Ok(Self {
            logical_unit_count,
            max_bits_to_read: max_bits_to_read.unwrap_or(Self::UNBOUNDED_BITS),
            max_quality_layer: max_quality_layer.unwrap_or(Self::UNBOUNDED_QUALITY_LAYER),
        })
    }

    pub const fn logical_unit_count(&self) -> i64 {
        self.logical_unit_count
    }

    pub const fn max_bits_to_read(&self) -> i64 {
        self.max_bits_to_read
    }

    pub const fn max_quality_layer(&self) -> i32 {
        self.max_quality_layer
    }

    pub const fn has_max_bits_to_read(&self) -> bool {
        self.max_bits_to_read >= 0
    }

    pub const fn has_max_quality_layer(&self) -> bool {
        self.max_quality_layer >= 0
    }

    pub fn allows_quality_layer(&self, quality_layer: i32) -> Result<bool> {
        if quality_layer < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Quality layer must be non-negative: {quality_layer}"
            )));
        }
        Ok(!self.has_max_quality_layer() || quality_layer <= self.max_quality_layer)
    }

    pub fn bit_limit_reached(&self, bits_read: i64) -> Result<bool> {
        if bits_read < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Bits read must be non-negative: {bits_read}"
            )));
        }
        Ok(self.has_max_bits_to_read() && bits_read >= self.max_bits_to_read)
    }

    pub fn remaining_bits(&self, bits_read: i64) -> Result<i64> {
        if bits_read < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Bits read must be non-negative: {bits_read}"
            )));
        }
        if !self.has_max_bits_to_read() {
            return Ok(Self::UNBOUNDED_BITS);
        }
        Ok(0.max(self.max_bits_to_read - bits_read))
    }
}

impl Default for ProgressiveHint {
    fn default() -> Self {
        Self::with_limits(0, None, None).expect("zero logical unit count is valid")
    }
}

impl std::fmt::Display for ProgressiveHint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "ProgressiveHint{{logicalUnitCount={}, maxBitsToRead={}, maxQualityLayer={}}}",
            self.logical_unit_count, self.max_bits_to_read, self.max_quality_layer
        )
    }
}
