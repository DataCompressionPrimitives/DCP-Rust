use dcp::entities::specialized::*;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

#[test]
fn background_value_finder_works_and_validates() {
    let mut frame = vec![0u8; 100];
    frame[10] = 1;
    frame[20] = 2;
    frame[30] = 2;
    assert_eq!(
        BackgroundValueFinder::find_background_value(&frame).unwrap(),
        0
    );
    assert_eq!(BackgroundValueFinder::count_background(&frame, 0), 97);
    assert_eq!(
        BackgroundValueFinder::find_foreground_indices(&frame, 0),
        vec![10, 20, 30]
    );
    assert!(BackgroundValueFinder::find_background_value(&[]).is_err());
    let tied = [5u8, 5, 9, 9];
    assert_eq!(
        BackgroundValueFinder::find_background_value(&tied).unwrap(),
        5
    );
}

#[test]
fn color_format_convertor_roundtrips_and_grayscale() {
    let rgb = [
        255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 123, 45, 200,
    ];
    let ycbcr = ColorFormatConvertor::rgb_to_ycbcr(&rgb).unwrap();
    let round_tripped = ColorFormatConvertor::ycbcr_to_rgb(&ycbcr).unwrap();
    for index in 0..rgb.len() {
        assert!(
            (rgb[index] as i32 - round_tripped[index] as i32).abs() <= 3,
            "pixel channel {index}"
        );
    }
    let gray = ColorFormatConvertor::rgb_to_grayscale(&rgb).unwrap();
    assert_eq!(gray, vec![76, 150, 29, 255, 0, 86]);
    assert!(ColorFormatConvertor::rgb_to_ycbcr(&[1, 2]).is_err());
    assert!(ColorFormatConvertor::ycbcr_to_rgb(&[1, 2]).is_err());
    assert!(ColorFormatConvertor::rgb_to_grayscale(&[1, 2]).is_err());
}

#[test]
fn rolling_hash_and_content_defined_chunking() {
    let mut data = vec![0u8; 5000];
    let mut state: u64 = 11;
    for byte in data.iter_mut() {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *byte = (state >> 33) as u8;
    }
    let mut hash = RollingHash::new(4, 257).unwrap();
    for &value in &data[..4] {
        hash.append(value);
    }
    let initial = hash.value();
    let mut reference = RollingHash::new(4, 257).unwrap();
    for &value in &data[1..4] {
        reference.append(value);
    }
    reference.append(data[4]);
    hash.slide(data[0], data[4]);
    assert_eq!(reference.value(), hash.value());
    assert_ne!(initial, hash.value());
    hash.reset();
    assert_eq!(hash.value(), 0);
    assert_eq!(hash.window_size(), 4);
    assert!(RollingHash::new(0, 257).is_err());
    assert!(RollingHash::new(4, 1).is_err());

    let chunks = ContentDefinedChunker::chunk(&data, 64, 512, 128, 257).unwrap();
    assert!(chunks.len() > 5);
    let mut position = 0usize;
    for chunk in &chunks {
        assert_eq!(position, chunk.offset);
        assert!(chunk.length >= 64 && chunk.length <= 512);
        position += chunk.length;
    }
    assert_eq!(data.len(), position);
    let duplicate = ContentDefinedChunker::chunk(&data, 64, 512, 128, 257).unwrap();
    assert_eq!(chunks, duplicate);
    assert!(ContentDefinedChunker::chunk(&data, 0, 512, 128, 257).is_err());
    assert!(ContentDefinedChunker::chunk(&data, 64, 32, 128, 257).is_err());
    assert!(ContentDefinedChunker::chunk(&data, 64, 512, 100, 257).is_err());
    assert!(ContentDefinedChunker::chunk(&[1u8, 2, 3], 1, 2, 1, 1).is_err());
    assert!(ContentDefinedChunker::chunk(&[], 64, 512, 128, 1)
        .unwrap()
        .is_empty());
}

