use crate::entities::bit::{BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::primitives::{Integer, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Delta encoding transform and bit-stream serializer for sequences of signed integers.
///
/// The first encoded value is the difference from zero, and each following encoded value is the
/// difference from the previous original value.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeltaCodec;

impl DeltaCodec {
    pub fn encode(values: &[i64]) -> Result<Vec<i64>> {
        let mut deltas = Vec::with_capacity(values.len());
        let mut previous_value: i64 = 0;
        for &value in values {
            let delta = value
                .checked_sub(previous_value)
                .ok_or_else(|| DcpError::invalid_argument("Delta value out of range."))?;
            deltas.push(delta);
            previous_value = value;
        }
        Ok(deltas)
    }

    pub fn decode(deltas: &[i64]) -> Result<Vec<i64>> {
        let mut values = Vec::with_capacity(deltas.len());
        let mut current_value: i64 = 0;
        for &delta in deltas {
            current_value = current_value
                .checked_add(delta)
                .ok_or_else(|| DcpError::invalid_argument("Delta decoded value out of range."))?;
            values.push(current_value);
        }
        Ok(values)
    }

    pub fn write_to(
        bit_output_stream: &mut dyn BitOutputStream,
        values: &[i64],
        delta_bits: usize,
    ) -> Result<()> {
        if !(1..=64).contains(&delta_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Delta width must be in range 1-64. Width: {delta_bits}"
            )));
        }
        let deltas = Self::encode(values)?;
        BitStreamCodecSupport::write_unsigned(bit_output_stream, values.len() as i64, 32)?;
        for delta in deltas {
            Integer::new(delta, delta_bits)?.write_to(bit_output_stream)?;
        }
        Ok(())
    }

    pub fn read_from(
        bit_input_stream: &mut dyn BitInputStream,
        delta_bits: usize,
    ) -> Result<Vec<i64>> {
        if !(1..=64).contains(&delta_bits) {
            return Err(DcpError::invalid_argument(format!(
                "Delta width must be in range 1-64. Width: {delta_bits}"
            )));
        }
        let count_long = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if count_long > i32::MAX as i64 {
            return Err(DcpError::invalid_argument(format!(
                "Delta count out of range. Count: {count_long}"
            )));
        }
        let count = count_long as usize;
        let mut deltas = Vec::new();
        for _ in 0..count {
            deltas.push(
                Integer::with_size(delta_bits)?
                    .read_from(bit_input_stream)?
                    .value(),
            );
        }
        Self::decode(&deltas)
    }
}
