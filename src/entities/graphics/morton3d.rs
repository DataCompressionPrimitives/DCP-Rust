use crate::{DcpError, Result};

/// 3D Morton (Z-order) encoding, decoding and stable index sorting for non-negative 21-bit
/// coordinates.
pub struct Morton3D;

impl Morton3D {
    pub const BITS_PER_COORDINATE: i32 = 21;
    const MAXIMUM_COORDINATE: i32 = (1 << Self::BITS_PER_COORDINATE) - 1;

    pub fn encode(x: i32, y: i32, z: i32) -> Result<i64> {
        Self::validate_coordinate(x)?;
        Self::validate_coordinate(y)?;
        Self::validate_coordinate(z)?;
        let mut code: i64 = 0;
        for bit in 0..Self::BITS_PER_COORDINATE {
            let shift = bit * 3;
            code |= i64::from((x >> bit) & 1) << shift;
            code |= i64::from((y >> bit) & 1) << (shift + 1);
            code |= i64::from((z >> bit) & 1) << (shift + 2);
        }
        Ok(code)
    }

    pub fn decode(code: i64) -> Result<Vec<i32>> {
        if code < 0 {
            return Err(DcpError::invalid_argument(
                "Morton code must be non-negative.",
            ));
        }
        let mut coordinates = vec![0i32; 3];
        for bit in 0..Self::BITS_PER_COORDINATE {
            let shift = bit * 3;
            coordinates[0] |= (((code as u64 >> shift) & 1) as i32) << bit;
            coordinates[1] |= (((code as u64 >> (shift + 1)) & 1) as i32) << bit;
            coordinates[2] |= (((code as u64 >> (shift + 2)) & 1) as i32) << bit;
        }
        Ok(coordinates)
    }

    /// Returns indices sorted by Morton code (stable on equal codes) without mutating inputs.
    pub fn sort_order(x: &[i32], y: &[i32], z: &[i32]) -> Result<Vec<usize>> {
        if x.len() != y.len() || x.len() != z.len() {
            return Err(DcpError::invalid_argument(
                "Coordinate arrays must have equal lengths.",
            ));
        }
        let length = x.len();
        let mut order: Vec<usize> = (0..length).collect();
        let mut keys = Vec::with_capacity(length);
        for index in 0..length {
            keys.push(Self::encode(x[index], y[index], z[index])?);
        }
        let mut temp_order = vec![0usize; length];
        let mut temp_keys = vec![0i64; length];
        merge_sort(
            &mut order,
            &mut keys,
            &mut temp_order,
            &mut temp_keys,
            0,
            length,
        );
        Ok(order)
    }

    fn validate_coordinate(coordinate: i32) -> Result<()> {
        if coordinate < 0 || coordinate > Self::MAXIMUM_COORDINATE {
            return Err(DcpError::invalid_argument(format!(
                "Morton coordinate out of range 0-{}: {coordinate}",
                Self::MAXIMUM_COORDINATE
            )));
        }
        Ok(())
    }
}

fn merge_sort(
    order: &mut [usize],
    keys: &mut [i64],
    temp_order: &mut [usize],
    temp_keys: &mut [i64],
    start: usize,
    end: usize,
) {
    if end - start < 2 {
        return;
    }
    let middle = (start + end) / 2;
    merge_sort(order, keys, temp_order, temp_keys, start, middle);
    merge_sort(order, keys, temp_order, temp_keys, middle, end);
    let mut left = start;
    let mut right = middle;
    let mut write = start;
    while left < middle && right < end {
        if keys[left] <= keys[right] {
            temp_order[write] = order[left];
            temp_keys[write] = keys[left];
            write += 1;
            left += 1;
        } else {
            temp_order[write] = order[right];
            temp_keys[write] = keys[right];
            write += 1;
            right += 1;
        }
    }
    while left < middle {
        temp_order[write] = order[left];
        temp_keys[write] = keys[left];
        write += 1;
        left += 1;
    }
    while right < end {
        temp_order[write] = order[right];
        temp_keys[write] = keys[right];
        write += 1;
        right += 1;
    }
    order[start..end].copy_from_slice(&temp_order[start..end]);
    keys[start..end].copy_from_slice(&temp_keys[start..end]);
}
