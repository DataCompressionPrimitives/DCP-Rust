use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::transform::BitStreamTransform;
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Streaming transform from 32-bit float unit normals to packed octahedral coordinates.
pub struct OctahedralNormalTransform {
    bits_per_component: i32,
}

impl OctahedralNormalTransform {
    pub fn new() -> Self {
        Self {
            bits_per_component: super::octahedral_normal::OctahedralNormal::DEFAULT_BITS,
        }
    }

    pub fn with_bits(bits_per_component: i32) -> Result<Self> {
        if !(super::octahedral_normal::OctahedralNormal::MINIMUM_BITS
            ..=super::octahedral_normal::OctahedralNormal::MAXIMUM_BITS)
            .contains(&bits_per_component)
        {
            return Err(crate::DcpError::invalid_argument(format!(
                "Octahedral bits must be in range {}-{}: {bits_per_component}",
                super::octahedral_normal::OctahedralNormal::MINIMUM_BITS,
                super::octahedral_normal::OctahedralNormal::MAXIMUM_BITS
            )));
        }
        Ok(Self { bits_per_component })
    }

    pub fn bits_per_component(&self) -> i32 {
        self.bits_per_component
    }
}

impl Default for OctahedralNormalTransform {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamTransform<Option<i64>> for OctahedralNormalTransform {
    fn forward(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let count = BitStreamCodecSupport::checked_int_length(
            hint,
            "OctahedralNormalTransform count hint",
        )?;
        for _ in 0..count {
            let x = super::smallest_three_quaternion_transform::read_float(input)?;
            let y = super::smallest_three_quaternion_transform::read_float(input)?;
            let z = super::smallest_three_quaternion_transform::read_float(input)?;
            let packed =
                super::octahedral_normal::OctahedralNormal::pack(x, y, z, self.bits_per_component)?;
            super::smallest_three_quaternion_transform::write_int(output, packed)?;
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
            "OctahedralNormalTransform count hint",
        )?;
        for _ in 0..count {
            let packed = super::smallest_three_quaternion_transform::read_int(input)?;
            let normal = super::octahedral_normal::OctahedralNormal::unpack(
                packed,
                self.bits_per_component,
            )?;
            for component in normal {
                super::smallest_three_quaternion_transform::write_float(output, component)?;
            }
        }
        Ok(())
    }
}
