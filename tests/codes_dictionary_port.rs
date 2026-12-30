#![allow(clippy::erasing_op)]
use dcp::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use dcp::entities::bit::{BitStreamCodec, BitStreamCodecSupport, BitStreamSerializable};
use dcp::entities::codes::{
    AlpCodec, BpeCodec, BrotliCodec, ByteStreamSplit, DcbCodec, DczCodec, DeltaCodec,
    DictionaryTransportSupport, FrameOfReference, FsstCodec, Lz77MatchFinder, LzCodec, LzwCodec,
    MorseCodec, MoveToFrontCodec, RoaringBitmap, RunLengthCodec, SharedDictionaryHint, SmazCodec,
    SnappyCodec, StreamDeltaEncoder, VariableNameCodec, VaricodeCodec, ZstandardCodec,
};
use dcp::entities::integrity::Sha256;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

fn encode_long(codec: &dyn BitStreamCodec<Option<i64>>, input: &[u8]) -> Vec<u8> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec
        .encode_to(&mut output, &mut input_stream, Some(input.len() as i64))
        .unwrap();
    output.into_bytes().unwrap()
}

fn decode_long(
    codec: &dyn BitStreamCodec<Option<i64>>,
    encoded: &[u8],
    hint: Option<i64>,
) -> dcp::Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input_stream, &mut output, hint)?;
    output.into_bytes()
}

fn decode_raw(codec: &dyn BitStreamCodec<Option<i64>>, encoded: &[u8]) -> dcp::Result<Vec<u8>> {
    decode_long(codec, encoded, None)
}

fn round_trip(codec: &dyn BitStreamCodec<Option<i64>>, input: &[u8]) -> Vec<u8> {
    let encoded = encode_long(codec, input);
    decode_long(codec, &encoded, Some(input.len() as i64)).unwrap()
}

fn assert_buffering<T: BufferingBitStreamCodec>() {}

fn dictionary_inputs() -> Vec<Vec<u8>> {
    let all_bytes: Vec<u8> = (0..=255).map(|value| value as u8).collect();
    let pattern: Vec<u8> = (0..2048).map(|index| b"abcde"[index % 5]).collect();
    let repeated = vec![b'q'; 10000];
    vec![
        b"Dictionary encoding: BPE, n-gram, LZ, Snappy, Zstandard, Brotli.".to_vec(),
        b"abracadabra abracadabra abracadabra".to_vec(),
        Vec::new(),
        vec![7],
        all_bytes,
        pattern,
        repeated,
    ]
}

fn encode_with_hint<H>(codec: &dyn BitStreamCodec<H>, input: &[u8], hint: H) -> Vec<u8> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec
        .encode_to(&mut output, &mut input_stream, hint)
        .unwrap();
    output.into_bytes().unwrap()
}

fn decode_with_hint<H>(
    codec: &dyn BitStreamCodec<H>,
    encoded: &[u8],
    hint: H,
) -> dcp::Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input_stream, &mut output, hint)?;
    output.into_bytes()
}

#[test]
fn delta_transform_and_bitstream() {
    let values = [100i64, 103, 100, 50, -25, -25, 0];
    let deltas = DeltaCodec::encode(&values).unwrap();
    assert_eq!(deltas, vec![100, 3, -3, -50, -75, 0, 25]);
    assert_eq!(DeltaCodec::decode(&deltas).unwrap(), values);
    assert_eq!(DeltaCodec::encode(&[]).unwrap(), Vec::<i64>::new());
    assert_eq!(DeltaCodec::decode(&[]).unwrap(), Vec::<i64>::new());
    assert!(DeltaCodec::encode(&[i64::MAX, -2]).is_err());

    let mut output = ByteArrayBitOutputStream::new();
    DeltaCodec::write_to(&mut output, &values, 10).unwrap();
    let bytes = output.into_bytes().unwrap();
    let decoded = DeltaCodec::read_from(&mut ByteArrayBitInputStream::new(&bytes), 10).unwrap();
    assert_eq!(decoded, values);
    assert!(DeltaCodec::write_to(&mut ByteArrayBitOutputStream::new(), &[1], 0).is_err());
    assert!(DeltaCodec::read_from(&mut ByteArrayBitInputStream::new(&[]), 0).is_err());
}

