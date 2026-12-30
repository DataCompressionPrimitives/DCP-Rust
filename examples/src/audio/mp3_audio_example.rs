//! Simplified MP3-style audio encoder with DCT and adaptive scalar quantization.

use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::codes::RangeCodec;
use dcp::entities::lossy::ScalarQuantizer;
use dcp::entities::primitives::UnsignedInteger;
use dcp::entities::signal::DiscreteCosineTransform;
use dcp::entities::specialized::WaveGenerator;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result};

use crate::example_metrics::ExampleMetrics;
use crate::example_streams::ExampleStreams;

pub const FRAME_SIZE: usize = 576;
const MAGIC: [u8; 7] = *b"DCPMP3\x01";

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub samples: usize,
    pub encoded_bytes: usize,
    pub raw_pcm_bytes: usize,
    pub snr: f64,
}

pub fn sample_audio(sample_rate: i32, sample_count: i32) -> Result<Vec<i16>> {
    let fundamental = WaveGenerator::generate_sine(sample_count, 220.0, sample_rate as f64, 0.55)?;
    let second_harmonic =
        WaveGenerator::generate_sine(sample_count, 440.0, sample_rate as f64, 0.25)?;
    let third_harmonic =
        WaveGenerator::generate_sine(sample_count, 880.0, sample_rate as f64, 0.12)?;
    let mut samples = vec![0i16; sample_count as usize];
    for index in 0..samples.len() {
        let envelope = 0.25 + 0.75 * (-3.0 * index as f64 / sample_rate as f64).exp();
        let value =
            envelope * (fundamental[index] + second_harmonic[index] + third_harmonic[index]);
        samples[index] = java_round(value * 22000.0) as i16;
    }
    Ok(samples)
}

pub fn encode(samples: &[i16]) -> Result<Vec<u8>> {
    let frame_count = (samples.len() + FRAME_SIZE - 1) / FRAME_SIZE;
    let mut output = ByteArrayBitOutputStream::new();
    output.write_bytes(&MAGIC)?;
    UnsignedInteger::new(samples.len() as i64, 32)?.write_to(&mut output)?;
    for frame in 0..frame_count {
        let mut samples_in_frame = [0.0f64; FRAME_SIZE];
        for (n, slot) in samples_in_frame.iter_mut().enumerate() {
            let sample_index = frame * FRAME_SIZE + n;
            *slot = if sample_index < samples.len() {
                samples[sample_index] as f64
            } else {
                0.0
            };
        }
        let normalized = DiscreteCosineTransform::forward(&samples_in_frame);
        let mut peak = 0.0f64;
        for &value in &normalized {
            peak = peak.max(value.abs());
        }
        let step = if peak > 0.0 { peak / 127.0 } else { 1.0 };
        let quantized_values = ScalarQuantizer::quantize_values(&normalized, step)?;
        let mut quantized = vec![0u8; FRAME_SIZE];
        for k in 0..FRAME_SIZE {
            let value = quantized_values[k];
            if !(-128..=127).contains(&value) {
                return Err(DcpError::invalid_state(
                    "Adaptive MP3 example quantization overflow.",
                ));
            }
            quantized[k] = value as i8 as u8;
        }
        let compressed = ExampleStreams::encode(&RangeCodec::new(), &quantized)?;
        UnsignedInteger::new(i64::from((step as f32).to_bits()), 32)?.write_to(&mut output)?;
        UnsignedInteger::new(compressed.len() as i64, 32)?.write_to(&mut output)?;
        output.write_bytes(&compressed)?;
    }
    output.into_bytes()
}

