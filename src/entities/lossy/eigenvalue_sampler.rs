use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Jacobi / `Java Math.round` helper used by the power-iteration sampler (unused attached here
/// intentionally to keep this module self-contained).
const POWER_ITERATIONS: usize = 64;

/// Eigenvalue (PCA-style) sampler using iterative power iteration and deflation.
pub struct EigenvalueSampler;

struct Projection {
    rows: usize,
    dimension: usize,
    components: usize,
    mean: Vec<f64>,
    basis: Vec<Vec<f64>>,
    projections: Vec<Vec<f64>>,
}

impl EigenvalueSampler {
    pub fn sample(data: &[Vec<f64>], components: i32) -> Result<Vec<Vec<f64>>> {
        let projection = Self::compute_projection(data, components)?;
        Self::reconstruct(
            projection.rows,
            projection.dimension,
            projection.components,
            &projection.mean,
            &projection.basis,
            &projection.projections,
        )
    }

    pub fn write_to(
        out: &mut dyn BitOutputStream,
        data: &[Vec<f64>],
        components: i32,
    ) -> Result<()> {
        let projection = Self::compute_projection(data, components)?;
        BitStreamCodecSupport::write_int(out, projection.rows as i32)?;
        BitStreamCodecSupport::write_int(out, projection.dimension as i32)?;
        BitStreamCodecSupport::write_int(out, projection.components as i32)?;
        if projection.rows == 0 && projection.dimension == 0 {
            return Ok(());
        }
        BitStreamCodecSupport::write_doubles(out, &projection.mean)?;
        for vector in &projection.basis {
            BitStreamCodecSupport::write_doubles(out, vector)?;
        }
        for values in &projection.projections {
            BitStreamCodecSupport::write_doubles(out, values)?;
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<Vec<f64>>> {
        let rows = BitStreamCodecSupport::read_int(input)?;
        let dimension = BitStreamCodecSupport::read_int(input)?;
        let components = BitStreamCodecSupport::read_int(input)?;
        if rows == 0 && dimension == 0 {
            return Ok(Vec::new());
        }
        if rows < 0 || dimension < 1 || components < 0 || components > dimension {
            return Err(DcpError::invalid_argument(
                "Invalid eigenvalue sampler header.",
            ));
        }
        let rows = rows as usize;
        let dimension = dimension as usize;
        let components = components as usize;
        let mean = BitStreamCodecSupport::read_doubles(input)?;
        if mean.len() != dimension {
            return Err(DcpError::invalid_argument("Invalid mean dimension."));
        }
        let mut basis = Vec::with_capacity(components);
        for _ in 0..components {
            let vector = BitStreamCodecSupport::read_doubles(input)?;
            if vector.len() != dimension {
                return Err(DcpError::invalid_argument(
                    "Invalid basis vector dimension.",
                ));
            }
            basis.push(vector);
        }
        let mut projections = Vec::with_capacity(rows);
        for _ in 0..rows {
            let values = BitStreamCodecSupport::read_doubles(input)?;
            if values.len() != components {
                return Err(DcpError::invalid_argument("Invalid projection dimension."));
            }
            projections.push(values);
        }
        Self::reconstruct(rows, dimension, components, &mean, &basis, &projections)
    }

    fn reconstruct(
        rows: usize,
        dimension: usize,
        components: usize,
        mean: &[f64],
        basis: &[Vec<f64>],
        projections: &[Vec<f64>],
    ) -> Result<Vec<Vec<f64>>> {
        let mut result = vec![vec![0.0; dimension]; rows];
        for row in 0..rows {
            result[row].copy_from_slice(&mean[..dimension]);
            for component in 0..components {
                for dim in 0..dimension {
                    result[row][dim] += projections[row][component] * basis[component][dim];
                }
            }
        }
        Ok(result)
    }

    fn compute_projection(data: &[Vec<f64>], components: i32) -> Result<Projection> {
        if data.is_empty() {
            return Ok(Projection {
                rows: 0,
                dimension: 0,
                components: 0,
                mean: Vec::new(),
                basis: Vec::new(),
                projections: Vec::new(),
            });
        }
        let dimension = data[0].len();
        if dimension == 0 {
            return Err(DcpError::invalid_argument("Dimension must be positive."));
        }
        if components < 0 || components as usize > dimension {
            return Err(DcpError::invalid_argument(format!(
                "Components must be in range 0-{}: {}",
                dimension, components
            )));
        }
        let rows = data.len();
        if data.iter().any(|row| row.len() != dimension) {
            return Err(DcpError::invalid_argument("Invalid data dimension."));
        }
        let components = components as usize;
        let mut mean = vec![0.0; dimension];
        for row in data {
            for dim in 0..dimension {
                mean[dim] += row[dim];
            }
        }
        for dim in 0..dimension {
            mean[dim] /= rows as f64;
        }
        let mut covariance = vec![vec![0.0; dimension]; dimension];
        for row in data {
            for first in 0..dimension {
                let centered_first = row[first] - mean[first];
                for second in first..dimension {
                    covariance[first][second] += centered_first * (row[second] - mean[second]);
                }
            }
        }
        for first in 0..dimension {
            for second in first..dimension {
                covariance[first][second] /= rows as f64;
                covariance[second][first] = covariance[first][second];
            }
        }
        let mut basis = vec![vec![0.0; dimension]; components];
        for component in 0..components {
            let mut vector = vec![0.0; dimension];
            vector[component % dimension] = 1.0;
            for _ in 0..POWER_ITERATIONS {
                let next = Self::multiply(&covariance, &vector);
                let norm = Self::norm(&next);
                if norm < 1e-12 {
                    vector = vec![0.0; dimension];
                    break;
                }
                for dim in 0..dimension {
                    vector[dim] = next[dim] / norm;
                }
            }
            let eigenvalue = Self::dot(&vector, &Self::multiply(&covariance, &vector));
            basis[component] = vector.clone();
            for first in 0..dimension {
                for second in 0..dimension {
                    covariance[first][second] -= eigenvalue * vector[first] * vector[second];
                }
            }
        }
        let mut projections = vec![vec![0.0; components]; rows];
        for row in 0..rows {
            for component in 0..components {
                let mut projection = 0.0;
                for dim in 0..dimension {
                    projection += (data[row][dim] - mean[dim]) * basis[component][dim];
                }
                projections[row][component] = projection;
            }
        }
        Ok(Projection {
            rows,
            dimension,
            components,
            mean,
            basis,
            projections,
        })
    }

    fn multiply(matrix: &[Vec<f64>], vector: &[f64]) -> Vec<f64> {
        let mut result = vec![0.0; vector.len()];
        for (row, result_value) in result.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (column, &vector_value) in vector.iter().enumerate() {
                sum += matrix[row][column] * vector_value;
            }
            *result_value = sum;
        }
        result
    }

    fn dot(first: &[f64], second: &[f64]) -> f64 {
        let mut sum = 0.0;
        for index in 0..first.len() {
            sum += first[index] * second[index];
        }
        sum
    }

    fn norm(values: &[f64]) -> f64 {
        Self::dot(values, values).sqrt()
    }
}