#[test]
fn run_length_codec_roundtrips_and_validates() {
    let input = b"aaaaabbbccd";
    let encoded = encode_long(&RunLengthCodec::new(), input);
    assert_eq!(encoded.len(), 3 * 4);
    assert_eq!(
        decode_long(&RunLengthCodec::new(), &encoded, Some(input.len() as i64)).unwrap(),
        input
    );
    assert_eq!(round_trip(&RunLengthCodec::new(), b""), b"");
    let long_run = vec![b'x'; 70000];
    let long_encoded = encode_long(&RunLengthCodec::new(), &long_run);
    assert_eq!(long_encoded.len(), 3 * 2);
    assert_eq!(
        decode_long(
            &RunLengthCodec::new(),
            &long_encoded,
            Some(long_run.len() as i64)
        )
        .unwrap(),
        long_run
    );
    let all_bytes: Vec<u8> = (0..=255).map(|value| value as u8).collect();
    assert_eq!(round_trip(&RunLengthCodec::new(), &all_bytes), all_bytes);

    assert!(decode_long(&RunLengthCodec::new(), &[1, 0], Some(1)).is_err());
    assert!(decode_long(&RunLengthCodec::new(), &[1, 0, 0], Some(1)).is_err());
}

#[test]
fn move_to_front_codec_matches_java_vectors() {
    let input = b"banana";
    assert_eq!(round_trip(&MoveToFrontCodec::new(), input), input);
    let repeated = b"aaaa";
    let repeated_encoded = encode_long(&MoveToFrontCodec::new(), repeated);
    assert_eq!(repeated_encoded, vec![b'a', 0, 0, 0]);
    assert_eq!(
        decode_long(
            &MoveToFrontCodec::new(),
            &repeated_encoded,
            Some(repeated.len() as i64)
        )
        .unwrap(),
        repeated
    );
    let all_bytes: Vec<u8> = (0..256 * 3).map(|index| (index % 256) as u8).collect();
    assert_eq!(round_trip(&MoveToFrontCodec::new(), &all_bytes), all_bytes);
}

#[test]
fn stream_delta_encoder_roundtrips() {
    let inputs: [Vec<u8>; 4] = [
        Vec::new(),
        vec![1, 2, 3, 4, 5],
        vec![9, 9, 9, 9, 9],
        (0..=255).map(|value| value as u8).collect(),
    ];
    for input in &inputs {
        assert_eq!(round_trip(&StreamDeltaEncoder::new(), input), *input);
    }
    assert_eq!(
        encode_long(&StreamDeltaEncoder::new(), &inputs[1]),
        vec![1, 1, 1, 1, 1]
    );
    assert_eq!(
        encode_long(&StreamDeltaEncoder::new(), &inputs[2]),
        vec![9, 0, 0, 0, 0]
    );
}

#[test]
fn frame_of_reference_int_and_long_roundtrips() {
    let ints: Vec<i32> = (0..=255).map(|value| value as i32).collect();
    let mut int_output = ByteArrayBitOutputStream::new();
    FrameOfReference::write_ints(&mut int_output, &ints, 128).unwrap();
    let int_bytes = int_output.into_bytes().unwrap();
    assert_eq!(
        FrameOfReference::read_ints(&mut ByteArrayBitInputStream::new(&int_bytes)).unwrap(),
        ints
    );

    let longs = [1000i64, 1001, 1001, 1002, 1005, 1010, 1_000_000, 1_000_005];
    let mut long_output = ByteArrayBitOutputStream::new();
    FrameOfReference::write_longs(&mut long_output, &longs, 4).unwrap();
    let long_bytes = long_output.into_bytes().unwrap();
    assert_eq!(
        FrameOfReference::read_longs(&mut ByteArrayBitInputStream::new(&long_bytes)).unwrap(),
        longs
    );

    let negative = [-50i64, -49, -48, -10, 0, 20];
    let mut negative_output = ByteArrayBitOutputStream::new();
    FrameOfReference::write_longs(&mut negative_output, &negative, 0).unwrap();
    let negative_bytes = negative_output.into_bytes().unwrap();
    assert_eq!(
        FrameOfReference::read_longs(&mut ByteArrayBitInputStream::new(&negative_bytes)).unwrap(),
        negative
    );

    let mut empty_output = ByteArrayBitOutputStream::new();
    FrameOfReference::write_ints(&mut empty_output, &[], 0).unwrap();
    let empty_bytes = empty_output.into_bytes().unwrap();
    assert_eq!(
        FrameOfReference::read_ints(&mut ByteArrayBitInputStream::new(&empty_bytes)).unwrap(),
        Vec::<i32>::new()
    );
}

