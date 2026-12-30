use crate::entities::signal::DiscreteCosineTransform;
use crate::DcpError;
use crate::Result as DcpResult;

/// Error-bounded orthogonal block float compression using an orthonormal DCT and scalar
/// quantization.
pub struct OrthogonalBlockFloatCodec;

/// Immutable block configuration.
#[derive(Clone, Copy, Debug)]
pub struct Hint {
    block_size: usize,
    max_absolute_error: f64,
}

impl Hint {
    pub fn new(block_size: i32, max_absolute_error: f64) -> DcpResult<Self> {
        if block_size <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Block size must be positive: {block_size}"
            )));
        }
        if !(max_absolute_error > 0.0) || max_absolute_error.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Max absolute error must be positive and finite.",
            ));
        }
        Ok(Self {
            block_size: block_size as usize,
            max_absolute_error,
        })
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn max_absolute_error(&self) -> f64 {
        self.max_absolute_error
    }

    pub fn step_size(&self) -> f64 {
        2.0 * self.max_absolute_error / (self.block_size as f64).sqrt()
    }
}

/// Immutable quantized DCT coefficient result.
#[derive(Clone, Debug)]
pub struct Result {
    value_count: usize,
    block_size: usize,
    max_absolute_error: f64,
    step_size: f64,
    coefficients: Vec<i32>,
}

impl Result {
    fn new(
        value_count: usize,
        block_size: usize,
        max_absolute_error: f64,
        step_size: f64,
        coefficients: Vec<i32>,
    ) -> Self {
        Self {
            value_count,
            block_size,
            max_absolute_error,
            step_size,
            coefficients,
        }
    }

    pub fn value_count(&self) -> usize {
        self.value_count
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn max_absolute_error(&self) -> f64 {
        self.max_absolute_error
    }

    pub fn step_size(&self) -> f64 {
        self.step_size
    }

    pub fn coefficients(&self) -> Vec<i32> {
        self.coefficients.clone()
    }

    pub fn block_count(&self) -> usize {
        self.coefficients.len() / self.block_size
    }
}

impl OrthogonalBlockFloatCodec {
    pub fn compress(values: &[f32], hint: &Hint) -> DcpResult<Result> {
        let block_size = hint.block_size();
        let block_count = if values.is_empty() {
            0
        } else {
            values.len() / block_size + usize::from(values.len() % block_size != 0)
        };
        let mut input_block = vec![0.0f64; block_size];
        let mut coefficients = vec![0i32; block_count * block_size];
        let step = hint.step_size();
        for block in 0..block_count {
            for index in 0..block_size {
                let source = block * block_size + index;
                input_block[index] = if source < values.len() {
                    values[source] as f64
                } else {
                    0.0
                };
            }
            let transformed = DiscreteCosineTransform::forward(&input_block);
            for index in 0..block_size {
                coefficients[block * block_size + index] =
                    super::ScalarQuantizer::quantize(transformed[index], step)?;
            }
        }
        Ok(Result::new(
            values.len(),
            block_size,
            hint.max_absolute_error(),
            step,
            coefficients,
        ))
    }

    pub fn decompress(result: &Result) -> Vec<f32> {
        let mut restored = vec![0.0f32; result.value_count];
        let block_size = result.block_size;
        let mut coefficients = vec![0.0f64; block_size];
        let block_count = result.block_count();
        for block in 0..block_count {
            for index in 0..block_size {
                coefficients[index] =
                    result.coefficients[block * block_size + index] as f64 * result.step_size;
            }
            let spatial = DiscreteCosineTransform::inverse(&coefficients);
            for index in 0..block_size {
                let destination = block * block_size + index;
                if destination < restored.len() {
                    restored[destination] = spatial[index] as f32;
                }
            }
        }
        restored
    }
}

/// Free-function entry points for path-style use as `OrthogonalBlockFloatCodec::compress`.
pub fn compress(values: &[f32], hint: &Hint) -> DcpResult<Result> {
    OrthogonalBlockFloatCodec::compress(values, hint)
}

/// Free-function entry point for path-style use as `OrthogonalBlockFloatCodec::decompress`.
pub fn decompress(result: &Result) -> Vec<f32> {
    OrthogonalBlockFloatCodec::decompress(result)
}
