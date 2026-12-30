use dcp::entities::bit::bit_stream_codec::BufferingBitStreamCodec;
use dcp::entities::bit::{BitStreamCodec, BitStreamCodecSupport};
use dcp::entities::codes::{
    AcbCodec, AdaptiveHuffmanCodec, AnsCodec, ArithmeticCodec, BurrowsWheelerCodec, CabacCodec,
    CanonicalHuffman, CanonicalHuffmanCodec, CtwCodec, DmcCodec, HuffmanCodec, InterleavedAnsCodec,
    NgramCodec, PpmCodec, RangeCodec, ShannonFanoCodec, SpreadMode, TansCodec,
    TokenArithmeticCodec, TokenArithmeticHint, TokenDistribution, TunstallCodec,
};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

fn to_hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        result.push_str(&format!("{byte:02x}"));
    }
    result
}

fn encode_with<H>(codec: &dyn BitStreamCodec<H>, input: &[u8], hint: H) -> Vec<u8> {
    let mut output = ByteArrayBitOutputStream::new();
    codec
        .encode_to(&mut output, &mut ByteArrayBitInputStream::new(input), hint)
        .unwrap();
    output.into_bytes().unwrap()
}

fn decode_with<H>(codec: &dyn BitStreamCodec<H>, encoded: &[u8], hint: H) -> Vec<u8> {
    let mut output = ByteArrayBitOutputStream::new();
    codec
        .decode_from(
            &mut ByteArrayBitInputStream::new(encoded),
            &mut output,
            hint,
        )
        .unwrap();
    output.into_bytes().unwrap()
}

fn encode_byte(codec: &dyn BitStreamCodec<Option<i64>>, input: &[u8]) -> Vec<u8> {
    encode_with(codec, input, Some(input.len() as i64))
}

fn decode_byte_result(
    codec: &dyn BitStreamCodec<Option<i64>>,
    encoded: &[u8],
    hint: Option<i64>,
) -> dcp::Result<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    codec.decode_from(
        &mut ByteArrayBitInputStream::new(encoded),
        &mut output,
        hint,
    )?;
    output.into_bytes()
}

fn decode_byte(codec: &dyn BitStreamCodec<Option<i64>>, encoded: &[u8], length: i64) -> Vec<u8> {
    decode_with(codec, encoded, Some(length))
}

fn round_trip(codec: &dyn BitStreamCodec<Option<i64>>, input: &[u8]) -> Vec<u8> {
    let encoded = encode_byte(codec, input);
    decode_byte(codec, &encoded, input.len() as i64)
}

fn assert_buffering<T: BufferingBitStreamCodec>() {}

