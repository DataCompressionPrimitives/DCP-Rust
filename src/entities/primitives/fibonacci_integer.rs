use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Fibonacci (C1, order 2) coded non-negative integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FibonacciInteger {
    integral_value: i64,
}

impl FibonacciInteger {
    fn fibonacci_numbers() -> Vec<u64> {
        let mut numbers = vec![1u64, 2u64];
        loop {
            let last = *numbers.last().expect("non-empty");
            let previous = numbers[numbers.len() - 2];
            if last > u64::MAX - previous {
                break;
            }
            numbers.push(last + previous);
        }
        numbers
    }

    pub fn new(integral_value: i64) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        Ok(Self { integral_value })
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    fn shifted_unsigned_value(value: i64) -> u64 {
        if value == i64::MAX {
            1u64 << 63
        } else {
            (value + 1) as u64
        }
    }

    fn highest_index(shifted_value: u64, fibonacci_numbers: &[u64]) -> Option<usize> {
        fibonacci_numbers
            .iter()
            .rposition(|&number| shifted_value >= number)
    }

    pub fn size_in_bits_for_value(value: i64) -> Result<i64> {
        if value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {value}"
            )));
        }
        let numbers = Self::fibonacci_numbers();
        let highest = Self::highest_index(Self::shifted_unsigned_value(value), &numbers)
            .ok_or_else(|| DcpError::invalid_argument("Fibonacci value out of range."))?;
        Ok(highest as i64 + 2)
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        Self::size_in_bits_for_value(self.integral_value)
    }
}

impl Default for FibonacciInteger {
    fn default() -> Self {
        Self { integral_value: 0 }
    }
}

impl BitStreamSerializable for FibonacciInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let numbers = Self::fibonacci_numbers();
        let mut shifted_value: u64 = 0;
        let mut previous_bit_set = false;
        let mut fibonacci_index: usize = 0;
        loop {
            if fibonacci_index > numbers.len() + 1 {
                return Err(DcpError::invalid_argument(
                    "Fibonacci value out of range.",
                ));
            }
            let current_bit_set = bit_input_stream.read_bit()?.value();
            if current_bit_set {
                if previous_bit_set {
                    break;
                }
                if fibonacci_index >= numbers.len() {
                    return Err(DcpError::invalid_argument(
                        "Fibonacci value out of range.",
                    ));
                }
                shifted_value = shifted_value.wrapping_add(numbers[fibonacci_index]);
                previous_bit_set = true;
            } else {
                previous_bit_set = false;
            }
            fibonacci_index += 1;
        }
        Self::new(shifted_value.wrapping_sub(1) as i64)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let numbers = Self::fibonacci_numbers();
        let shifted_value = Self::shifted_unsigned_value(self.integral_value);
        let highest_index = Self::highest_index(shifted_value, &numbers)
            .ok_or_else(|| DcpError::invalid_argument("Fibonacci value out of range."))?;
        let mut digit_bits = vec![false; highest_index + 1];
        let mut remaining = shifted_value;
        for index in (0..=highest_index).rev() {
            if remaining >= numbers[index] {
                digit_bits[index] = true;
                remaining -= numbers[index];
            }
        }
        for digit in digit_bits {
            bit_output_stream.write_bit(Bit::value_of(digit))?;
        }
        bit_output_stream.write_bit(Bit::TRUE)
    }
}

impl std::fmt::Display for FibonacciInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