#[test]
fn quadtree_intra_prediction_and_loop_filter() {
    let mut frame = vec![0i32; 64];
    for y in 0..8 {
        for x in 0..8 {
            frame[(y * 8 + x) as usize] = x * 20 + y * 5;
        }
    }
    let prediction =
        IntraPredictor::predict(&frame, 8, 8, 4, 4, 4, IntraPredictor::PLANAR, 128).unwrap();
    assert_eq!(prediction.len(), 16);
    assert_eq!(prediction[0], 87);
    let dc = IntraPredictor::predict(&frame, 8, 8, 0, 0, 4, IntraPredictor::DC, 77).unwrap();
    assert!(dc.iter().all(|&value| value == 77));
    let vertical =
        IntraPredictor::predict(&frame, 8, 8, 0, 0, 4, IntraPredictor::VERTICAL, 55).unwrap();
    assert!(vertical.iter().all(|&value| value == 55));
    let horizontal =
        IntraPredictor::predict(&frame, 8, 8, 0, 0, 4, IntraPredictor::HORIZONTAL, 33).unwrap();
    assert!(horizontal.iter().all(|&value| value == 33));
    assert!(IntraPredictor::predict(&frame, 8, 8, 4, 4, 4, 9, 0).is_err());
    assert!(IntraPredictor::predict(&frame, 8, 8, 7, 0, 4, 0, 0).is_err());
    assert!(IntraPredictor::predict(&frame[..10], 8, 8, 0, 0, 4, 0, 0).is_err());

    let original = frame.clone();
    let mut filtered = frame.clone();
    LoopFilter::deblock(&mut filtered, 8, 8, 4, 100).unwrap();
    assert!(filtered[0] != original[0] || filtered[4] != original[4]);
    let mut unchanged = original.clone();
    LoopFilter::deblock(&mut unchanged, 8, 8, 4, 0).unwrap();
    assert_eq!(unchanged, original);
    let mut small = vec![0, 4];
    LoopFilter::deblock(&mut small, 2, 1, 1, 100).unwrap();
    assert_eq!(small, vec![1, 3]);
    assert!(LoopFilter::deblock(&mut unchanged, 8, 8, 0, 10).is_err());
    assert!(LoopFilter::deblock(&mut unchanged, 7, 7, 4, 10).is_err());

    let blocks = Quadtree::partition(16, 16, 4, 16, |_| true).unwrap();
    assert_eq!(blocks.len(), 16);
    assert_eq!(blocks[0].size, 4);
    let blocks = Quadtree::partition(16, 16, 4, 16, |_| false).unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].size, 16);
    let selected =
        Quadtree::partition(16, 16, 4, 16, |block| block.x == 0 && block.y == 0).unwrap();
    assert!(selected.len() > 1);
    assert!(Quadtree::partition(16, 16, 3, 16, |_| false).is_err());
    assert!(Quadtree::partition(15, 16, 4, 16, |_| false).is_err());
}

#[test]
fn perceptual_weights_roundtrip_and_validation() {
    let weights = PerceptualWeights::linear(4, 1.0, 4.0).unwrap();
    assert_eq!(weights.size(), 4);
    assert!((weights.weight(0).unwrap() - 1.0).abs() < 1e-9);
    assert!((weights.weight(3).unwrap() - 4.0).abs() < 1e-9);
    let coefficients = [10.0, 5.0, -2.0, 1.0];
    let weighted = weights.apply(&coefficients).unwrap();
    let restored = weights.inverse(&weighted).unwrap();
    for index in 0..coefficients.len() {
        assert!((coefficients[index] - restored[index]).abs() < 1e-9);
    }
    assert!(
        weights.masking_threshold(3, 8.0).unwrap() < weights.masking_threshold(0, 8.0).unwrap()
    );
    assert!(PerceptualWeights::new(&[1.0, 0.0]).is_err());
    assert!(PerceptualWeights::new(&[]).is_err());
    assert!(PerceptualWeights::new(&[f64::NAN]).is_err());
    assert!(PerceptualWeights::new(&[f64::INFINITY]).is_err());
    assert!(PerceptualWeights::linear(0, 1.0, 2.0).is_err());
    assert!(PerceptualWeights::linear(4, f64::NAN, 2.0).is_err());
    assert!(weights.weight(-1).is_err());
    assert!(weights.weight(4).is_err());
    assert!(weights.apply(&[1.0]).is_err());
    assert!(weights.inverse(&[1.0]).is_err());
}

