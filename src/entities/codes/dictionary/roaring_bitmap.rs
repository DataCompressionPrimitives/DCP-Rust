use std::collections::BTreeMap;

use crate::entities::bit::{BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::primitives::{Boolean, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

const ARRAY_CONTAINER_THRESHOLD: usize = 4096;

#[derive(Clone, Debug)]
enum Container {
    Array(Vec<u16>),
    Bitmap { words: Vec<u64>, cardinality: i64 },
}

fn bitmap_set(words: &mut [u64], low: u16) -> bool {
    let word_index = (low >> 6) as usize;
    let mask = 1u64 << (low & 63);
    let was_set = words[word_index] & mask != 0;
    words[word_index] |= mask;
    !was_set
}

impl Container {
    fn add(&mut self, low: u16) -> Option<Container> {
        match self {
            Container::Array(values) => match values.binary_search(&low) {
                Ok(_) => None,
                Err(position) => {
                    values.insert(position, low);
                    if values.len() > ARRAY_CONTAINER_THRESHOLD {
                        let mut words = vec![0u64; 1024];
                        for &value in values.iter() {
                            bitmap_set(&mut words, value);
                        }
                        Some(Container::Bitmap {
                            words,
                            cardinality: values.len() as i64,
                        })
                    } else {
                        None
                    }
                }
            },
            Container::Bitmap { words, cardinality } => {
                if bitmap_set(words, low) {
                    *cardinality += 1;
                }
                None
            }
        }
    }

    fn remove(&mut self, low: u16) -> Option<Container> {
        match self {
            Container::Array(values) => {
                if let Ok(position) = values.binary_search(&low) {
                    values.remove(position);
                }
                None
            }
            Container::Bitmap { words, cardinality } => {
                let word_index = (low >> 6) as usize;
                let mask = 1u64 << (low & 63);
                if words[word_index] & mask == 0 {
                    return None;
                }
                words[word_index] &= !mask;
                *cardinality -= 1;
                if *cardinality <= ARRAY_CONTAINER_THRESHOLD as i64 {
                    let mut values = Vec::new();
                    for (index, &word) in words.iter().enumerate() {
                        let mut current = word;
                        while current != 0 {
                            let bit = current.trailing_zeros() as usize;
                            values.push((index * 64 + bit) as u16);
                            current &= current - 1;
                        }
                    }
                    Some(Container::Array(values))
                } else {
                    None
                }
            }
        }
    }

    fn contains(&self, low: u16) -> bool {
        match self {
            Container::Array(values) => values.binary_search(&low).is_ok(),
            Container::Bitmap { words, .. } => {
                let word_index = (low >> 6) as usize;
                let mask = 1u64 << (low & 63);
                words[word_index] & mask != 0
            }
        }
    }

    fn cardinality(&self) -> i64 {
        match self {
            Container::Array(values) => values.len() as i64,
            Container::Bitmap { cardinality, .. } => *cardinality,
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Container::Array(values) => values.is_empty(),
            Container::Bitmap { cardinality, .. } => *cardinality == 0,
        }
    }

    fn to_array_lows(&self) -> Vec<u16> {
        match self {
            Container::Array(values) => values.clone(),
            Container::Bitmap { words, .. } => {
                let mut result = Vec::new();
                for (index, &word) in words.iter().enumerate() {
                    let mut current = word;
                    while current != 0 {
                        let bit = current.trailing_zeros() as usize;
                        result.push((index * 64 + bit) as u16);
                        current &= current - 1;
                    }
                }
                result
            }
        }
    }
}

/// Simple Roaring Bitmap over unsigned 32-bit integers.
///
/// Values are partitioned by their high 16 bits into containers. Low-cardinality containers use
/// sorted arrays and high-cardinality containers use 1024-word bitmaps. Includes a self-contained
/// binary serialization format.
#[derive(Clone, Debug, Default)]
pub struct RoaringBitmap {
    containers: BTreeMap<u16, Container>,
}

impl RoaringBitmap {
    pub fn new() -> Self {
        Self {
            containers: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, value: i32) {
        let high_bits = ((value as u32) >> 16) as u16;
        let low_bits = (value as u32 & 0xFFFF) as u16;
        if let Some(container) = self.containers.get_mut(&high_bits) {
            if let Some(updated) = container.add(low_bits) {
                self.containers.insert(high_bits, updated);
            }
            return;
        }
        let mut created = Container::Array(Vec::new());
        created.add(low_bits);
        self.containers.insert(high_bits, created);
    }

    pub fn remove(&mut self, value: i32) -> bool {
        let high_bits = ((value as u32) >> 16) as u16;
        let low_bits = (value as u32 & 0xFFFF) as u16;
        let present = match self.containers.get(&high_bits) {
            Some(container) => container.contains(low_bits),
            None => return false,
        };
        if !present {
            return false;
        }
        let updated = self
            .containers
            .get_mut(&high_bits)
            .expect("container exists")
            .remove(low_bits);
        match updated {
            Some(new_container) => {
                if new_container.is_empty() {
                    self.containers.remove(&high_bits);
                } else {
                    self.containers.insert(high_bits, new_container);
                }
            }
            None => {
                let empty = self
                    .containers
                    .get(&high_bits)
                    .map(|container| container.is_empty())
                    .unwrap_or(true);
                if empty {
                    self.containers.remove(&high_bits);
                }
            }
        }
        true
    }

    pub fn contains(&self, value: i32) -> bool {
        let high_bits = ((value as u32) >> 16) as u16;
        let low_bits = (value as u32 & 0xFFFF) as u16;
        match self.containers.get(&high_bits) {
            Some(container) => container.contains(low_bits),
            None => false,
        }
    }

    pub fn cardinality(&self) -> i64 {
        let mut total = 0i64;
        for container in self.containers.values() {
            total += container.cardinality();
        }
        total
    }

    pub fn is_empty(&self) -> bool {
        self.containers.is_empty()
    }

    pub fn clear(&mut self) {
        self.containers.clear();
    }

    pub fn to_array(&self) -> Vec<i32> {
        let mut result = Vec::new();
        for (&high_bits, container) in self.containers.iter() {
            for low_bits in container.to_array_lows() {
                result.push((((high_bits as u32) << 16) | (low_bits as u32)) as i32);
            }
        }
        result
    }

    pub fn or(&mut self, other: &RoaringBitmap) {
        for value in other.to_array() {
            self.add(value);
        }
    }

    pub fn and(&mut self, other: &RoaringBitmap) {
        let mut changes: Vec<(u16, Option<Container>)> = Vec::new();
        for (&high_bits, container) in self.containers.iter() {
            let mut intersection = Container::Array(Vec::new());
            for low_bits in container.to_array_lows() {
                let value = (((high_bits as u32) << 16) | (low_bits as u32)) as i32;
                if other.contains(value) {
                    if let Some(updated) = intersection.add(low_bits) {
                        intersection = updated;
                    }
                }
            }
            if intersection.is_empty() {
                changes.push((high_bits, None));
            } else {
                changes.push((high_bits, Some(intersection)));
            }
        }
        for (high_bits, replacement) in changes {
            match replacement {
                Some(container) => {
                    self.containers.insert(high_bits, container);
                }
                None => {
                    self.containers.remove(&high_bits);
                }
            }
        }
    }

    pub fn xor(&mut self, other: &RoaringBitmap) {
        for value in other.to_array() {
            if self.contains(value) {
                self.remove(value);
            } else {
                self.add(value);
            }
        }
    }

    pub fn iter(&self) -> std::vec::IntoIter<i32> {
        self.to_array().into_iter()
    }

    pub fn iterator(&self) -> std::vec::IntoIter<i32> {
        self.iter()
    }

    fn read_inner(input: &mut dyn BitInputStream) -> Result<Self> {
        let container_count = UnsignedInteger::read_with_size(input, 32)?.value();
        if container_count < 0 || container_count > 65536 {
            return Err(DcpError::invalid_argument(format!(
                "Container count out of range. Count: {container_count}"
            )));
        }
        let mut bitmap = Self::new();
        for _ in 0..container_count {
            let key = UnsignedInteger::read_with_size(input, 16)?.value() as u16;
            let is_bitmap = input.read_bit()?.value();
            if !is_bitmap {
                let cardinality = UnsignedInteger::read_with_size(input, 32)?.value();
                if cardinality < 0 || cardinality > ARRAY_CONTAINER_THRESHOLD as i64 {
                    return Err(DcpError::invalid_argument(format!(
                        "Array container cardinality out of range. {cardinality}"
                    )));
                }
                let mut container = Container::Array(Vec::new());
                for _ in 0..cardinality {
                    let value = UnsignedInteger::read_with_size(input, 16)?.value() as u16;
                    if let Some(updated) = container.add(value) {
                        container = updated;
                    }
                }
                if !container.is_empty() {
                    bitmap.containers.insert(key, container);
                }
            } else {
                let cardinality = UnsignedInteger::read_with_size(input, 32)?.value();
                if cardinality < 0 || cardinality > 65536 {
                    return Err(DcpError::invalid_argument(format!(
                        "Bitmap container cardinality out of range. {cardinality}"
                    )));
                }
                let mut words = vec![0u64; 1024];
                for word in words.iter_mut() {
                    *word = BitUtil::read_unsigned_long(input, 64)? as u64;
                }
                if cardinality > 0 {
                    bitmap
                        .containers
                        .insert(key, Container::Bitmap { words, cardinality });
                }
            }
        }
        Ok(bitmap)
    }
}

impl PartialEq for RoaringBitmap {
    fn eq(&self, other: &Self) -> bool {
        self.to_array() == other.to_array()
    }
}

impl Eq for RoaringBitmap {}

impl<'a> IntoIterator for &'a RoaringBitmap {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for RoaringBitmap {
    type Item = i32;
    type IntoIter = std::vec::IntoIter<i32>;

    fn into_iter(self) -> Self::IntoIter {
        self.to_array().into_iter()
    }
}

impl BitStreamSerializable for RoaringBitmap {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        match Self::read_inner(bit_input_stream) {
            Ok(bitmap) => Ok(bitmap),
            Err(error @ DcpError::InvalidArgument(_)) => Err(error),
            Err(_) => Err(DcpError::invalid_argument(
                "Encoded Roaring bitmap truncated.",
            )),
        }
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(self.containers.len() as i64, 32)?.write_to(bit_output_stream)?;
        for (&high_bits, container) in self.containers.iter() {
            UnsignedInteger::new(high_bits as i64, 16)?.write_to(bit_output_stream)?;
            match container {
                Container::Bitmap { words, cardinality } => {
                    Boolean::new(true).write_to(bit_output_stream)?;
                    UnsignedInteger::new(*cardinality, 32)?.write_to(bit_output_stream)?;
                    for &word in words.iter() {
                        BitStreamCodecSupport::write_unsigned(bit_output_stream, word as i64, 64)?;
                    }
                }
                Container::Array(_) => {
                    Boolean::new(false).write_to(bit_output_stream)?;
                    let values = container.to_array_lows();
                    UnsignedInteger::new(values.len() as i64, 32)?.write_to(bit_output_stream)?;
                    for value in values {
                        UnsignedInteger::new(value as i64, 16)?.write_to(bit_output_stream)?;
                    }
                }
            }
        }
        Ok(())
    }
}