pub fn decode(encoded: &[u8]) -> Result<Vec<i16>> {
    let mut input = ByteArrayBitInputStream::new(encoded);
    let mut magic = [0u8; MAGIC.len()];
    input.read_bytes(&mut magic)?;
    if magic != MAGIC {
        return Err(DcpError::invalid_argument(
            "Invalid MP3 example frame stream.",
        ));
    }
    let sample_count_long = UnsignedInteger::read_with_size(&mut input, 32)?.value();
    if !(0..=i32::MAX as i64).contains(&sample_count_long) {
        return Err(DcpError::invalid_argument(
            "MP3 sample count is out of range.",
        ));
    }
    let sample_count = sample_count_long as usize;
    let mut output = vec![0i16; sample_count];
    let mut output_position = 0usize;
    while output_position < sample_count {
        let step_bits = UnsignedInteger::read_with_size(&mut input, 32)?.value() as u32;
        let step = f32::from_bits(step_bits) as f64;
        let payload_length_long = UnsignedInteger::read_with_size(&mut input, 32)?.value();
        if !(0..=i32::MAX as i64).contains(&payload_length_long) {
            return Err(DcpError::invalid_argument(
                "MP3 payload length is out of range.",
            ));
        }
        let mut compressed = vec![0u8; payload_length_long as usize];
        input.read_bytes(&mut compressed)?;
        let quantized = ExampleStreams::decode(&RangeCodec::new(), &compressed, FRAME_SIZE as i64)?;
        let spectrum = ScalarQuantizer::dequantize_bytes(&quantized, step)?;
        let samples = DiscreteCosineTransform::inverse(&spectrum);
        for &sample in &samples {
            if output_position >= sample_count {
                break;
            }
            let rounded = java_round(sample).clamp(i64::from(i16::MIN), i64::from(i16::MAX));
            output[output_position] = rounded as i16;
            output_position += 1;
        }
    }
    Ok(output)
}

pub fn snr(original: &[i16], reconstructed: &[i16]) -> Result<f64> {
    ExampleMetrics::snr(original, reconstructed)
}

pub fn read_mono_wav(wav: &[u8]) -> Result<Vec<i16>> {
    if wav.len() < 12 || &wav[0..4] != b"RIFF" {
        return Err(DcpError::invalid_argument("Invalid WAV header."));
    }
    let mut position = 12usize;
    let mut channels = 1i32;
    let mut bits_per_sample = 16i32;
    let mut data_start: Option<usize> = None;
    let mut data_length = 0usize;
    while position + 8 <= wav.len() {
        let id = &wav[position..position + 4];
        let size = (read_int_le(wav, position + 4) as u32) as usize;
        let body = position + 8;
        if id == b"fmt " {
            channels = i32::from(read_short_le(wav, body + 2));
            bits_per_sample = i32::from(read_short_le(wav, body + 14));
        } else if id == b"data" {
            data_start = Some(body);
            data_length = size.min(wav.len() - body);
            break;
        }
        position = match body
            .checked_add(size)
            .and_then(|value| value.checked_add(size & 1))
        {
            Some(next) => next,
            None => break,
        };
    }
    let Some(data_start) = data_start else {
        return Err(DcpError::invalid_argument("Unsupported WAV format."));
    };
    if bits_per_sample != 8 && bits_per_sample != 16 {
        return Err(DcpError::invalid_argument("Unsupported WAV format."));
    }
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    let frame_bytes = bytes_per_sample * channels as usize;
    let sample_count = data_length / frame_bytes;
    let mut result = vec![0i16; sample_count];
    for (index, slot) in result.iter_mut().enumerate() {
        let mut mixed = 0i32;
        for channel in 0..channels as usize {
            let offset = data_start + index * frame_bytes + channel * bytes_per_sample;
            if bits_per_sample == 16 {
                mixed += i32::from(i16::from_le_bytes([wav[offset], wav[offset + 1]]));
            } else {
                mixed += i32::from(wav[offset]) - 128;
            }
        }
        *slot = (mixed / channels) as i16;
    }
    Ok(result)
}

pub fn run() -> Result<Summary> {
    let original = sample_audio(8000, (FRAME_SIZE * 4) as i32)?;
    let encoded = encode(&original)?;
    let decoded = decode(&encoded)?;
    let snr = snr(&original, &decoded)?;
    Ok(Summary {
        samples: original.len(),
        encoded_bytes: encoded.len(),
        raw_pcm_bytes: original.len() * 2,
        snr,
    })
}

fn read_int_le(data: &[u8], offset: usize) -> i32 {
    (i32::from(data[offset]))
        | (i32::from(data[offset + 1]) << 8)
        | (i32::from(data[offset + 2]) << 16)
        | (i32::from(data[offset + 3]) << 24)
}

fn read_short_le(data: &[u8], offset: usize) -> u16 {
    u16::from(data[offset]) | (u16::from(data[offset + 1]) << 8)
}

fn java_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}
