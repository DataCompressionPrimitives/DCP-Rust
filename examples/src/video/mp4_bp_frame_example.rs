//! MP4-style GOP example encoding I, P and bidirectional B frames.

use dcp::entities::bit::{BitStreamCodec, BitStreamSerializable};
use dcp::entities::codes::{LzCodec, RangeCodec};
use dcp::entities::primitives::UnsignedInteger;
use dcp::entities::specialized::MotionPredictor;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result};

const WIDTH: i32 = 32;
const HEIGHT: i32 = 32;
const FRAME_SIZE: usize = (WIDTH * HEIGHT) as usize;
const TYPE_I: i32 = 0;
const TYPE_P: i32 = 1;
const TYPE_B: i32 = 2;
const MAGIC: [u8; 9] = *b"DCPMP4BP\x01";
const NONE: i32 = -1;

pub struct Mp4BpFrameExample;

pub struct Summary {
    pub frame_count: i32,
    pub raw_bytes: usize,
    pub encoded_bytes: usize,
    pub exact: bool,
}

impl Mp4BpFrameExample {
    pub fn sample_frame(frame_index: i32) -> Vec<u8> {
        let mut frame = vec![0u8; FRAME_SIZE];
        let shift_x = frame_index * 3;
        let shift_y = frame_index * 2;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let sx = x + shift_x;
                let sy = y + shift_y;
                let checker = ((sx / 8) + (sy / 8)) & 1;
                let value = if checker == 0 {
                    40 + (sx * 3 + sy * 2) % 120
                } else {
                    180 + (sx + sy) % 50
                };
                frame[(y * WIDTH + x) as usize] = (value & 0xFF) as u8;
            }
        }
        frame
    }

    pub fn encode(frames: &[Vec<u8>]) -> Result<Vec<u8>> {
        if frames.len() % 4 != 0 {
            return Err(DcpError::invalid_argument(
                "Expected whole four-frame GOPs (I, B, B, P).",
            ));
        }
        for frame in frames {
            if frame.len() != FRAME_SIZE {
                return Err(DcpError::invalid_argument("Invalid frame dimensions."));
            }
        }
        let mut output = ByteArrayBitOutputStream::new();
        output.write_bytes(&MAGIC)?;
        write_uint(&mut output, i64::from(WIDTH), 16)?;
        write_uint(&mut output, i64::from(HEIGHT), 16)?;
        write_uint(&mut output, frames.len() as i64, 16)?;
        let mut encoded_frame_count = 0usize;
        let mut start = 0usize;
        while start + 4 <= frames.len() {
            encode_i(&frames[start], start as i32, &mut output)?;
            encode_p(
                &frames[start + 3],
                &frames[start],
                start as i32,
                (start + 3) as i32,
                &mut output,
            )?;
            encode_b(
                &frames[start + 1],
                &frames[start],
                &frames[start + 3],
                start as i32,
                (start + 3) as i32,
                (start + 1) as i32,
                &mut output,
            )?;
            encode_b(
                &frames[start + 2],
                &frames[start],
                &frames[start + 3],
                start as i32,
                (start + 3) as i32,
                (start + 2) as i32,
                &mut output,
            )?;
            encoded_frame_count += 4;
            start += 4;
        }
        if encoded_frame_count != frames.len() {
            return Err(DcpError::invalid_state("Frame count mismatch."));
        }
        output.into_bytes()
    }

    pub fn decode(encoded: &[u8]) -> Result<Vec<Vec<u8>>> {
        let mut input = ByteArrayBitInputStream::new(encoded);
        let mut magic = [0u8; 9];
        input.read_bytes(&mut magic)?;
        if magic != MAGIC {
            return Err(DcpError::invalid_argument("Invalid MP4 BP example stream."));
        }
        let width = read_uint(&mut input, 16)? as i32;
        let height = read_uint(&mut input, 16)? as i32;
        let frame_count = read_uint(&mut input, 16)? as i32;
        if width != WIDTH || height != HEIGHT {
            return Err(DcpError::invalid_argument("Unexpected frame dimensions."));
        }
        if frame_count < 0 {
            return Err(DcpError::invalid_argument("Invalid frame count."));
        }
        let mut decoded: Vec<Option<Vec<u8>>> = vec![None; frame_count as usize];
        let mut decoded_frames = 0i32;
        while decoded_frames < frame_count {
            let display_index = read_uint(&mut input, 32)? as i32;
            let frame_type = read_uint(&mut input, 8)? as i32;
            let dx = read_uint(&mut input, 8)? as i32 - 128;
            let dy = read_uint(&mut input, 8)? as i32 - 128;
            let selector = read_uint(&mut input, 8)? as i32;
            let reference_a = read_uint(&mut input, 32)? as i32;
            let reference_b = read_uint(&mut input, 32)? as i32;
            let payload_length = read_uint(&mut input, 32)? as i32;
            if payload_length < 0 {
                return Err(DcpError::invalid_argument("Invalid payload length."));
            }
            let mut payload = vec![0u8; payload_length as usize];
            input.read_bytes(&mut payload)?;
            let frame = if frame_type == TYPE_I {
                decode_with_codec(&LzCodec, &payload, Some(FRAME_SIZE as i64))?
            } else {
                let reference_index = if frame_type == TYPE_P {
                    reference_a
                } else if selector == 0 {
                    reference_a
                } else {
                    reference_b
                };
                if reference_index < 0 || reference_index >= decoded.len() as i32 {
                    return Err(DcpError::invalid_argument(
                        "Reference frame index out of range.",
                    ));
                }
                let reference = match &decoded[reference_index as usize] {
                    Some(reference) => reference,
                    None => {
                        return Err(DcpError::invalid_argument(
                            "Reference frame has not been decoded yet.",
                        ))
                    }
                };
                let residual = decode_with_codec(&RangeCodec, &payload, Some(FRAME_SIZE as i64))?;
                MotionPredictor::reconstruct(reference, &residual, WIDTH, HEIGHT, dx, dy)?
            };
            if display_index < 0 || display_index >= decoded.len() as i32 {
                return Err(DcpError::invalid_argument(
                    "Display frame index out of range.",
                ));
            }
            decoded[display_index as usize] = Some(frame);
            decoded_frames += 1;
        }
        let mut frames = Vec::with_capacity(decoded.len());
        for frame in decoded {
            frames.push(
                frame.ok_or_else(|| DcpError::invalid_state("Incomplete decoded frame set."))?,
            );
        }
        Ok(frames)
    }

    pub fn run() -> Result<Summary> {
        let mut frames = Vec::new();
        for frame in 0..8 {
            frames.push(Self::sample_frame(frame));
        }
        let encoded = Self::encode(&frames)?;
        let decoded = Self::decode(&encoded)?;
        let mut exact = decoded.len() == frames.len();
        for index in 0..frames.len() {
            if !exact {
                break;
            }
            exact = frames[index] == decoded[index];
        }
        Ok(Summary {
            frame_count: frames.len() as i32,
            raw_bytes: frames.len() * FRAME_SIZE,
            encoded_bytes: encoded.len(),
            exact,
        })
    }
}