#[test]
fn wire_vectors_match_java() {
    let input = b"banana banana";
    let small = [0u8, 1, 2, 0, 1, 0, 255];

    assert_eq!(
        to_hex(&encode_byte(&HuffmanCodec::new(), input)),
        "98710188dd5b4ad8"
    );
    assert_eq!(
        to_hex(&encode_byte(&ShannonFanoCodec::new(), input)),
        "9866e98841927c90"
    );
    assert_eq!(
        to_hex(&encode_byte(&CanonicalHuffmanCodec::new(), input)),
        "000000046100016e0002200003620003e93748"
    );
    assert_eq!(
        to_hex(&encode_byte(&AdaptiveHuffmanCodec::new(), input)),
        "62616c000800f03002000800"
    );
    assert_eq!(
        to_hex(&encode_byte(&TunstallCodec::new(), input)),
        "080005002061626ec00208004100080c26237188dc628004061311ba0010400208004061311b8c46e314002030988dd8004100080c26237188dd000820010184c46e311bb00080c262374002030988dd0008200104002030988dc62374002030988dd00080c26237400208004061311b8c46e8004100080c2623718a0010184c46e8004100080c2623718a0010184c46e80041000820010184c46e314002030988dd00080c26237400208004061311b8c46e80041000820010184c46e314002030988dd00080c26237400208004061311b8c500080c2623760010184c46e8004061311ba0010400208004061311b8c500080c262374002030988dd000820010184c46e311ba00104002030988dc628004061311ba0010400208004061311b8c46e8004061311ba0010184c46e9fbf9fbe0"
    );
    assert_eq!(
        to_hex(&encode_byte(&ArithmeticCodec::new(), input)),
        "62610e7346a755f3f559906000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&RangeCodec::new(), input)),
        "62610dafcd274e434e5371a8c0ea00000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&AnsCodec::new(), input)),
        "000420013b6107636202766e04ec305d397695b8"
    );
    assert_eq!(
        to_hex(&encode_byte(&InterleavedAnsCodec::new(), input)),
        "000420013b6107636202766e04ec11bc1920015d1302789e"
    );
    assert_eq!(
        to_hex(&encode_byte(&TansCodec::new(), input)),
        "000420013b6107636202766e04ec832bf15f80"
    );
    assert_eq!(
        to_hex(&encode_byte(
            &TansCodec::with_spread_mode(SpreadMode::Contiguous),
            input
        )),
        "000420013b6107636202766e04eca8d9eeb400"
    );
    assert_eq!(
        to_hex(&encode_byte(&AcbCodec::new(), input)),
        "31184dc61371844062309b8c34"
    );
    assert_eq!(
        to_hex(&encode_byte(&CabacCodec::new(), input)),
        "6264eb280697cc0000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&DmcCodec::new(), input)),
        "6c741dd2afd93be86173e5378e2000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&CtwCodec::new(), input)),
        "0871400bade0d62744f339c000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&PpmCodec::new(), input)),
        "62b0db829a19e000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&NgramCodec::new(), input)),
        "0462616e616e612062616e616e5400000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&BurrowsWheelerCodec::new(), input)),
        "00000007616e6e6e6e6262612061616161"
    );

    struct Uniform;
    impl TokenDistribution for Uniform {
        fn probability(&self, _position: i64, _token: i32) -> f64 {
            1.0
        }
    }
    let hint = TokenArithmeticHint::new(input.len() as i64, 256, Uniform).unwrap();
    let token_encoded = encode_with(&TokenArithmeticCodec::new(), input, hint.clone());
    assert_eq!(
        to_hex(&token_encoded),
        "62616e616e612062616e616e614000000000"
    );
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &token_encoded, hint),
        input
    );

    assert_eq!(
        to_hex(&encode_byte(&HuffmanCodec::new(), &small)),
        "80201809feb270"
    );
    assert_eq!(
        to_hex(&encode_byte(&CanonicalHuffmanCodec::new(), &small)),
        "00000004000001010002020003ff00035938"
    );
    assert_eq!(
        to_hex(&encode_byte(&TunstallCodec::new(), &small)),
        "080004000102fffc0001013fe0000809fe027fe0000809fe01013fe0000809ff0000404ffe0000809fe01013fe0000809fe027fe0000809fe01013ff0000404ff00809ffe0000809fe01013fe0000809fe027fe0000809ff0000404ff013fe0000809ff0000404ffe0000809fe01013fe0000809ff0000404ff80002027ff0000404ff00809ff0000404ff80002027fbffe0000809fe01013fe0000809fe027fe0000809ff0000404ff013fe0000809ff0000404ffe0000809ff0000404ff013ff0000404ff00809ff0000404ff80002027fe0000809ff0000404ff013ff0000404ff80002027f809ffe0000809fe01013fe0000809fe027fe0000809ff0000404ff013fe0000809ff0000404fff0000404ff00809ff0000404ff013ff0000404ff80002027f809ff0000404ff80002027fa5c88"
    );
    assert_eq!(
        to_hex(&encode_byte(&ArithmeticCodec::new(), &small)),
        "000201f61f94c800000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&RangeCodec::new(), &small)),
        "000201f619d0bb3a970000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&AnsCodec::new(), &small)),
        "00040006dc010492020249ff02490ee4f19934"
    );
    assert_eq!(
        to_hex(&encode_byte(&TansCodec::new(), &small)),
        "00040006dc010492020249ff0249d981d0"
    );
    assert_eq!(
        to_hex(&encode_byte(&AcbCodec::new(), &small)),
        "00004040000801fe"
    );
    assert_eq!(
        to_hex(&encode_byte(&CabacCodec::new(), &small)),
        "000aa81b740000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&DmcCodec::new(), &small)),
        "0f87e8f9dc1000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&CtwCodec::new(), &small)),
        "082449aa98c000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&PpmCodec::new(), &small)),
        "0080c084554c00000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&NgramCodec::new(), &small)),
        "04000102000100ff4000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&BurrowsWheelerCodec::new(), &small)),
        "0000000102ff0100000100"
    );

    let empty: [u8; 0] = [];
    assert_eq!(encode_byte(&HuffmanCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(
        encode_byte(&CanonicalHuffmanCodec::new(), &empty),
        Vec::<u8>::new()
    );
    assert_eq!(encode_byte(&TunstallCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(
        encode_byte(&ArithmeticCodec::new(), &empty),
        Vec::<u8>::new()
    );
    assert_eq!(encode_byte(&RangeCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&AnsCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&TansCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&AcbCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&CabacCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&DmcCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(encode_byte(&CtwCodec::new(), &empty), Vec::<u8>::new());
    assert_eq!(to_hex(&encode_byte(&PpmCodec::new(), &empty)), "4000000000");
    assert_eq!(
        to_hex(&encode_byte(&NgramCodec::new(), &empty)),
        "044000000000"
    );
    assert_eq!(
        to_hex(&encode_byte(&BurrowsWheelerCodec::new(), &empty)),
        "00000000"
    );
}

#[test]
fn prefix_codecs_roundtrip_and_compress() {
    assert_eq!(round_trip(&HuffmanCodec::new(), &[]), Vec::<u8>::new());
    assert_eq!(round_trip(&ShannonFanoCodec::new(), &[]), Vec::<u8>::new());

    let single = vec![b'A'; 1000];
    let huffman = encode_byte(&HuffmanCodec::new(), &single);
    let shannon = encode_byte(&ShannonFanoCodec::new(), &single);
    assert_eq!(decode_byte(&HuffmanCodec::new(), &huffman, 1000), single);
    assert_eq!(
        decode_byte(&ShannonFanoCodec::new(), &shannon, 1000),
        single
    );
    assert!(huffman.len() < single.len());
    assert!(shannon.len() < single.len());

    let text = b"Data compression primitives make large data systems practical. Data compression primitives are reusable and readable. aaaaaaaaaaaaaaaabbbbbbbbccccddeefg";
    let huffman = encode_byte(&HuffmanCodec::new(), text);
    let shannon = encode_byte(&ShannonFanoCodec::new(), text);
    assert_eq!(
        decode_byte(&HuffmanCodec::new(), &huffman, text.len() as i64),
        text
    );
    assert_eq!(
        decode_byte(&ShannonFanoCodec::new(), &shannon, text.len() as i64),
        text
    );
    assert!(huffman.len() < text.len());
    assert!(shannon.len() < text.len());

    let all_bytes: Vec<u8> = (0..256 * 7).map(|index| (index % 256) as u8).collect();
    assert_eq!(round_trip(&HuffmanCodec::new(), &all_bytes), all_bytes);
    assert_eq!(round_trip(&ShannonFanoCodec::new(), &all_bytes), all_bytes);

    let mut skewed = vec![0u8; 5000];
    for index in 0..50 {
        skewed[index * 97] = (index % 5 + 1) as u8;
    }
    let huffman = encode_byte(&HuffmanCodec::new(), &skewed);
    let shannon = encode_byte(&ShannonFanoCodec::new(), &skewed);
    assert_eq!(decode_byte(&HuffmanCodec::new(), &huffman, 5000), skewed);
    assert_eq!(
        decode_byte(&ShannonFanoCodec::new(), &shannon, 5000),
        skewed
    );
    assert!(huffman.len() < skewed.len() / 4);
    assert!(shannon.len() < skewed.len() / 4);
}

#[test]
fn canonical_huffman_roundtrip_and_table_validation() {
    let inputs: Vec<Vec<u8>> = vec![
        Vec::new(),
        vec![42],
        b"canonical huffman canonical huffman canonical huffman".to_vec(),
        (0..256).map(|value| value as u8).collect(),
    ];
    for input in &inputs {
        assert_eq!(round_trip(&CanonicalHuffmanCodec::new(), input), *input);
    }
    let repeated = vec![b'z'; 4000];
    let encoded = encode_byte(&CanonicalHuffmanCodec::new(), &repeated);
    assert!(encoded.len() < repeated.len() / 5);
    assert_eq!(
        decode_byte(&CanonicalHuffmanCodec::new(), &encoded, 4000),
        repeated
    );

    let table = CanonicalHuffman::build(&[1, 2, 3], &[5, 1, 1], 16).unwrap();
    assert!(table.code_length(1).unwrap() <= table.code_length(2).unwrap());
    assert_eq!(table.code_length(2).unwrap(), table.code_length(3).unwrap());
    assert!(table.maximum_length() <= 16);
    assert!(CanonicalHuffman::from_code_lengths(&[1, 2, 3], &[1, 1, 1]).is_err());
    assert!(CanonicalHuffman::build(&[1, 2], &[1, 1, 1], 16).is_err());
    assert!(CanonicalHuffman::build(&[], &[], 16).is_err());
    assert!(CanonicalHuffman::build(&[1], &[1], 0).is_err());
    assert!(CanonicalHuffman::build(&[1], &[1], 63).is_err());
    assert!(CanonicalHuffman::build(&[1], &[0], 16).is_err());
    assert!(CanonicalHuffman::build(&[1, 1], &[1, 1], 16).is_err());

    let random_data: Vec<u8> = {
        let mut state = 7i64;
        (0..512)
            .map(|_| {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                (state >> 33) as u8
            })
            .collect()
    };
    assert_eq!(
        round_trip(&CanonicalHuffmanCodec::new(), &random_data),
        random_data
    );
}

fn range_ans_test_inputs() -> Vec<Vec<u8>> {
    let all_bytes: Vec<u8> = (0..256 * 4).map(|index| (index % 256) as u8).collect();
    let pattern: Vec<u8> = (0..5000)
        .map(|index| ((index * 17 + 3) & 0xFF) as u8)
        .collect();
    let mut skewed = vec![b'a'; 60000];
    for index in 0..300 {
        skewed[index * 173] = b'b' + (index % 5) as u8;
    }
    vec![
        b"Hello, range and ANS coding!".to_vec(),
        b"abracadabra abracadabra abracadabra".to_vec(),
        Vec::new(),
        vec![0],
        all_bytes,
        pattern,
        skewed,
    ]
}

#[test]
fn range_and_ans_roundtrip_and_compress() {
    for input in range_ans_test_inputs() {
        let encoded = encode_byte(&RangeCodec::new(), &input);
        assert_eq!(
            decode_byte(&RangeCodec::new(), &encoded, input.len() as i64),
            input
        );
        let encoded = encode_byte(&AnsCodec::new(), &input);
        assert_eq!(
            decode_byte(&AnsCodec::new(), &encoded, input.len() as i64),
            input
        );
    }

    let mut input = vec![b'A'; 100000];
    for index in 0..600 {
        input[index * 149] = b'B' + (index % 4) as u8;
    }
    let encoded = encode_byte(&RangeCodec::new(), &input);
    assert_eq!(
        decode_byte(&RangeCodec::new(), &encoded, input.len() as i64),
        input
    );
    assert!(encoded.len() < input.len() / 10);
    let encoded = encode_byte(&AnsCodec::new(), &input);
    assert_eq!(
        decode_byte(&AnsCodec::new(), &encoded, input.len() as i64),
        input
    );
    assert!(encoded.len() < input.len() / 10);

    let long_run = vec![7u8; 70000];
    assert_eq!(round_trip(&RangeCodec::new(), &long_run), long_run);
    let long_zero = vec![0u8; 5000];
    let encoded = encode_byte(&AnsCodec::new(), &long_zero);
    assert_eq!(
        decode_byte(&AnsCodec::new(), &encoded, long_zero.len() as i64),
        long_zero
    );
    assert!(encoded.len() < 20);
}

#[test]
fn tans_roundtrip_and_validation() {
    let samples = || {
        let mut skewed = vec![0u8; 4096];
        for index in 0..skewed.len() {
            skewed[index] = if index % 7 == 0 {
                3
            } else if index % 97 == 0 {
                11
            } else {
                0
            };
        }
        let uniform: Vec<u8> = (0..4096).map(|index| (index & 0xFF) as u8).collect();
        let all_bytes: Vec<u8> = (0..256).map(|index| index as u8).collect();
        vec![
            Vec::new(),
            vec![42],
            vec![7, 7, 7, 7],
            skewed,
            uniform,
            all_bytes,
        ]
    };
    for mode in [SpreadMode::Fast, SpreadMode::Contiguous] {
        let codec = TansCodec::with_spread_mode(mode);
        assert_eq!(codec.spread_mode(), mode);
        for input in samples() {
            assert_eq!(round_trip(&codec, &input), input);
        }
    }

    let codec = TansCodec::new();
    let input = b"tabled ANS streaming test input";
    let encoded = encode_byte(&codec, input);
    assert_eq!(decode_byte(&codec, &encoded, input.len() as i64), input);
    assert!(decode_byte_result(&codec, &encoded[..1], Some(input.len() as i64)).is_err());
    let mut corrupted = encoded.clone();
    corrupted[0] = 0x7F;
    corrupted[1] = 0xFF;
    assert!(decode_byte_result(&codec, &corrupted, Some(input.len() as i64)).is_err());

    assert!(TansCodec::with_optional_spread_mode(None).is_err());
    let mut output = ByteArrayBitOutputStream::new();
    let mut empty = ByteArrayBitInputStream::new(&[]);
    assert!(codec.encode_to(&mut output, &mut empty, Some(-1)).is_err());
    let mut output = ByteArrayBitOutputStream::new();
    let mut empty = ByteArrayBitInputStream::new(&[]);
    assert!(codec
        .encode_to(&mut output, &mut empty, Some(i32::MAX as i64 + 1))
        .is_err());
    assert_buffering::<TansCodec>();
    assert_buffering::<AnsCodec>();
    assert_buffering::<InterleavedAnsCodec>();
    assert_buffering::<BurrowsWheelerCodec>();
    assert_buffering::<CanonicalHuffmanCodec>();
    assert_buffering::<HuffmanCodec>();
    assert_buffering::<ShannonFanoCodec>();
    assert_buffering::<TunstallCodec>();
}

struct TableDistribution {
    table: Vec<Vec<f64>>,
}

impl TokenDistribution for TableDistribution {
    fn probability(&self, position: i64, token: i32) -> f64 {
        self.table[position as usize][token as usize]
    }
}

struct ConstantDistribution(f64);

impl TokenDistribution for ConstantDistribution {
    fn probability(&self, _position: i64, _token: i32) -> f64 {
        self.0
    }
}

#[test]
fn token_arithmetic_roundtrip_validation_and_truncation() {
    let tokens = [0u8, 1, 2, 3, 3, 3, 2, 0, 1, 3, 3, 0];
    let uniform_table = vec![vec![0.25; 4]; tokens.len()];
    let uniform_hint = TokenArithmeticHint::new(
        tokens.len() as i64,
        4,
        TableDistribution {
            table: uniform_table,
        },
    )
    .unwrap();
    let encoded = encode_with(&TokenArithmeticCodec::new(), &tokens, uniform_hint.clone());
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &encoded, uniform_hint),
        tokens
    );

    let skewed_table = vec![vec![0.05, 0.05, 0.2, 0.7]; tokens.len()];
    let skewed_hint = TokenArithmeticHint::new(
        tokens.len() as i64,
        4,
        TableDistribution {
            table: skewed_table,
        },
    )
    .unwrap();
    let encoded = encode_with(&TokenArithmeticCodec::new(), &tokens, skewed_hint.clone());
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &encoded, skewed_hint),
        tokens
    );

    let empty_hint =
        TokenArithmeticHint::new(0, 4, TableDistribution { table: Vec::new() }).unwrap();
    assert_eq!(
        encode_with(&TokenArithmeticCodec::new(), &[], empty_hint.clone()),
        Vec::<u8>::new()
    );
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &[], empty_hint),
        Vec::<u8>::new()
    );

    let adaptive_tokens = [2u8, 0, 1, 2];
    let adaptive = vec![
        vec![0.0, 0.0, 1.0],
        vec![0.8, 0.2, 0.0],
        vec![0.1, 0.9, 0.0],
        vec![0.0, 0.0, 1.0],
    ];
    let adaptive_hint = TokenArithmeticHint::new(
        adaptive_tokens.len() as i64,
        3,
        TableDistribution { table: adaptive },
    )
    .unwrap();
    let encoded = encode_with(
        &TokenArithmeticCodec::new(),
        &adaptive_tokens,
        adaptive_hint.clone(),
    );
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &encoded, adaptive_hint),
        adaptive_tokens
    );

    let single = [0u8, 0, 0, 0];
    let single_hint =
        TokenArithmeticHint::new(single.len() as i64, 1, ConstantDistribution(1.0)).unwrap();
    let encoded = encode_with(&TokenArithmeticCodec::new(), &single, single_hint.clone());
    assert_eq!(
        decode_with(&TokenArithmeticCodec::new(), &encoded, single_hint),
        single
    );

    assert!(TokenArithmeticHint::from_rc(-1, 4, None).is_err());
    assert!(TokenArithmeticHint::from_rc(1, 0, None).is_err());
    assert!(TokenArithmeticHint::from_rc(1, 257, None).is_err());
    assert!(TokenArithmeticHint::from_rc(1, 4, None).is_err());

    let zero_hint = TokenArithmeticHint::new(2, 2, ConstantDistribution(0.0)).unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(&[0, 1]);
    assert!(TokenArithmeticCodec::new()
        .encode_to(&mut output, &mut input, zero_hint)
        .is_err());

    let with_zero_token = TokenArithmeticHint::new(
        2,
        2,
        TableDistribution {
            table: vec![vec![1.0, 0.0], vec![1.0, 0.0]],
        },
    )
    .unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(&[0, 1]);
    assert!(TokenArithmeticCodec::new()
        .encode_to(&mut output, &mut input, with_zero_token)
        .is_err());

    let invalid = TokenArithmeticHint::new(
        2,
        2,
        TableDistribution {
            table: vec![vec![f64::NAN, 0.0], vec![1.0, 0.0]],
        },
    )
    .unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(&[0, 1]);
    assert!(TokenArithmeticCodec::new()
        .encode_to(&mut output, &mut input, invalid)
        .is_err());

    let valid_hint = TokenArithmeticHint::new(
        2,
        2,
        TableDistribution {
            table: vec![vec![0.5, 0.5], vec![0.5, 0.5]],
        },
    )
    .unwrap();
    let encoded = encode_with(&TokenArithmeticCodec::new(), &[0u8, 1], valid_hint.clone());
    assert!(!encoded.is_empty());
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(&encoded[..1]);
    assert!(TokenArithmeticCodec::new()
        .decode_from(&mut input, &mut output, valid_hint)
        .is_err());
}

