use crate::{DcpError, Result};

const MAX_WIDTH: i32 = 32;

/// Immutable configurable CRC engine for widths 1 through 32 bits.
///
/// Supports reflected and non-reflected input/output, arbitrary initial value and final XOR.
/// Polynomials may be supplied with or without the implicit top bit (`x^width`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crc {
    width: i32,
    polynomial: i64,
    initial_value: i64,
    reflect_input: bool,
    reflect_output: bool,
    xor_out: i64,
    mask: i64,
}

impl Crc {
    pub fn of(
        width: i32,
        polynomial: i64,
        initial_value: i64,
        reflect_input: bool,
        reflect_output: bool,
        xor_out: i64,
    ) -> Result<Self> {
        if !(1..=MAX_WIDTH).contains(&width) {
            return Err(DcpError::invalid_argument(format!(
                "CRC width must be in range 1-32: {width}"
            )));
        }
        let mask = if width == MAX_WIDTH {
            0xFFFF_FFFFi64
        } else {
            (1i64 << width) - 1
        };
        if polynomial < 0 {
            return Err(DcpError::invalid_argument(format!(
                "CRC polynomial must be non-negative: {polynomial}"
            )));
        }
        let high_bits = polynomial & !mask;
        let implicit_top_bit = 1i64 << width;
        if high_bits != 0 && high_bits != implicit_top_bit {
            return Err(DcpError::invalid_argument(format!(
                "CRC polynomial exceeds width {width} (full top bit allowed): 0x{polynomial:x}"
            )));
        }
        let normalized_polynomial = polynomial & mask;
        if normalized_polynomial == 0 {
            return Err(DcpError::invalid_argument(
                "CRC polynomial must not be zero.",
            ));
        }
        validate_value(initial_value, width, mask, "Initial value")?;
        validate_value(xor_out, width, mask, "XOR out")?;
        Ok(Self {
            width,
            polynomial: normalized_polynomial,
            initial_value,
            reflect_input,
            reflect_output,
            xor_out,
            mask,
        })
    }

    /// Standard CRC-32/ISO-HDLC (IEEE) used by PNG and many container formats.
    pub fn crc32() -> Self {
        Self::of(32, 0x04C1_1DB7, 0xFFFF_FFFF, true, true, 0xFFFF_FFFF)
            .expect("CRC-32 parameters are valid")
    }

