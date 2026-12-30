use std::collections::BTreeMap;
use std::sync::Arc;

use crate::entities::array::sparse_array_support::SparseArraySupport;
use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Sparse fixed-length array with a default value and serialized non-default entries.
pub struct SparseArray<T> {
    prototype: Arc<T>,
    length: i32,
    default_value: Arc<T>,
    entries: BTreeMap<i32, T>,
}

impl<T> SparseArray<T> {
    pub fn new(prototype: T, length: i32, default_value: T) -> Result<Self> {
        if length < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Length cannot be negative: {length}"
            )));
        }
        Ok(Self {
            prototype: Arc::new(prototype),
            length,
            default_value: Arc::new(default_value),
            entries: BTreeMap::new(),
        })
    }

    pub fn empty(prototype: T) -> Self {
        let value = Arc::new(prototype);
        Self {
            prototype: Arc::clone(&value),
            length: 0,
            default_value: value,
            entries: BTreeMap::new(),
        }
    }

    pub fn from_prototype(prototype: T) -> Self {
        Self::empty(prototype)
    }

    pub fn length(&self) -> i32 {
        self.length
    }

    pub fn get(&self, index: i32) -> Result<&T> {
        if index < 0 || index >= self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of range. Index: {index} Length: {}",
                self.length
            )));
        }
        Ok(self
            .entries
            .get(&index)
            .unwrap_or_else(|| self.default_value.as_ref()))
    }

    pub fn set(&mut self, index: i32, value: T) -> Result<()>
    where
        T: PartialEq,
    {
        if index < 0 || index >= self.length {
            return Err(DcpError::index_out_of_bounds(format!(
                "Index out of range. Index: {index} Length: {}",
                self.length
            )));
        }
        if value == *self.default_value {
            self.entries.remove(&index);
        } else {
            self.entries.insert(index, value);
        }
        Ok(())
    }

    pub fn sparse_size(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &BTreeMap<i32, T> {
        &self.entries
    }
}

impl<T: BitStreamSerializable> BitStreamSerializable for SparseArray<T> {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let decoded_length = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&decoded_length) {
            return Err(DcpError::invalid_argument(format!(
                "Sparse array length out of range: {decoded_length}"
            )));
        }
        let decoded_default = self.prototype.read_from(bit_input_stream)?;
        let decoded_entries = SparseArraySupport::read_entries(
            bit_input_stream,
            self.prototype.as_ref(),
            decoded_length,
        )?;
        Ok(Self {
            prototype: Arc::clone(&self.prototype),
            length: decoded_length as i32,
            default_value: Arc::new(decoded_default),
            entries: decoded_entries,
        })
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(i64::from(self.length), 32)?.write_to(bit_output_stream)?;
        self.default_value.write_to(bit_output_stream)?;
        SparseArraySupport::write_entries(bit_output_stream, &self.entries)
    }
}