#[test]
fn tunstall_and_arithmetic_roundtrip_and_validation() {
    assert_eq!(round_trip(&TunstallCodec::new(), &[]), Vec::<u8>::new());
    let input = vec![b'A'; 2000];
    let encoded = encode_byte(&TunstallCodec::with_code_bits(8).unwrap(), &input);
    assert_eq!(decode_byte(&TunstallCodec::new(), &encoded, 2000), input);
    assert!(encoded.len() < input.len());

    let text = b"Data compression primitives: Tunstall coding builds a phrase dictionary. ";
    for code_bits in [8, 9, 10] {
        let encoded = encode_byte(&TunstallCodec::with_code_bits(code_bits).unwrap(), text);
        assert_eq!(
            decode_byte(&TunstallCodec::new(), &encoded, text.len() as i64),
            text
        );
    }
    let all_bytes: Vec<u8> = (0..256 * 3).map(|index| (index % 256) as u8).collect();
    let encoded = encode_byte(&TunstallCodec::with_code_bits(8).unwrap(), &all_bytes);
    assert_eq!(
        decode_byte(&TunstallCodec::new(), &encoded, all_bytes.len() as i64),
        all_bytes
    );
    assert!(TunstallCodec::with_code_bits(0).is_err());
    assert!(TunstallCodec::with_code_bits(17).is_err());
    let mut output = ByteArrayBitOutputStream::new();
    let mut input = ByteArrayBitInputStream::new(&[0, 1, 2, 3]);
    assert!(TunstallCodec::with_code_bits(1)
        .unwrap()
        .encode_to(&mut output, &mut input, Some(4))
        .is_err());
    assert!(decode_byte_result(&TunstallCodec::new(), &[1], Some(1)).is_err());

    assert_eq!(round_trip(&ArithmeticCodec::new(), &[]), Vec::<u8>::new());
    let inputs: Vec<Vec<u8>> = vec![
        b"Hello, arithmetic coding!".to_vec(),
        vec![b'a'; 68],
        b"abracadabra abracadabra abracadabra".to_vec(),
        (0..256 * 4).map(|index| (index % 256) as u8).collect(),
        (0..1000)
            .map(|index| ((index * 31 + 7) & 0xFF) as u8)
            .collect(),
    ];
    for input in inputs {
        let encoded = encode_byte(&ArithmeticCodec::new(), &input);
        assert_eq!(
            decode_byte(&ArithmeticCodec::new(), &encoded, input.len() as i64),
            input
        );
    }
    let mut input = vec![b'A'; 100000];
    for index in 0..500 {
        input[index * 199] = b'B' + (index % 3) as u8;
    }
    let encoded = encode_byte(&ArithmeticCodec::new(), &input);
    assert_eq!(
        decode_byte(&ArithmeticCodec::new(), &encoded, input.len() as i64),
        input
    );
    assert!(encoded.len() < input.len() / 10);
    let long_run = vec![0u8; 70000];
    assert_eq!(round_trip(&ArithmeticCodec::new(), &long_run), long_run);
}

