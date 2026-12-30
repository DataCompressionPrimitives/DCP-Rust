use crate::entities::bit::BitStreamSerializable;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const MAXIMUM_SAMPLE_RATE: i32 = 1_000_000;
const AMPLITUDE_BITS: usize = 16;
const FREQUENCY_BITS: usize = 32;
const PHASE_BITS: usize = 16;
const COUNT_BITS: usize = 8;
const AMPLITUDE_QUANTIZATION_MAX: f64 = ((1u32 << AMPLITUDE_BITS) - 1) as f64;
const PHASE_QUANTIZATION_MAX: f64 = ((1u32 << PHASE_BITS) - 1) as f64;
const DECIHERTZ_PER_HERTZ: f64 = 10.0;
const FULL_TURN: f64 = 2.0 * std::f64::consts::PI;

/// Sinusoidal vocoder frame analysis, synthesis and compact parameter framing.
pub struct SinusoidalVocoder;

/// A single sinusoid with amplitude, frequency in Hz and phase in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sinusoid {
    amplitude: f64,
    frequency_hz: f64,
    phase_radians: f64,
}

impl Sinusoid {
    pub fn new(amplitude: f64, frequency_hz: f64, phase_radians: f64) -> Result<Self> {
        if !(amplitude >= 0.0) || amplitude.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Amplitude must be finite and non-negative.",
            ));
        }
        if !(frequency_hz >= 0.0) || frequency_hz.is_infinite() {
            return Err(DcpError::invalid_argument(
                "Frequency must be finite and non-negative.",
            ));
        }
        if !phase_radians.is_finite() {
            return Err(DcpError::invalid_argument("Phase must be finite."));
        }
        Ok(Self {
            amplitude,
            frequency_hz,
            phase_radians,
        })
    }

    pub fn amplitude(&self) -> f64 {
        self.amplitude
    }

    pub fn frequency_hz(&self) -> f64 {
        self.frequency_hz
    }

    pub fn phase_radians(&self) -> f64 {
        self.phase_radians
    }
}

/// A sinusoidal vocoder frame with sample rate, sample count and sinusoids.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    sample_rate: i32,
    sample_count: i32,
    sinusoids: Vec<Sinusoid>,
}

impl Frame {
    pub fn new(sample_rate: i32, sample_count: i32, sinusoids: Vec<Sinusoid>) -> Result<Self> {
        if sample_rate <= 0 || sample_rate > MAXIMUM_SAMPLE_RATE {
            return Err(DcpError::invalid_argument(format!(
                "Sample rate must be in range 1-{MAXIMUM_SAMPLE_RATE} Hz."
            )));
        }
        if sample_count <= 0 {
            return Err(DcpError::invalid_argument("Sample count must be positive."));
        }
        if sinusoids.len() > SinusoidalVocoder::MAXIMUM_SINUSOIDS as usize {
            return Err(DcpError::invalid_argument(format!(
                "Sinusoid list must not be null or exceed {} entries.",
                SinusoidalVocoder::MAXIMUM_SINUSOIDS
            )));
        }
        Ok(Self {
            sample_rate,
            sample_count,
            sinusoids,
        })
    }

    pub fn sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn sample_count(&self) -> i32 {
        self.sample_count
    }

    pub fn sinusoids(&self) -> Vec<Sinusoid> {
        self.sinusoids.clone()
    }
}

impl SinusoidalVocoder {
    pub const MAXIMUM_SINUSOIDS: i32 = 64;