#[test]
fn keyframe_decimator_selects_and_reconstructs() {
    let times = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    let linear = vec![
        vec![0.0],
        vec![1.0],
        vec![2.0],
        vec![3.0],
        vec![4.0],
        vec![5.0],
    ];
    let linear_keys = KeyframeDecimator::select_keyframes(&times, &linear, 0.0).unwrap();
    assert_eq!(linear_keys, vec![0, 5]);
    let linear_restored = KeyframeDecimator::reconstruct(&times, &linear, &linear_keys).unwrap();
    for index in 0..times.len() {
        assert!((linear[index][0] - linear_restored[index][0]).abs() < 1e-12);
    }

    let curved = vec![
        vec![0.0, 0.0],
        vec![1.0, 1.0],
        vec![2.0, 2.0],
        vec![3.0, 10.0],
        vec![4.0, 4.0],
        vec![5.0, 5.0],
    ];
    let curved_keys = KeyframeDecimator::select_keyframes(&times, &curved, 0.5).unwrap();
    assert!(curved_keys.len() >= 2);
    assert_eq!(curved_keys[0], 0);
    assert_eq!(*curved_keys.last().unwrap(), 5);
    let restored = KeyframeDecimator::reconstruct(&times, &curved, &curved_keys).unwrap();
    for index in 0..times.len() {
        let mut squared = 0.0;
        for dimension in 0..2 {
            let error = curved[index][dimension] - restored[index][dimension];
            squared += error * error;
        }
        assert!(squared.sqrt() <= 0.5 + 1e-9);
    }
    assert!(KeyframeDecimator::select_keyframes(&[], &[], 0.1)
        .unwrap()
        .is_empty());
    let single = KeyframeDecimator::select_keyframes(&[0.0], &[vec![1.0, 2.0]], 0.1).unwrap();
    assert_eq!(single, vec![0]);
    assert_eq!(
        KeyframeDecimator::reconstruct(&[0.0], &[vec![1.0, 2.0]], &single).unwrap(),
        vec![vec![1.0, 2.0]]
    );

    assert!(KeyframeDecimator::select_keyframes(&[], &[vec![1.0]], 0.1).is_err());
    assert!(KeyframeDecimator::select_keyframes(&[0.0, 1.0], &[vec![1.0]], 0.1).is_err());
    assert!(
        KeyframeDecimator::select_keyframes(&[0.0, 1.0], &[vec![1.0], vec![2.0]], -0.1).is_err()
    );
    assert!(
        KeyframeDecimator::select_keyframes(&[0.0, 1.0], &[vec![1.0], vec![2.0]], f64::NAN)
            .is_err()
    );
    assert!(
        KeyframeDecimator::select_keyframes(&[1.0, 0.0], &[vec![1.0], vec![2.0]], 0.1).is_err()
    );
    assert!(
        KeyframeDecimator::select_keyframes(&[0.0, 1.0], &[vec![1.0, 2.0], vec![3.0]], 0.1)
            .is_err()
    );
    assert!(KeyframeDecimator::reconstruct(&[0.0, 1.0], &[vec![1.0], vec![2.0]], &[]).is_err());
    assert!(KeyframeDecimator::reconstruct(&[0.0, 1.0], &[vec![1.0], vec![2.0]], &[0, 2]).is_err());
    assert!(KeyframeDecimator::reconstruct(&[0.0, 1.0], &[vec![1.0], vec![2.0]], &[1, 0]).is_err());
    assert!(KeyframeDecimator::reconstruct(&[], &[], &[])
        .unwrap()
        .is_empty());
}

