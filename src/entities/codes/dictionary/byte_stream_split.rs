use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::constants::{
    BITS_IN_AN_INT, BITS_IN_A_BYTE, BYTES_IN_AN_INT, BYTES_IN_A_LONG, MAXIMUM_SYMBOL_VALUE,
};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Byte Stream Split (Parquet/Arrow style) for IEEE-754 32-bit and 64-bit values.
#[derive(Clone, Copy, Debug, Default)]
pub struct ByteStreamSplit;

impl ByteStreamSplit {
    pub fn write_floats(output: &mut dyn BitOutputStream, values: &[f32]) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        for lane in 0..BYTES_IN_AN_INT {
            for &value in values {
                let bits = value.to_bits();
                output.write_byte(
                    ((bits >> (lane * BITS_IN_A_BYTE)) & MAXIMUM_SYMBOL_VALUE as u32) as u8,
                )?;
            }
        }
        Ok(())
    }

    pub fn read_floats(input: &mut dyn BitInputStream) -> Result<Vec<f32>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        if count < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid byte-stream-split count.",
            ));
        }
        let count = count as usize;
        let mut values = vec![0f32; count];
        for lane in 0..BYTES_IN_AN_INT {
            let shift = lane * BITS_IN_A_BYTE;
            for value in values.iter_mut() {
                let bits = value.to_bits()
                    | ((input.read_byte()? as u32 & MAXIMUM_SYMBOL_VALUE as u32) << shift);
                *value = f32::from_bits(bits);
            }
        }
        Ok(values)
    }

    pub fn write_doubles(output: &mut dyn BitOutputStream, values: &[f64]) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, values.len() as i64, BITS_IN_AN_INT)?;
        for lane in 0..BYTES_IN_A_LONG {
            for &value in values {
                let bits = value.to_bits();
                output.write_byte(
                    ((bits >> (lane * BITS_IN_A_BYTE)) & MAXIMUM_SYMBOL_VALUE as u64) as u8,
                )?;
            }
        }
        Ok(())
    }

    pub fn read_doubles(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count_raw = BitStreamCodecSupport::read_unsigned(input, BITS_IN_AN_INT)?;
        let count = count_raw as i32;
        if count < 0 {
            return Err(DcpError::invalid_argument(
                "Invalid byte-stream-split count.",
            ));
        }
        let count = count as usize;
        let mut values = vec![0f64; count];
        for lane in 0..BYTES_IN_A_LONG {
            let shift = lane * BITS_IN_A_BYTE;
            for value in values.iter_mut() {
                let bits = value.to_bits()
                    | ((input.read_byte()? as u64 & MAXIMUM_SYMBOL_VALUE as u64) << shift);
                *value = f64::from_bits(bits);
            }
        }
        Ok(values)
    }
}
