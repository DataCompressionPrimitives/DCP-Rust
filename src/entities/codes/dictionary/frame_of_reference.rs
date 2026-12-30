use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::constants::{BITS_IN_AN_INT, BITS_IN_A_BYTE, BITS_IN_A_LONG};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAXIMUM_LONG_RESIDUAL_BITS: usize = BITS_IN_A_LONG - 1;

/// Frame-of-Reference encoding with minimum-width bit packing, optionally in independent blocks.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameOfReference;

impl FrameOfReference {
    pub fn write_ints(
        output: &mut dyn BitOutputStream,
        values: &[i32],
        block_size: i32,
    ) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        BitStreamCodecSupport::write_unsigned(output, block_size.max(0) as i64, BITS_IN_AN_INT)?;
        if values.is_empty() {
            return Ok(());
        }
        let actual_block_size = if block_size <= 0 {
            values.len()
        } else {
            block_size as usize
        };
        let mut start = 0usize;
        while start < values.len() {
            let length = actual_block_size.min(values.len() - start);
            let reference = values[start];
            let mut minimum = reference;
            let mut maximum = reference;
            for index in 1..length {
                let value = values[start + index];
                if value < minimum {
                    minimum = value;
                }
                if value > maximum {
                    maximum = value;
                }
            }
            let maximum_residual = maximum as i64 - minimum as i64;
            let width = if maximum_residual == 0 {
                0usize
            } else {
                BITS_IN_A_LONG - (maximum_residual as u64).leading_zeros() as usize
            };
            BitStreamCodecSupport::write_fixed_width(
                output,
                (minimum as u32) as i64,
                BITS_IN_AN_INT,
            )?;
            BitStreamCodecSupport::write_unsigned(output, width as i64, BITS_IN_A_BYTE)?;
            for index in 0..length {
                let residual = values[start + index] as i64 - minimum as i64;
                BitStreamCodecSupport::write_fixed_width(output, residual, width)?;
            }
            start += length;
        }
        Ok(())
    }

    pub fn read_ints(input: &mut dyn BitInputStream) -> Result<Vec<i32>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let block_size_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        let block_size = block_size_raw as i32;
        if count < 0 || block_size < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid frame-of-reference header.",
            ));
        }
        let count = count as usize;
        let mut values = vec![0i32; count];
        if count == 0 {
            return Ok(values);
        }
        let actual_block_size = if block_size == 0 {
            count
        } else {
            block_size as usize
        };
        let mut start = 0usize;
        while start < count {
            let length = actual_block_size.min(count - start);
            let reference = BitStreamCodecSupport::read_fixed_width(input, BITS_IN_AN_INT)? as i32;
            let width = BitStreamCodecSupport::read_unsigned(input, BITS_IN_A_BYTE)? as i32;
            if width > BITS_IN_AN_INT as i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid FOR bit width: {width}"
                )));
            }
            for index in 0..length {
                let residual = BitStreamCodecSupport::read_fixed_width(input, width as usize)?;
                values[start + index] = (reference as i64 + residual) as i32;
            }
            start += length;
        }
        Ok(values)
    }

    fn residual_error() -> DcpError {
        DcpError::invalid_argument(format!(
            "FOR residual exceeds {MAXIMUM_LONG_RESIDUAL_BITS} bits."
        ))
    }

    pub fn write_longs(
        output: &mut dyn BitOutputStream,
        values: &[i64],
        block_size: i32,
    ) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        BitStreamCodecSupport::write_unsigned(output, block_size.max(0) as i64, BITS_IN_AN_INT)?;
        if values.is_empty() {
            return Ok(());
        }
        let actual_block_size = if block_size <= 0 {
            values.len()
        } else {
            block_size as usize
        };
        let mut start = 0usize;
        while start < values.len() {
            let length = actual_block_size.min(values.len() - start);
            let reference = values[start];
            let mut minimum = reference;
            let mut maximum = reference;
            for index in 1..length {
                let value = values[start + index];
                if value < minimum {
                    minimum = value;
                }
                if value > maximum {
                    maximum = value;
                }
            }
            let maximum_residual = maximum
                .checked_sub(minimum)
                .ok_or_else(Self::residual_error)?;
            let width = if maximum_residual == 0 {
                0usize
            } else {
                BITS_IN_A_LONG - (maximum_residual as u64).leading_zeros() as usize
            };
            if width > MAXIMUM_LONG_RESIDUAL_BITS {
                return Err(Self::residual_error());
            }
            BitStreamCodecSupport::write_fixed_width(output, minimum, BITS_IN_A_LONG)?;
            BitStreamCodecSupport::write_unsigned(output, width as i64, BITS_IN_A_BYTE)?;
            for index in 0..length {
                let residual = values[start + index]
                    .checked_sub(minimum)
                    .ok_or_else(Self::residual_error)?;
                BitStreamCodecSupport::write_fixed_width(output, residual, width)?;
            }
            start += length;
        }
        Ok(())
    }

    pub fn read_longs(input: &mut dyn BitInputStream) -> Result<Vec<i64>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let block_size_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        let block_size = block_size_raw as i32;
        if count < 0 || block_size < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid frame-of-reference header.",
            ));
        }
        let count = count as usize;
        let mut values = vec![0i64; count];
        if count == 0 {
            return Ok(values);
        }
        let actual_block_size = if block_size == 0 {
            count
        } else {
            block_size as usize
        };
        let mut start = 0usize;
        while start < count {
            let length = actual_block_size.min(count - start);
            let reference = BitStreamCodecSupport::read_fixed_width(input, BITS_IN_A_LONG)?;
            let width = BitStreamCodecSupport::read_unsigned(input, BITS_IN_A_BYTE)? as i32;
            if width > MAXIMUM_LONG_RESIDUAL_BITS as i32 {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid FOR bit width: {width}"
                )));
            }
            for index in 0..length {
                let residual = BitStreamCodecSupport::read_fixed_width(input, width as usize)?;
                values[start + index] = reference.wrapping_add(residual);
            }
            start += length;
        }
        Ok(values)
    }
}