#[test]
fn byte_stream_split_preserves_raw_bits() {
    let floats = [0.0f32, -0.0, 1.5, f32::NAN, f32::INFINITY, -12.25];
    let mut float_output = ByteArrayBitOutputStream::new();
    ByteStreamSplit::write_floats(&mut float_output, &floats).unwrap();
    let float_bytes = float_output.into_bytes().unwrap();
    let decoded_floats =
        ByteStreamSplit::read_floats(&mut ByteArrayBitInputStream::new(&float_bytes)).unwrap();
    assert_eq!(decoded_floats.len(), floats.len());
    for (expected, actual) in floats.iter().zip(decoded_floats.iter()) {
        assert_eq!(expected.to_bits(), actual.to_bits());
    }

    let doubles = [
        0.0f64,
        -0.0,
        std::f64::consts::PI,
        f64::NAN,
        f64::NEG_INFINITY,
        42.125,
    ];
    let mut double_output = ByteArrayBitOutputStream::new();
    ByteStreamSplit::write_doubles(&mut double_output, &doubles).unwrap();
    let double_bytes = double_output.into_bytes().unwrap();
    let decoded_doubles =
        ByteStreamSplit::read_doubles(&mut ByteArrayBitInputStream::new(&double_bytes)).unwrap();
    for (expected, actual) in doubles.iter().zip(decoded_doubles.iter()) {
        assert_eq!(expected.to_bits(), actual.to_bits());
    }
}

#[test]
fn alp_lossless_roundtrip() {
    let doubles = [
        12.34f64,
        56.78,
        -0.0,
        100.0,
        f64::NAN,
        f64::INFINITY,
        0.0001,
    ];
    let mut double_output = ByteArrayBitOutputStream::new();
    AlpCodec::write_doubles(&mut double_output, &doubles).unwrap();
    let double_bytes = double_output.into_bytes().unwrap();
    let decoded_doubles =
        AlpCodec::read_doubles(&mut ByteArrayBitInputStream::new(&double_bytes)).unwrap();
    for (expected, actual) in doubles.iter().zip(decoded_doubles.iter()) {
        assert_eq!(expected.to_bits(), actual.to_bits());
    }

    let floats = [1.25f32, -3.5, 0.0, 100000.0, f32::NAN, f32::NEG_INFINITY];
    let mut float_output = ByteArrayBitOutputStream::new();
    AlpCodec::write_floats(&mut float_output, &floats).unwrap();
    let float_bytes = float_output.into_bytes().unwrap();
    let decoded_floats =
        AlpCodec::read_floats(&mut ByteArrayBitInputStream::new(&float_bytes)).unwrap();
    for (expected, actual) in floats.iter().zip(decoded_floats.iter()) {
        assert_eq!(expected.to_bits(), actual.to_bits());
    }
}

#[test]
fn lz77_match_finder_longest_match_and_window() {
    let input = b"abcabcabcabc";
    let mut finder = Lz77MatchFinder::new(input, 64, 3, 32, 64).unwrap();
    assert!(!finder.find_longest_match(0).unwrap().found());
    for position in 0..input.len() {
        if position + 3 < input.len() {
            finder.insert(position as i32).unwrap();
        }
    }
    let found = finder.find_longest_match(3).unwrap();
    assert!(found.found());
    assert_eq!(found.distance, 3);
    assert_eq!(found.length, 9);

    let mut small_window = Lz77MatchFinder::new(input, 2, 3, 32, 64).unwrap();
    for position in 0..input.len() {
        if position + 3 < input.len() {
            small_window.insert(position as i32).unwrap();
        }
    }
    assert!(!small_window.find_longest_match(3).unwrap().found());
    assert!(Lz77MatchFinder::new(input, 0, 3, 32, 64).is_err());
}

#[test]
fn lz_lzw_bpe_snappy_zstandard_brotli_buffering_markers() {
    assert_buffering::<LzCodec>();
    assert_buffering::<LzwCodec>();
    assert_buffering::<BpeCodec>();
    assert_buffering::<SnappyCodec>();
    assert_buffering::<BrotliCodec>();
    assert_buffering::<FsstCodec>();
    assert_buffering::<SmazCodec>();
    assert_buffering::<VariableNameCodec>();
    assert_buffering::<DcbCodec>();
    assert_buffering::<DczCodec>();
}

