use dcp::entities::bit::BitStreamCodec;
use dcp::entities::codes::{AnsCodec, CanonicalHuffmanCodec, LzCodec, LzwCodec, RangeCodec};
use dcp::entities::symbol::Symbol;
use dcp_examples::codec_showcase_example;
use dcp_examples::common::fixture_path;
use dcp_examples::dna::dna_compression_example;
use dcp_examples::dna::dna_symbol::DNASymbol;
use dcp_examples::example_metrics;
use dcp_examples::example_streams;
use dcp_examples::learned::siren_coordinate_example;
use dcp_examples::learned::tensor_train_coordinate_example;
use dcp_examples::radio::next_gen_radio_audio_example;
use dcp_examples::radio::shared_dictionary_telemetry_example;

#[test]
fn example_metrics_psnr_snr_and_relative_error() {
    let identical_image = [10i32, 20, 30, 40];
    assert!(example_metrics::psnr(&identical_image, &identical_image)
        .unwrap()
        .is_infinite());
    let noisy_image = [12i32, 18, 33, 37];
    let psnr = example_metrics::psnr(&identical_image, &noisy_image).unwrap();
    assert!(psnr.is_finite() && psnr > 0.0);
    assert!(example_metrics::psnr(&identical_image, &[1, 2]).is_err());

    let original_audio = [100i16, -100, 200];
    let reconstructed_audio = [110i16, -90, 190];
    let snr = example_metrics::snr(&original_audio, &reconstructed_audio).unwrap();
    assert!(snr.is_finite() && snr > 0.0);
    assert!(example_metrics::snr(&original_audio, &reconstructed_audio[..2]).is_err());

    let expected = [1.0f32, 2.0];
    assert_eq!(
        example_metrics::relative_error(&expected, &expected).unwrap(),
        0.0
    );
    assert!(example_metrics::relative_error(&expected, &[1.5, 1.5]).unwrap() > 0.0);
    assert_eq!(
        example_metrics::relative_error(&[0.0f32, 0.0], &[1.0, 1.0]).unwrap(),
        0.0
    );
    assert!(example_metrics::relative_error(&expected, &[1.0]).is_err());
}

#[test]
fn example_streams_int_varints_reuse_base128_encoding() {
    let values = [i32::MIN, -1000, -1, 0, 1, 127, 128, 16384, i32::MAX];
    let encoded = example_streams::to_varints(&values).unwrap();
    assert_eq!(
        values.to_vec(),
        example_streams::from_varints(&encoded, values.len() as i32).unwrap()
    );

    let mut stream = Vec::new();
    for &value in &values {
        example_streams::write_varint(&mut stream, value).unwrap();
    }
    assert_eq!(encoded, stream);

    let mut position = 0usize;
    for &value in &values {
        assert_eq!(
            value,
            example_streams::read_varint(&encoded, &mut position).unwrap()
        );
    }
    assert_eq!(encoded.len(), position);

    assert!(example_streams::from_varints(&[], -1).is_err());
    assert!(example_streams::from_varints(&[0x80], 1).is_err());
    assert!(example_streams::from_varints(&[0x80, 0x80, 0x80, 0x80, 0x80, 0], 1).is_err());
    let mut out_of_range_position = 1usize;
    assert!(example_streams::read_varint(&[1], &mut out_of_range_position).is_err());
    let mut empty_position = 0usize;
    assert!(example_streams::read_varint(&[], &mut empty_position).is_err());
}

#[test]
fn dna_tp53_symbolic_compression() {
    let fragment = dna_compression_example::TP53_FRAGMENT;
    let encoded = dna_compression_example::encode(fragment).unwrap();
    assert_eq!(fragment, dna_compression_example::decode(&encoded).unwrap());
    let symbols = dna_compression_example::strand(fragment).unwrap();
    assert_eq!(symbols[0], DNASymbol::C);
    assert!(encoded.len() < fragment.chars().count() / 2);

    let summary = dna_compression_example::run().unwrap();
    assert!(summary.round_trip);
    assert_eq!(summary.bases, fragment.chars().count());
    assert_eq!(summary.encoded_bytes, encoded.len());
}

#[test]
fn dna_multiton_uniqueness_and_reverse_mapping() {
    assert_eq!(DNASymbol::A.index_value(), 0);
    assert_eq!(DNASymbol::C.index_value(), 0);
    assert_ne!(DNASymbol::A, DNASymbol::C);
    assert_eq!(DNASymbol::from_base('A').unwrap(), DNASymbol::A);
    assert_eq!(DNASymbol::from_key(2).unwrap(), DNASymbol::G);
    assert_eq!(DNASymbol::from_index(3).unwrap(), DNASymbol::T);
    assert!(DNASymbol::from_base('X').is_err());
    assert!(DNASymbol::from_key(4).is_err());

    let mut alphabet = DNASymbol::alphabet();
    assert_eq!(alphabet.size(), 4);
    assert_eq!(alphabet.get(&'A').unwrap(), &DNASymbol::A);
    assert_eq!(alphabet.key_of(alphabet.get(&'A').unwrap()).unwrap(), 'A');
    assert_eq!(alphabet.key_of(alphabet.get(&'C').unwrap()).unwrap(), 'C');
    assert_eq!(alphabet.key_of(alphabet.get(&'G').unwrap()).unwrap(), 'G');
    assert_eq!(alphabet.key_of(alphabet.get(&'T').unwrap()).unwrap(), 'T');
    assert_eq!(alphabet.intern('A').unwrap().base(), 'A');
    assert_eq!(alphabet.size(), 4);
}