#[test]
fn adaptive_huffman_and_interleaved_ans_roundtrip() {
    let mut input = vec![b'A'; 600];
    for index in 0..10 {
        input[index * 53] = b'B' + (index % 3) as u8;
    }
    let encoded = encode_byte(&AdaptiveHuffmanCodec::new(), &input);
    assert_eq!(
        decode_byte(&AdaptiveHuffmanCodec::new(), &encoded, input.len() as i64),
        input
    );
    assert!(encoded.len() < input.len() / 4);
    assert_eq!(
        round_trip(&AdaptiveHuffmanCodec::new(), &[]),
        Vec::<u8>::new()
    );

    let text = b"interleaved rANS multi-state compression ".repeat(80);
    let all_bytes: Vec<u8> = (0..1024).map(|index| (index % 256) as u8).collect();
    for lanes in [1, 2, 4] {
        let codec = InterleavedAnsCodec::with_lanes(lanes).unwrap();
        let encoded = encode_byte(&codec, &text);
        assert_eq!(
            decode_byte(
                &InterleavedAnsCodec::with_lanes(lanes).unwrap(),
                &encoded,
                text.len() as i64
            ),
            text
        );
        assert_eq!(round_trip(&codec, &all_bytes), all_bytes);
        assert_eq!(round_trip(&codec, &[]), Vec::<u8>::new());
    }
    assert!(InterleavedAnsCodec::with_lanes(0).is_err());
    assert!(InterleavedAnsCodec::with_lanes(9).is_err());
}