#[test]
fn lz_lzw_roundtrip_and_compression() {
    let inputs = dictionary_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&LzCodec::new(), input), *input);
        assert_eq!(round_trip(&LzwCodec::new(), input), *input);
    }
    let repeated_lz = vec![b'r'; 10000];
    let encoded_lz = encode_long(&LzCodec::new(), &repeated_lz);
    assert!(encoded_lz.len() < repeated_lz.len() / 10);
    assert_eq!(
        decode_long(&LzCodec::new(), &encoded_lz, Some(repeated_lz.len() as i64)).unwrap(),
        repeated_lz
    );

    let repeated_lzw = vec![b'a'; 20000];
    let encoded_lzw = encode_long(&LzwCodec::new(), &repeated_lzw);
    assert!(encoded_lzw.len() < repeated_lzw.len() / 15);
    assert_eq!(
        decode_long(
            &LzwCodec::new(),
            &encoded_lzw,
            Some(repeated_lzw.len() as i64)
        )
        .unwrap(),
        repeated_lzw
    );

    let mut random = vec![0u8; 20000];
    let mut state: i64 = 17;
    for value in random.iter_mut() {
        state = (state * 1_103_515_245 + 12_345) & 0x7FFF_FFFF;
        *value = ((state >> 16) & 0xFF) as u8;
    }
    assert_eq!(round_trip(&LzwCodec::new(), &random), random);
}

#[test]
fn bpe_roundtrip_and_compression() {
    let inputs = dictionary_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&BpeCodec::new(), input), *input);
    }
    let repeated = vec![b'a'; 4096];
    let encoded = encode_long(&BpeCodec::new(), &repeated);
    assert_eq!(
        decode_long(&BpeCodec::new(), &encoded, Some(repeated.len() as i64)).unwrap(),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 4);
}

#[test]
fn snappy_roundtrip_compression_and_malformed() {
    let inputs = dictionary_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&SnappyCodec::new(), input), *input);
    }
    let repeated = vec![b's'; 10000];
    let encoded = encode_long(&SnappyCodec::new(), &repeated);
    assert_eq!(
        decode_long(&SnappyCodec::new(), &encoded, Some(repeated.len() as i64)).unwrap(),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 10);

    assert!(decode_raw(&SnappyCodec::new(), &[0x80]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[1, 0x04]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[1, 0xF0]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[1, 0xF4, 0xFF, 0xFF, 0xFF, 0xFF]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[1, 0x00]).is_err());
    assert!(decode_raw(&SnappyCodec::new(), &[8, 1 | (0 << 2)]).is_err());
    assert!(decode_raw(
        &SnappyCodec::new(),
        b"\x08\x0C" // truncated literal data
    )
    .is_err());

    let copy1 = [8u8, 0x0C, b'a', b'b', b'c', b'd', 0x01, 4];
    assert_eq!(
        decode_raw(&SnappyCodec::new(), &copy1).unwrap(),
        b"abcdabcd"
    );
    let copy4 = [8u8, 0x0C, b'a', b'b', b'c', b'd', 0x0F, 4, 0, 0, 0];
    assert_eq!(
        decode_raw(&SnappyCodec::new(), &copy4).unwrap(),
        b"abcdabcd"
    );
}

