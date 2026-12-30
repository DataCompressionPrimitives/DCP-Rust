use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Periodic wave transformer: averages each residue class modulo a period and repeats it.
pub struct PeriodicWaveTransformer;

impl PeriodicWaveTransformer {
    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64], period: i32) -> Result<()> {
        if period < 1 || period > 65536 {
            return Err(DcpError::invalid_argument(format!(
                "Period must be 1-65536: {period}"
            )));
        }
        let period = period as usize;
        let mut sums = vec![0.0; period];
        let mut counts = vec![0usize; period];
        for (index, &value) in values.iter().enumerate() {
            let residue = index % period;
            sums[residue] += value;
            counts[residue] += 1;
        }
        let mut pattern = vec![0.0; period];
        for residue in 0..period {
            pattern[residue] = if counts[residue] == 0 {
                0.0
            } else {
                sums[residue] / counts[residue] as f64
            };
        }
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, period as i32)?;
        BitStreamCodecSupport::write_doubles(out, &pattern)
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let length = BitStreamCodecSupport::read_int(input)?;
        let period = BitStreamCodecSupport::read_int(input)?;
        let pattern = BitStreamCodecSupport::read_doubles(input)?;
        if length < 0 || period < 1 || pattern.len() != period as usize {
            return Err(DcpError::invalid_argument("Invalid periodic wave header."));
        }
        let period = period as usize;
        let mut result = vec![0.0; length as usize];
        for (index, value) in result.iter_mut().enumerate() {
            *value = pattern[index % period];
        }
        Ok(result)
    }
}
