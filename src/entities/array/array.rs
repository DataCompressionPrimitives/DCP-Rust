use std::sync::Arc;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Fixed-sequence array of [`BitStreamSerializable`] elements with binary SerDe.
pub struct Array<T> {
    prototype: Arc<T>,
    values: Vec<T>,
}

impl<T> Array<T> {
    pub fn new(prototype: T, values: Vec<T>) -> Self {
        Self {
            prototype: Arc::new(prototype),
            values,
        }
    }

    pub fn empty(prototype: T) -> Self {
        Self {
            prototype: Arc::new(prototype),
            values: Vec::new(),
        }
    }

    pub fn from_prototype(prototype: T) -> Self {
        Self::empty(prototype)
    }

    pub fn size(&self) -> usize {
        self.values.len()
    }

    pub fn get(&self, index: usize) -> Result<&T> {
        self.values.get(index).ok_or_else(|| {
            DcpError::index_out_of_bounds(format!(
                "Array index out of range: {index} Size: {}",
                self.values.len()
            ))
        })
    }

    pub fn add(&mut self, value: T) {
        self.values.push(value);
    }

    pub fn values(&self) -> &[T] {
        &self.values
    }

    pub fn prototype(&self) -> &T {
        self.prototype.as_ref()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.values.iter()
    }
}

impl<T> IntoIterator for Array<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Array<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.values.iter()
    }
}

impl<T: BitStreamSerializable> BitStreamSerializable for Array<T> {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let count = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&count) {
            return Err(DcpError::invalid_argument(format!(
                "Array count out of range: {count}"
            )));
        }
        let mut decoded_values = Vec::with_capacity(count as usize);
        for _ in 0..count {
            decoded_values.push(self.prototype.read_from(bit_input_stream)?);
        }
        Ok(Self {
            prototype: Arc::clone(&self.prototype),
            values: decoded_values,
        })
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(self.values.len() as i64, 32)?.write_to(bit_output_stream)?;
        for value in &self.values {
            value.write_to(bit_output_stream)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::primitives::UnsignedInteger;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    fn u(value: i64, bits: usize) -> UnsignedInteger {
        UnsignedInteger::new(value, bits).unwrap()
    }

    #[test]
    fn array_roundtrip() {
        let array = Array::new(u(0, 8), vec![u(1, 8), u(2, 8), u(255, 8)]);
        assert_eq!(array.size(), 3);
        assert_eq!(array.get(1).unwrap(), &u(2, 8));
        let mut output = ByteArrayBitOutputStream::new();
        array.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = Array::empty(u(0, 8)).read_from(&mut input).unwrap();
        assert_eq!(decoded.size(), 3);
        for index in 0..3 {
            assert_eq!(array.get(index).unwrap(), decoded.get(index).unwrap());
        }
    }

    #[test]
    fn sparse_and_indexed_arrays_roundtrip() {
        use crate::entities::array::{IndexedArray, SparseArray};

        let mut indexed = IndexedArray::new(u(0, 8));
        indexed.put(5, u(12, 8)).unwrap();
        indexed.put(2, u(34, 8)).unwrap();
        assert_eq!(indexed.size(), 2);
        assert!(indexed.contains_index(5));
        assert!(indexed.get(3).is_none());
        assert!(indexed.put(-1, u(1, 8)).is_err());
        let mut output = ByteArrayBitOutputStream::new();
        indexed.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = IndexedArray::new(u(0, 8)).read_from(&mut input).unwrap();
        assert_eq!(decoded.size(), 2);
        assert_eq!(decoded.get(5).unwrap(), &u(12, 8));
        assert_eq!(decoded.get(2).unwrap(), &u(34, 8));
        assert_eq!(
            decoded.entries().keys().copied().collect::<Vec<_>>(),
            vec![2, 5]
        );

        let default_value = u(0, 8);
        let mut sparse = SparseArray::new(u(0, 8), 10, default_value).unwrap();
        sparse.set(3, u(7, 8)).unwrap();
        sparse.set(5, default_value).unwrap();
        sparse.set(9, u(255, 8)).unwrap();
        assert_eq!(sparse.length(), 10);
        assert_eq!(sparse.sparse_size(), 2);
        assert_eq!(sparse.get(0).unwrap(), &default_value);
        assert_eq!(sparse.get(3).unwrap(), &u(7, 8));
        assert!(sparse.set(10, u(1, 8)).is_err());
        let mut output = ByteArrayBitOutputStream::new();
        sparse.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = SparseArray::empty(u(0, 8)).read_from(&mut input).unwrap();
        assert_eq!(decoded.length(), 10);
        assert_eq!(decoded.get(0).unwrap(), &default_value);
        assert_eq!(decoded.get(3).unwrap(), &u(7, 8));
        assert_eq!(decoded.get(9).unwrap(), &u(255, 8));
        assert_eq!(decoded.sparse_size(), 2);
    }
}