#[test]
fn predictive_filter_paeth_and_roundtrip() {
    assert_eq!(
        PredictiveFilter::predict(PredictiveFilter::NONE, 1, 2, 3).unwrap(),
        0
    );
    assert_eq!(
        PredictiveFilter::predict(PredictiveFilter::SUB, 1, 2, 3).unwrap(),
        1
    );
    assert_eq!(
        PredictiveFilter::predict(PredictiveFilter::UP, 1, 2, 3).unwrap(),
        2
    );
    assert_eq!(
        PredictiveFilter::predict(PredictiveFilter::AVERAGE, 10, 20, 0).unwrap(),
        15
    );
    assert_eq!(
        PredictiveFilter::predict(PredictiveFilter::AVERAGE, -2, 0, 0).unwrap(),
        i32::MAX
    );
    assert_eq!(PredictiveFilter::paeth(10, 20, 15), 15);
    assert_eq!(PredictiveFilter::paeth(15, 20, 20), 15);
    assert_eq!(PredictiveFilter::paeth(10, 30, 5), 30);
    assert!(PredictiveFilter::predict(9, 0, 0, 0).is_err());

    for filter in [
        PredictiveFilter::NONE,
        PredictiveFilter::SUB,
        PredictiveFilter::UP,
        PredictiveFilter::AVERAGE,
        PredictiveFilter::PAETH,
    ] {
        for value in [0, 1, 37, 128, 255] {
            let left = 21;
            let up = 200;
            let up_left = 17;
            let encoded = PredictiveFilter::encode(filter, value, left, up, up_left).unwrap();
            assert!((0..=255).contains(&encoded));
            let decoded = PredictiveFilter::decode(filter, encoded, left, up, up_left).unwrap();
            assert_eq!(decoded, value);
        }
    }
}

#[test]
fn event_camera_quadtree_groups_and_roundtrips() {
    let events = [
        EventCameraQuadtree::Event::new(7, 7, 100, true),
        EventCameraQuadtree::Event::new(1, 2, 50, false),
        EventCameraQuadtree::Event::new(2, 3, 75, true),
        EventCameraQuadtree::Event::new(7, 6, 40, false),
    ];
    let result = EventCameraQuadtree::encode(&events, 8, 8, 2, 4).unwrap();
    assert_eq!(result.width(), 8);
    assert_eq!(result.height(), 8);
    assert_eq!(result.minimum_block_size(), 2);
    assert_eq!(result.maximum_block_size(), 4);
    assert_eq!(result.event_count(), events.len());
    assert!(result.block_count() > 0);
    let decoded = EventCameraQuadtree::decode(&result);
    assert_eq!(decoded.len(), events.len());
    for event in &events {
        assert!(decoded.contains(event));
    }
    let mut read = 0usize;
    for block in 0..result.block_count() {
        let count = result.block_event_counts()[block];
        let mut timestamp = 0i64;
        for _ in 0..count {
            timestamp += result.timestamp_deltas()[read];
            assert_eq!(timestamp, decoded[read].timestamp);
            read += 1;
        }
    }
    let empty = EventCameraQuadtree::encode(&[], 8, 8, 2, 4).unwrap();
    assert_eq!(empty.event_count(), 0);
    assert!(EventCameraQuadtree::decode(&empty).is_empty());
    let mut block_x = empty.block_x();
    if !block_x.is_empty() {
        let original = empty.block_x()[0];
        block_x[0] = 99;
        assert_eq!(original, empty.block_x()[0]);
    }
    assert!(EventCameraQuadtree::encode(
        &[EventCameraQuadtree::Event::new(9, 0, 1, true)],
        8,
        8,
        2,
        4
    )
    .is_err());
    assert!(EventCameraQuadtree::encode(&[], 8, 8, 3, 6).is_err());
}

