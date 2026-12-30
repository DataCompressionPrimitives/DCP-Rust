use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Projects points onto a selected subset of dimensions and serializes the sampled matrix.
pub struct DimensionalSampler;

impl DimensionalSampler {
    pub fn sample(points: &[Vec<f64>], dimensions: &[i32]) -> Result<Vec<Vec<f64>>> {
        let mut result = vec![vec![0.0; dimensions.len()]; points.len()];
        for (row_index, point) in points.iter().enumerate() {
            for (column_index, &dimension) in dimensions.iter().enumerate() {
                if dimension < 0 || dimension as usize >= point.len() {
                    return Err(DcpError::invalid_argument(format!(
                        "Dimension out of range: {dimension}"
                    )));
                }
                result[row_index][column_index] = point[dimension as usize];
            }
        }
        Ok(result)
    }

    pub fn write_to(
        out: &mut dyn BitOutputStream,
        points: &[Vec<f64>],
        dimensions: &[i32],
    ) -> Result<()> {
        let sampled = Self::sample(points, dimensions)?;
        BitStreamCodecSupport::write_int(out, sampled.len() as i32)?;
        BitStreamCodecSupport::write_int(out, dimensions.len() as i32)?;
        for &dimension in dimensions {
            BitStreamCodecSupport::write_int(out, dimension)?;
        }
        for row in &sampled {
            for &value in row {
                BitStreamCodecSupport::write_double(out, value)?;
            }
        }
        Ok(())
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<Vec<f64>>> {
        let rows = BitStreamCodecSupport::read_int(input)?;
        let columns = BitStreamCodecSupport::read_int(input)?;
        if rows < 0 || columns < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid sampled matrix dimensions.",
            ));
        }
        for _ in 0..columns {
            BitStreamCodecSupport::read_int(input)?;
        }
        let mut result = vec![vec![0.0; columns as usize]; rows as usize];
        for row in result.iter_mut() {
            for value in row.iter_mut() {
                *value = BitStreamCodecSupport::read_double(input)?;
            }
        }
        Ok(result)
    }

    pub fn read_dimensions(input: &mut dyn BitInputStream) -> Result<Vec<i32>> {
        BitStreamCodecSupport::read_int(input)?;
        let columns = BitStreamCodecSupport::read_int(input)?;
        if columns < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid sampled matrix dimensions.",
            ));
        }
        let mut dimensions = vec![0; columns as usize];
        for dimension in dimensions.iter_mut() {
            *dimension = BitStreamCodecSupport::read_int(input)?;
        }
        Ok(dimensions)
    }

    pub fn flatten(values: &[Vec<f64>]) -> Vec<f64> {
        let rows = values.len();
        let columns = if rows == 0 { 0 } else { values[0].len() };
        let mut result = vec![0.0; rows * columns];
        for row in 0..rows {
            result[row * columns..(row + 1) * columns].copy_from_slice(&values[row][..columns]);
        }
        result
    }
}