    pub fn analyze(samples: &[i16], sample_rate: i32, sinusoid_count: i32) -> Result<Frame> {
        if samples.is_empty() {
            return Err(DcpError::invalid_argument(
                "Samples must not be null or empty.",
            ));
        }
        if sample_rate <= 0 || sample_rate > MAXIMUM_SAMPLE_RATE {
            return Err(DcpError::invalid_argument(format!(
                "Sample rate must be in range 1-{MAXIMUM_SAMPLE_RATE} Hz."
            )));
        }
        let maximum_bins = samples.len() / 2 + 1;
        if sinusoid_count < 1
            || sinusoid_count > Self::MAXIMUM_SINUSOIDS
            || sinusoid_count as usize > maximum_bins
        {
            return Err(DcpError::invalid_argument(
                "Invalid sinusoid count for the frame.",
            ));
        }
        let length = samples.len();
        let length_f64 = length as f64;
        let mut real = vec![0.0f64; maximum_bins];
        let mut imaginary = vec![0.0f64; maximum_bins];
        for bin in 0..maximum_bins {
            let mut sum_real = 0.0f64;
            let mut sum_imaginary = 0.0f64;
            for (sample, &sample_value) in samples.iter().enumerate() {
                let angle = -2.0 * std::f64::consts::PI * bin as f64 * sample as f64 / length_f64;
                let value = sample_value as f64;
                sum_real += value * angle.cos();
                sum_imaginary += value * angle.sin();
            }
            real[bin] = sum_real;
            imaginary[bin] = sum_imaginary;
        }
        let mut magnitude = vec![0.0f64; maximum_bins];
        for bin in 0..maximum_bins {
            magnitude[bin] = real[bin].hypot(imaginary[bin]);
        }
        let mut peaks = Vec::new();
        for bin in 0..maximum_bins {
            let left = if bin > 0 { magnitude[bin - 1] } else { -1.0 };
            let right = if bin + 1 < maximum_bins {
                magnitude[bin + 1]
            } else {
                -1.0
            };
            if magnitude[bin] > 0.0 && magnitude[bin] >= left && magnitude[bin] >= right {
                peaks.push(bin);
            }
        }
        peaks.sort_by(|&left, &right| {
            magnitude[right]
                .total_cmp(&magnitude[left])
                .then_with(|| left.cmp(&right))
        });
        let mut selected: Vec<usize> = Vec::new();
        for &bin in &peaks {
            if selected.len() >= sinusoid_count as usize {
                break;
            }
            let mut near_existing = false;
            for &existing in &selected {
                if existing.abs_diff(bin) <= 1 {
                    near_existing = true;
                    break;
                }
            }
            if !near_existing {
                selected.push(bin);
            }
        }
        if selected.len() < sinusoid_count as usize {
            for &bin in &peaks {
                if selected.len() >= sinusoid_count as usize {
                    break;
                }
                if !selected.contains(&bin) {
                    selected.push(bin);
                }
            }
        }
        let mut sinusoids = Vec::with_capacity(selected.len());
        for &bin in &selected {
            let scale = if bin == 0 || bin == maximum_bins - 1 {
                1.0 / length_f64
            } else {
                2.0 / length_f64
            };
            let amplitude = magnitude[bin] * scale;
            let frequency = bin as f64 * sample_rate as f64 / length_f64;
            let phase = imaginary[bin].atan2(real[bin]);
            sinusoids.push(Sinusoid::new(amplitude, frequency, phase)?);
        }
        let sample_count = i32::try_from(length)
            .map_err(|_| DcpError::invalid_argument("Sample count is out of range."))?;
        Frame::new(sample_rate, sample_count, sinusoids)
    }

    pub fn synthesize(frame: &Frame) -> Result<Vec<i16>> {
        let sample_count = frame.sample_count as usize;
        let mut samples = vec![0i16; sample_count];
        for (sample_index, sample) in samples.iter_mut().enumerate() {
            let mut value = 0.0f64;
            for sinusoid in &frame.sinusoids {
                let angle =
                    2.0 * std::f64::consts::PI * sinusoid.frequency_hz * sample_index as f64
                        / frame.sample_rate as f64
                        + sinusoid.phase_radians;
                value += sinusoid.amplitude * angle.cos();
            }
            let rounded = java_round(value);
            let clamped = rounded.clamp(i16::MIN as i64, i16::MAX as i64);
            *sample = clamped as i16;
        }
        Ok(samples)
    }

    pub fn encode_to(output: &mut dyn BitOutputStream, frame: &Frame) -> Result<()> {
        write_unsigned(output, frame.sample_rate as i64, 32)?;
        write_unsigned(output, frame.sample_count as i64, 32)?;
        write_unsigned(output, frame.sinusoids.len() as i64, COUNT_BITS)?;
        for sinusoid in &frame.sinusoids {
            let amplitude = java_round(AMPLITUDE_QUANTIZATION_MAX.min(sinusoid.amplitude));
            let frequency = java_round(sinusoid.frequency_hz * DECIHERTZ_PER_HERTZ);
            let wrapped_phase = sinusoid.phase_radians
                - 2.0
                    * std::f64::consts::PI
                    * ((sinusoid.phase_radians + std::f64::consts::PI)
                        / (2.0 * std::f64::consts::PI))
                        .floor();
            let phase = java_round(
                (wrapped_phase + std::f64::consts::PI) / FULL_TURN * PHASE_QUANTIZATION_MAX,
            ) & 0xFFFF;
            write_unsigned(output, amplitude, AMPLITUDE_BITS)?;
            write_unsigned(output, frequency, FREQUENCY_BITS)?;
            write_unsigned(output, phase, PHASE_BITS)?;
        }
        Ok(())
    }

