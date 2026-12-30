use std::collections::HashMap;

use num_bigint::BigInt;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::{BigUnsignedInteger, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Symbol table mapping strings to dense numeric codes with occurrence statistics and SerDe.
pub struct SymbolTable {
    code_by_symbol: HashMap<String, i32>,
    symbol_by_code: Vec<String>,
    occurrences: Vec<i64>,
}

impl SymbolTable {
    pub fn new() -> Self {
        Self {
            code_by_symbol: HashMap::new(),
            symbol_by_code: Vec::new(),
            occurrences: Vec::new(),
        }
    }

    pub fn add(&mut self, symbol: &str) -> Result<i32> {
        let code = if let Some(&code) = self.code_by_symbol.get(symbol) {
            code
        } else {
            let next_code = self.symbol_by_code.len() as i64;
            if next_code > 0x7FFF_FFFF {
                return Err(DcpError::invalid_argument(
                    "Symbol table capacity exceeded.",
                ));
            }
            let code = next_code as i32;
            self.code_by_symbol.insert(symbol.to_string(), code);
            self.symbol_by_code.push(symbol.to_string());
            self.occurrences.push(0);
            code
        };
        let index = code as usize;
        self.occurrences[index] = self.occurrences[index].wrapping_add(1);
        Ok(code)
    }

    pub fn get_code(&self, symbol: &str) -> Option<i32> {
        self.code_by_symbol.get(symbol).copied()
    }

    pub fn get_symbol(&self, code: i32) -> Result<&str> {
        let index = usize::try_from(code).map_err(|_| {
            DcpError::index_out_of_bounds(format!("Symbol code out of range: {code}"))
        })?;
        self.symbol_by_code
            .get(index)
            .map(String::as_str)
            .ok_or_else(|| {
                DcpError::index_out_of_bounds(format!("Symbol code out of range: {code}"))
            })
    }

    pub fn get_occurrences(&self, code: i32) -> Result<i64> {
        let index = usize::try_from(code).map_err(|_| {
            DcpError::index_out_of_bounds(format!("Symbol code out of range: {code}"))
        })?;
        self.occurrences.get(index).copied().ok_or_else(|| {
            DcpError::index_out_of_bounds(format!("Symbol code out of range: {code}"))
        })
    }

    pub fn size(&self) -> usize {
        self.symbol_by_code.len()
    }

    pub fn symbols(&self) -> &[String] {
        &self.symbol_by_code
    }
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl BitStreamSerializable for SymbolTable {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let count = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&count) {
            return Err(DcpError::invalid_argument(format!(
                "Symbol count out of range: {count}"
            )));
        }
        let mut table = Self::new();
        for _ in 0..count {
            let byte_length = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
            if !(0..=i32::MAX as i64).contains(&byte_length) {
                return Err(DcpError::invalid_argument(format!(
                    "Symbol byte length out of range: {byte_length}"
                )));
            }
            let mut bytes = Vec::with_capacity(byte_length as usize);
            for _ in 0..byte_length {
                bytes.push(UnsignedInteger::read_with_size(bit_input_stream, 8)?.value() as u8);
            }
            let occurrence_value = BigUnsignedInteger::with_size(64)?
                .read_from(bit_input_stream)?
                .value()
                .clone();
            let occurrence_count = big_unsigned_64_to_long(&occurrence_value);
            let symbol = String::from_utf8_lossy(&bytes).into_owned();
            let code = table.add(&symbol)?;
            table.occurrences[code as usize] = occurrence_count;
        }
        Ok(table)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(self.symbol_by_code.len() as i64, 32)?.write_to(bit_output_stream)?;
        for (code, symbol) in self.symbol_by_code.iter().enumerate() {
            let bytes = symbol.as_bytes();
            UnsignedInteger::new(bytes.len() as i64, 32)?.write_to(bit_output_stream)?;
            for &value in bytes {
                UnsignedInteger::new(i64::from(value), 8)?.write_to(bit_output_stream)?;
            }
            BigUnsignedInteger::new(BigInt::from(self.occurrences[code]), 64)?
                .write_to(bit_output_stream)?;
        }
        Ok(())
    }
}

fn big_unsigned_64_to_long(value: &BigInt) -> i64 {
    let (_, bytes) = value.to_bytes_le();
    let mut raw = [0u8; 8];
    let count = bytes.len().min(8);
    raw[..count].copy_from_slice(&bytes[..count]);
    i64::from_le_bytes(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    #[test]
    fn symbol_table_tracks_codes_occurrences_and_roundtrips() {
        let mut table = SymbolTable::new();
        assert_eq!(table.add("alpha").unwrap(), 0);
        assert_eq!(table.add("beta").unwrap(), 1);
        assert_eq!(table.add("alpha").unwrap(), 0);
        assert_eq!(table.size(), 2);
        assert_eq!(table.get_occurrences(0).unwrap(), 2);
        assert_eq!(table.get_occurrences(1).unwrap(), 1);
        assert_eq!(table.get_symbol(1).unwrap(), "beta");
        assert_eq!(table.get_code("alpha"), Some(0));

        let mut output = ByteArrayBitOutputStream::new();
        table.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = SymbolTable::new().read_from(&mut input).unwrap();
        assert_eq!(decoded.size(), 2);
        assert_eq!(decoded.get_code("alpha"), Some(0));
        assert_eq!(decoded.get_code("beta"), Some(1));
        assert_eq!(decoded.get_occurrences(0).unwrap(), 2);
        assert_eq!(decoded.get_occurrences(1).unwrap(), 1);
    }
}
