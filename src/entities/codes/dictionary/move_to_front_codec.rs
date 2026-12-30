use crate::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Move-to-front transform and inverse for byte arrays.
///
/// Maintains a list of all 256 byte values in their current order. Each symbol is replaced by its
/// current index in the list and then moved to the front.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveToFrontCodec;

impl MoveToFrontCodec {
    pub fn new() -> Self {
        Self
    }

    fn initial_list() -> [i32; 256] {
        let mut list = [0i32; 256];
        for (index, value) in list.iter_mut().enumerate() {
            *value = index as i32;
        }
        list
    }

    fn find_position(list: &[i32; 256], symbol: i32) -> Result<usize> {
        for (index, &value) in list.iter().enumerate() {
            if value == symbol {
                return Ok(index);
            }
        }
        Err(DcpError::invalid_argument(format!(
            "Symbol not found in table. Symbol: {symbol}"
        )))
    }

    fn move_to_front(list: &mut [i32; 256], position: usize) {
        let symbol = list[position];
        let mut index = position;
        while index > 0 {
            list[index] = list[index - 1];
            index -= 1;
        }
        list[0] = symbol;
    }
}

impl BitStreamCodec<Option<i64>> for MoveToFrontCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "MTF")?;
        let mut list = Self::initial_list();
        for _ in 0..length {
            let symbol = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
            let position = Self::find_position(&list, symbol)?;
            BitStreamCodecSupport::write_unsigned(bit_output_stream, position as i64, 8)?;
            Self::move_to_front(&mut list, position);
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "MTF")?;
        let mut list = Self::initial_list();
        for _ in 0..length {
            let position = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as usize;
            let symbol = list[position];
            BitStreamCodecSupport::write_unsigned(bit_output_stream, symbol as i64, 8)?;
            Self::move_to_front(&mut list, position);
        }
        Ok(())
    }
}