fn encode_i(frame: &[u8], display_index: i32, output: &mut ByteArrayBitOutputStream) -> Result<()> {
    let payload = encode_with_codec(&LzCodec, frame, Some(frame.len() as i64))?;
    write_header(
        output,
        display_index,
        TYPE_I,
        0,
        0,
        0,
        NONE,
        NONE,
        payload.len() as i32,
    )?;
    output.write_bytes(&payload)
}

fn encode_p(
    current: &[u8],
    reference: &[u8],
    reference_display_index: i32,
    display_index: i32,
    output: &mut ByteArrayBitOutputStream,
) -> Result<()> {
    let motion = MotionPredictor::find_best_translation(reference, current, WIDTH, HEIGHT, 4)?;
    let residual =
        MotionPredictor::residual(reference, current, WIDTH, HEIGHT, motion[0], motion[1])?;
    let payload = encode_with_codec(&RangeCodec, &residual, Some(residual.len() as i64))?;
    write_header(
        output,
        display_index,
        TYPE_P,
        motion[0],
        motion[1],
        0,
        reference_display_index,
        NONE,
        payload.len() as i32,
    )?;
    output.write_bytes(&payload)
}

fn encode_b(
    current: &[u8],
    past_reference: &[u8],
    future_reference: &[u8],
    past_index: i32,
    future_index: i32,
    display_index: i32,
    output: &mut ByteArrayBitOutputStream,
) -> Result<()> {
    let past_motion =
        MotionPredictor::find_best_translation(past_reference, current, WIDTH, HEIGHT, 4)?;
    let future_motion =
        MotionPredictor::find_best_translation(future_reference, current, WIDTH, HEIGHT, 4)?;
    let past_residual = MotionPredictor::residual(
        past_reference,
        current,
        WIDTH,
        HEIGHT,
        past_motion[0],
        past_motion[1],
    )?;
    let future_residual = MotionPredictor::residual(
        future_reference,
        current,
        WIDTH,
        HEIGHT,
        future_motion[0],
        future_motion[1],
    )?;
    let use_past = absolute_sum(&past_residual) <= absolute_sum(&future_residual);
    let motion = if use_past {
        &past_motion
    } else {
        &future_motion
    };
    let residual = if use_past {
        &past_residual
    } else {
        &future_residual
    };
    let payload = encode_with_codec(&RangeCodec, residual, Some(residual.len() as i64))?;
    write_header(
        output,
        display_index,
        TYPE_B,
        motion[0],
        motion[1],
        if use_past { 0 } else { 1 },
        past_index,
        future_index,
        payload.len() as i32,
    )?;
    output.write_bytes(&payload)
}

