/// Shared ZigZag integer mappings and square scan-order permutation.
pub struct ZigZagUtil;

impl ZigZagUtil {
    pub const fn zigzag_encode_long(value: i64) -> i64 {
        ((value << 1) ^ (value >> 63)) as i64
    }

    pub const fn zigzag_decode_long(encoded_value: i64) -> i64 {
        (((encoded_value as u64) >> 1) ^ (-(encoded_value & 1)) as u64) as i64
    }

    pub const fn zigzag_encode_int(value: i32) -> i32 {
        (value << 1) ^ (value >> 31)
    }

    pub const fn zigzag_decode_int(encoded_value: i32) -> i32 {
        (((encoded_value as u32) >> 1) ^ (-(encoded_value & 1)) as u32) as i32
    }

    /// Returns the natural row-major indices of a square matrix in diagonal zigzag scan order,
    /// as used by JPEG and similar block codecs.
    pub fn zigzag_order(size: usize) -> crate::Result<Vec<usize>> {
        if size < 1 {
            return Err(crate::DcpError::invalid_argument(format!(
                "Matrix size must be positive: {size}"
            )));
        }
        let mut order = vec![0; size * size];
        let mut position = 0;
        for diagonal in 0..=2 * (size - 1) {
            let low = diagonal.saturating_sub(size - 1);
            let high = diagonal.min(size - 1);
            if diagonal & 1 == 0 {
                for x in low..=high {
                    let y = diagonal - x;
                    order[position] = y * size + x;
                    position += 1;
                }
            } else {
                for x in (low..=high).rev() {
                    let y = diagonal - x;
                    order[position] = y * size + x;
                    position += 1;
                }
            }
        }
        Ok(order)
    }
}
