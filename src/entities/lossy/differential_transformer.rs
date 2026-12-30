use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Differential transformer: stores successive differences and reconstructs by integration.
pub struct DifferentialTransformer;

impl DifferentialTransformer {
    pub fn transform(values: &[f64]) -> Vec<f64> {
        let mut deltas = vec![0.0; values.len()];
        let mut previous = 0.0;
        for (index, &value) in values.iter().enumerate() {
            deltas[index] = value - previous;
            previous = value;
        }
        deltas
    }

    pub fn inverse(deltas: &[f64]) -> Vec<f64> {
        let mut values = vec![0.0; deltas.len()];
        let mut running = 0.0;
        for (index, &delta) in deltas.iter().enumerate() {
            running += delta;
            values[index] = running;
        }
        values
    }

    pub fn write_to(out: &mut dyn BitOutputStream, values: &[f64]) -> Result<()> {
        let deltas = Self::transform(values);
        BitStreamCodecSupport::write_doubles(out, &deltas)
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let deltas = BitStreamCodecSupport::read_doubles(input)?;
        Ok(Self::inverse(&deltas))
    }
}
