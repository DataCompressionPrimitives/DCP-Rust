use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::constants::BITS_IN_A_SHORT;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// HyperLogLog cardinality estimator with register SerDe.
pub struct HyperLogLog {
    precision: usize,
    registers: Vec<u8>,
}

impl HyperLogLog {
    pub fn new(precision: i32) -> Result<Self> {
        if precision < 4 || precision > 16 {
            return Err(DcpError::invalid_argument(format!(
                "Precision must be in range 4-16: {precision}"
            )));
        }
        let precision = precision as usize;
        Ok(Self {
            precision,
            registers: vec![0; 1usize << precision],
        })
    }

    pub fn add(&mut self, value: i64) {
        let hashed = Self::mix64(value);
        let index = ((hashed as u64) >> (64 - self.precision)) as usize;
        let remaining = (hashed as u64).wrapping_shl(self.precision as u32) as i64;
        let leading_zeros = if remaining == 0 {
            64 - self.precision + 1
        } else {
            (remaining as u64).leading_zeros() as usize + 1
        };
        if leading_zeros > self.registers[index] as usize {
            self.registers[index] = leading_zeros.min(255) as u8;
        }
    }

    pub fn estimate(&self) -> f64 {
        let register_count = self.registers.len();
        let alpha = if register_count == 16 {
            0.673
        } else if register_count == 32 {
            0.697
        } else if register_count == 64 {
            0.709
        } else {
            0.7213 / (1.0 + 1.079 / register_count as f64)
        };
        let mut sum = 0.0;
        let mut zero_count = 0usize;
        for &register in &self.registers {
            let value = register as u32;
            sum += 1.0 / (1i64.wrapping_shl(value) as f64);
            if value == 0 {
                zero_count += 1;
            }
        }
        let mut estimate = alpha * register_count as f64 * register_count as f64 / sum;
        if estimate <= 2.5 * register_count as f64 && zero_count > 0 {
            estimate = register_count as f64 * (register_count as f64 / zero_count as f64).ln();
        }
        estimate
    }

    pub fn write_to(&self, output: &mut dyn BitOutputStream) -> Result<()> {
        BitStreamCodecSupport::write_unsigned(output, self.precision as i64, BITS_IN_A_SHORT)?;
        BitStreamCodecSupport::write_bytes(output, &self.registers)
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Self> {
        let precision = BitStreamCodecSupport::read_unsigned(input, BITS_IN_A_SHORT)? as i32;
        let mut decoded = Self::new(precision)?;
        input.read_bytes(&mut decoded.registers)?;
        Ok(decoded)
    }

    fn mix64(mut value: i64) -> i64 {
        value ^= (value as u64 >> 33) as i64;
        value = value.wrapping_mul(0xFF51_AFD7_ED55_8CCDu64 as i64);
        value ^= (value as u64 >> 33) as i64;
        value = value.wrapping_mul(0xC4CE_B9FE_1A85_EC53u64 as i64);
        value ^= (value as u64 >> 33) as i64;
        value
    }
}
