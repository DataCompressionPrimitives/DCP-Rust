use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result as DcpResult};

/// Matrix-product-state (tensor-train) core packing and contraction.
pub struct TensorTrainPacking;

/// Immutable rank-3 MPS core in row-major order `[left, physical, right]`.
#[derive(Clone, Debug)]
pub struct Core {
    left_rank: usize,
    physical_size: usize,
    right_rank: usize,
    values: Vec<f64>,
}

impl Core {
    pub fn new(
        left_rank: i32,
        physical_size: i32,
        right_rank: i32,
        values: impl AsRef<[f64]>,
    ) -> DcpResult<Self> {
        if left_rank <= 0 || physical_size <= 0 || right_rank <= 0 {
            return Err(DcpError::invalid_argument(
                "Core dimensions must be positive.",
            ));
        }
        let expected = (left_rank as i64)
            .checked_mul(physical_size as i64)
            .and_then(|value| value.checked_mul(right_rank as i64))
            .ok_or_else(|| {
                DcpError::invalid_argument("Core value count does not match dimensions.")
            })?;
        let values = values.as_ref();
        if values.len() as i64 != expected {
            return Err(DcpError::invalid_argument(
                "Core value count does not match dimensions.",
            ));
        }
        Ok(Self {
            left_rank: left_rank as usize,
            physical_size: physical_size as usize,
            right_rank: right_rank as usize,
            values: values.to_vec(),
        })
    }

    pub fn left_rank(&self) -> usize {
        self.left_rank
    }

    pub fn physical_size(&self) -> usize {
        self.physical_size
    }

    pub fn right_rank(&self) -> usize {
        self.right_rank
    }

    pub fn values(&self) -> Vec<f64> {
        self.values.clone()
    }

    pub fn value(&self, left: i32, physical: i32, right: i32) -> DcpResult<f64> {
        if left < 0
            || left as usize >= self.left_rank
            || physical < 0
            || physical as usize >= self.physical_size
            || right < 0
            || right as usize >= self.right_rank
        {
            return Err(DcpError::index_out_of_bounds("Core index out of bounds."));
        }
        Ok(self.raw_value(left as usize, physical as usize, right as usize))
    }

    fn raw_value(&self, left: usize, physical: usize, right: usize) -> f64 {
        self.values[(left * self.physical_size + physical) * self.right_rank + right]
    }
}

impl TensorTrainPacking {
    pub fn pack(output: &mut dyn BitOutputStream, cores: &[Core]) -> DcpResult<()> {
        BitStreamCodecSupport::write_int(output, cores.len() as i32)?;
        for core in cores {
            BitStreamCodecSupport::write_int(output, core.left_rank as i32)?;
            BitStreamCodecSupport::write_int(output, core.physical_size as i32)?;
            BitStreamCodecSupport::write_int(output, core.right_rank as i32)?;
            for &value in &core.values {
                BitStreamCodecSupport::write_double(output, value)?;
            }
        }
        Ok(())
    }

    pub fn unpack(input: &mut dyn BitInputStream) -> DcpResult<Vec<Core>> {
        let core_count = BitStreamCodecSupport::read_int(input)?;
        if core_count < 0 {
            return Err(DcpError::invalid_argument(
                "Negative tensor-train core count.",
            ));
        }
        let mut cores = Vec::with_capacity(core_count as usize);
        for _ in 0..core_count as usize {
            let left_rank = BitStreamCodecSupport::read_int(input)?;
            let physical_size = BitStreamCodecSupport::read_int(input)?;
            let right_rank = BitStreamCodecSupport::read_int(input)?;
            if left_rank <= 0 || physical_size <= 0 || right_rank <= 0 {
                return Err(DcpError::invalid_argument(
                    "Invalid tensor-train core dimensions.",
                ));
            }
            let value_count = (left_rank as i64)
                .checked_mul(physical_size as i64)
                .and_then(|value| value.checked_mul(right_rank as i64))
                .ok_or_else(|| DcpError::invalid_argument("Tensor-train core is too large."))?;
            if value_count > i32::MAX as i64 || value_count < 0 {
                return Err(DcpError::invalid_argument(
                    "Tensor-train core is too large.",
                ));
            }
            let mut values = vec![0.0; value_count as usize];
            for value in values.iter_mut() {
                *value = BitStreamCodecSupport::read_double(input)?;
            }
            cores.push(Core::new(left_rank, physical_size, right_rank, values)?);
        }
        Ok(cores)
    }

    pub fn contract(cores: &[Core]) -> DcpResult<Vec<f64>> {
        if cores.is_empty() {
            return Ok(Vec::new());
        }
        Self::validate_cores(cores)?;
        Self::contract_general(cores)
    }

