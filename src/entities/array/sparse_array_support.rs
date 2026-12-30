use std::collections::BTreeMap;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Shared sorted sparse-entry serialization for indexed and bounded sparse arrays.
pub struct SparseArraySupport;

impl SparseArraySupport {
    pub fn write_entries<T: BitStreamSerializable>(
        output: &mut dyn BitOutputStream,
        entries: &BTreeMap<i32, T>,
    ) -> Result<()> {
        UnsignedInteger::new(entries.len() as i64, 32)?.write_to(output)?;
        for (index, value) in entries {
            UnsignedInteger::new(i64::from(*index), 32)?.write_to(output)?;
            value.write_to(output)?;
        }
        Ok(())
    }

    pub fn read_entries<T: BitStreamSerializable>(
        input: &mut dyn BitInputStream,
        prototype: &T,
        maximum_index_exclusive: i64,
    ) -> Result<BTreeMap<i32, T>> {
        let count = UnsignedInteger::read_with_size(input, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&count) {
            return Err(DcpError::invalid_argument(format!(
                "Sparse count out of range: {count}"
            )));
        }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let index_long = UnsignedInteger::read_with_size(input, 32)?.value();
            if index_long < 0 || index_long >= maximum_index_exclusive {
                return Err(DcpError::invalid_argument(format!(
                    "Sparse index out of range: {index_long}"
                )));
            }
            entries.insert(index_long as i32, prototype.read_from(input)?);
        }
        Ok(entries)
    }
}
