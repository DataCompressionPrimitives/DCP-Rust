use super::RegressionTransformer;
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Fits a polynomial of a chosen degree to a signal using least squares.
pub struct PolynomialEquationQuantizer;

impl PolynomialEquationQuantizer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], degree: i32) -> Result<()> {
        if degree < 0 || degree > 8 {
            return Err(DcpError::invalid_argument(format!(
                "Degree must be 0-8: {degree}"
            )));
        }
        let coefficients = if degree == 1 {
            RegressionTransformer::fit_linear(values)
        } else {
            let dimension = (degree + 1) as usize;
            let mut matrix = vec![vec![0.0; dimension + 1]; dimension];
            for row in 0..dimension {
                for column in 0..dimension {
                    let mut sum = 0.0;
                    for index in 0..values.len() {
                        sum += (index as f64).powi((row + column) as i32);
                    }
                    matrix[row][column] = sum;
                }
                let mut rhs = 0.0;
                for (index, &value) in values.iter().enumerate() {
                    rhs += value * (index as f64).powi(row as i32);
                }
                matrix[row][dimension] = rhs;
            }
            Self::solve(&matrix)
        };
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, degree)?;
        BitStreamCodecSupport::write_doubles(out, &coefficients)
    }

    fn solve(augmented: &[Vec<f64>]) -> Vec<f64> {
        let dimension = augmented.len();
        let mut matrix: Vec<Vec<f64>> = augmented.to_vec();
        for column in 0..dimension {
            let mut pivot = column;
            for row in column + 1..dimension {
                if matrix[row][column].abs() > matrix[pivot][column].abs() {
                    pivot = row;
                }
            }
            if matrix[pivot][column].abs() < 1e-12 {
                continue;
            }
            matrix.swap(column, pivot);
            let divisor = matrix[column][column];
            for entry in column..=dimension {
                matrix[column][entry] /= divisor;
            }
            for row in 0..dimension {
                if row == column {
                    continue;
                }
                let factor = matrix[row][column];
                if factor == 0.0 {
                    continue;
                }
                for entry in column..=dimension {
                    matrix[row][entry] -= factor * matrix[column][entry];
                }
            }
        }
        let mut solution = vec![0.0; dimension];
        for index in 0..dimension {
            solution[index] = matrix[index][dimension];
        }
        solution
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let degree = BitStreamCodecSupport::read_int(input)?;
        let coefficients = BitStreamCodecSupport::read_doubles(input)?;
        if count < 0 || degree < 0 || degree > 8 || coefficients.len() != (degree + 1) as usize {
            return Err(DcpError::invalid_argument("Invalid polynomial header."));
        }
        let mut result = vec![0.0; count as usize];
        for (index, value) in result.iter_mut().enumerate() {
            let mut total = 0.0;
            let mut power = 1.0;
            for &coefficient in &coefficients {
                total += coefficient * power;
                power *= index as f64;
            }
            *value = total;
        }
        Ok(result)
    }
}
