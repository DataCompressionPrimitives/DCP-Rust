use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::entropy::AnsFrequencyTable;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Range Asymmetric Numeral Systems (rANS) codec for byte arrays.
///
/// Builds an order-0 frequency table normalized to a total of 4096, serializes the table in the
/// header, encodes symbols in reverse with an rANS state, and decodes forward.
pub struct AnsCodec;

/// Lower bound for rANS states; shared with interleaved rANS.
pub const RANS_L: i64 = 1 << 23;

impl AnsCodec {
    pub const RANS_L: i64 = 1 << 23;

    pub fn new() -> Self {
        Self
    }
}

impl Default for AnsCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for AnsCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "ANS")?;
        if length == 0 {
            return Ok(());
        }
        let input = BitStreamCodecSupport::read_bytes(bit_input_stream, length)?;
        let mut counts = [0i64; 256];
        for &symbol in &input {
            counts[symbol as usize] += 1;
        }
        let frequencies = AnsFrequencyTable::normalize(&counts, input.len() as i32)?;
        let mut cumulative = vec![0i32; 256];
        let mut present_symbols: Vec<i32> = Vec::new();
        let mut cumulative_sum: i32 = 0;
        for symbol in 0..256usize {
            cumulative[symbol] = cumulative_sum;
            if frequencies[symbol] > 0 {
                present_symbols.push(symbol as i32);
            }
            cumulative_sum = cumulative_sum.wrapping_add(frequencies[symbol]);
        }
        if cumulative_sum != AnsFrequencyTable::TOTAL_FREQUENCY {
            return Err(DcpError::invalid_state(
                "ANS frequency table does not sum to total.",
            ));
        }
        bit_output_stream.write_byte(((present_symbols.len() as i32 >> 8) & 0xFF) as u8)?;
        bit_output_stream.write_byte((present_symbols.len() & 0xFF) as u8)?;
        for &symbol in &present_symbols {
            let frequency = frequencies[symbol as usize];
            bit_output_stream.write_byte((symbol & 0xFF) as u8)?;
            bit_output_stream.write_byte(((frequency >> 8) & 0xFF) as u8)?;
            bit_output_stream.write_byte((frequency & 0xFF) as u8)?;
        }
        let mut state: i64 = RANS_L;
        let mut emitted_bytes: Vec<u8> = Vec::new();
        let mut index = input.len();
        while index > 0 {
            index -= 1;
            let symbol = input[index] as usize;
            let frequency = i64::from(frequencies[symbol]);
            let cumulative_frequency = i64::from(cumulative[symbol]);
            let maximum_state = ((RANS_L >> AnsFrequencyTable::SCALE_BITS) << 8) * frequency;
            while state >= maximum_state {
                emitted_bytes.push((state & 0xFF) as u8);
                state >>= 8;
            }
            state = ((state / frequency) << AnsFrequencyTable::SCALE_BITS)
                + (state % frequency)
                + cumulative_frequency;
        }
        for shift in [24, 16, 8, 0] {
            bit_output_stream.write_byte(((state as u64 >> shift) & 0xFF) as u8)?;
        }
        for &byte in emitted_bytes.iter().rev() {
            bit_output_stream.write_byte(byte)?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "ANS length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let high_count = i32::from(bit_input_stream.read_byte()?);
        let low_count = i32::from(bit_input_stream.read_byte()?);
        let present_count = (high_count << 8) | low_count;
        if !(1..=256).contains(&present_count) {
            return Err(DcpError::invalid_argument(format!(
                "Frequency symbol count out of range. Count: {present_count}"
            )));
        }
        let mut frequencies = vec![0i32; 256];
        for _ in 0..present_count {
            let symbol = i32::from(bit_input_stream.read_byte()?);
            let high_frequency = i32::from(bit_input_stream.read_byte()?);
            let low_frequency = i32::from(bit_input_stream.read_byte()?);
            let frequency = (high_frequency << 8) | low_frequency;
            if !(1..=AnsFrequencyTable::TOTAL_FREQUENCY).contains(&frequency) {
                return Err(DcpError::invalid_argument(format!(
                    "Frequency out of range for symbol {symbol}: {frequency}"
                )));
            }
            frequencies[symbol as usize] = frequency;
        }
        let mut cumulative = vec![0i32; 256];
        let mut cumulative_sum: i32 = 0;
        for symbol in 0..256usize {
            cumulative[symbol] = cumulative_sum;
            cumulative_sum = cumulative_sum.wrapping_add(frequencies[symbol]);
        }
        if cumulative_sum != AnsFrequencyTable::TOTAL_FREQUENCY {
            return Err(DcpError::invalid_argument(
                "Serialized frequency table is invalid.",
            ));
        }
        let mut state: i64 = 0;
        for _ in 0..4 {
            state = (state << 8) | i64::from(bit_input_stream.read_byte()?);
        }
        if state < RANS_L {
            return Err(DcpError::invalid_argument("ANS initial state is invalid."));
        }
        let mask = i64::from(AnsFrequencyTable::TOTAL_FREQUENCY - 1);
        let mut index: i64 = 0;
        while index < hint {
            let slot = (state & mask) as i32;
            let mut symbol = 0usize;
            while symbol < 256 && slot >= cumulative[symbol].wrapping_add(frequencies[symbol]) {
                symbol += 1;
            }
            if symbol >= 256 || frequencies[symbol] == 0 {
                return Err(DcpError::invalid_argument(format!(
                    "ANS slot has no symbol. Slot: {slot}"
                )));
            }
            bit_output_stream.write_byte(symbol as u8)?;
            state = i64::from(frequencies[symbol]) * (state >> AnsFrequencyTable::SCALE_BITS)
                + i64::from(slot - cumulative[symbol]);
            while state < RANS_L {
                state = (state << 8) | i64::from(bit_input_stream.read_byte()?);
            }
            index += 1;
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for AnsCodec {}
