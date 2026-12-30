//! Lossy transforms, quantization, sketching, packing and sparse delta codecs.

pub mod banding_transformer;
pub mod bloom_filter_quantizer;
pub mod clustering_transformer;
pub mod differential_transformer;
pub mod dimensional_sampler;
pub mod dynamic_range_transformer;
pub mod eigenvalue_sampler;
pub mod exponential_range_transformer;
pub mod fractal_transformer;
pub mod group_wise_quantizer;
pub mod hyper_log_log;
pub mod johnson_lindenstrauss_sketch;
pub mod kv_cache_delta_codec;
pub mod matryoshka_vector_quantizer;
pub mod orthogonal_block_float_codec;
pub mod periodic_wave_transformer;
pub mod polynomial_equation_quantizer;
pub mod regression_transformer;
pub mod scalar_quantizer;
pub mod tensor_train_packing;
pub mod top_k_sparse_delta_codec;
pub mod vector_quantizer;

pub use banding_transformer::BandingTransformer;
pub use bloom_filter_quantizer::BloomFilterQuantizer;
pub use clustering_transformer::ClusteringTransformer;
pub use differential_transformer::DifferentialTransformer;
pub use dimensional_sampler::DimensionalSampler;
pub use dynamic_range_transformer::DynamicRangeTransformer;
pub use eigenvalue_sampler::EigenvalueSampler;
pub use exponential_range_transformer::ExponentialRangeTransformer;
pub use fractal_transformer::FractalTransformer;
pub use group_wise_quantizer as GroupWiseQuantizer;
pub use group_wise_quantizer::Format as GroupWiseQuantizerFormat;
pub use group_wise_quantizer::Quantized as GroupWiseQuantized;
pub use hyper_log_log::HyperLogLog;
pub use johnson_lindenstrauss_sketch::JohnsonLindenstraussSketch;
pub use kv_cache_delta_codec as KvCacheDeltaCodec;
pub use kv_cache_delta_codec::Hint as KvCacheDeltaHint;
pub use kv_cache_delta_codec::Result as KvCacheDeltaResult;
pub use matryoshka_vector_quantizer::MatryoshkaVectorQuantizer;
pub use orthogonal_block_float_codec as OrthogonalBlockFloatCodec;
pub use orthogonal_block_float_codec::Hint as OrthogonalBlockFloatHint;
pub use orthogonal_block_float_codec::Result as OrthogonalBlockFloatResult;
pub use periodic_wave_transformer::PeriodicWaveTransformer;
pub use polynomial_equation_quantizer::PolynomialEquationQuantizer;
pub use regression_transformer::RegressionTransformer;
pub use scalar_quantizer::ScalarQuantizer;
pub use tensor_train_packing as TensorTrainPacking;
pub use tensor_train_packing::Core as TensorTrainCore;
pub use top_k_sparse_delta_codec as TopKSparseDeltaCodec;
pub use top_k_sparse_delta_codec::Result as TopKSparseDeltaResult;
pub use vector_quantizer::VectorQuantizer;

/// Java `Math.round(double)` semantics (round half towards positive infinity).
pub(crate) fn java_round_double(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            i64::MAX
        } else {
            i64::MIN
        };
    }
    const LONG_MAX_AS_DOUBLE: f64 = 9_223_372_036_854_776_000.0;
    if value >= LONG_MAX_AS_DOUBLE {
        return i64::MAX;
    }
    if value <= -LONG_MAX_AS_DOUBLE {
        return i64::MIN;
    }
    let floor = value.floor();
    let fraction = value - floor;
    if fraction >= 0.5 {
        floor as i64 + 1
    } else {
        floor as i64
    }
}

/// Java `Math.round(float)` semantics (round half towards positive infinity).
pub(crate) fn java_round_float(value: f32) -> i32 {
    if value.is_nan() {
        return 0;
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            i32::MAX
        } else {
            i32::MIN
        };
    }
    const INT_MAX_AS_FLOAT: f32 = 2_147_483_648.0;
    if value >= INT_MAX_AS_FLOAT {
        return i32::MAX;
    }
    if value <= -INT_MAX_AS_FLOAT {
        return i32::MIN;
    }
    let floor = value.floor();
    let fraction = value - floor;
    if fraction >= 0.5 {
        floor as i32 + 1
    } else {
        floor as i32
    }
}

