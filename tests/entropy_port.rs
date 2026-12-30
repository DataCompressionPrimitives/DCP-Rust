use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::entropy::{
    AdaptiveFrequencyModel, AnsFrequencyTable, ArithmeticCodingEngine, EntropyUtil,
    LaplaceLatentEntropyModel, LatentEntropyModel, LatentHyperprior, LatentResidualCodec,
};
use dcp::entities::primitives::{Decimal, UnsignedInteger};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

struct UniformModel {
    alphabet_size: i32,
    probability: f64,
}

impl LatentEntropyModel for UniformModel {
    fn alphabet_size(&self) -> i32 {
        self.alphabet_size
    }

    fn probability(&self, symbol: i32) -> f64 {
        if symbol < 0 || symbol >= self.alphabet_size {
            0.0
        } else {
            self.probability
        }
    }
}

#[test]
fn adaptive_frequency_model_initial_and_update() {
    let mut model = AdaptiveFrequencyModel::new();
    assert_eq!(model.total(), 256);
    for symbol in 0..256 {
        assert_eq!(model.frequency(symbol).unwrap(), 1);
    }
    assert_eq!(model.cumulative(10).unwrap(), 10);
    assert_eq!(model.cumulative(256).unwrap(), 256);
    assert!(model.cumulative(257).is_err());
    assert!(model.frequency(256).is_err());
    assert_eq!(model.symbol_for_value(0).unwrap(), 0);
    assert_eq!(model.symbol_for_value(10).unwrap(), 10);
    assert!(model.symbol_for_value(256).is_err());

    model.update(0).unwrap();
    assert_eq!(model.total(), 257);
    assert_eq!(model.frequency(0).unwrap(), 2);
    assert_eq!(model.cumulative(1).unwrap(), 2);
    assert_eq!(model.symbol_for_value(1).unwrap(), 0);
    assert_eq!(model.symbol_for_value(2).unwrap(), 1);
    assert!(model.update(256).is_err());
}

#[test]
fn adaptive_frequency_model_rescales_at_threshold() {
    let mut model = AdaptiveFrequencyModel::new();
    for _ in 0..32512 {
        model.update(0).unwrap();
    }
    assert_eq!(model.total(), 16512);
    assert_eq!(model.frequency(0).unwrap(), 16257);
    assert_eq!(model.frequency(1).unwrap(), 1);
    let sum: i32 = (0..256).map(|s| model.frequency(s).unwrap()).sum();
    assert_eq!(i64::from(sum), model.total());
}

#[test]
fn ans_frequency_table_normalize_and_cumulative() {
    let mut counts = vec![0i64; 256];
    counts[10] = 1;
    counts[20] = 3;
    let frequencies = AnsFrequencyTable::normalize(&counts, 4).unwrap();
    assert_eq!(frequencies[10], 1024);
    assert_eq!(frequencies[20], 3072);
    assert_eq!(frequencies[0], 0);
    let total: i32 = frequencies.iter().sum();
    assert_eq!(total, AnsFrequencyTable::TOTAL_FREQUENCY);

    let mut single = vec![0i64; 256];
    single[5] = 7;
    let frequencies = AnsFrequencyTable::normalize(&single, 7).unwrap();
    assert_eq!(frequencies[5], AnsFrequencyTable::TOTAL_FREQUENCY);
    assert_eq!(frequencies[4], 0);

    let mut equal = vec![0i64; 256];
    equal[1] = 1;
    equal[2] = 1;
    equal[3] = 1;
    let frequencies = AnsFrequencyTable::normalize(&equal, 3).unwrap();
    assert_eq!(frequencies[1], 1366);
    assert_eq!(frequencies[2], 1365);
    assert_eq!(frequencies[3], 1365);
    assert_eq!(frequencies.iter().sum::<i32>(), 4096);

    let mut decrement = vec![0i64; 256];
    decrement[0] = 1;
    decrement[1] = 1;
    let frequencies = AnsFrequencyTable::normalize(&decrement, 1).unwrap();
    assert_eq!(frequencies[0], 2048);
    assert_eq!(frequencies[1], 2048);

    let cumulative = AnsFrequencyTable::cumulative(&frequencies).unwrap();
    assert_eq!(cumulative[0], 0);
    assert_eq!(cumulative[1], 2048);
    assert_eq!(cumulative[2], 4096);

    assert!(AnsFrequencyTable::normalize(&counts[..10], 4).is_err());
    assert!(AnsFrequencyTable::cumulative(&[1, 2, 3]).is_err());
}

