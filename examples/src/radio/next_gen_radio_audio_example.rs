//! Audio/radio showcase: RVQ, semantic-first multi-scale RVQ, sinusoidal vocoder,
//! APRS Base-91, FT8 CRC + LDPC and systematic LT fountain coding.

use dcp::entities::audio::{FactorizedRvq, SemanticAudioRvq, SinusoidalVocoder};
use dcp::entities::bit::ProgressiveHint;
use dcp::entities::radio::{
    AprsBase91, Ft8CrcFrame, Ft8Ldpc, XorFountainCodec, XorFountainCodecDecoder,
};
use dcp::entities::signal::DiscreteCosineTransform;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::Result as DcpResult;

use crate::audio::mp3_audio_example;
use crate::example_metrics::ExampleMetrics;

#[derive(Clone, Debug)]
pub struct Result {
    pub rvq_stages: i32,
    pub rvq_relative_error: f64,
    pub semantic_scales: i32,
    pub semantic_relative_error: f64,
    pub semantic_frame_round_trip: bool,
    pub semantic_layer_errors: Vec<f64>,
    pub semantic_prefix_unread_bytes: i32,
    pub vocoder_sinusoids: i32,
    pub vocoder_snr: f64,
    pub vocoder_coded_snr: f64,
    pub aprs_telemetry: String,
    pub aprs_decoded: i64,
    pub ft8_valid: bool,
    pub ft8_corrupt_rejected: bool,
    pub ldpc_valid: bool,
    pub ldpc_corrupt_rejected: bool,
    pub fountain_blocks: i32,
    pub fountain_lt_decoded: bool,
}