#[test]
fn dna_empty_and_single_base_strands() {
    let empty = dna_compression_example::encode("").unwrap();
    assert!(dna_compression_example::decode(&empty).unwrap().is_empty());
    let single = dna_compression_example::encode("G").unwrap();
    assert_eq!(dna_compression_example::decode(&single).unwrap(), "G");
    assert!(dna_compression_example::strand("AX").is_err());
}

#[test]
fn mp3_style_audio_encoding_roundtrip() {
    let original = dcp_examples::audio::mp3_audio_example::sample_audio(
        8000,
        (dcp_examples::audio::mp3_audio_example::FRAME_SIZE * 4) as i32,
    )
    .unwrap();
    let encoded = dcp_examples::audio::mp3_audio_example::encode(&original).unwrap();
    let decoded = dcp_examples::audio::mp3_audio_example::decode(&encoded).unwrap();
    assert_eq!(original.len(), decoded.len());
    let snr = dcp_examples::audio::mp3_audio_example::snr(&original, &decoded).unwrap();
    assert!(snr > 20.0, "Audio SNR too low: {snr}");
    assert!(encoded.len() < original.len() * 2);

    let summary = dcp_examples::audio::mp3_audio_example::run().unwrap();
    assert_eq!(summary.samples, original.len());
    assert!(summary.snr > 20.0);
}

#[test]
fn mp3_style_audio_on_public_speech_commands_wav() {
    let wav = std::fs::read(fixture_path("public/speech-commands/bed.wav")).unwrap();
    let original = dcp_examples::audio::mp3_audio_example::read_mono_wav(&wav).unwrap();
    assert!(original.len() > 1000);
    let encoded = dcp_examples::audio::mp3_audio_example::encode(&original).unwrap();
    let decoded = dcp_examples::audio::mp3_audio_example::decode(&encoded).unwrap();
    assert_eq!(original.len(), decoded.len());
    let snr = dcp_examples::audio::mp3_audio_example::snr(&original, &decoded).unwrap();
    assert!(snr > 15.0, "Public WAV audio SNR too low: {snr}");
    assert!(encoded.len() < original.len() * 2);
}

#[test]
fn siren_training_improves_loss() {
    let model = siren_coordinate_example::train();
    assert!(
        model.final_loss() < model.initial_loss(),
        "Expected training to reduce loss"
    );
    assert!(model.evaluate(0.25).is_finite());
    assert_eq!(model.parameter_count(), 48);
}

#[test]
fn quantized_tensor_train_coordinate_queries() {
    let result = tensor_train_coordinate_example::run().unwrap();
    assert_eq!(result.grid_size, 16);
    assert_eq!(result.parameter_count, 96);
    assert!(result.packed_bytes > 0);
    assert!(result.pack_round_trip);
    assert!(
        result.max_abs_error < 0.5,
        "Expected useful INT4 coordinate approximation: {}",
        result.max_abs_error
    );
    assert!(
        result.core_versus_dense_error < 1.0e-9,
        "Core query should agree with dense contraction: {}",
        result.core_versus_dense_error
    );
}

#[test]
fn next_gen_radio_audio_showcase() {
    let result = next_gen_radio_audio_example::run().unwrap();
    assert_eq!(result.rvq_stages, 4);
    assert!(result.rvq_relative_error >= 0.0 && result.rvq_relative_error < 0.5);
    assert_eq!(result.aprs_decoded, 39_123_456);
    assert!(result.ft8_valid);
    assert!(result.ft8_corrupt_rejected);
    assert_eq!(result.semantic_scales, 2);
    assert!(result.semantic_relative_error < 0.5);
    assert!(result.semantic_frame_round_trip);
    assert_eq!(
        result.semantic_layer_errors.len(),
        result.semantic_scales as usize + 1
    );
    assert!(
        result.semantic_layer_errors[0]
            > result.semantic_layer_errors[result.semantic_scales as usize],
        "Expected semantic-only layer to be coarser"
    );
    assert_eq!(
        result.semantic_layer_errors[result.semantic_scales as usize],
        result.semantic_relative_error
    );
    assert!(
        result.semantic_prefix_unread_bytes > 0,
        "Expected prefix read to leave later scales unread"
    );
    assert!(result.vocoder_sinusoids > 0);
    assert!(
        result.vocoder_snr > 10.0,
        "Vocoder SNR too low: {}",
        result.vocoder_snr
    );
    assert!(
        result.vocoder_coded_snr > 8.0,
        "Coded vocoder SNR too low: {}",
        result.vocoder_coded_snr
    );
    assert!(result.ldpc_valid);
    assert!(result.ldpc_corrupt_rejected);
    assert_eq!(result.fountain_blocks, 10);
    assert!(result.fountain_lt_decoded);
}