#[test]
fn arithmetic_coding_engine_roundtrip() {
    let symbols = [0usize, 2, 3, 1, 0, 3, 2, 2, 1, 0, 3, 3, 1];
    let mut output = ByteArrayBitOutputStream::new();
    {
        let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut output);
        for &symbol in &symbols {
            encoder.encode(symbol as i64, symbol as i64 + 1, 4).unwrap();
        }
        encoder.finish().unwrap();
    }
    UnsignedInteger::with_size(32)
        .unwrap()
        .write_to(&mut output)
        .unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let mut decoder = ArithmeticCodingEngine::Decoder::new(&mut input).unwrap();
    for &expected in &symbols {
        let value = decoder.value(4).unwrap();
        assert!((0..4).contains(&value));
        let symbol = value as i64;
        assert_eq!(symbol, expected as i64);
        decoder.update(symbol, symbol + 1, 4).unwrap();
    }
}

#[test]
fn arithmetic_coding_encoder_error_paths() {
    let mut output = ByteArrayBitOutputStream::new();
    let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut output);
    assert!(encoder.encode(0, 1, 0).is_err());
    assert!(encoder.encode(0, 1, -1).is_err());
}

#[test]
fn laplace_latent_entropy_model_validation_and_probability() {
    assert!(LaplaceLatentEntropyModel::new(0, 1.0).is_err());
    assert!(LaplaceLatentEntropyModel::new(4, 0.0).is_err());
    assert!(LaplaceLatentEntropyModel::new(4, -1.0).is_err());
    assert!(LaplaceLatentEntropyModel::new(4, f64::NAN).is_err());
    assert!(LaplaceLatentEntropyModel::new(4, f64::INFINITY).is_err());
    assert!(LaplaceLatentEntropyModel::with_hyperprior(4, None).is_err());

    let hyperprior = LatentHyperprior::new(2.0).unwrap();
    let model = LaplaceLatentEntropyModel::with_hyperprior(4, Some(&hyperprior)).unwrap();
    assert_eq!(model.alphabet_size(), 4);
    assert_eq!(model.scale(), 2.0);
    assert_eq!(model.probability(-1), 0.0);
    assert_eq!(model.probability(4), 0.0);
    assert_eq!(model.probability(0), 1.0);
    assert!((model.probability(2) - (-1.0f64).exp()).abs() < 1e-15);
}

#[test]
fn latent_hyperprior_serialization_and_validation() {
    assert!(LatentHyperprior::new(0.0).is_err());
    assert!(LatentHyperprior::new(-2.0).is_err());
    assert!(LatentHyperprior::new(f64::NAN).is_err());
    assert!(LatentHyperprior::new(f64::INFINITY).is_err());

    let hyperprior = LatentHyperprior::new(1.25).unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    hyperprior.write_to(&mut output).unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = LatentHyperprior::new(1.0)
        .unwrap()
        .read_from(&mut input)
        .unwrap();
    assert_eq!(decoded.scale(), 1.25);

    let mut invalid_output = ByteArrayBitOutputStream::new();
    Decimal::from_f64(-1.0)
        .unwrap()
        .write_to(&mut invalid_output)
        .unwrap();
    let invalid_bytes = invalid_output.to_byte_array().unwrap();
    let mut invalid_input = ByteArrayBitInputStream::new(&invalid_bytes);
    assert!(LatentHyperprior::new(1.0)
        .unwrap()
        .read_from(&mut invalid_input)
        .is_err());
}

#[test]
fn latent_residual_quantization_uses_java_rounding() {
    let latents = [0.5, 1.5, -0.5, -1.5];
    let predictions = [0.0, 0.0, 0.0, 0.0];
    let quantized = LatentResidualCodec::quantize_residuals(&latents, &predictions, 1.0).unwrap();
    assert_eq!(quantized, vec![1, 2, 0, -1]);

    let reconstructed = LatentResidualCodec::reconstruct(&quantized, &predictions, 1.0).unwrap();
    assert_eq!(reconstructed, vec![1.0, 2.0, 0.0, -1.0]);

    assert!(LatentResidualCodec::quantize_residuals(&[1.0], &[0.0, 1.0], 1.0).is_err());
    assert!(LatentResidualCodec::reconstruct(&[1], &[0.0, 1.0], 1.0).is_err());
    assert!(LatentResidualCodec::quantize_residuals(&[1.0], &[0.0], 0.0).is_err());
    assert!(LatentResidualCodec::quantize_residuals(&[f64::NAN], &[0.0], 1.0).is_err());
    assert!(LatentResidualCodec::quantize_residuals(&[1e20], &[0.0], 1.0).is_err());
}

