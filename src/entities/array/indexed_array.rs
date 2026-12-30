use std::collections::BTreeMap;
use std::sync::Arc;

use crate::entities::array::sparse_array_support::SparseArraySupport;
use crate::entities::bit::BitStreamSerializable;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Sparse indexing array mapping non-negative integer indices to serializable values.
pub struct IndexedArray<T> {
    prototype: Arc<T>,
    entries: BTreeMap<i32, T>,
}

impl<T> IndexedArray<T> {
    pub fn new(prototype: T) -> Self {
        Self {
            prototype: Arc::new(prototype),
            entries: BTreeMap::new(),
        }
    }

    pub fn put(&mut self, index: i32, value: T) -> Result<()> {
        if index < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Index cannot be negative: {index}"
            )));
        }
        self.entries.insert(index, value);
        Ok(())
    }

    pub fn get(&self, index: i32) -> Option<&T> {
        self.entries.get(&index)
    }

    pub fn get_mut(&mut self, index: i32) -> Option<&mut T> {
        self.entries.get_mut(&index)
    }

    pub fn remove(&mut self, index: i32) -> Option<T> {
        self.entries.remove(&index)
    }

    pub fn contains_index(&self, index: i32) -> bool {
        self.entries.contains_key(&index)
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &BTreeMap<i32, T> {
        &self.entries
    }
}

impl<T: BitStreamSerializable> BitStreamSerializable for IndexedArray<T> {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let entries = SparseArraySupport::read_entries(
            bit_input_stream,
            self.prototype.as_ref(),
            i32::MAX as i64 + 1,
        )?;
        Ok(Self {
            prototype: Arc::clone(&self.prototype),
            entries,
        })
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        SparseArraySupport::write_entries(bit_output_stream, &self.entries)
    }
}
