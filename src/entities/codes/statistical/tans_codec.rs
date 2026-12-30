use crate::entities::bit::bit_stream_codec::{BitStreamCodec, BufferingBitStreamCodec};
use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::entropy::AnsFrequencyTable;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const TABLE_LOG: usize = AnsFrequencyTable::SCALE_BITS;
const TABLE_SIZE: usize = 1 << TABLE_LOG;
const TABLE_MASK: usize = TABLE_SIZE - 1;

/// Symbol placement strategy for the tANS state table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpreadMode {
    /// Spread symbols across the table with an odd stride to reduce clustering.
    Fast,
    /// Place each symbol's occurrences contiguously in the table.
    Contiguous,
}

impl SpreadMode {
    pub const FAST: Self = Self::Fast;
    pub const CONTIGUOUS: Self = Self::Contiguous;
}

/// Tabled asymmetric numeral systems (tANS) codec for byte arrays.
///
/// Normalizes an order-0 frequency table over a 4096-entry state table, spreads symbols with a
/// selectable placement strategy, and precomputes decode transitions so decoding performs only
/// table lookups plus fixed-width bit reads. Encoding buffers the hinted input and constructs the
/// inverse transition ranges. Instances are stateless and thread-safe.
pub struct TansCodec {
    spread_mode: SpreadMode,
}

struct DecodeTable {
    symbol: Vec<i32>,
    bits: Vec<i32>,
    base: Vec<i32>,
}

struct EncodeTable {
    entries: Vec<Vec<EncodeEntry>>,
}

struct EncodeEntry {
    base: i32,
    bits: i32,
    state: i32,
}

struct BitGroup {
    value: i32,
    bits: i32,
}

impl TansCodec {
    pub fn new() -> Self {
        Self {
            spread_mode: SpreadMode::Fast,
        }
    }

    pub fn with_spread_mode(spread_mode: SpreadMode) -> Self {
        Self { spread_mode }
    }

    pub fn new_with_spread_mode(spread_mode: SpreadMode) -> Self {
        Self::with_spread_mode(spread_mode)
    }

    /// Validates an optional spread mode, mirroring the Java `null` check.
    pub fn with_optional_spread_mode(spread_mode: Option<SpreadMode>) -> Result<Self> {
        match spread_mode {
            Some(mode) => Ok(Self::with_spread_mode(mode)),
            None => Err(DcpError::invalid_argument("Spread mode must not be null.")),
        }
    }

    pub fn spread_mode(&self) -> SpreadMode {
        self.spread_mode
    }

    fn write_frequency_table(
        output: &mut dyn BitOutputStream,
        frequencies: &[i32],
        present_symbols: &[i32],
    ) -> Result<()> {
        output.write_byte(((present_symbols.len() as i32 >> 8) & 0xFF) as u8)?;
        output.write_byte((present_symbols.len() & 0xFF) as u8)?;
        for &symbol in present_symbols {
            let frequency = frequencies[symbol as usize];
            output.write_byte((symbol & 0xFF) as u8)?;
            output.write_byte(((frequency >> 8) & 0xFF) as u8)?;
            output.write_byte((frequency & 0xFF) as u8)?;
        }
        Ok(())
    }

    fn build_symbol_table(frequencies: &[i32], mode: SpreadMode) -> Vec<i32> {
        let mut table = vec![0i32; TABLE_SIZE];
        let mut position: usize = 0;
        if mode == SpreadMode::Contiguous {
            for symbol in 0..frequencies.len() {
                for _ in 0..frequencies[symbol] as usize {
                    table[position] = symbol as i32;
                    position += 1;
                }
            }
            return table;
        }
        let step = (TABLE_SIZE >> 1) + (TABLE_SIZE >> 3) + 3;
        for symbol in 0..frequencies.len() {
            for _ in 0..frequencies[symbol] as usize {
                table[position] = symbol as i32;
                position = (position + step) & TABLE_MASK;
            }
        }
        table
    }

    fn build_decode_table(frequencies: &[i32], symbol_table: &[i32]) -> Result<DecodeTable> {
        let mut next_state = frequencies.to_vec();
        let mut symbol = vec![0i32; TABLE_SIZE];
        let mut bits = vec![0i32; TABLE_SIZE];
        let mut base = vec![0i32; TABLE_SIZE];
        for state in 0..TABLE_SIZE {
            let current_symbol = symbol_table[state];
            let symbol_index = current_symbol as usize;
            let next = next_state[symbol_index];
            next_state[symbol_index] += 1;
            if next <= 0 || next > ((TABLE_SIZE as i32) << 1) - 1 {
                return Err(DcpError::invalid_state(
                    "Invalid tANS transition construction.",
                ));
            }
            let leading = 31 - (next as u32).leading_zeros() as i32;
            let nb_bits = TABLE_LOG as i32 - leading;
            if !(0..=TABLE_LOG as i32).contains(&nb_bits) {
                return Err(DcpError::invalid_state("Invalid tANS bit count."));
            }
            let new_base = (next << nb_bits) - TABLE_SIZE as i32;
            if new_base < 0 || new_base + (1i32 << nb_bits) > TABLE_SIZE as i32 {
                return Err(DcpError::invalid_state("Invalid tANS decode range."));
            }
            symbol[state] = current_symbol;
            bits[state] = nb_bits;
            base[state] = new_base;
        }
        Ok(DecodeTable { symbol, bits, base })
    }