#[test]
fn zstandard_roundtrip_compression_and_malformed() {
    let inputs = dictionary_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&ZstandardCodec::new(), input), *input);
    }
    let repeated = vec![b'w'; 20000];
    let encoded = encode_long(&ZstandardCodec::new(), &repeated);
    assert_eq!(
        decode_long(
            &ZstandardCodec::new(),
            &encoded,
            Some(repeated.len() as i64)
        )
        .unwrap(),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 100);

    let mut output = ByteArrayBitOutputStream::new();
    assert!(ZstandardCodec::new()
        .encode_to(
            &mut output,
            &mut ByteArrayBitInputStream::new(&[]),
            Some(0x1_0000_0000)
        )
        .is_err());
    assert!(decode_raw(&ZstandardCodec::new(), &[0, 0]).is_err());
    assert!(decode_raw(&ZstandardCodec::new(), &[0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    // Non-single-segment frame with window descriptor and empty raw block.
    let empty_frame = [0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x00, 0x01, 0x00, 0x00];
    assert_eq!(
        decode_raw(&ZstandardCodec::new(), &empty_frame).unwrap(),
        b""
    );
    // 2-byte FCS frame of 300 bytes.
    let data300: Vec<u8> = (0..300).map(|index| (index + 1) as u8).collect();
    let mut fcs2 = vec![0x28, 0xB5, 0x2F, 0xFD, 0x60];
    fcs2.push(((300 - 256) & 0xFF) as u8);
    fcs2.push((((300 - 256) >> 8) & 0xFF) as u8);
    let header = 1u32 | (300u32 << 3);
    fcs2.push((header & 0xFF) as u8);
    fcs2.push(((header >> 8) & 0xFF) as u8);
    fcs2.push(((header >> 16) & 0xFF) as u8);
    fcs2.extend_from_slice(&data300);
    assert_eq!(decode_raw(&ZstandardCodec::new(), &fcs2).unwrap(), data300);
    // 8-byte FCS frame with empty raw block.
    let mut fcs8 = vec![0x28, 0xB5, 0x2F, 0xFD, 0xE0];
    fcs8.extend_from_slice(&[0u8; 8]);
    fcs8.extend_from_slice(&[1, 0, 0]);
    assert_eq!(decode_raw(&ZstandardCodec::new(), &fcs8).unwrap(), b"");
}

#[test]
fn brotli_roundtrip_and_compression() {
    let inputs = dictionary_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&BrotliCodec::new(), input), *input);
    }
    let repeated = vec![b'b'; 10000];
    let encoded = encode_long(&BrotliCodec::new(), &repeated);
    assert_eq!(
        decode_long(&BrotliCodec::new(), &encoded, Some(repeated.len() as i64)).unwrap(),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 10);
}

#[test]
fn fsst_smaz_varicode_morse_and_variable_name() {
    for input in [Vec::new(), b"a".to_vec(), b"abcabcabc".to_vec()] {
        assert_eq!(round_trip(&FsstCodec::new(), &input), input);
    }
    let text =
        b"the data compression primitive string is common and shared dictionary header code. "
            .repeat(20);
    let fsst_encoded = encode_long(&FsstCodec::new(), &text);
    assert_eq!(
        decode_long(&FsstCodec::new(), &fsst_encoded, Some(text.len() as i64)).unwrap(),
        text
    );
    assert!(fsst_encoded.len() < text.len());

    let smaz_text = b"the data compression primitive string is common and shared. the data string.";
    let smaz_encoded = encode_long(&SmazCodec::new(), smaz_text);
    assert_eq!(
        decode_long(
            &SmazCodec::new(),
            &smaz_encoded,
            Some(smaz_text.len() as i64)
        )
        .unwrap(),
        smaz_text
    );
    assert!(smaz_encoded.len() < smaz_text.len());
    assert_eq!(round_trip(&SmazCodec::new(), b""), b"");
    let all_bytes: Vec<u8> = (0..=255).map(|value| value as u8).collect();
    assert_eq!(round_trip(&SmazCodec::new(), &all_bytes), all_bytes);
    assert!(decode_long(&SmazCodec::new(), &[254], Some(1)).is_err());

    let varicode_inputs = [
        b"Variable length code".to_vec(),
        Vec::new(),
        all_bytes.clone(),
    ];
    for input in &varicode_inputs {
        assert_eq!(round_trip(&VaricodeCodec::new(), input), *input);
    }

    for message in [b"SOS".as_slice(), b"HELLO WORLD 73.".as_slice(), b""] {
        assert_eq!(round_trip(&MorseCodec::new(), message), message);
    }
    let mut lowering = ByteArrayBitOutputStream::new();
    assert!(MorseCodec::new()
        .encode_to(
            &mut lowering,
            &mut ByteArrayBitInputStream::new(b"hello"),
            Some(5)
        )
        .is_err());

    let variable_text =
        b"longVariableName + longVariableName * longVariableName = result; result++;";
    let encoded = encode_long(&VariableNameCodec::new(), variable_text);
    assert_eq!(
        decode_long(
            &VariableNameCodec::new(),
            &encoded,
            Some(variable_text.len() as i64)
        )
        .unwrap(),
        variable_text
    );
    assert!(encoded.len() < variable_text.len());
    assert_eq!(round_trip(&VariableNameCodec::new(), b""), b"");
    assert!(decode_long(&VariableNameCodec::new(), &[9], Some(1)).is_err());
}

