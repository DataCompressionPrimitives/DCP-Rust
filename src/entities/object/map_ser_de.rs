use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;

use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// SerDe for maps whose keys and values implement [`BitStreamSerializable`].
///
/// Insertion order is preserved, matching Java's `LinkedHashMap`.
pub struct MapSerDe<K, V> {
    key_prototype: Arc<K>,
    value_prototype: Arc<V>,
    entries: Vec<(K, V)>,
    index_by_key: HashMap<K, usize>,
}

impl<K: Eq + Hash + Clone, V> MapSerDe<K, V> {
    pub fn new(key_prototype: K, value_prototype: V) -> Self {
        Self {
            key_prototype: Arc::new(key_prototype),
            value_prototype: Arc::new(value_prototype),
            entries: Vec::new(),
            index_by_key: HashMap::new(),
        }
    }

    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&index) = self.index_by_key.get(&key) {
            return Some(std::mem::replace(&mut self.entries[index].1, value));
        }
        let index = self.entries.len();
        self.index_by_key.insert(key.clone(), index);
        self.entries.push((key, value));
        None
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.index_by_key
            .get(key)
            .map(|&index| &self.entries[index].1)
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[(K, V)] {
        &self.entries
    }

    pub fn entry_set(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    pub fn key_prototype(&self) -> &K {
        self.key_prototype.as_ref()
    }

    pub fn value_prototype(&self) -> &V {
        self.value_prototype.as_ref()
    }
}

impl<K, V> BitStreamSerializable for MapSerDe<K, V>
where
    K: BitStreamSerializable + Eq + Hash + Clone,
    V: BitStreamSerializable,
{
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let count = UnsignedInteger::read_with_size(bit_input_stream, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&count) {
            return Err(DcpError::invalid_argument(format!(
                "Map count out of range: {count}"
            )));
        }
        let mut decoded = Self {
            key_prototype: Arc::clone(&self.key_prototype),
            value_prototype: Arc::clone(&self.value_prototype),
            entries: Vec::new(),
            index_by_key: HashMap::new(),
        };
        for _ in 0..count {
            let key = self.key_prototype.read_from(bit_input_stream)?;
            let value = self.value_prototype.read_from(bit_input_stream)?;
            decoded.put(key, value);
        }
        Ok(decoded)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(self.entries.len() as i64, 32)?.write_to(bit_output_stream)?;
        for (key, value) in &self.entries {
            key.write_to(bit_output_stream)?;
            value.write_to(bit_output_stream)?;
        }
        Ok(())
    }
}