    /// FT8/FT4 CRC-14 with polynomial `0x6757` (normalized low 14 bits `0x2757`).
    pub fn ft8() -> Self {
        Self::of(14, 0x6757, 0, false, false, 0).expect("FT8 CRC parameters are valid")
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn polynomial(&self) -> i64 {
        self.polynomial
    }

    pub fn initial_value(&self) -> i64 {
        self.initial_value
    }

    pub fn reflect_input(&self) -> bool {
        self.reflect_input
    }

    pub fn reflect_output(&self) -> bool {
        self.reflect_output
    }

    pub fn xor_out(&self) -> i64 {
        self.xor_out
    }

    pub fn compute(&self, data: &[u8]) -> i64 {
        self.compute_range(data, 0, data.len())
            .expect("full data range is always valid")
    }

    pub fn compute_range(&self, data: &[u8], offset: usize, length: usize) -> Result<i64> {
        if offset > data.len() || length > data.len() - offset {
            return Err(DcpError::index_out_of_bounds(format!(
                "Invalid CRC range. Offset: {offset} Length: {length} Size: {}",
                data.len()
            )));
        }
        let mut crc = self.initial_value;
        for index in 0..length {
            let mut current = i64::from(data[offset + index]);
            if self.reflect_input {
                current = i64::from(reverse_u32(current as u32, 8));
            }
            for bit in (0..8).rev() {
                let input_bit = (current >> bit) & 1;
                let top_bit = (crc >> (self.width - 1)) & 1;
                crc = (crc << 1) & self.mask;
                if (top_bit ^ input_bit) != 0 {
                    crc ^= self.polynomial;
                }
            }
        }
        if self.reflect_output {
            crc = i64::from(reverse_u32(crc as u32, self.width));
        }
        Ok((crc ^ self.xor_out) & self.mask)
    }

    /// Computes the CRC over the first `bit_length` bits in MSB-first order.
    ///
    /// This bit-oriented operation does not apply byte reflection.
    pub fn compute_bits(&self, data: &[u8], bit_length: usize) -> Result<i64> {
        let maximum_bits = data
            .len()
            .checked_mul(8)
            .ok_or_else(|| DcpError::invalid_argument("Invalid CRC bit length."))?;
        if bit_length > maximum_bits {
            return Err(DcpError::invalid_argument(format!(
                "Invalid CRC bit length. Bits: {bit_length} Bytes: {}",
                data.len()
            )));
        }
        let mut crc = self.initial_value;
        for bit_index in 0..bit_length {
            let byte_index = bit_index / 8;
            let bit_in_byte = 7 - (bit_index % 8);
            let input_bit = ((data[byte_index] as u64) >> bit_in_byte) & 1;
            let top_bit = ((crc as u64) >> (self.width - 1)) & 1;
            crc = (crc << 1) & self.mask;
            if (top_bit ^ input_bit) != 0 {
                crc ^= self.polynomial;
            }
        }
        Ok((crc ^ self.xor_out) & self.mask)
    }
}

fn validate_value(value: i64, width: i32, mask: i64, name: &str) -> Result<()> {
    if value < 0 || (value & !mask) != 0 {
        return Err(DcpError::invalid_argument(format!(
            "{name} does not fit in {width} bits: {value}"
        )));
    }
    Ok(())
}

fn reverse_u32(value: u32, bits: i32) -> u32 {
    let mut result = 0u32;
    for index in 0..bits {
        result = (result << 1) | ((value >> index) & 1);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_standard_vector() {
        let crc = Crc::crc32();
        assert_eq!(crc.width(), 32);
        assert_eq!(crc.polynomial(), 0x04C1_1DB7);
        assert_eq!(crc.initial_value(), 0xFFFF_FFFF);
        assert!(crc.reflect_input());
        assert!(crc.reflect_output());
        assert_eq!(crc.xor_out(), 0xFFFF_FFFF);
        assert_eq!(crc.compute(b""), 0);
        assert_eq!(crc.compute(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc.compute_range(b"123456789", 0, 9).unwrap(), 0xCBF4_3926);
    }

    #[test]
    fn ft8_crc_and_validation() {
        let ft8 = Crc::ft8();
        assert_eq!(ft8.width(), 14);
        assert_eq!(ft8.polynomial(), 0x2757);
        assert_eq!(ft8.initial_value(), 0);
        assert!(!ft8.reflect_input());
        assert!(!ft8.reflect_output());
        assert_eq!(ft8.xor_out(), 0);
        assert_eq!(
            ft8.compute(&[0xAB, 0x3C]),
            Crc::of(14, 0x6757, 0, false, false, 0)
                .unwrap()
                .compute(&[0xAB, 0x3C])
        );
        let aligned = [0x12, 0x34, 0xFE, 0x7B];
        assert_eq!(
            ft8.compute(&aligned),
            ft8.compute_bits(&aligned, aligned.len() * 8).unwrap()
        );
        let payload: Vec<u8> = (0..12).map(|index| (index * 37 + 11) as u8).collect();
        let crc77 = ft8.compute_bits(&payload, 77).unwrap();
        let crc82 = ft8.compute_bits(&payload, 82).unwrap();
        assert!((0..(1i64 << 14)).contains(&crc77));
        assert!((0..(1i64 << 14)).contains(&crc82));
        assert_eq!(ft8.compute(&[]), 0);

        assert!(Crc::of(0, 1, 0, false, false, 0).is_err());
        assert!(Crc::of(33, 1, 0, false, false, 0).is_err());
        assert!(Crc::of(14, -1, 0, false, false, 0).is_err());
        assert!(Crc::of(14, 0x8000, 0, false, false, 0).is_err());
        assert!(Crc::of(14, 0, 0, false, false, 0).is_err());
        assert!(Crc::of(14, 0x6757, 0x4000, false, false, 0).is_err());
        assert!(Crc::of(14, 0x6757, 0, false, false, 0x4000).is_err());
        assert!(ft8.compute_range(&[0u8; 2], 1, 2).is_err());
        assert!(ft8.compute_bits(&[0u8; 1], 9).is_err());
    }
}
