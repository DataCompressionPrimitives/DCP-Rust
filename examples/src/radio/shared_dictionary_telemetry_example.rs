//! Incremental telemetry frames under RFC 9842 shared-dictionary framing.

use dcp::entities::bit::BitStreamCodec;
use dcp::entities::codes::{DcbCodec, DczCodec, SharedDictionaryHint};
use dcp::Result as DcpResult;

use crate::example_streams::ExampleStreams;

const FRAME_SIZE: usize = 4096;
const FRAME_COUNT: usize = 4;
const UPDATE_WIDTH: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Result {
    pub dictionary_bytes: i32,
    pub frame_count: i32,
    pub raw_frame_bytes: i32,
    pub encoded_frame_bytes: i32,
    pub full_frame_encoded_bytes: i32,
    pub wire_bytes: i32,
    pub round_trip: bool,
}

pub fn run() -> DcpResult<Result> {
    let mut dictionary = vec![0u8; FRAME_SIZE];
    for (index, byte) in dictionary.iter_mut().enumerate() {
        *byte = (40 + ((index % 16) * 3)) as u8;
    }
    let mut frames = vec![vec![0u8; FRAME_SIZE]; FRAME_COUNT];
    let mut residuals = vec![vec![0u8; FRAME_SIZE]; FRAME_COUNT];
    let update_start = FRAME_SIZE - UPDATE_WIDTH;
    for frame in 0..FRAME_COUNT {
        frames[frame] = dictionary.clone();
        let start = (frame * 53) % (update_start + 1);
        for offset in 0..UPDATE_WIDTH {
            let index = start + offset;
            let delta = ((index * 3 + frame) % 7) as i32 - 3;
            frames[frame][index] = ((dictionary[index] as i8 as i32) + delta) as i8 as u8;
            residuals[frame][index] = delta as i8 as u8;
        }
    }
    let mut encoded_bytes = 0usize;
    let mut full_frame_encoded_bytes = 0usize;
    let mut round_trip = true;
    let hint = SharedDictionaryHint::new(&dictionary, FRAME_SIZE as i64)?;
    for frame in 0..FRAME_COUNT {
        let codec: Box<dyn BitStreamCodec<SharedDictionaryHint>> = if frame & 1 == 0 {
            Box::new(DczCodec::new())
        } else {
            Box::new(DcbCodec::new())
        };
        let encoded =
            ExampleStreams::encode_with_hint(codec.as_ref(), hint.clone(), &residuals[frame])?;
        encoded_bytes += encoded.len();
        let full_encoded =
            ExampleStreams::encode_with_hint(codec.as_ref(), hint.clone(), &frames[frame])?;
        full_frame_encoded_bytes += full_encoded.len();
        let decoded_residual =
            ExampleStreams::decode_with_hint(codec.as_ref(), hint.clone(), &encoded)?;
        let mut reconstructed = vec![0u8; FRAME_SIZE];
        for index in 0..FRAME_SIZE {
            reconstructed[index] =
                (dictionary[index] as i8).wrapping_add(decoded_residual[index] as i8) as u8;
        }
        round_trip = round_trip && frames[frame] == reconstructed;
    }
    let raw_frame_bytes = FRAME_COUNT * FRAME_SIZE;
    Ok(Result {
        dictionary_bytes: dictionary.len() as i32,
        frame_count: FRAME_COUNT as i32,
        raw_frame_bytes: raw_frame_bytes as i32,
        encoded_frame_bytes: encoded_bytes as i32,
        full_frame_encoded_bytes: full_frame_encoded_bytes as i32,
        wire_bytes: (dictionary.len() + encoded_bytes) as i32,
        round_trip,
    })
}