fn write_header(
    output: &mut ByteArrayBitOutputStream,
    display_index: i32,
    frame_type: i32,
    dx: i32,
    dy: i32,
    reference_selector: i32,
    reference_a: i32,
    reference_b: i32,
    payload_length: i32,
) -> Result<()> {
    write_uint(output, i64::from(display_index), 32)?;
    write_uint(output, i64::from(frame_type), 8)?;
    write_uint(output, i64::from((dx + 128) & 0xFF), 8)?;
    write_uint(output, i64::from((dy + 128) & 0xFF), 8)?;
    write_uint(output, i64::from(reference_selector & 0xFF), 8)?;
    write_uint(output, i64::from(reference_a) & 0xFFFF_FFFF, 32)?;
    write_uint(output, i64::from(reference_b) & 0xFFFF_FFFF, 32)?;
    write_uint(output, i64::from(payload_length), 32)
}

fn write_uint(output: &mut ByteArrayBitOutputStream, value: i64, bits: usize) -> Result<()> {
    UnsignedInteger::new(value, bits)?.write_to(output)
}

fn read_uint(input: &mut ByteArrayBitInputStream<'_>, bits: usize) -> Result<i64> {
    Ok(UnsignedInteger::read_with_size(input, bits)?.value())
}

fn encode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    input: &[u8],
    hint: Option<i64>,
) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec.encode_to(&mut output, &mut input_stream, hint)?;
    output.into_bytes()
}

fn decode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    encoded: &[u8],
    hint: Option<i64>,
) -> Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input_stream, &mut output, hint)?;
    output.into_bytes()
}

fn absolute_sum(values: &[u8]) -> i64 {
    let mut sum = 0i64;
    for &value in values {
        let signed = i32::from(value as i8);
        sum += i64::from(signed.abs());
    }
    sum
}