fn moderate_inputs() -> Vec<Vec<u8>> {
    let all_bytes: Vec<u8> = (0..256).map(|index| index as u8).collect();
    let pattern: Vec<u8> = (0..3000)
        .map(|index| ((index * 17 + 3) & 0xFF) as u8)
        .collect();
    let mut skewed = vec![b'a'; 4000];
    for index in 0..40 {
        skewed[index * 97] = b'b' + (index % 4) as u8;
    }
    vec![
        b"Contextual coding: CABAC, BWT, ACB, DMC, CTW and PPM!".to_vec(),
        b"abracadabra abracadabra abracadabra".to_vec(),
        Vec::new(),
        vec![42],
        all_bytes,
        pattern,
        skewed,
    ]
}

#[test]
fn contextual_codecs_roundtrip_and_compress() {
    let banana = BurrowsWheelerCodec::forward(b"banana").unwrap();
    assert_eq!(banana.last_column, b"nnbaaa");
    assert_eq!(banana.primary_index, 3);
    assert_eq!(
        BurrowsWheelerCodec::inverse(&banana.last_column, banana.primary_index).unwrap(),
        b"banana"
    );
    assert!(BurrowsWheelerCodec::inverse(b"abc", 3).is_err());
    assert!(BurrowsWheelerCodec::inverse(b"abc", -1).is_err());
    assert_eq!(
        BurrowsWheelerCodec::inverse(&[], 99).unwrap(),
        Vec::<u8>::new()
    );
    for input in moderate_inputs() {
        assert_eq!(round_trip(&BurrowsWheelerCodec::new(), &input), input);
    }

    for input in moderate_inputs() {
        assert_eq!(round_trip(&CabacCodec::new(), &input), input);
        assert_eq!(round_trip(&AcbCodec::new(), &input), input);
        assert_eq!(round_trip(&DmcCodec::new(), &input), input);
        assert_eq!(round_trip(&PpmCodec::new(), &input), input);
    }

    let mut cabac_input = vec![b'A'; 10000];
    for index in 0..50 {
        cabac_input[index * 197] = b'B' + (index % 3) as u8;
    }
    let encoded = encode_byte(&CabacCodec::new(), &cabac_input);
    assert_eq!(
        decode_byte(&CabacCodec::new(), &encoded, cabac_input.len() as i64),
        cabac_input
    );
    assert!(encoded.len() < cabac_input.len() / 4);

    let repeated = vec![b'x'; 5000];
    let encoded = encode_byte(&AcbCodec::new(), &repeated);
    assert_eq!(
        decode_byte(&AcbCodec::new(), &encoded, repeated.len() as i64),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 2);

    let repeated = vec![b'z'; 20000];
    let encoded = encode_byte(&DmcCodec::new(), &repeated);
    assert_eq!(
        decode_byte(&DmcCodec::new(), &encoded, repeated.len() as i64),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 4);

    let ppm_text = b"Data compression primitives: prediction by partial matching. Prediction by partial matching uses contexts. Contexts up to order five with escape method C. ";
    let encoded = encode_byte(&PpmCodec::new(), ppm_text);
    assert_eq!(
        decode_byte(&PpmCodec::new(), &encoded, ppm_text.len() as i64),
        ppm_text
    );
    assert!(encoded.len() < ppm_text.len());

    let ctw_inputs: Vec<Vec<u8>> = vec![
        b"Context tree weighting works on bits.".to_vec(),
        Vec::new(),
        vec![1, 2, 3],
        vec![b'q'; 512],
    ];
    for input in &ctw_inputs {
        for depth in [4, 8] {
            let encoded = encode_byte(&CtwCodec::with_depth(depth).unwrap(), input);
            assert_eq!(
                decode_byte(&CtwCodec::new(), &encoded, input.len() as i64),
                *input
            );
        }
    }
    let repeated = vec![b'm'; 2000];
    let encoded = encode_byte(&CtwCodec::with_depth(8).unwrap(), &repeated);
    assert_eq!(
        decode_byte(&CtwCodec::new(), &encoded, repeated.len() as i64),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 2);
    assert!(CtwCodec::with_depth(0).is_err());
    assert!(CtwCodec::with_depth(13).is_err());
}