#[test]
fn shared_dictionary_dcb_dcz_roundtrip_and_headers() {
    let dictionary =
        b"dictionary shared web assets with rolling matches and stable digests. ".repeat(32);
    let mut content = b"HTTP shared dictionary content: ".to_vec();
    content.extend_from_slice(&dictionary);
    content.extend_from_slice(b" with change.");
    let hint = SharedDictionaryHint::new(&dictionary, content.len() as i64).unwrap();
    assert_eq!(hint.dictionary(), dictionary);
    assert_eq!(hint.digest(), Sha256::digest(&dictionary));
    assert_eq!(hint.content_length(), content.len() as i64);

    let dcb = DcbCodec::new();
    let dcz = DczCodec::new();
    let dcb_encoded = encode_with_hint(&dcb, &content, hint.clone());
    let dcz_encoded = encode_with_hint(&dcz, &content, hint.clone());
    let mut direct_output = ByteArrayBitOutputStream::new();
    dcb.encode_to(
        &mut direct_output,
        &mut ByteArrayBitInputStream::new(&content),
        hint.clone(),
    )
    .unwrap();
    let direct_bytes = direct_output.into_bytes().unwrap();
    let mut direct_decoded = ByteArrayBitOutputStream::new();
    dcb.decode_from(
        &mut ByteArrayBitInputStream::new(&direct_bytes),
        &mut direct_decoded,
        hint.clone(),
    )
    .unwrap();
    assert_eq!(direct_decoded.into_bytes().unwrap(), content);
    assert_eq!(
        decode_with_hint(&dcb, &dcb_encoded, hint.clone()).unwrap(),
        content
    );
    assert_eq!(
        decode_with_hint(&dcz, &dcz_encoded, hint.clone()).unwrap(),
        content
    );
    assert!(dcb_encoded.len() > 36);
    assert!(dcz_encoded.len() > 40);
    assert_eq!(&dcb_encoded[0..4], &[0xFF, 0x44, 0x43, 0x42]);
    assert_eq!(
        &dcz_encoded[0..8],
        &[0x5E, 0x2A, 0x4D, 0x18, 0x20, 0x00, 0x00, 0x00]
    );
    assert_eq!(&dcb_encoded[4..36], Sha256::digest(&dictionary).as_slice());
    assert_eq!(&dcz_encoded[8..40], Sha256::digest(&dictionary).as_slice());

    // Empty content and dictionary defensive copy.
    let mut mutable_dictionary = dictionary.clone();
    let empty_hint = SharedDictionaryHint::new(&mutable_dictionary, 0).unwrap();
    mutable_dictionary[0] ^= 0x7F;
    assert_eq!(empty_hint.dictionary(), dictionary);
    let dcb_empty = encode_with_hint(&dcb, &[], empty_hint.clone());
    let dcz_empty = encode_with_hint(&dcz, &[], empty_hint.clone());
    assert_eq!(
        decode_with_hint(&dcb, &dcb_empty, empty_hint.clone()).unwrap(),
        b""
    );
    assert_eq!(
        decode_with_hint(&dcz, &dcz_empty, empty_hint.clone()).unwrap(),
        b""
    );

    // Digest, magic and truncation rejection.
    let payload = b"dictionary payload";
    let payload_hint = SharedDictionaryHint::new(&dictionary, payload.len() as i64).unwrap();
    let mut alternate = dictionary.clone();
    alternate[0] ^= 0x01;
    let wrong_hint = SharedDictionaryHint::new(&alternate, payload.len() as i64).unwrap();
    let dcb_payload = encode_with_hint(&dcb, payload, payload_hint.clone());
    let dcz_payload = encode_with_hint(&dcz, payload, payload_hint.clone());
    assert!(decode_with_hint(&dcb, &dcb_payload, wrong_hint.clone()).is_err());
    assert!(decode_with_hint(&dcz, &dcz_payload, wrong_hint).is_err());
    let mut bad_magic = dcb_payload.clone();
    bad_magic[0] ^= 1;
    assert!(decode_with_hint(&dcb, &bad_magic, payload_hint.clone()).is_err());
    assert!(decode_with_hint(&dcb, &dcb_payload[..3], payload_hint.clone()).is_err());
    assert!(decode_with_hint(&dcz, &dcz_payload[..5], payload_hint.clone()).is_err());
    assert!(decode_with_hint(&dcb, &dcb_payload, None::<SharedDictionaryHint>).is_err());
    let mut unmatched_output = ByteArrayBitOutputStream::new();
    assert!(dcb
        .encode_to(
            &mut unmatched_output,
            &mut ByteArrayBitInputStream::new(payload),
            None::<SharedDictionaryHint>
        )
        .is_err());

    // Hint validation.
    assert!(SharedDictionaryHint::new(&dictionary, -1).is_err());
    let mut bad_hint_enc = ByteArrayBitOutputStream::new();
    assert!(DcbCodec::new()
        .encode_to(
            &mut bad_hint_enc,
            &mut ByteArrayBitInputStream::new(&[]),
            None::<SharedDictionaryHint>
        )
        .is_err());
}