#[test]
fn motion_predictor_finds_translation_and_reconstructs() {
    let (width, height) = (8i32, 8i32);
    let mut previous = vec![0u8; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            previous[(y * width + x) as usize] = ((x * 17 + y * 31 + x * y * 7) & 0xFF) as u8;
        }
    }
    let mut current = vec![0u8; (width * height) as usize];
    for y in 0..height {
        for x in 2..width {
            current[(y * width + x) as usize] = previous[(y * width + x - 2) as usize];
        }
    }
    let translation =
        MotionPredictor::find_best_translation(&previous, &current, width, height, 2).unwrap();
    assert_eq!(translation, vec![2, 0]);
    let prediction = MotionPredictor::predict(&previous, width, height, 2, 0).unwrap();
    assert_eq!(prediction, current);
    let residual = MotionPredictor::residual(&previous, &current, width, height, 1, -1).unwrap();
    let reconstructed =
        MotionPredictor::reconstruct(&previous, &residual, width, height, 1, -1).unwrap();
    assert_eq!(reconstructed, current);
    assert!(MotionPredictor::find_best_translation(&previous, &current, 8, 8, -1).is_err());
    assert!(MotionPredictor::predict(&previous[..10], 8, 8, 0, 0).is_err());
    assert!(MotionPredictor::residual(&previous, &current[..10], 8, 8, 0, 0).is_err());
}

#[test]
fn shape_binner_histogram_and_validation() {
    let values = [0, 5, 9, 10, 15, 20, -5, 25];
    assert_eq!(
        ShapeBinner::bin(&values, 0, 20, 4).unwrap(),
        vec![3, 2, 1, 2]
    );
    assert!(ShapeBinner::bin(&values, 10, 0, 4).is_err());
    assert!(ShapeBinner::bin(&values, 0, 20, 0).is_err());
}

#[test]
fn symplectic_integrator_energy_and_momentum() {
    struct Harmonic;
    impl SymplecticIntegrator::Acceleration for Harmonic {
        fn accelerate(&self, _step: i32, dimension: usize, positions: &[f64]) -> f64 {
            -positions[dimension]
        }
    }
    struct Free;
    impl SymplecticIntegrator::Acceleration for Free {
        fn accelerate(&self, _step: i32, _dimension: usize, _positions: &[f64]) -> f64 {
            0.0
        }
    }
    let orbit =
        SymplecticIntegrator::simulate(&[1.0, 0.0], &[0.0, 1.0], 2000, 0.01, &Harmonic).unwrap();
    let initial_energy = orbit.initial_energy();
    let final_energy = orbit.final_energy();
    assert!(initial_energy > 0.0);
    assert!((final_energy - initial_energy).abs() / initial_energy < 0.05);
    assert_eq!(orbit.positions().len(), 2);
    assert_eq!(orbit.velocities().len(), 2);
    let inertial =
        SymplecticIntegrator::simulate(&[0.0, 0.0], &[1.0, 2.0], 100, 0.1, &Free).unwrap();
    assert!((inertial.initial_momentum() - inertial.final_momentum()).abs() < 1e-12);
    let closure = SymplecticIntegrator::simulate(
        &[1.0, 0.0],
        &[0.0, 1.0],
        10,
        0.01,
        &(|_step: i32, dimension: usize, positions: &[f64]| -positions[dimension]),
    )
    .unwrap();
    assert_eq!(closure.positions().len(), 2);
    assert!(SymplecticIntegrator::simulate(&[0.0], &[0.0, 0.0], 1, 0.1, &Free).is_err());
    assert!(SymplecticIntegrator::simulate(&[0.0], &[0.0], -1, 0.1, &Free).is_err());
    assert!(SymplecticIntegrator::simulate(&[0.0], &[0.0], 1, 0.0, &Free).is_err());
    assert!(SymplecticIntegrator::simulate(&[0.0], &[0.0], 1, f64::INFINITY, &Free).is_err());
}