#[test]
fn ngram_roundtrip_and_validation() {
    let inputs = moderate_inputs();
    for input in &inputs {
        assert_eq!(round_trip(&NgramCodec::new(), input), *input);
    }
    let repeated = vec![b'z'; 5000];
    let encoded = encode_byte(&NgramCodec::with_order(4).unwrap(), &repeated);
    assert_eq!(
        decode_byte(&NgramCodec::new(), &encoded, repeated.len() as i64),
        repeated
    );
    assert!(encoded.len() < repeated.len() / 4);
    assert!(NgramCodec::with_order(0).is_err());
    assert!(NgramCodec::with_order(7).is_err());
    assert!(decode_byte_result(&NgramCodec::new(), &[0], Some(0)).is_err());
    assert!(decode_byte_result(&NgramCodec::new(), &[7], Some(0)).is_err());
}

#[test]
fn long_hint_contract_and_ans_malformed_errors() {
    assert_eq!(
        BitStreamCodecSupport::checked_int_length(Some(5), "Test").unwrap(),
        5
    );
    assert!(BitStreamCodecSupport::checked_int_length(None, "Test").is_err());
    assert!(BitStreamCodecSupport::checked_int_length(Some(-1), "Test").is_err());
    assert!(BitStreamCodecSupport::checked_int_length(Some(i32::MAX as i64 + 1), "Test").is_err());

    let codecs: Vec<Box<dyn BitStreamCodec<Option<i64>>>> = vec![
        Box::new(AnsCodec::new()),
        Box::new(BurrowsWheelerCodec::new()),
        Box::new(CanonicalHuffmanCodec::new()),
        Box::new(HuffmanCodec::new()),
        Box::new(InterleavedAnsCodec::new()),
        Box::new(ShannonFanoCodec::new()),
        Box::new(TansCodec::new()),
        Box::new(TunstallCodec::new()),
    ];
    for codec in &codecs {
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&[]);
        assert!(codec
            .encode_to(&mut output, &mut input, Some(i32::MAX as i64 + 1))
            .is_err());
    }

    let bytes = |values: &[u8]| values.to_vec();
    let ans = AnsCodec::new();
    assert!(decode_byte_result(&ans, &bytes(&[]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[]), Some(-1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 0]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[1, 1]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 1, 65]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 1, 65, 0, 0]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 1, 65, 0x10, 0x01]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 1, 65, 0, 1]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &bytes(&[0, 1, 65, 0x10, 0x00]), Some(1)).is_err());
    assert!(decode_byte_result(&ans, &vec![0u8; 2 + 3 + 4], Some(1)).is_err());

    let mut skewed = vec![b'a'; 10000];
    for symbol in 1..256usize {
        skewed[symbol - 1] = symbol as u8;
    }
    assert_eq!(round_trip(&ans, &skewed), skewed);

    let sample = b"hello hello hello";
    let encoded = encode_byte(&ans, sample);
    assert!(decode_byte_result(
        &ans,
        &encoded[..encoded.len() - 1],
        Some(sample.len() as i64)
    )
    .is_err());
}