    pub fn decode_from(input: &mut dyn BitInputStream) -> Result<Frame> {
        let sample_rate = read_unsigned(input, 32)? as i32;
        let sample_count = read_unsigned(input, 32)? as i32;
        let count = read_unsigned(input, COUNT_BITS)? as usize;
        if count > Self::MAXIMUM_SINUSOIDS as usize {
            return Err(DcpError::invalid_argument(
                "Encoded sinusoid count exceeds the maximum.",
            ));
        }
        let mut sinusoids = Vec::with_capacity(count);
        for _ in 0..count {
            let amplitude = read_unsigned(input, AMPLITUDE_BITS)? as f64;
            let frequency = read_unsigned(input, FREQUENCY_BITS)? as f64 / DECIHERTZ_PER_HERTZ;
            let phase_value = read_unsigned(input, PHASE_BITS)? as i32;
            let phase =
                phase_value as f64 * FULL_TURN / PHASE_QUANTIZATION_MAX - std::f64::consts::PI;
            sinusoids.push(Sinusoid::new(amplitude, frequency, phase)?);
        }
        Frame::new(sample_rate, sample_count, sinusoids)
    }
}

fn java_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

fn write_unsigned(output: &mut dyn BitOutputStream, value: i64, size_in_bits: usize) -> Result<()> {
    UnsignedInteger::new(value, size_in_bits)?.write_to(output)
}

fn read_unsigned(input: &mut dyn BitInputStream, size_in_bits: usize) -> Result<i64> {
    Ok(UnsignedInteger::with_size(size_in_bits)?
        .read_from(input)?
        .value())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    #[test]
    fn analyze_synthesize_and_roundtrip() {
        let sample_rate = 8000;
        let length = 128usize;
        let mut samples = vec![0i16; length];
        for (index, sample) in samples.iter_mut().enumerate() {
            let value = (10000.0
                * (2.0 * std::f64::consts::PI * 500.0 * index as f64 / sample_rate as f64).cos())
            .round();
            *sample = value as i16;
        }
        let frame = SinusoidalVocoder::analyze(&samples, sample_rate, 1).unwrap();
        assert_eq!(frame.sample_rate(), sample_rate);
        assert_eq!(frame.sample_count(), length as i32);
        assert_eq!(frame.sinusoids().len(), 1);
        let sinusoid = frame.sinusoids()[0];
        assert!((sinusoid.frequency_hz() - 500.0).abs() < 10.0);
        assert!((sinusoid.amplitude() - 10000.0).abs() < 200.0);

        let synthesized = SinusoidalVocoder::synthesize(&frame).unwrap();
        assert_eq!(synthesized.len(), length);
        let max_error = samples
            .iter()
            .zip(synthesized.iter())
            .map(|(left, right)| (*left as i32 - *right as i32).abs())
            .max()
            .unwrap();
        assert!(max_error <= 50, "max error {max_error}");

        let mut output = ByteArrayBitOutputStream::new();
        SinusoidalVocoder::encode_to(&mut output, &frame).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = SinusoidalVocoder::decode_from(&mut input).unwrap();
        assert_eq!(decoded.sample_rate(), frame.sample_rate());
        assert_eq!(decoded.sample_count(), frame.sample_count());
        assert_eq!(decoded.sinusoids().len(), frame.sinusoids().len());
    }

    #[test]
    fn validation_errors() {
        assert!(Sinusoid::new(-1.0, 1.0, 0.0).is_err());
        assert!(Sinusoid::new(f64::INFINITY, 1.0, 0.0).is_err());
        assert!(Sinusoid::new(1.0, -1.0, 0.0).is_err());
        assert!(Sinusoid::new(1.0, 1.0, f64::NAN).is_err());
        assert!(Frame::new(0, 1, vec![]).is_err());
        assert!(Frame::new(1_000_001, 1, vec![]).is_err());
        assert!(Frame::new(8000, 0, vec![]).is_err());
        assert!(SinusoidalVocoder::analyze(&[], 8000, 1).is_err());
        assert!(SinusoidalVocoder::analyze(&[0i16; 4], 8000, 0).is_err());
        assert!(SinusoidalVocoder::analyze(&[0i16; 4], 8000, 64).is_err());
    }
}
