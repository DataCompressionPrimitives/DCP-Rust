use crate::{DcpError, Result};

pub struct KeyframeDecimator;

impl KeyframeDecimator {
    pub fn select_keyframes(
        times: &[f64],
        values: &[Vec<f64>],
        max_error: f64,
    ) -> Result<Vec<i32>> {
        Self::validate(times, values, max_error)?;
        if times.is_empty() {
            return Ok(Vec::new());
        }
        let mut kept: Vec<i32> = Vec::new();
        kept.push(0);
        let mut anchor = 0usize;
        while anchor < times.len() - 1 {
            let mut farthest = anchor + 1;
            let mut candidate = anchor + 2;
            while candidate < times.len() {
                if Self::within_error(times, values, anchor, candidate, max_error) {
                    farthest = candidate;
                } else {
                    break;
                }
                candidate += 1;
            }
            kept.push(farthest as i32);
            anchor = farthest;
        }
        Ok(kept)
    }

    pub fn reconstruct(
        times: &[f64],
        values: &[Vec<f64>],
        keyframes: &[i32],
    ) -> Result<Vec<Vec<f64>>> {
        Self::validate(times, values, 0.0)?;
        if keyframes.is_empty() {
            if !times.is_empty() {
                return Err(DcpError::invalid_argument("Keyframes must not be empty."));
            }
            return Ok(Vec::new());
        }
        for index in 0..keyframes.len() {
            if keyframes[index] < 0
                || keyframes[index] >= times.len() as i32
                || (index > 0 && keyframes[index] <= keyframes[index - 1])
            {
                return Err(DcpError::invalid_argument(
                    "Keyframe indices must be increasing and valid.",
                ));
            }
        }
        let mut result = vec![Vec::new(); times.len()];
        let mut segment = 0usize;
        for sample in 0..times.len() {
            while segment + 2 < keyframes.len() && keyframes[segment + 1] < sample as i32 {
                segment += 1;
            }
            let left = keyframes[segment] as usize;
            let right_index = (segment + 1).min(keyframes.len() - 1);
            let right = keyframes[right_index] as usize;
            if left == right || sample == left {
                result[sample] = values[left].clone();
            } else if sample == right {
                result[sample] = values[right].clone();
            } else {
                let alpha = (times[sample] - times[left]) / (times[right] - times[left]);
                let mut row = vec![0.0; values[left].len()];
                for dimension in 0..values[left].len() {
                    row[dimension] = values[left][dimension]
                        + alpha * (values[right][dimension] - values[left][dimension]);
                }
                result[sample] = row;
            }
        }
        Ok(result)
    }

    fn within_error(
        times: &[f64],
        values: &[Vec<f64>],
        left: usize,
        right: usize,
        max_error: f64,
    ) -> bool {
        let duration = times[right] - times[left];
        for sample in (left + 1)..right {
            let alpha = (times[sample] - times[left]) / duration;
            let mut squared = 0.0;
            for dimension in 0..values[left].len() {
                let interpolated = values[left][dimension]
                    + alpha * (values[right][dimension] - values[left][dimension]);
                let error = values[sample][dimension] - interpolated;
                squared += error * error;
            }
            if squared.sqrt() > max_error {
                return false;
            }
        }
        true
    }

    fn validate(times: &[f64], values: &[Vec<f64>], max_error: f64) -> Result<()> {
        if times.len() != values.len() {
            return Err(DcpError::invalid_argument(
                "Times and values must have equal lengths.",
            ));
        }
        if !(max_error >= 0.0) || max_error.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Max error must be non-negative and finite.",
            ));
        }
        if values.is_empty() {
            return Ok(());
        }
        let dimensions = values[0].len();
        for index in 0..times.len() {
            if index > 0 && !(times[index] > times[index - 1]) {
                return Err(DcpError::invalid_argument(
                    "Times must be strictly increasing.",
                ));
            }
            if values[index].len() != dimensions {
                return Err(DcpError::invalid_argument(
                    "Value rows must have equal dimensions.",
                ));
            }
        }
        Ok(())
    }
}