#[test]
fn dictionary_transport_headers_and_match_ratio() {
    let dictionary =
        b"dictionary shared web assets with rolling matches and stable digests. ".repeat(32);
    let available = DictionaryTransportSupport::available_dictionary_header(&dictionary);
    assert!(available.starts_with(':') && available.ends_with(':'));
    assert!(DictionaryTransportSupport::matches_available_dictionary(
        &available,
        &dictionary
    ));
    assert!(!DictionaryTransportSupport::matches_available_dictionary(
        &available,
        &[1]
    ));
    assert!(!DictionaryTransportSupport::matches_available_dictionary(
        "invalid",
        &dictionary
    ));
    assert!(!DictionaryTransportSupport::matches_available_dictionary(
        ":not-base64:",
        &dictionary
    ));
    assert_eq!(
        DictionaryTransportSupport::use_as_dictionary_header("/assets/*").unwrap(),
        "match=\"/assets/*\""
    );
    assert!(DictionaryTransportSupport::use_as_dictionary_matches(
        "match=\"/assets/*\"",
        "/assets/app.js"
    ));
    assert!(DictionaryTransportSupport::use_as_dictionary_matches(
        "match=\"/assets/app.js\"",
        "/assets/app.js"
    ));
    assert!(!DictionaryTransportSupport::use_as_dictionary_matches(
        "match=\"/assets/*\"",
        "/other/app.js"
    ));
    assert!(!DictionaryTransportSupport::use_as_dictionary_matches(
        "invalid",
        "/assets/app.js"
    ));
    assert!(DictionaryTransportSupport::use_as_dictionary_header("").is_err());
    assert!(DictionaryTransportSupport::use_as_dictionary_header("a\"b").is_err());

    let mut content = b"prefix ".to_vec();
    content.extend_from_slice(&dictionary);
    content.extend_from_slice(b" suffix");
    let ratio = DictionaryTransportSupport::dictionary_match_ratio(&dictionary, &content);
    assert!(
        ratio > 0.8,
        "Expected high rolling-hash dictionary match ratio: {ratio}"
    );
    assert_eq!(
        DictionaryTransportSupport::dictionary_match_ratio(&[1, 2], &content),
        0.0
    );
}

#[test]
fn roaring_bitmap_basic_operations_and_serialization() {
    let mut bitmap = RoaringBitmap::new();
    assert!(bitmap.is_empty());
    assert_eq!(bitmap.cardinality(), 0);
    bitmap.add(0);
    bitmap.add(65535);
    bitmap.add(65536);
    bitmap.add(-1);
    bitmap.add(65535);
    assert_eq!(bitmap.cardinality(), 4);
    assert!(bitmap.contains(0));
    assert!(bitmap.contains(65535));
    assert!(bitmap.contains(65536));
    assert!(bitmap.contains(-1));
    assert!(!bitmap.contains(1));
    assert_eq!(bitmap.to_array(), vec![0, 65535, 65536, -1]);
    assert!(bitmap.remove(65535));
    assert!(!bitmap.remove(65535));
    assert_eq!(bitmap.cardinality(), 3);
    bitmap.clear();
    assert!(bitmap.is_empty());

    let boundary_values = [
        0,
        1,
        65535,
        65536,
        65537,
        0x10000,
        0x12345678,
        i32::MIN,
        i32::MAX,
        -1,
    ];
    let mut boundary = RoaringBitmap::new();
    for value in boundary_values {
        boundary.add(value);
    }
    let mut output = ByteArrayBitOutputStream::new();
    boundary.write_to(&mut output).unwrap();
    let bytes = output.into_bytes().unwrap();
    let decoded = RoaringBitmap::new()
        .read_from(&mut ByteArrayBitInputStream::new(&bytes))
        .unwrap();
    assert_eq!(decoded, boundary);
    assert_eq!(decoded.cardinality(), boundary.cardinality());
    assert_eq!(decoded.to_array(), boundary.to_array());
}

