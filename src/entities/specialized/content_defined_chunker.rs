use super::rolling_hash::RollingHash;
use crate::{DcpError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub offset: usize,
    pub length: usize,
}

pub fn chunk(
    data: &[u8],
    minimum_chunk_size: i32,
    maximum_chunk_size: i32,
    average_chunk_size: i32,
    base: i64,
) -> Result<Vec<Chunk>> {
    if minimum_chunk_size < 1 || maximum_chunk_size < minimum_chunk_size {
        return Err(DcpError::invalid_argument(
            "Invalid content-defined chunk bounds.",
        ));
    }
    if average_chunk_size < 1 || (average_chunk_size & (average_chunk_size - 1)) != 0 {
        return Err(DcpError::invalid_argument(
            "Average chunk size must be a power of two.",
        ));
    }
    let mask = (average_chunk_size - 1) as i64;
    let window_size = minimum_chunk_size.min(32);
    let maximum_chunk_size = maximum_chunk_size as usize;
    let minimum_chunk_size = minimum_chunk_size as usize;
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < data.len() {
        let limit = data.len().min(start.saturating_add(maximum_chunk_size));
        let mut rolling = RollingHash::new(window_size, base)?;
        let mut end = limit;
        for position in start..limit {
            let offset = position - start;
            if offset < window_size as usize {
                rolling.append(data[position]);
            } else {
                rolling.slide(data[position - window_size as usize], data[position]);
            }
            let length = offset + 1;
            if length >= minimum_chunk_size
                && ((rolling.value() & mask) == 0 || length == maximum_chunk_size)
            {
                end = position + 1;
                break;
            }
        }
        chunks.push(Chunk {
            offset: start,
            length: end - start,
        });
        start = end;
    }
    Ok(chunks)
}
