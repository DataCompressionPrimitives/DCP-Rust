use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::entities::entropy::EntropyUtil;
use crate::entities::primitives::{UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Block Taboo coded unsigned integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabooInteger {
    integral_value: i64,
    taboo_pattern: UnsignedInteger,
}

impl TabooInteger {
    pub fn new(integral_value: i64, taboo_pattern: UnsignedInteger) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if taboo_pattern.size_in_bits() < 1 {
            return Err(DcpError::invalid_argument(format!(
                "Taboo pattern must have at least one bit. Size: {}",
                taboo_pattern.size_in_bits()
            )));
        }
        Ok(Self {
            integral_value,
            taboo_pattern,
        })
    }

    pub fn with_base(integral_value: i64, base: i64) -> Result<Self> {
        let size = EntropyUtil::find_size_of_bits_to_hold(base);
        Self::new(integral_value, UnsignedInteger::new(base, size)?)
    }

    pub fn with_default_pattern(integral_value: i64) -> Result<Self> {
        Self::with_base(integral_value, 2)
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub const fn taboo_pattern(&self) -> UnsignedInteger {
        self.taboo_pattern
    }

    fn base_value(&self) -> i64 {
        (1i64 << self.taboo_pattern.size_in_bits()) - 1
    }

    fn number_of_digits(&self) -> usize {
        if self.integral_value == 0 {
            return 0;
        }
        let base = self.base_value();
        let mut base_val: i64 = 1;
        let mut next_pow: i64 = base;
        let mut digits = 1usize;
        loop {
            if next_pow > i64::MAX - base_val || self.integral_value < base_val + next_pow {
                break;
            }
            base_val += next_pow;
            digits += 1;
            if next_pow > i64::MAX / base {
                break;
            }
            next_pow *= base;
        }
        digits
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        let n = self.taboo_pattern.size_in_bits();
        if self.integral_value == 0 {
            return Ok(n as i64);
        }
        if n == 1 {
            return self
                .integral_value
                .checked_add(1)
                .ok_or_else(|| DcpError::invalid_argument("Taboo value out of range."));
        }
        let digits = self.number_of_digits();
        (digits as i64 + 1)
            .checked_mul(n as i64)
            .ok_or_else(|| DcpError::invalid_argument("Taboo size out of range."))
    }
}

impl Default for TabooInteger {
    fn default() -> Self {
        Self {
            integral_value: 0,
            taboo_pattern: UnsignedInteger::new(2, 2).expect("valid pattern"),
        }
    }
}

impl BitStreamSerializable for TabooInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let n = self.taboo_pattern.size_in_bits();
        let taboo = self.taboo_pattern.value();
        if n == 1 {
            let mut count: i64 = 0;
            while bit_input_stream.read_bit()?.int_value() != taboo {
                count = count
                    .checked_add(1)
                    .ok_or_else(|| DcpError::invalid_argument("Taboo value out of range."))?;
            }
            return Self::new(count, self.taboo_pattern);
        }

        let base = self.base_value();
        let mut value: i64 = 0;
        let mut base_val: i64 = 0;
        let mut power: i64 = 1;
        loop {
            let chunk = UnsignedInteger::read_with_size(bit_input_stream, n)?.value();
            if chunk == taboo {
                break;
            }
            let digit = if chunk > taboo { chunk - 1 } else { chunk };
            value = value
                .checked_mul(base)
                .and_then(|product| product.checked_add(digit))
                .ok_or_else(|| DcpError::invalid_argument("Value too large to decode."))?;
            base_val = base_val
                .checked_add(power)
                .ok_or_else(|| DcpError::invalid_argument("Value too large to decode."))?;
            power = power.checked_mul(base).unwrap_or(i64::MAX);
        }
        let decoded = value
            .checked_add(base_val)
            .ok_or_else(|| DcpError::invalid_argument("Value too large to decode."))?;
        Self::new(decoded, self.taboo_pattern)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let n = self.taboo_pattern.size_in_bits();
        let taboo = self.taboo_pattern.value();
        if n == 1 {
            let forbidden_bit = taboo == 1;
            for _ in 0..self.integral_value {
                bit_output_stream.write_bit(Bit::value_of(!forbidden_bit))?;
            }
            return bit_output_stream.write_bit(Bit::value_of(forbidden_bit));
        }
        if self.integral_value == 0 {
            return self.taboo_pattern.write_to(bit_output_stream);
        }

        let base = self.base_value();
        let digits = self.number_of_digits();
        let mut base_val: i64 = 1;
        let mut next_pow: i64 = base;
        for i in 1..digits {
            base_val += next_pow;
            if i + 1 < digits {
                next_pow *= base;
            }
        }

        let mut remaining = self.integral_value - base_val;
        let mut digit_values = vec![0i64; digits];
        for digit in digit_values.iter_mut() {
            *digit = remaining % base;
            remaining /= base;
        }
        for &digit in digit_values.iter().rev() {
            let mut code = digit;
            if code >= taboo {
                code += 1;
            }
            UnsignedInteger::new(code, n)?.write_to(bit_output_stream)?;
        }
        self.taboo_pattern.write_to(bit_output_stream)
    }
}

impl std::fmt::Display for TabooInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