pub fn run() -> DcpResult<Result> {
    let samples = mp3_audio_example::sample_audio(8000, 576)?;
    let frame: Vec<f64> = samples
        .iter()
        .map(|&sample| sample as f64 / 32768.0)
        .collect();
    let spectrum = DiscreteCosineTransform::forward(&frame);
    let vector: Vec<f32> = spectrum.iter().take(2).map(|&value| value as f32).collect();
    let normalized = FactorizedRvq::normalize(&vector)?;
    let mut stage = vec![vec![0.0f32; 2]; 8];
    for (direction, entry) in stage.iter_mut().enumerate() {
        let angle = direction as f64 * std::f64::consts::PI / 4.0;
        entry[0] = angle.cos() as f32;
        entry[1] = angle.sin() as f32;
    }
    let codebooks = vec![stage.clone(), stage.clone(), stage.clone(), stage.clone()];
    let rvq = FactorizedRvq::quantize(&normalized, &codebooks)?;
    let reconstructed = FactorizedRvq::reconstruct(&rvq.indices(), &codebooks)?;
    let rvq_relative_error = ExampleMetrics::relative_error(&normalized, &reconstructed)?;

    let coarse_semantic = vec![vec![1.0f32, 0.0], vec![0.0, 1.0]];
    let semantic_vector = [normalized[0] * 2.0, normalized[1] * 2.0];
    let semantic_scales = vec![vec![stage.clone()], vec![stage.clone()]];
    let semantic_frame =
        SemanticAudioRvq::quantize_frame(&semantic_vector, &coarse_semantic, &semantic_scales)?;
    let semantic_reconstructed =
        SemanticAudioRvq::reconstruct(&semantic_frame, &coarse_semantic, &semantic_scales)?;
    let mut output = ByteArrayBitOutputStream::new();
    SemanticAudioRvq::write_frame(&mut output, &semantic_frame)?;
    let semantic_frame_bytes = output.into_bytes()?;
    let mut input = ByteArrayBitInputStream::new(&semantic_frame_bytes);
    let decoded = SemanticAudioRvq::read_frame(&mut input)?;
    let decoded_reconstruction =
        SemanticAudioRvq::reconstruct(&decoded, &coarse_semantic, &semantic_scales)?;
    let semantic_frame_round_trip = semantic_reconstructed == decoded_reconstruction;

    let mut semantic_layer_errors = vec![0.0f64; semantic_scales.len() + 1];
    let mut semantic_prefix_unread_bytes = 0i32;
    for layer in 0..=semantic_scales.len() {
        let hint = ProgressiveHint::with_limits(2, None, Some(layer as i32))?;
        let mut prefix_input = ByteArrayBitInputStream::new(&semantic_frame_bytes);
        let prefix = SemanticAudioRvq::read_frame_with_hint(&mut prefix_input, &hint)?;
        let prefix_reconstruction = SemanticAudioRvq::reconstruct_with_hint(
            &prefix,
            &coarse_semantic,
            &semantic_scales,
            &hint,
        )?;
        semantic_layer_errors[layer] =
            ExampleMetrics::relative_error(&semantic_vector, &prefix_reconstruction)?;
        if layer == 1 {
            semantic_prefix_unread_bytes = prefix_input.available() as i32;
        }
    }

    let vocoder_input = mp3_audio_example::sample_audio(8000, 256)?;
    let vocoder_frame = SinusoidalVocoder::analyze(&vocoder_input, 8000, 3)?;
    let vocoder_synthesized = SinusoidalVocoder::synthesize(&vocoder_frame)?;
    let vocoder_snr = ExampleMetrics::snr(&vocoder_input, &vocoder_synthesized)?;
    let mut output = ByteArrayBitOutputStream::new();
    SinusoidalVocoder::encode_to(&mut output, &vocoder_frame)?;
    let encoded_vocoder = output.into_bytes()?;
    let mut input = ByteArrayBitInputStream::new(&encoded_vocoder);
    let decoded_vocoder = SinusoidalVocoder::decode_from(&mut input)?;
    let coded_synthesized = SinusoidalVocoder::synthesize(&decoded_vocoder)?;
    let vocoder_coded_snr = ExampleMetrics::snr(&vocoder_input, &coded_synthesized)?;

    let telemetry = AprsBase91::encode(39_123_456, 4)?;
    let aprs_decoded = AprsBase91::decode(&telemetry)?;

    let mut payload = vec![false; Ft8CrcFrame::PAYLOAD_BITS];
    let message = b"CQ K1ABC";
    for (bit, slot) in payload.iter_mut().enumerate() {
        let byte_index = (bit / 8) % message.len();
        *slot = ((message[byte_index] >> (7 - (bit % 8))) & 1) != 0;
    }
    let mut framed = Ft8CrcFrame::append_crc(&payload)?;
    let ft8_valid = Ft8CrcFrame::verify(&framed)?;
    let codeword = Ft8Ldpc::encode(&framed)?;
    let ldpc_valid = Ft8Ldpc::verify(&codeword)?;
    let mut corrupted_codeword = codeword;
    corrupted_codeword[173] = !corrupted_codeword[173];
    let ldpc_corrupt_rejected = !Ft8Ldpc::verify(&corrupted_codeword)?;
    framed[0] = !framed[0];
    let ft8_corrupt_rejected = !Ft8CrcFrame::verify(&framed)?;

    let mut fountain_data = vec![0u8; 600];
    for (index, byte) in fountain_data.iter_mut().enumerate() {
        *byte = ((index as i32 * 31 + 7) & 0xFF) as u8;
    }
    let block_size = 64usize;
    let block_count = (fountain_data.len() + block_size - 1) / block_size;
    let symbols = XorFountainCodec::encode(&fountain_data, block_size, block_count * 5, 12345)?;
    let mut fountain_decoder = XorFountainCodecDecoder::new(block_count, block_size)?;
    for symbol in symbols.iter().skip(block_count) {
        fountain_decoder.add_symbol(symbol)?;
    }
    let fountain_lt_decoded = if fountain_decoder.is_complete() {
        fountain_data == fountain_decoder.decode_with_length(fountain_data.len())?
    } else {
        false
    };

    Ok(Result {
        rvq_stages: codebooks.len() as i32,
        rvq_relative_error,
        semantic_scales: semantic_scales.len() as i32,
        semantic_relative_error: ExampleMetrics::relative_error(
            &semantic_vector,
            &semantic_reconstructed,
        )?,
        semantic_frame_round_trip,
        semantic_layer_errors,
        semantic_prefix_unread_bytes,
        vocoder_sinusoids: vocoder_frame.sinusoids().len() as i32,
        vocoder_snr,
        vocoder_coded_snr,
        aprs_telemetry: telemetry,
        aprs_decoded,
        ft8_valid,
        ft8_corrupt_rejected,
        ldpc_valid,
        ldpc_corrupt_rejected,
        fountain_blocks: block_count as i32,
        fountain_lt_decoded,
    })
}
