use crate::entities::bit::Bit;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Bit-level helpers for writing and reading fixed-width unsigned fields.
///
/// Widths up to 64 bits are supported. Values are treated as unsigned bit patterns; widths
/// larger than 64 bits write leading zero bits and reject non-zero high bits when reading.
pub struct BitUtil;

impl BitUtil {
    pub fn write_unsigned_long(
        bit_output_stream: &mut dyn BitOutputStream,
        value: i64,
        size_in_bits: usize,
    ) -> Result<()> {
        if size_in_bits > 64 {
            for _ in 0..(size_in_bits - 64) {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
        }
        let bits_to_write = size_in_bits.min(64);
        for bit_iter in (0..bits_to_write).rev() {
            bit_output_stream
                .write_bit(Bit::value_of(((value as u64 >> bit_iter) & 1) != 0))?;
        }
        Ok(())
    }

    pub fn read_unsigned_long(
        bit_input_stream: &mut dyn BitInputStream,
        size_in_bits: usize,
    ) -> Result<i64> {
        if size_in_bits > 64 {
            for _ in 0..(size_in_bits - 64) {
                if bit_input_stream.read_bit()?.value() {
                    return Err(DcpError::invalid_argument(format!(
                        "Value does not fit in 64 bits. Width: {size_in_bits}"
                    )));
                }
            }
        }
        let bits_to_read = size_in_bits.min(64);
        let mut value: u64 = 0;
        for _ in 0..bits_to_read {
            value = (value << 1) | (bit_input_stream.read_bit()?.value() as u64);
        }
        Ok(value as i64)
    }
}