#[test]
fn incremental_telemetry_frames_share_one_dictionary() {
    let result = shared_dictionary_telemetry_example::run().unwrap();
    assert_eq!(result.frame_count, 4);
    assert_eq!(result.dictionary_bytes, 4096);
    assert!(result.round_trip);
    assert!(result.encoded_frame_bytes > 0);
    assert!(result.full_frame_encoded_bytes > result.encoded_frame_bytes);
    assert_eq!(result.raw_frame_bytes, 4 * 4096);
    assert_eq!(
        result.wire_bytes,
        result.dictionary_bytes + result.encoded_frame_bytes
    );
}

#[test]
fn codec_showcase_core_codecs_roundtrip_public_jpeg() {
    let payload = std::fs::read(fixture_path("public/libjpeg-turbo/testorig.jpg")).unwrap();
    let mut compressed = 0;
    for codec in codec_showcase_example::codecs() {
        let encoded = example_streams::encode(codec.as_ref(), &payload).unwrap();
        let decoded =
            example_streams::decode(codec.as_ref(), &encoded, payload.len() as i64).unwrap();
        assert_eq!(payload, decoded);
        if encoded.len() < payload.len() {
            compressed += 1;
        }
    }
    assert!(
        compressed >= 1,
        "Expected a codec to compress a real JPEG fixture"
    );
}

#[test]
fn codec_showcase_core_codecs_roundtrip_synthetic_payload() {
    let payload = codec_showcase_example::sample_payload();
    for codec in codec_showcase_example::codecs() {
        let encoded = example_streams::encode(codec.as_ref(), &payload).unwrap();
        let decoded =
            example_streams::decode(codec.as_ref(), &encoded, payload.len() as i64).unwrap();
        assert_eq!(payload, decoded);
    }
    let rows = codec_showcase_example::run().unwrap();
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().all(|row| row.round_trip));
    assert!(rows.iter().all(|row| row.input_bytes == payload.len()));
}

#[test]
fn codec_showcase_extended_codecs_roundtrip_realistic_text() {
    let payload = b"Extended codecs: Tunstall, PPM, ACB, CTW, BPE, ANS, adaptive Huffman and interleaved ANS compress symbolic and textual streams. ";
    for codec in codec_showcase_example::extended_codecs() {
        let encoded = example_streams::encode(codec.as_ref(), payload).unwrap();
        let decoded =
            example_streams::decode(codec.as_ref(), &encoded, payload.len() as i64).unwrap();
        assert_eq!(payload.as_slice(), decoded.as_slice());
    }
}

fn round_trip_with_core_codecs(payload: &[u8]) {
    let codecs: Vec<Box<dyn BitStreamCodec<Option<i64>>>> = vec![
        Box::new(RangeCodec::new()),
        Box::new(LzCodec::new()),
        Box::new(LzwCodec::new()),
        Box::new(CanonicalHuffmanCodec::new()),
        Box::new(AnsCodec::new()),
    ];
    for codec in codecs {
        let encoded = example_streams::encode(codec.as_ref(), payload).unwrap();
        let decoded =
            example_streams::decode(codec.as_ref(), &encoded, payload.len() as i64).unwrap();
        assert_eq!(payload, decoded.as_slice());
    }
}

#[test]
fn real_format_mp4_fixture_signature_and_codecs() {
    let file = std::fs::read(fixture_path("public/videolan/90rotation.mp4")).unwrap();
    assert!(file.len() > 1000);
    assert_eq!(&file[4..8], b"ftyp");
    round_trip_with_core_codecs(&file);
}

#[test]
fn real_format_vvc_fixture_signature_and_codecs() {
    let file = std::fs::read(fixture_path("public/videolan/bbb_360p.vvc")).unwrap();
    assert!(file.len() > 1000);
    let has_start_code = file.windows(4).any(|window| window == [0, 0, 0, 1]);
    assert!(
        has_start_code,
        "VVC fixture should contain an Annex-B start code"
    );
    round_trip_with_core_codecs(&file);
}

#[test]
fn real_format_jpeg2000_fixture_signature_and_codecs() {
    let file = std::fs::read(fixture_path("public/openjpeg/gray.j2k")).unwrap();
    assert!(file.len() > 20);
    assert_eq!(file[0], 0xFF);
    assert_eq!(file[1], 0x4F);
    round_trip_with_core_codecs(&file);
}