/// Java `Math.min(double, double)` semantics (NaN propagating, signed zero aware).
pub(crate) fn java_min_f64(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    if first == 0.0 && second == 0.0 {
        if first.is_sign_negative() || second.is_sign_negative() {
            return -0.0;
        }
        return 0.0;
    }
    if first < second {
        first
    } else {
        second
    }
}

/// Java `Math.max(double, double)` semantics (NaN propagating, signed zero aware).
pub(crate) fn java_max_f64(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    if first == 0.0 && second == 0.0 {
        if first.is_sign_positive() || second.is_sign_positive() {
            return 0.0;
        }
        return -0.0;
    }
    if first > second {
        first
    } else {
        second
    }
}

/// Java `Math.max(float, float)` semantics (NaN propagating, signed zero aware).
pub(crate) fn java_max_f32(first: f32, second: f32) -> f32 {
    if first.is_nan() || second.is_nan() {
        return f32::NAN;
    }
    if first == 0.0 && second == 0.0 {
        if first.is_sign_positive() || second.is_sign_positive() {
            return 0.0;
        }
        return -0.0;
    }
    if first > second {
        first
    } else {
        second
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::bit::ProgressiveHint;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
    use crate::io::{BitInputStream, BitOutputStream};

    fn encode<F>(writer: F) -> Vec<u8>
    where
        F: FnOnce(&mut dyn BitOutputStream) -> crate::Result<()>,
    {
        let mut output = ByteArrayBitOutputStream::new();
        writer(&mut output).unwrap();
        output.into_bytes().unwrap()
    }

    fn decode<T, F>(reader: F, encoded: &[u8]) -> T
    where
        F: FnOnce(&mut dyn BitInputStream) -> crate::Result<T>,
    {
        let mut input = ByteArrayBitInputStream::new(encoded);
        reader(&mut input).unwrap()
    }

    #[test]
    fn dimensional_sampler_roundtrip() {
        let points = vec![
            vec![1.0, 2.0, 3.0],
            vec![4.0, 5.0, 6.0],
            vec![7.0, 8.0, 9.0],
        ];
        let sampled = DimensionalSampler::sample(&points, &[0, 2]).unwrap();
        assert_eq!(sampled[0], vec![1.0, 3.0]);
        assert_eq!(sampled[2], vec![7.0, 9.0]);
        let encoded = encode(|out| DimensionalSampler::write_to(out, &points, &[0, 2]));
        let decoded: Vec<Vec<f64>> = decode(DimensionalSampler::read_from, &encoded);
        assert_eq!(decoded[1], vec![4.0, 6.0]);
        let dimensions: Vec<i32> = decode(DimensionalSampler::read_dimensions, &encoded);
        assert_eq!(dimensions, vec![0, 2]);
        assert_eq!(
            DimensionalSampler::flatten(&sampled),
            vec![1.0, 3.0, 4.0, 6.0, 7.0, 9.0]
        );
        assert!(DimensionalSampler::sample(&points, &[-1]).is_err());
    }

    #[test]
    fn eigenvalue_sampler_roundtrip() {
        let data = vec![
            vec![0.0, 0.0],
            vec![1.0, 2.0],
            vec![2.0, 4.0],
            vec![3.0, 6.0],
            vec![4.0, 8.0],
        ];
        let sampled = EigenvalueSampler::sample(&data, 1).unwrap();
        for (row, expected) in data.iter().enumerate() {
            assert!((expected[0] - sampled[row][0]).abs() <= 1e-5);
            assert!((expected[1] - sampled[row][1]).abs() <= 1e-5);
        }
        let encoded = encode(|out| EigenvalueSampler::write_to(out, &data, 2));
        let decoded: Vec<Vec<f64>> = decode(EigenvalueSampler::read_from, &encoded);
        for (row, expected) in data.iter().enumerate() {
            assert!((expected[0] - decoded[row][0]).abs() <= 1e-5);
            assert!((expected[1] - decoded[row][1]).abs() <= 1e-5);
        }
        assert_eq!(
            EigenvalueSampler::read_from(&mut ByteArrayBitInputStream::new(&encode(|out| {
                EigenvalueSampler::write_to(out, &Vec::<Vec<f64>>::new(), 1)
            })))
            .unwrap()
            .len(),
            0
        );
    }

    #[test]
    fn hyper_log_log_matches_expected_range() {
        let mut sketch = HyperLogLog::new(12).unwrap();
        for value in 0..5000i64 {
            sketch.add(value);
        }
        let estimate = sketch.estimate();
        assert!(
            estimate > 4000.0 && estimate < 6000.0,
            "Estimate too low: {estimate}"
        );
        let encoded = encode(|out| sketch.write_to(out));
        let decoded: HyperLogLog = decode(HyperLogLog::read_from, &encoded);
        assert!((estimate - decoded.estimate()).abs() <= 0.5);
        assert!(HyperLogLog::new(3).is_err());
        assert!(HyperLogLog::new(17).is_err());
    }

    #[test]
    fn dynamic_and_exponential_range_transformers() {
        let values = [-10.0, -1.0, 0.0, 5.0, 10.0];
        let encoded = encode(|out| DynamicRangeTransformer::write_to(out, &values, 8));
        let decoded: Vec<f64> = decode(DynamicRangeTransformer::read_from, &encoded);
        for (index, &value) in values.iter().enumerate() {
            assert!((value - decoded[index]).abs() <= 20.0 / 255.0 + 0.01);
        }
        let empty_encoded = encode(|out| DynamicRangeTransformer::write_to(out, &[], 8));
        let empty: Vec<f64> = decode(DynamicRangeTransformer::read_from, &empty_encoded);
        assert!(empty.is_empty());

        let exponential = [0.001, 0.01, 0.1, 1.0, 10.0, 100.0, 1000.0];
        let encoded = encode(|out| ExponentialRangeTransformer::write_to(out, &exponential, 12));
        let decoded: Vec<f64> = decode(ExponentialRangeTransformer::read_from, &encoded);
        for (index, &value) in exponential.iter().enumerate() {
            let relative_error = (decoded[index] - value).abs() / value;
            assert!(relative_error < 0.02);
        }
        let mut invalid_output = ByteArrayBitOutputStream::new();
        assert!(ExponentialRangeTransformer::write_to(&mut invalid_output, &[0.0], 8).is_err());
    }

    #[test]
    fn differential_clustering_banding_and_scalar() {
        let values = [1.5, 2.0, 10.0, 9.5, 100.0];
        let deltas = DifferentialTransformer::transform(&values);
        assert!((deltas[0] - 1.5).abs() < 1e-12);
        assert!((deltas[1] - 0.5).abs() < 1e-12);
        assert!((deltas[3] + 0.5).abs() < 1e-12);
        assert_eq!(DifferentialTransformer::inverse(&deltas), values);
        let encoded = encode(|out| DifferentialTransformer::write_to(out, &values));
        let decoded: Vec<f64> = decode(DifferentialTransformer::read_from, &encoded);
        assert_eq!(decoded, values);

        let clustered = [0.0, 0.5, 1.0, 100.0, 100.5, 101.0];
        let encoded = encode(|out| ClusteringTransformer::write_to(out, &clustered, 2, 10));
        let decoded: Vec<f64> = decode(ClusteringTransformer::read_from, &encoded);
        for &value in &decoded[..3] {
            assert!((value - 0.5).abs() <= 1.0);
        }
        for &value in &decoded[3..] {
            assert!((value - 100.5).abs() <= 1.0);
        }

        let banded = [0.1, 1.2, 2.4];
        let encoded = encode(|out| BandingTransformer::write_to(out, &banded, 1.0));
        let decoded: Vec<f64> = decode(BandingTransformer::read_from, &encoded);
        for (index, &value) in banded.iter().enumerate() {
            assert!((decoded[index] - value).abs() <= 0.5);
        }

        let quantized = ScalarQuantizer::quantize_values(&[-1.2, 0.3, 2.7], 0.5).unwrap();
        let dequantized = ScalarQuantizer::dequantize_values(&quantized, 0.5).unwrap();
        assert!((dequantized[0] - (-1.2)).abs() <= 0.25 + 1e-9);
        assert_eq!(
            ScalarQuantizer::dequantize_bytes(&[254, 3], 0.5).unwrap(),
            vec![-1.0, 1.5]
        );
        let encoded = encode(|out| ScalarQuantizer::write_to(out, &[-1.2, 0.3, 2.7], 0.5));
        let decoded: Vec<f64> = decode(ScalarQuantizer::read_from, &encoded);
        for (index, value) in [-1.2, 0.3, 2.7].iter().enumerate() {
            assert!((decoded[index] - value).abs() <= 0.25 + 1e-9);
        }
        assert!(ScalarQuantizer::quantize(f64::NAN, 1.0).is_err());
        assert!(ScalarQuantizer::quantize_values(&[1.0], 0.0).is_err());
    }

    #[test]
    fn vector_fractal_periodic_polynomial_regression() {
        let vectors = vec![
            vec![0.0, 0.0],
            vec![1.0, 0.0],
            vec![10.0, 10.0],
            vec![11.0, 10.0],
        ];
        let encoded = encode(|out| VectorQuantizer::write_to(out, &vectors, 2, 10));
        let decoded: Vec<Vec<f64>> = decode(VectorQuantizer::read_from, &encoded);
        assert_eq!(decoded.len(), 4);
        for (row, original) in vectors.iter().enumerate() {
            let dx = decoded[row][0] - original[0];
            let dy = decoded[row][1] - original[1];
            assert!((dx * dx + dy * dy).sqrt() < 2.0);
        }
        let empty_encoded =
            encode(|out| VectorQuantizer::write_to(out, &Vec::<Vec<f64>>::new(), 2, 1));
        let empty: Vec<Vec<f64>> = decode(VectorQuantizer::read_from, &empty_encoded);
        assert!(empty.is_empty());

        let linear: Vec<f64> = (0..11).map(|index| index as f64 * 2.0).collect();
        let encoded = encode(|out| FractalTransformer::write_to(out, &linear, 2));
        let fractal: Vec<f64> = decode(FractalTransformer::read_from, &encoded);
        for (expected, actual) in linear.iter().zip(fractal.iter()) {
            assert!((expected - actual).abs() < 1e-9);
        }

        let periodic: Vec<f64> = (0..12).map(|index| (index % 3) as f64 + 1.0).collect();
        let encoded = encode(|out| PeriodicWaveTransformer::write_to(out, &periodic, 3));
        let periodic_decoded: Vec<f64> = decode(PeriodicWaveTransformer::read_from, &encoded);
        for (expected, actual) in periodic.iter().zip(periodic_decoded.iter()) {
            assert!((expected - actual).abs() < 1e-9);
        }

        let linear20: Vec<f64> = (0..20).map(|index| 3.0 + 2.0 * index as f64).collect();
        let quadratic20: Vec<f64> = (0..20)
            .map(|index| {
                let index = index as f64;
                1.0 + 2.0 * index + 0.5 * index * index
            })
            .collect();
        let encoded = encode(|out| PolynomialEquationQuantizer::write_to(out, &linear20, 1));
        let decoded: Vec<f64> = decode(PolynomialEquationQuantizer::read_from, &encoded);
        for (index, &expected) in linear20.iter().enumerate() {
            assert!((decoded[index] - expected).abs() <= 1e-6);
        }
        let encoded = encode(|out| PolynomialEquationQuantizer::write_to(out, &quadratic20, 2));
        let decoded: Vec<f64> = decode(PolynomialEquationQuantizer::read_from, &encoded);
        for (index, &expected) in quadratic20.iter().enumerate() {
            assert!((decoded[index] - expected).abs() <= 1e-5);
        }
        let encoded = encode(|out| RegressionTransformer::write_to(out, &linear20));
        let decoded: Vec<f64> = decode(RegressionTransformer::read_from, &encoded);
        for (index, &expected) in linear20.iter().enumerate() {
            assert!((decoded[index] - expected).abs() <= 1e-6);
        }
    }

    #[test]
    fn bloom_filter_quantizer_roundtrip() {
        let mut filter = BloomFilterQuantizer::new(2048, 5).unwrap();
        for value in 0..100i64 {
            filter.add(value);
        }
        for value in 0..100i64 {
            assert!(filter.might_contain(value));
        }
        let mut false_positives = 0;
        for value in 1000..2000i64 {
            if filter.might_contain(value) {
                false_positives += 1;
            }
        }
        assert!(false_positives < 50);
        let encoded = encode(|out| filter.write_to(out));
        let decoded: BloomFilterQuantizer = decode(BloomFilterQuantizer::read_from, &encoded);
        for value in 0..100i64 {
            assert!(decoded.might_contain(value));
        }
        assert!(!decoded.bits().is_empty());
    }

    #[test]
    fn group_wise_quantizer_int4_int3_nf4() {
        let values = [1.0f32, -2.0, 0.5, 9.5, 3.0, -0.25, 0.0, 21.0, -0.5];
        for format in [
            GroupWiseQuantizer::Format::Int4,
            GroupWiseQuantizer::Format::Int3,
            GroupWiseQuantizer::Format::Nf4,
        ] {
            let quantized = GroupWiseQuantizer::quantize(&values, 4, format, 1).unwrap();
            assert_eq!(quantized.value_count(), values.len());
            assert_eq!(quantized.group_size(), 4);
            assert_eq!(quantized.format(), format);
            assert_eq!(quantized.outlier_limit(), 1);
            assert_eq!(quantized.group_count(), 3);
            let restored = GroupWiseQuantizer::dequantize(&quantized);
            assert_eq!(restored.len(), values.len());
            for group in 0..quantized.group_count() {
                let start = group * 4;
                let end = values.len().min(start + 4);
                let scale = quantized.scales()[group];
                let outlier_indices = quantized.outlier_indices();
                let outlier_values = quantized.outlier_values();
                for entry in 0..quantized.outlier_counts()[group] {
                    assert_eq!(
                        outlier_values[start + entry],
                        restored[outlier_indices[start + entry]]
                    );
                }
                if format == GroupWiseQuantizer::Format::Nf4 {
                    let mut maximum = 0.0f32;
                    for &value in &values[start..end] {
                        maximum = maximum.max(value.abs());
                    }
                    for index in start..end {
                        if (0..quantized.outlier_counts()[group])
                            .any(|entry| outlier_indices[start + entry] == index)
                        {
                            continue;
                        }
                        assert!((values[index] - restored[index]).abs() <= maximum * 0.35 + 1.0e-5);
                    }
                } else {
                    for index in start..end {
                        if (0..quantized.outlier_counts()[group])
                            .any(|entry| outlier_indices[start + entry] == index)
                        {
                            continue;
                        }
                        assert!((values[index] - restored[index]).abs() <= scale * 0.5 + 1.0e-5);
                    }
                }
            }
        }
        let empty =
            GroupWiseQuantizer::quantize(&[], 4, GroupWiseQuantizer::Format::Int4, 1).unwrap();
        assert_eq!(empty.group_count(), 0);
        assert!(GroupWiseQuantizer::dequantize(&empty).is_empty());
        let all_outliers =
            GroupWiseQuantizer::quantize(&[1.0f32, -5.0], 2, GroupWiseQuantizer::Format::Int4, 5)
                .unwrap();
        assert_eq!(all_outliers.outlier_counts()[0], 2);
        assert_eq!(
            GroupWiseQuantizer::dequantize(&all_outliers),
            vec![1.0f32, -5.0]
        );
        let quantized =
            GroupWiseQuantizer::quantize(&[1.0f32, 9.0], 2, GroupWiseQuantizer::Format::Int4, 1)
                .unwrap();
        let mut scales = quantized.scales();
        let original_scale = quantized.scales()[0];
        scales[0] = 99.0;
        assert_eq!(quantized.scales()[0], original_scale);
        let mut codes = quantized.codes();
        let original_code = quantized.codes()[0];
        codes[0] = 42;
        assert_eq!(quantized.codes()[0], original_code);
        assert!(
            GroupWiseQuantizer::quantize(&[1.0f32], 0, GroupWiseQuantizer::Format::Int4, 0)
                .is_err()
        );
        assert!(
            GroupWiseQuantizer::quantize(&[1.0f32], 2, GroupWiseQuantizer::Format::Int4, -1)
                .is_err()
        );
    }

    #[test]
    fn johnson_lindenstrauss_sketch_determinism() {
        let vector: Vec<f64> = (0..128)
            .map(|index| (index as f64 * 0.37).sin() + (index % 5) as f64 * 0.1)
            .collect();
        let first = JohnsonLindenstraussSketch::sketch_with_seed(&vector, 64, 2, 12345).unwrap();
        let second = JohnsonLindenstraussSketch::sketch_with_seed(&vector, 64, 2, 12345).unwrap();
        let different =
            JohnsonLindenstraussSketch::sketch_with_seed(&vector, 64, 2, 54321).unwrap();
        assert_eq!(first, second);
        assert_ne!(first, different);
        assert_eq!(first.len(), 64);
        let original_norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
        let sketch_norm = first.iter().map(|value| value * value).sum::<f64>().sqrt();
        let ratio = sketch_norm / original_norm;
        assert!(ratio > 0.5 && ratio < 2.0, "ratio: {ratio}");
        assert_eq!(
            JohnsonLindenstraussSketch::sketch(&vector, 32)
                .unwrap()
                .len(),
            32
        );
        let floats: Vec<f32> = vector.iter().map(|&value| value as f32).collect();
        let float_sketch =
            JohnsonLindenstraussSketch::sketch_f32_with_seed(&floats, 16, 3, 7).unwrap();
        assert_eq!(float_sketch.len(), 16);
        assert_eq!(
            float_sketch,
            JohnsonLindenstraussSketch::sketch_f32_with_seed(&floats, 16, 3, 7).unwrap()
        );
        assert!(JohnsonLindenstraussSketch::sketch(&vector, 0).is_err());
        assert!(JohnsonLindenstraussSketch::sketch_with_nonzeros(&vector, 8, 0).is_err());
    }

    #[test]
    fn orthogonal_block_float_codec_error_bound() {
        let values: Vec<f32> = (0..100)
            .map(|index| {
                ((index as f64 * 0.21).sin() * 7.0 + (index as f64 * 0.07).cos() * 2.0) as f32
            })
            .collect();
        let epsilon = 0.05;
        for block_size in [1, 4, 8, 16, 32] {
            let hint = OrthogonalBlockFloatCodec::Hint::new(block_size, epsilon).unwrap();
            let result = OrthogonalBlockFloatCodec::compress(&values, &hint).unwrap();
            assert_eq!(result.value_count(), values.len());
            assert_eq!(result.block_size(), block_size as usize);
            assert_eq!(result.max_absolute_error(), epsilon);
            assert_eq!(
                result.block_count(),
                (values.len() + block_size as usize - 1) / block_size as usize
            );
            assert_eq!(result.step_size(), hint.step_size());
            let restored = OrthogonalBlockFloatCodec::decompress(&result);
            assert_eq!(restored.len(), values.len());
            let mut max_error = 0.0f64;
            for (index, &value) in values.iter().enumerate() {
                max_error = max_error.max((value - restored[index]).abs() as f64);
            }
            assert!(
                max_error <= epsilon + 1.0e-4,
                "Error bound exceeded for block {block_size}: {max_error}"
            );
        }
        let hint = OrthogonalBlockFloatCodec::Hint::new(8, 0.1).unwrap();
        let empty = OrthogonalBlockFloatCodec::compress(&[], &hint).unwrap();
        assert!(OrthogonalBlockFloatCodec::decompress(&empty).is_empty());
        assert!(OrthogonalBlockFloatCodec::Hint::new(0, 0.1).is_err());
        assert!(OrthogonalBlockFloatCodec::Hint::new(4, 0.0).is_err());
        assert!(OrthogonalBlockFloatCodec::Hint::new(4, f64::NAN).is_err());
        assert!(OrthogonalBlockFloatCodec::Hint::new(4, f64::INFINITY).is_err());
        let result = OrthogonalBlockFloatCodec::compress(
            &[1.0f32, 2.0, 3.0],
            &OrthogonalBlockFloatCodec::Hint::new(4, 0.1).unwrap(),
        )
        .unwrap();
        let mut coefficients = result.coefficients();
        let first = result.coefficients()[0];
        coefficients[0] = 123456;
        assert_eq!(result.coefficients()[0], first);
        assert!(OrthogonalBlockFloatCodec::compress(&[f32::NAN], &hint).is_err());
    }

    #[test]
    fn tensor_train_contraction_and_roundtrip() {
        let first = TensorTrainPacking::Core::new(1, 2, 2, &[1.0, 2.0, 3.0, 4.0]).unwrap();
        let second = TensorTrainPacking::Core::new(2, 2, 1, &[5.0, 6.0, 7.0, 8.0]).unwrap();
        let cores = vec![first.clone(), second.clone()];
        assert_eq!(first.left_rank(), 1);
        assert_eq!(first.physical_size(), 2);
        assert_eq!(first.right_rank(), 2);
        assert_eq!(first.value(0, 1, 1).unwrap(), 4.0);
        assert_eq!(
            TensorTrainPacking::contract(&cores).unwrap(),
            vec![19.0, 22.0, 43.0, 50.0]
        );
        assert_eq!(
            TensorTrainPacking::contract_at(&cores, &[0, 0]).unwrap(),
            19.0
        );
        assert_eq!(
            TensorTrainPacking::contract_at(&cores, &[0, 1]).unwrap(),
            22.0
        );
        assert_eq!(
            TensorTrainPacking::contract_at(&cores, &[1, 0]).unwrap(),
            43.0
        );
        assert_eq!(
            TensorTrainPacking::contract_at(&cores, &[1, 1]).unwrap(),
            50.0
        );
        let encoded = encode(|out| TensorTrainPacking::pack(out, &cores));
        let restored: Vec<TensorTrainPacking::Core> = decode(TensorTrainPacking::unpack, &encoded);
        assert_eq!(restored.len(), 2);
        assert_eq!(
            TensorTrainPacking::contract(&restored).unwrap(),
            vec![19.0, 22.0, 43.0, 50.0]
        );
        assert!(TensorTrainPacking::contract(&[]).unwrap().is_empty());
        let values = first.values();
        assert_eq!(values[0], 1.0);
        let first = TensorTrainPacking::Core::new(1, 2, 2, &[1.0, 2.0, 3.0, 4.0]).unwrap();
        let middle =
            TensorTrainPacking::Core::new(2, 2, 2, &[1.0, 0.0, 2.0, 0.0, 0.0, 3.0, 0.0, 4.0])
                .unwrap();
        let last = TensorTrainPacking::Core::new(2, 2, 1, &[1.0, 2.0, 3.0, 4.0]).unwrap();
        let cores = vec![first.clone(), middle, last];
        let dense = TensorTrainPacking::contract(&cores).unwrap();
        assert_eq!(dense, vec![19.0, 26.0, 26.0, 36.0, 39.0, 54.0, 54.0, 76.0]);
        for x in 0..2i32 {
            for y in 0..2i32 {
                for z in 0..2i32 {
                    assert_eq!(
                        dense[(x * 4 + y * 2 + z) as usize],
                        TensorTrainPacking::contract_at(&cores, &[x, y, z]).unwrap()
                    );
                }
            }
        }
        assert!(TensorTrainPacking::Core::new(0, 2, 1, &[]).is_err());
        assert!(first.value(-1, 0, 0).is_err());
        assert!(TensorTrainPacking::contract_at(&cores, &[-1, 0, 0]).is_err());
    }

    #[test]
    fn kv_cache_delta_and_outliers() {
        let values = [1.0f32, 2.0, 1.1, 2.1, 50.0, 2.2, 1.2, 2.3];
        let hint = KvCacheDeltaCodec::Hint::new(2, 1).unwrap();
        let result = KvCacheDeltaCodec::encode(&values, &hint).unwrap();
        assert_eq!(result.sequence_length(), 4);
        assert_eq!(result.channels(), 2);
        assert_eq!(result.outlier_limit(), hint.outlier_limit());
        let restored = KvCacheDeltaCodec::decode(&result);
        assert_eq!(restored[4], 50.0);
        assert_eq!(restored[0], 1.0);
        assert!((restored[2] - 1.1).abs() <= 0.5);
        assert!((restored[7] - 2.3).abs() <= 0.5);
        let empty =
            KvCacheDeltaCodec::encode(&[], &KvCacheDeltaCodec::Hint::new(2, 1).unwrap()).unwrap();
        assert_eq!(empty.sequence_length(), 0);
        assert!(KvCacheDeltaCodec::decode(&empty).is_empty());
        let mut scales = result.channel_scales();
        scales[0] = 99.0;
        assert_ne!(result.channel_scales()[0], 99.0);
        assert!(KvCacheDeltaCodec::Hint::new(0, 0).is_err());
        assert!(KvCacheDeltaCodec::Hint::new(2, -1).is_err());
        assert!(KvCacheDeltaCodec::encode(&[0.0f32; 3], &hint).is_err());
    }

    #[test]
    fn matryoshka_prefixes_and_progressive_layers() {
        let vector: Vec<f32> = (0..256)
            .map(|index| ((index as f64 * 0.11).sin() * 10.0) as f32)
            .collect();
        let dimensions = [64, 128, 256];
        let all = MatryoshkaVectorQuantizer::quantize(
            &vector,
            &dimensions,
            &ProgressiveHint::new(256).unwrap(),
        )
        .unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].len(), 64);
        assert_eq!(all[1].len(), 128);
        assert_eq!(all[2].len(), 256);
        let first_two = MatryoshkaVectorQuantizer::quantize(
            &vector,
            &dimensions,
            &ProgressiveHint::with_limits(256, Some(100), Some(1)).unwrap(),
        )
        .unwrap();
        assert_eq!(first_two.len(), 2);
        assert_eq!(first_two[1].len(), 128);
        let first_only = MatryoshkaVectorQuantizer::quantize(
            &vector,
            &dimensions,
            &ProgressiveHint::with_limits(256, None, Some(0)).unwrap(),
        )
        .unwrap();
        assert_eq!(first_only.len(), 1);
        assert_eq!(first_only[0].len(), 64);
        let none = MatryoshkaVectorQuantizer::quantize(
            &vector,
            &dimensions,
            &ProgressiveHint::with_limits(0, Some(0), Some(0)).unwrap(),
        )
        .unwrap();
        assert_eq!(none.len(), 1);
        assert!(MatryoshkaVectorQuantizer::quantize(
            &vector,
            &[],
            &ProgressiveHint::new(1).unwrap()
        )
        .is_err());
        assert!(MatryoshkaVectorQuantizer::quantize(
            &vector,
            &[64, 64],
            &ProgressiveHint::new(1).unwrap()
        )
        .is_err());
        assert!(MatryoshkaVectorQuantizer::quantize(
            &vector,
            &[300],
            &ProgressiveHint::new(1).unwrap()
        )
        .is_err());
    }

    #[test]
    fn top_k_sparse_delta_and_feedback_residual() {
        let gradient = [0.1f32, -7.0, 0.2, 3.0, -0.05];
        let result = TopKSparseDeltaCodec::encode(&gradient, 2).unwrap();
        assert_eq!(result.length(), gradient.len());
        assert_eq!(result.indices().len(), 2);
        assert_eq!(result.values().len(), 2);
        let dense = TopKSparseDeltaCodec::decode(&result);
        let residual = result.residual();
        assert_eq!(dense[1], -7.0);
        assert_eq!(dense[3], 3.0);
        for (index, &value) in gradient.iter().enumerate() {
            assert!((value - (dense[index] + residual[index])).abs() <= 1.0e-6);
        }
        let zeros = TopKSparseDeltaCodec::encode(&[0.0f32; 3], 2).unwrap();
        assert_eq!(TopKSparseDeltaCodec::decode(&zeros)[0], 0.0);
        assert_eq!(
            TopKSparseDeltaCodec::encode(&[0.0f32; 3], 0)
                .unwrap()
                .residual()[0],
            0.0
        );
        assert!(TopKSparseDeltaCodec::encode(&gradient, -1).is_err());
        assert!(TopKSparseDeltaCodec::encode(&gradient, 6).is_err());
    }
}