#[test]
fn time_series_codec_delta_and_xor_streams() {
    let values = [1000i64, 1100, 1210, 1330, 1450, 1700, 1800, 1800, 1950];
    let delta_of_delta = TimeSeriesCodec::delta_of_delta(&values);
    assert_eq!(
        TimeSeriesCodec::inverse_delta_of_delta(&delta_of_delta),
        values
    );
    assert!(TimeSeriesCodec::delta_of_delta(&[]).is_empty());
    assert!(TimeSeriesCodec::inverse_delta_of_delta(&[]).is_empty());
    assert_eq!(TimeSeriesCodec::delta_of_delta(&[7]), vec![7]);
    assert_eq!(TimeSeriesCodec::inverse_delta_of_delta(&[7]), vec![7]);
    assert_eq!(
        TimeSeriesCodec::delta_of_delta(&[i64::MAX, i64::MIN]),
        vec![i64::MAX, 1]
    );
    let mut output = ByteArrayBitOutputStream::new();
    TimeSeriesCodec::write_delta_of_delta(&mut output, &values).unwrap();
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert_eq!(
        TimeSeriesCodec::read_delta_of_delta(&mut input).unwrap(),
        values
    );

    let doubles = [
        0.0,
        -0.0,
        1.5,
        1.5,
        std::f64::consts::PI,
        -std::f64::consts::E,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        42.0,
        42.0,
    ];
    let mut output = ByteArrayBitOutputStream::new();
    TimeSeriesCodec::write_xor_doubles(&mut output, &doubles).unwrap();
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = TimeSeriesCodec::read_xor_doubles(&mut input).unwrap();
    assert_eq!(decoded.len(), doubles.len());
    for index in 0..doubles.len() {
        assert_eq!(doubles[index].to_bits(), decoded[index].to_bits());
    }
    let mut empty_output = ByteArrayBitOutputStream::new();
    TimeSeriesCodec::write_xor_doubles(&mut empty_output, &[]).unwrap();
    let empty_bytes = empty_output.into_bytes().unwrap();
    let mut empty_input = ByteArrayBitInputStream::new(&empty_bytes);
    assert!(TimeSeriesCodec::read_xor_doubles(&mut empty_input)
        .unwrap()
        .is_empty());
}

#[test]
fn wave_generator_waveforms_and_validation() {
    let sine = WaveGenerator::generate_sine(8, 1.0, 8.0, 1.0).unwrap();
    assert_eq!(sine.len(), 8);
    for index in 0..8 {
        assert!(
            (sine[index] - (2.0 * std::f64::consts::PI * index as f64 / 8.0).sin()).abs() < 1e-9
        );
    }
    let square = WaveGenerator::generate_square(8, 1.0, 8.0, 1.0).unwrap();
    assert_eq!(square[0], 1.0);
    assert_eq!(square[3], 1.0);
    assert_eq!(square[4], -1.0);
    let triangle = WaveGenerator::generate_triangle(8, 1.0, 8.0, 1.0).unwrap();
    assert!((triangle[0] + 1.0).abs() < 1e-9);
    assert!(triangle[2].abs() < 1e-9);
    assert!((triangle[4] - 1.0).abs() < 1e-9);
    assert!(WaveGenerator::generate_sine(-1, 1.0, 8.0, 1.0).is_err());
    assert!(WaveGenerator::generate_sine(8, 1.0, 0.0, 1.0).is_err());
    assert!(WaveGenerator::generate_sine(8, 1.0, f64::INFINITY, 1.0).is_err());
    assert!(WaveGenerator::generate_sine(8, f64::NAN, 8.0, 1.0).is_err());
    assert!(WaveGenerator::generate_square(8, f64::INFINITY, 8.0, 1.0).is_err());
    assert!(
        WaveGenerator::generate_triangle(8, 1.0, 8.0, 1.0)
            .unwrap()
            .len()
            == 8
    );
}

#[test]
fn xor_rollback_delta_roundtrips_and_validates() {
    let base = [1u8, 2, 3, 200, 255, 0];
    let current = [1u8, 4, 3, 100, 0, 9];
    let delta = XorRollbackDelta::delta(&base, &current).unwrap();
    let applied = XorRollbackDelta::apply(&base, &delta).unwrap();
    assert_eq!(applied, current);
    let restored = XorRollbackDelta::apply(&current, &delta).unwrap();
    assert_eq!(restored, base);
    assert!(XorRollbackDelta::delta(&base, &current[..3]).is_err());
    assert!(XorRollbackDelta::apply(&base[..3], &delta).is_err());
}