    fn build_encode_table(decode_table: &DecodeTable) -> Result<EncodeTable> {
        let mut entries: Vec<Vec<EncodeEntry>> = (0..256).map(|_| Vec::new()).collect();
        for state in 0..TABLE_SIZE {
            let symbol = decode_table.symbol[state] as usize;
            entries[symbol].push(EncodeEntry {
                base: decode_table.base[state],
                bits: decode_table.bits[state],
                state: state as i32,
            });
        }
        for bucket in entries.iter_mut() {
            bucket.sort_by(|first, second| first.base.cmp(&second.base));
            let mut expected: i32 = 0;
            for entry in bucket.iter() {
                if entry.base != expected {
                    return Err(DcpError::invalid_state(
                        "tANS encode ranges do not partition the state table.",
                    ));
                }
                expected += 1i32 << entry.bits;
            }
        }
        Ok(EncodeTable { entries })
    }

    fn find_encode_entry(entries: &[EncodeEntry], state: i32) -> Result<&EncodeEntry> {
        if entries.is_empty() {
            return Err(DcpError::invalid_argument(
                "Symbol is absent from tANS table.",
            ));
        }
        let mut low: i32 = 0;
        let mut high: i32 = entries.len() as i32 - 1;
        while low <= high {
            let middle = ((low + high) >> 1) as usize;
            let entry = &entries[middle];
            if state < entry.base {
                high = middle as i32 - 1;
            } else if state >= entry.base + (1i32 << entry.bits) {
                low = middle as i32 + 1;
            } else {
                return Ok(entry);
            }
        }
        Err(DcpError::invalid_argument(
            "tANS encode state is not covered by the symbol table.",
        ))
    }
}

impl Default for TansCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamCodec<Option<i64>> for TansCodec {
    fn encode_to(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let length = BitStreamCodecSupport::checked_int_length(hint, "tANS")?;
        if length == 0 {
            return Ok(());
        }
        let bytes = BitStreamCodecSupport::read_bytes(input, length)?;
        let mut counts = [0i64; 256];
        for &value in &bytes {
            counts[value as usize] += 1;
        }
        let frequencies = AnsFrequencyTable::normalize(&counts, bytes.len() as i32)?;
        let present_symbols: Vec<i32> = (0..frequencies.len())
            .filter(|&symbol| frequencies[symbol] > 0)
            .map(|symbol| symbol as i32)
            .collect();
        Self::write_frequency_table(output, &frequencies, &present_symbols)?;
        let symbol_table = Self::build_symbol_table(&frequencies, self.spread_mode);
        let decode_table = Self::build_decode_table(&frequencies, &symbol_table)?;
        let encode_table = Self::build_encode_table(&decode_table)?;
        let mut state: i32 = 0;
        let mut groups: Vec<BitGroup> = Vec::with_capacity(bytes.len());
        let mut index = bytes.len();
        while index > 0 {
            index -= 1;
            let symbol = bytes[index] as usize;
            let entry = Self::find_encode_entry(&encode_table.entries[symbol], state)?;
            groups.push(BitGroup {
                value: state - entry.base,
                bits: entry.bits,
            });
            state = entry.state;
        }
        BitStreamCodecSupport::write_fixed_width(output, i64::from(state), TABLE_LOG)?;
        for group in groups.iter().rev() {
            BitStreamCodecSupport::write_fixed_width(
                output,
                i64::from(group.value),
                group.bits as usize,
            )?;
        }
        Ok(())
    }

    fn decode_from(
        &self,
        input: &mut dyn BitInputStream,
        output: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "tANS length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let high_count = i32::from(input.read_byte()?);
        let low_count = i32::from(input.read_byte()?);
        let present_count = (high_count << 8) | low_count;
        if !(1..=256).contains(&present_count) {
            return Err(DcpError::invalid_argument(format!(
                "Frequency symbol count out of range. Count: {present_count}"
            )));
        }
        let mut frequencies = vec![0i32; 256];
        let mut seen = [false; 256];
        for _ in 0..present_count {
            let symbol = i32::from(input.read_byte()?);
            let high_frequency = i32::from(input.read_byte()?);
            let low_frequency = i32::from(input.read_byte()?);
            let frequency = (high_frequency << 8) | low_frequency;
            if !(1..=TABLE_SIZE as i32).contains(&frequency) {
                return Err(DcpError::invalid_argument(format!(
                    "Frequency out of range for symbol {symbol}: {frequency}"
                )));
            }
            if seen[symbol as usize] {
                return Err(DcpError::invalid_argument(format!(
                    "Duplicate symbol in tANS frequency table: {symbol}"
                )));
            }
            seen[symbol as usize] = true;
            frequencies[symbol as usize] = frequency;
        }
        let mut total: i32 = 0;
        for &frequency in &frequencies {
            total += frequency;
        }
        if total != TABLE_SIZE as i32 {
            return Err(DcpError::invalid_argument(
                "Serialized tANS frequency table is invalid.",
            ));
        }
        let symbol_table = Self::build_symbol_table(&frequencies, self.spread_mode);
        let table = Self::build_decode_table(&frequencies, &symbol_table)?;
        let initial_state = BitStreamCodecSupport::read_fixed_width(input, TABLE_LOG)? as i32;
        if !(0..TABLE_SIZE as i32).contains(&initial_state) {
            return Err(DcpError::invalid_argument(
                "tANS initial state is out of range.",
            ));
        }
        let mut state = initial_state;
        let mut index: i64 = 0;
        while index < hint {
            let state_index = state as usize;
            let symbol = table.symbol[state_index];
            output.write_byte(symbol as u8)?;
            let bits = table.bits[state_index];
            let bits_value = BitStreamCodecSupport::read_fixed_width(input, bits as usize)? as i32;
            state = table.base[state_index] + bits_value;
            if !(0..TABLE_SIZE as i32).contains(&state) {
                return Err(DcpError::invalid_argument(
                    "tANS transition state is out of range.",
                ));
            }
            index += 1;
        }
        Ok(())
    }
}

impl BufferingBitStreamCodec for TansCodec {}
