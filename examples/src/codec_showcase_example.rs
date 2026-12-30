//! Runs several core codecs over the same realistic payload to compare usability and ratios.

use dcp::entities::bit::BitStreamCodec;
use dcp::entities::codes::{
    AcbCodec, AdaptiveHuffmanCodec, AnsCodec, BpeCodec, BrotliCodec, CanonicalHuffmanCodec,
    CtwCodec, HuffmanCodec, InterleavedAnsCodec, LzCodec, LzwCodec, PpmCodec, RangeCodec,
    SnappyCodec, TunstallCodec, ZstandardCodec,
};
use dcp::Result;

use crate::example_streams::ExampleStreams;

const SENTENCE: &str = "Data compression primitives: streaming codecs, symbols and math. ";

const CODEC_NAMES: [&str; 8] = [
    "HuffmanCodec",
    "CanonicalHuffmanCodec",
    "RangeCodec",
    "LzCodec",
    "LzwCodec",
    "BrotliCodec",
    "SnappyCodec",
    "ZstandardCodec",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShowcaseRow {
    pub name: &'static str,
    pub input_bytes: usize,
    pub encoded_bytes: usize,
    pub round_trip: bool,
}

pub fn sample_payload() -> Vec<u8> {
    let mut builder = String::with_capacity(SENTENCE.len() * 120);
    for _ in 0..120 {
        builder.push_str(SENTENCE);
    }
    builder.into_bytes()
}

pub fn codecs() -> Vec<Box<dyn BitStreamCodec<Option<i64>>>> {
    vec![
        Box::new(HuffmanCodec::new()),
        Box::new(CanonicalHuffmanCodec::new()),
        Box::new(RangeCodec::new()),
        Box::new(LzCodec::new()),
        Box::new(LzwCodec::new()),
        Box::new(BrotliCodec::new()),
        Box::new(SnappyCodec::new()),
        Box::new(ZstandardCodec::new()),
    ]
}

pub fn extended_codecs() -> Vec<Box<dyn BitStreamCodec<Option<i64>>>> {
    vec![
        Box::new(TunstallCodec::new()),
        Box::new(PpmCodec::new()),
        Box::new(AcbCodec::new()),
        Box::new(CtwCodec::new()),
        Box::new(BpeCodec::new()),
        Box::new(AnsCodec::new()),
        Box::new(AdaptiveHuffmanCodec::new()),
        Box::new(InterleavedAnsCodec::new()),
    ]
}

pub fn run() -> Result<Vec<ShowcaseRow>> {
    let input = sample_payload();
    let codecs = codecs();
    let mut rows = Vec::with_capacity(CODEC_NAMES.len());
    for (&name, codec) in CODEC_NAMES.iter().zip(codecs.iter()) {
        let encoded = ExampleStreams::encode(codec.as_ref(), &input)?;
        let decoded = ExampleStreams::decode(codec.as_ref(), &encoded, input.len() as i64)?;
        rows.push(ShowcaseRow {
            name,
            input_bytes: input.len(),
            encoded_bytes: encoded.len(),
            round_trip: input == decoded,
        });
    }
    Ok(rows)
}
