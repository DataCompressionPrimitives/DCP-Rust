use crate::entities::bit::{Bit, BitStreamSerializable};
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::BitUtil;
use crate::{DcpError, Result};

/// Start-Stop (start-step-stop) coded non-negative integer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StartStopInteger {
    integral_value: i64,
    step_bits: Vec<usize>,
    stage_widths: Vec<usize>,
    stage_minimums: Vec<i64>,
    stage_maximums: Vec<i64>,
}

impl StartStopInteger {
    pub fn new(integral_value: i64, step_bits: &[usize]) -> Result<Self> {
        if integral_value < 0 {
            return Err(DcpError::invalid_argument(format!(
                "Unsigned numbers cannot be negative. Value: {integral_value}"
            )));
        }
        if step_bits.is_empty() {
            return Err(DcpError::invalid_argument(
                "At least one step width is required.",
            ));
        }
        let copied_steps = step_bits.to_vec();
        let mut widths = vec![0usize; copied_steps.len()];
        let mut minimums = vec![0i64; copied_steps.len()];
        let mut maximums = vec![0i64; copied_steps.len()];
        let mut cumulative_width: usize = 0;
        let mut cumulative_offset: i64 = 0;
        for (stage_iter, &step) in copied_steps.iter().enumerate() {
            if cumulative_width + step > 63 {
                return Err(DcpError::invalid_argument(format!(
                    "Cumulative width cannot exceed 63. Width: {}",
                    cumulative_width + step
                )));
            }
            cumulative_width += step;
            widths[stage_iter] = cumulative_width;
            minimums[stage_iter] = cumulative_offset;
            let last_stage = stage_iter == copied_steps.len() - 1;
            if cumulative_width == 63 {
                if !last_stage {
                    return Err(DcpError::invalid_argument(
                        "A non-final Start-Stop stage cannot have width 63.",
                    ));
                }
                maximums[stage_iter] = i64::MAX;
            } else {
                let range_size = 1i64 << cumulative_width;
                if !last_stage {
                    cumulative_offset =
                        cumulative_offset.checked_add(range_size).ok_or_else(|| {
                            DcpError::invalid_argument("Start-Stop stage ranges overflow.")
                        })?;
                }
                maximums[stage_iter] = minimums[stage_iter]
                    .checked_add(range_size - 1)
                    .ok_or_else(|| {
                        DcpError::invalid_argument("Start-Stop stage ranges overflow.")
                    })?;
            }
        }
        if integral_value > maximums[maximums.len() - 1] {
            return Err(DcpError::invalid_argument(format!(
                "Value does not fit in Start-Stop stages. Value: {integral_value} Maximum: {}",
                maximums[maximums.len() - 1]
            )));
        }
        Ok(Self {
            integral_value,
            step_bits: copied_steps,
            stage_widths: widths,
            stage_minimums: minimums,
            stage_maximums: maximums,
        })
    }

    pub fn with_default_value(step_bits: &[usize]) -> Result<Self> {
        Self::new(0, step_bits)
    }

    fn find_stage(&self, value: i64) -> Result<usize> {
        for (stage_iter, &maximum) in self.stage_maximums.iter().enumerate() {
            if value <= maximum {
                return Ok(stage_iter);
            }
        }
        Err(DcpError::invalid_argument(
            "Value does not fit in Start-Stop stages.",
        ))
    }

    fn prefix_length(stage_iter: usize, stage_count: usize) -> usize {
        if stage_iter == stage_count - 1 {
            stage_count - 1
        } else {
            stage_iter + 1
        }
    }

    pub fn size_in_bits_for_value(value: i64, step_bits: &[usize]) -> Result<i64> {
        if step_bits.is_empty() {
            return Err(DcpError::invalid_argument(
                "At least one step width is required.",
            ));
        }
        let probe = Self::new(value, step_bits)?;
        let stage_iter = probe.find_stage(value)?;
        Ok(Self::prefix_length(stage_iter, step_bits.len()) as i64
            + probe.stage_widths[stage_iter] as i64)
    }

    pub const fn value(&self) -> i64 {
        self.integral_value
    }

    pub fn get_size_in_bits(&self) -> Result<i64> {
        let stage_iter = self.find_stage(self.integral_value)?;
        Ok(Self::prefix_length(stage_iter, self.step_bits.len()) as i64
            + self.stage_widths[stage_iter] as i64)
    }
}

impl BitStreamSerializable for StartStopInteger {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let stage_count = self.step_bits.len();
        let stage_iter = if stage_count == 1 {
            0
        } else {
            let mut zero_count = 0;
            let mut found_one = false;
            while zero_count < stage_count - 1 {
                if bit_input_stream.read_bit()?.value() {
                    found_one = true;
                    break;
                }
                zero_count += 1;
            }
            if found_one {
                if zero_count >= stage_count - 1 {
                    return Err(DcpError::invalid_argument("Invalid Start-Stop prefix."));
                }
                zero_count
            } else {
                stage_count - 1
            }
        };
        let data_value =
            BitUtil::read_unsigned_long(bit_input_stream, self.stage_widths[stage_iter])?;
        let decoded_value = self.stage_minimums[stage_iter]
            .checked_add(data_value)
            .ok_or_else(|| DcpError::invalid_argument("Start-Stop decoded value out of range."))?;
        if decoded_value < 0 || decoded_value > self.stage_maximums[stage_iter] {
            return Err(DcpError::invalid_argument(
                "Start-Stop decoded value out of range.",
            ));
        }
        Self::new(decoded_value, &self.step_bits)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let stage_iter = self.find_stage(self.integral_value)?;
        let stage_count = self.step_bits.len();
        let prefix_length = Self::prefix_length(stage_iter, stage_count);
        if stage_iter == stage_count - 1 {
            for _ in 0..prefix_length {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
        } else {
            for _ in 0..prefix_length - 1 {
                bit_output_stream.write_bit(Bit::FALSE)?;
            }
            bit_output_stream.write_bit(Bit::TRUE)?;
        }
        let data_value = self.integral_value - self.stage_minimums[stage_iter];
        BitUtil::write_unsigned_long(bit_output_stream, data_value, self.stage_widths[stage_iter])
    }
}

impl std::fmt::Display for StartStopInteger {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.integral_value)
    }
}
