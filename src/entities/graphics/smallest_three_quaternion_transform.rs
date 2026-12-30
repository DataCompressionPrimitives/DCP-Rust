use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::constants::BYTES_IN_AN_INT;
use crate::entities::transform::BitStreamTransform;
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Streaming transform from 32-bit float quaternions to smallest-three packed 32-bit values.
pub struct SmallestThreeQuaternionTransform;

impl SmallestThreeQuaternionTransform {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SmallestThreeQuaternionTransform {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamTransform<Option<i64>> for SmallestThreeQuaternionTransform {
    fn forward(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let count = BitStreamCodecSupport::checked_int_length(
            hint,
            "SmallestThreeQuaternionTransform count hint",
        )?;
        for _ in 0..count {
            let x = read_float(input)?;
            let y = read_float(input)?;
            let z = read_float(input)?;
            let w = read_float(input)?;
            let packed =
                super::smallest_three_quaternion::SmallestThreeQuaternion::pack(x, y, z, w)?;
            write_int(output, packed)?;
        }
        Ok(())
    }

    fn inverse(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let count = BitStreamCodecSupport::checked_int_length(
            hint,
            "SmallestThreeQuaternionTransform count hint",
        )?;
        for _ in 0..count {
            let quaternion =
                super::smallest_three_quaternion::SmallestThreeQuaternion::unpack(read_int(input)?);
            for component in quaternion {
                write_float(output, component)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn read_float(input: &mut dyn BitInputStream) -> Result<f32> {
    Ok(f32::from_bits(read_int(input)? as u32))
}

pub(crate) fn write_float(output: &mut dyn BitOutputStream, value: f32) -> Result<()> {
    write_int(output, value.to_bits() as i32)
}

pub(crate) fn read_int(input: &mut dyn BitInputStream) -> Result<i32> {
    let mut value = 0i32;
    for _ in 0..BYTES_IN_AN_INT {
        value = (value << 8) | (i32::from(input.read_byte()?) & 0xFF);
    }
    Ok(value)
}

pub(crate) fn write_int(output: &mut dyn BitOutputStream, value: i32) -> Result<()> {
    for index in 0..BYTES_IN_AN_INT {
        let shift = 8 * (BYTES_IN_AN_INT - 1 - index);
        output.write_byte(((value as u32 >> shift) & 0xFF) as u8)?;
    }
    Ok(())
}