#[test]
fn roaring_bitmap_promotion_demotion_and_boolean_ops() {
    let mut bitmap = RoaringBitmap::new();
    for value in 0..5000 {
        bitmap.add(value);
    }
    assert_eq!(bitmap.cardinality(), 5000);
    assert!(bitmap.contains(4999));
    let mut output = ByteArrayBitOutputStream::new();
    bitmap.write_to(&mut output).unwrap();
    let bytes = output.into_bytes().unwrap();
    let decoded = RoaringBitmap::new()
        .read_from(&mut ByteArrayBitInputStream::new(&bytes))
        .unwrap();
    assert_eq!(bitmap, decoded);
    assert_eq!(decoded.cardinality(), 5000);
    for value in 0..4900 {
        assert!(bitmap.remove(value));
    }
    assert_eq!(bitmap.cardinality(), 100);
    assert_eq!(bitmap.to_array(), (4900..5000).collect::<Vec<i32>>());
    let mut output = ByteArrayBitOutputStream::new();
    bitmap.write_to(&mut output).unwrap();
    let bytes = output.into_bytes().unwrap();
    assert_eq!(
        RoaringBitmap::new()
            .read_from(&mut ByteArrayBitInputStream::new(&bytes))
            .unwrap(),
        bitmap
    );

    let mut first = RoaringBitmap::new();
    let mut second = RoaringBitmap::new();
    for value in 0..100 {
        first.add(value);
    }
    for value in 50..150 {
        second.add(value);
    }
    let mut union = first.clone();
    union.or(&second);
    assert_eq!(union.cardinality(), 150);
    assert!(union.contains(0));
    assert!(union.contains(149));

    let mut intersection = first.clone();
    intersection.and(&second);
    assert_eq!(intersection.cardinality(), 50);
    assert!(intersection.contains(50));
    assert!(intersection.contains(99));
    assert!(!intersection.contains(100));

    let mut xor = first.clone();
    xor.xor(&second);
    assert_eq!(xor.cardinality(), 100);
    assert!(xor.contains(0));
    assert!(xor.contains(149));
    assert!(!xor.contains(75));

    let mut large_first = RoaringBitmap::new();
    let mut large_second = RoaringBitmap::new();
    for value in 0..6000 {
        large_first.add(value);
    }
    for value in 3000..9000 {
        large_second.add(value);
    }
    let mut large_and = large_first.clone();
    large_and.and(&large_second);
    assert_eq!(large_and.cardinality(), 3000);
    assert!(large_and.contains(3000));
    assert!(large_and.contains(5999));
    assert!(!large_and.contains(2999));
    assert!(!large_and.contains(6000));

    // Iterator and equality branches.
    let mut small = RoaringBitmap::new();
    small.add(1);
    small.add(66000);
    assert_eq!(small.iterator().collect::<Vec<i32>>(), vec![1, 66000]);
    let same = small.clone();
    assert_eq!(small, same);
    let mut different = same.clone();
    different.remove(1);
    assert_ne!(small, different);
}

#[test]
fn long_hint_contract_rejects_oversized_hints_before_allocation() {
    let oversized = i32::MAX as i64 + 1;
    let codecs: Vec<Box<dyn BitStreamCodec<Option<i64>>>> = vec![
        Box::new(BpeCodec::new()),
        Box::new(BrotliCodec::new()),
        Box::new(FsstCodec::new()),
        Box::new(LzCodec::new()),
        Box::new(LzwCodec::new()),
        Box::new(SmazCodec::new()),
        Box::new(SnappyCodec::new()),
        Box::new(VariableNameCodec::new()),
    ];
    for codec in codecs {
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&[]);
        assert!(codec
            .encode_to(&mut output, &mut input, Some(oversized))
            .is_err());
    }
    assert!(BitStreamCodecSupport::checked_int_length(None, "Test").is_err());
    assert!(BitStreamCodecSupport::checked_int_length(Some(-1), "Test").is_err());
    assert!(BitStreamCodecSupport::checked_int_length(Some(oversized), "Test").is_err());
}