    pub fn contract_at(cores: &[Core], coordinates: &[i32]) -> DcpResult<f64> {
        if cores.is_empty() || coordinates.len() != cores.len() {
            return Err(DcpError::invalid_argument(
                "One coordinate per core is required.",
            ));
        }
        Self::validate_cores(cores)?;
        let mut state = vec![1.0];
        let mut current_rank = 1usize;
        for (core_index, core) in cores.iter().enumerate() {
            let physical = coordinates[core_index];
            if physical < 0 || physical as usize >= core.physical_size {
                return Err(DcpError::index_out_of_bounds(format!(
                    "Tensor-train coordinate out of range at core {core_index}: {physical}"
                )));
            }
            let physical = physical as usize;
            let mut next = vec![0.0; core.right_rank];
            for left in 0..current_rank {
                let state_value = state[left];
                if state_value == 0.0 {
                    continue;
                }
                for right in 0..core.right_rank {
                    next[right] += state_value * core.raw_value(left, physical, right);
                }
            }
            state = next;
            current_rank = core.right_rank;
        }
        Ok(state[0])
    }

    fn validate_cores(cores: &[Core]) -> DcpResult<()> {
        for (index, core) in cores.iter().enumerate() {
            if index == 0 && core.left_rank != 1 {
                return Err(DcpError::invalid_argument(
                    "First MPS core left rank must be 1.",
                ));
            }
            if index > 0 && core.left_rank != cores[index - 1].right_rank {
                return Err(DcpError::invalid_argument(
                    "Adjacent MPS core ranks do not match.",
                ));
            }
        }
        if cores[cores.len() - 1].right_rank != 1 {
            return Err(DcpError::invalid_argument(
                "Last MPS core right rank must be 1.",
            ));
        }
        Ok(())
    }

    fn contract_general(cores: &[Core]) -> DcpResult<Vec<f64>> {
        let mut maximum_state_size = 1usize;
        let mut accumulated_dimensions: i64 = 1;
        for core in cores {
            let next_dimensions = accumulated_dimensions
                .checked_mul(core.physical_size as i64)
                .ok_or_else(|| {
                    DcpError::invalid_argument("Tensor-train contraction state is too large.")
                })?;
            let next_state_size = next_dimensions
                .checked_mul(core.right_rank as i64)
                .ok_or_else(|| {
                    DcpError::invalid_argument("Tensor-train contraction state is too large.")
                })?;
            if next_dimensions > i32::MAX as i64 || next_state_size > i32::MAX as i64 {
                return Err(DcpError::invalid_argument(
                    "Tensor-train contraction state is too large.",
                ));
            }
            accumulated_dimensions = next_dimensions;
            maximum_state_size = maximum_state_size.max(next_state_size as usize);
        }
        let mut state = vec![0.0; maximum_state_size];
        let mut next = vec![0.0; maximum_state_size];
        state[0] = 1.0;
        let mut accumulated_dimensions: i64 = 1;
        let mut current_rank = 1usize;
        let mut current_state_size = 1usize;
        for core in cores {
            let physical = core.physical_size;
            let next_state_size =
                (accumulated_dimensions * physical as i64 * core.right_rank as i64) as usize;
            for value in next.iter_mut().take(next_state_size) {
                *value = 0.0;
            }
            for prefix in 0..accumulated_dimensions as usize {
                for physical_value in 0..physical {
                    for left in 0..current_rank {
                        let state_value = state[prefix * current_rank + left];
                        if state_value == 0.0 {
                            continue;
                        }
                        let base = (prefix * physical + physical_value) * core.right_rank;
                        for right in 0..core.right_rank {
                            next[base + right] +=
                                state_value * core.raw_value(left, physical_value, right);
                        }
                    }
                }
            }
            accumulated_dimensions *= physical as i64;
            current_rank = core.right_rank;
            current_state_size = next_state_size;
            std::mem::swap(&mut state, &mut next);
        }
        Ok(state[..current_state_size].to_vec())
    }
}

/// Free-function entry point for path-style use as `TensorTrainPacking::pack`.
pub fn pack(output: &mut dyn BitOutputStream, cores: &[Core]) -> DcpResult<()> {
    TensorTrainPacking::pack(output, cores)
}

/// Free-function entry point for path-style use as `TensorTrainPacking::unpack`.
pub fn unpack(input: &mut dyn BitInputStream) -> DcpResult<Vec<Core>> {
    TensorTrainPacking::unpack(input)
}

/// Free-function entry point for path-style use as `TensorTrainPacking::contract`.
pub fn contract(cores: &[Core]) -> DcpResult<Vec<f64>> {
    TensorTrainPacking::contract(cores)
}

/// Free-function entry point for path-style use as `TensorTrainPacking::contract_at`.
pub fn contract_at(cores: &[Core], coordinates: &[i32]) -> DcpResult<f64> {
    TensorTrainPacking::contract_at(cores, coordinates)
}