#[test]
fn latent_residuals_roundtrip_with_custom_model() {
    let model = UniformModel {
        alphabet_size: 8,
        probability: 1.0,
    };
    let residuals = [0, 1, -1, 3, -4, 2, -2];
    let mut output = ByteArrayBitOutputStream::new();
    LatentResidualCodec::write_residuals(&mut output, &residuals, &model).unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = LatentResidualCodec::read_residuals(&mut input, &model).unwrap();
    assert_eq!(decoded, residuals);
}

#[test]
fn latent_residuals_empty_roundtrip() {
    let model = UniformModel {
        alphabet_size: 4,
        probability: 1.0,
    };
    let mut output = ByteArrayBitOutputStream::new();
    LatentResidualCodec::write_residuals(&mut output, &[], &model).unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = LatentResidualCodec::read_residuals(&mut input, &model).unwrap();
    assert!(decoded.is_empty());
}

#[test]
fn latent_residual_codec_hyperprior_roundtrip() {
    let predictions = [1.0, -2.0, 0.5, 10.0];
    let latents = [1.5, -2.5, 0.0, 8.5];
    let step_size = 0.5;
    let hyperprior = LatentHyperprior::new(1.0).unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    LatentResidualCodec::write_to_with_hyperprior(
        &mut output,
        &latents,
        &predictions,
        step_size,
        &hyperprior,
    )
    .unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = LatentResidualCodec::read_from(&mut input, &predictions).unwrap();
    assert_eq!(decoded, latents);
}

#[test]
fn latent_residual_codec_model_roundtrip() {
    let predictions = [0.0, 2.0, -1.0];
    let latents = [0.5, 1.5, -2.0];
    let step_size = 0.5;
    let model = LaplaceLatentEntropyModel::new(256, 2.0).unwrap();
    let mut output = ByteArrayBitOutputStream::new();
    LatentResidualCodec::write_to_with_model(
        &mut output,
        &latents,
        &predictions,
        step_size,
        &model,
    )
    .unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded =
        LatentResidualCodec::read_from_with_model(&mut input, &predictions, &model).unwrap();
    assert_eq!(decoded, latents);

    let mut output = ByteArrayBitOutputStream::new();
    LatentResidualCodec::write_to_with_model(
        &mut output,
        &latents,
        &predictions,
        step_size,
        &model,
    )
    .unwrap();
    let bytes = output.to_byte_array().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert!(
        LatentResidualCodec::read_from_with_model(&mut input, &[0.0, 0.0, 0.0, 0.0], &model,)
            .is_err()
    );
}

#[test]
fn latent_residual_codec_validation_errors() {
    let model = UniformModel {
        alphabet_size: 8,
        probability: 1.0,
    };
    let mut output = ByteArrayBitOutputStream::new();
    assert!(LatentResidualCodec::write_residuals(&mut output, &[100], &model).is_err());

    let bad_alphabet_zero = UniformModel {
        alphabet_size: 0,
        probability: 1.0,
    };
    assert!(LatentResidualCodec::write_residuals(&mut output, &[0], &bad_alphabet_zero).is_err());
    let bad_alphabet_large = UniformModel {
        alphabet_size: 65537,
        probability: 1.0,
    };
    assert!(LatentResidualCodec::write_residuals(&mut output, &[0], &bad_alphabet_large).is_err());
    let bad_probability = UniformModel {
        alphabet_size: 4,
        probability: f64::NAN,
    };
    assert!(LatentResidualCodec::write_residuals(&mut output, &[0], &bad_probability).is_err());
    let negative_probability = UniformModel {
        alphabet_size: 4,
        probability: -1.0,
    };
    assert!(
        LatentResidualCodec::write_residuals(&mut output, &[0], &negative_probability).is_err()
    );

    let mut count_output = ByteArrayBitOutputStream::new();
    UnsignedInteger::new(4_294_967_295, 32)
        .unwrap()
        .write_to(&mut count_output)
        .unwrap();
    let count_bytes = count_output.to_byte_array().unwrap();
    let mut count_input = ByteArrayBitInputStream::new(&count_bytes);
    assert!(LatentResidualCodec::read_residuals(&mut count_input, &model).is_err());

    assert!(LatentResidualCodec::write_to_with_hyperprior(
        &mut output,
        &[1.0],
        &[0.0],
        0.0,
        &LatentHyperprior::new(1.0).unwrap(),
    )
    .is_err());
}

#[test]
fn entropy_util_export_remains_available() {
    assert_eq!(EntropyUtil::find_size_of_bits_to_hold(255), 8);
}
