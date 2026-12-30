//! Signal transforms: DCT, wavelets, FFT, Hadamard and MDCT.

pub mod discrete_cosine_transform;
pub mod discrete_wavelet_transform;
pub mod fast_fourier_transform;
pub mod hadamard_transform;
pub mod modified_discrete_cosine_transform;

pub use discrete_cosine_transform::DiscreteCosineTransform;
pub use discrete_wavelet_transform::DiscreteWaveletTransform;
pub use fast_fourier_transform::FastFourierTransform;
pub use hadamard_transform::HadamardTransform;
pub use modified_discrete_cosine_transform::ModifiedDiscreteCosineTransform;

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(expected: &[f64], actual: &[f64], tolerance: f64) {
        assert_eq!(expected.len(), actual.len());
        for (expected_value, actual_value) in expected.iter().zip(actual.iter()) {
            assert!(
                (expected_value - actual_value).abs() <= tolerance,
                "expected {expected_value}, got {actual_value}"
            );
        }
    }

    #[test]
    fn fft_roundtrip_and_impulse() {
        let mut real = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let mut imaginary = [0.0; 8];
        FastFourierTransform::forward(&mut real, &mut imaginary).unwrap();
        for index in 0..8 {
            assert!((real[index] - 1.0).abs() < 1e-9);
            assert!(imaginary[index].abs() < 1e-9);
        }
        FastFourierTransform::inverse(&mut real, &mut imaginary).unwrap();
        assert!((real[0] - 1.0).abs() < 1e-9);
        for index in 1..8 {
            assert!(real[index].abs() < 1e-9);
        }
        assert!(imaginary[0].abs() < 1e-9);

        let original = [0.25, -0.5, 1.0, 0.75, -0.25, 0.5, 0.0, -1.0];
        let mut samples_real = original;
        let mut samples_imaginary = [0.0; 8];
        FastFourierTransform::forward(&mut samples_real, &mut samples_imaginary).unwrap();
        FastFourierTransform::inverse(&mut samples_real, &mut samples_imaginary).unwrap();
        for index in 0..original.len() {
            assert!((original[index] - samples_real[index]).abs() < 1e-9);
            assert!(samples_imaginary[index].abs() < 1e-9);
        }
        assert!(FastFourierTransform::forward(&mut [0.0; 3], &mut [0.0; 3]).is_err());
        assert!(FastFourierTransform::forward(&mut [0.0; 4], &mut [0.0; 3]).is_err());
    }

    #[test]
    fn dct_one_and_two_dimensional() {
        let flat = [2.0, 2.0, 2.0, 2.0];
        let spectrum = DiscreteCosineTransform::forward(&flat);
        assert!((spectrum[0] - 4.0).abs() < 1e-9);
        for value in spectrum.iter().skip(1) {
            assert!(value.abs() < 1e-9);
        }
        let restored = DiscreteCosineTransform::inverse(&spectrum);
        assert_close(&flat, &restored, 1e-9);

        let signal: Vec<f64> = (0..16)
            .map(|index| (index as f64 * 0.3).sin() + 0.1 * index as f64)
            .collect();
        let transformed = DiscreteCosineTransform::forward(&signal);
        let reconstructed = DiscreteCosineTransform::inverse(&transformed);
        assert_close(&signal, &reconstructed, 1e-9);

        let block: Vec<f64> = (0..64).map(|index| (index % 17) as f64 - 8.0).collect();
        let coefficients = DiscreteCosineTransform::forward_2d(&block, 8).unwrap();
        let restored_block = DiscreteCosineTransform::inverse_2d(&coefficients, 8).unwrap();
        assert_close(&block, &restored_block, 1e-9);
        assert!(DiscreteCosineTransform::forward_2d(&block, 7).is_err());
        assert!(DiscreteCosineTransform::forward_2d(&block, 0).is_err());
    }

    #[test]
    fn hadamard_roundtrip() {
        let signal = [1.0, 2.0, 3.0, 4.0, -1.0, 0.5, 2.5, -3.0];
        let forward = HadamardTransform::forward(&signal).unwrap();
        let restored = HadamardTransform::inverse(&forward).unwrap();
        assert_close(&signal, &restored, 1e-9);
        assert!(HadamardTransform::forward(&[1.0, 2.0, 3.0]).is_err());
        assert!(HadamardTransform::forward(&[]).unwrap().is_empty());
    }

    #[test]
    fn wavelet_lifting_roundtrips_and_rejections() {
        let signals: [Vec<f64>; 4] = [
            vec![0.0; 2],
            vec![1.0, -2.0, 3.5, 0.25, -1.5, 4.0, 2.0, -0.75],
            (0..64)
                .map(|index| (index as f64 * 0.21).sin() + 0.1 * index as f64)
                .collect(),
            (0..18).map(|index| (index % 5) as f64 - 2.0).collect(),
        ];
        for signal in &signals {
            let restored = DiscreteWaveletTransform::haar_inverse(
                &DiscreteWaveletTransform::haar_forward(signal).unwrap(),
            )
            .unwrap();
            assert_close(signal, &restored, 1e-12);
            let restored = DiscreteWaveletTransform::lift53_inverse(
                &DiscreteWaveletTransform::lift53_forward(signal).unwrap(),
            )
            .unwrap();
            assert_close(signal, &restored, 1e-10);
            let restored = DiscreteWaveletTransform::lift97_inverse(
                &DiscreteWaveletTransform::lift97_forward(signal).unwrap(),
            )
            .unwrap();
            assert_close(signal, &restored, 1e-9);
        }
        assert!(DiscreteWaveletTransform::haar_forward(&[1.0, 2.0, 3.0]).is_err());
        assert!(DiscreteWaveletTransform::lift53_forward(&[1.0, 2.0, 3.0]).is_err());

        let ints = [1, -2, 3, 7, -5, 0, 12, -8];
        let restored = DiscreteWaveletTransform::haar_inverse_int(
            &DiscreteWaveletTransform::haar_forward_int(&ints).unwrap(),
        )
        .unwrap();
        assert_eq!(ints, restored.as_slice());
        let restored = DiscreteWaveletTransform::lift53_inverse_int(
            &DiscreteWaveletTransform::lift53_forward_int(&ints).unwrap(),
        )
        .unwrap();
        assert_eq!(ints, restored.as_slice());
        assert!(DiscreteWaveletTransform::haar_forward_int(&[1, 2, 3]).is_err());
    }

    #[test]
    fn mdct_overlap_add_and_fast_matches_direct() {
        let block = 16usize;
        let frame_length = block * 2;
        let signal_length = block * 6;
        let signal: Vec<f64> = (0..signal_length)
            .map(|index| (index as f64 * 0.17).sin() + 0.5 * (index as f64 * 0.071).cos())
            .collect();
        let window = ModifiedDiscreteCosineTransform::sine_window(frame_length as i32).unwrap();
        let mut reconstructed = vec![0.0; signal_length + frame_length];
        let mut start = 0;
        while start + frame_length <= signal_length {
            let frame: Vec<f64> = (0..frame_length)
                .map(|index| signal[start + index] * window[index])
                .collect();
            let spectrum = ModifiedDiscreteCosineTransform::forward(&frame).unwrap();
            let inverse = ModifiedDiscreteCosineTransform::inverse(&spectrum).unwrap();
            for index in 0..frame_length {
                reconstructed[start + index] += inverse[index] * window[index];
            }
            start += block;
        }
        for index in block * 2..signal_length - block * 2 {
            assert!((signal[index] - reconstructed[index]).abs() < 1e-9);
        }
        assert!(ModifiedDiscreteCosineTransform::forward(&[1.0, 2.0, 3.0]).is_err());
        assert_eq!(
            ModifiedDiscreteCosineTransform::forward(&[1.0, 2.0, 3.0, 4.0])
                .unwrap()
                .len(),
            2
        );

        let frame: Vec<f64> = (0..32)
            .map(|index| (index as f64 * 0.19).sin() + 0.3 * (index as f64 * 0.07).cos())
            .collect();
        let direct = ModifiedDiscreteCosineTransform::forward(&frame).unwrap();
        let fast = ModifiedDiscreteCosineTransform::forward_fast(&frame).unwrap();
        assert_close(&direct, &fast, 1e-8);
        let direct_inverse = ModifiedDiscreteCosineTransform::inverse(&direct).unwrap();
        let fast_inverse = ModifiedDiscreteCosineTransform::inverse_fast(&fast).unwrap();
        assert_close(&direct_inverse, &fast_inverse, 1e-8);

        let non_power_frame: Vec<f64> = (0..12).map(|index| index as f64).collect();
        let direct = ModifiedDiscreteCosineTransform::forward(&non_power_frame).unwrap();
        let fast = ModifiedDiscreteCosineTransform::forward_fast(&non_power_frame).unwrap();
        assert_close(&direct, &fast, 1e-9);
        assert!(ModifiedDiscreteCosineTransform::sine_window(0).is_err());
    }
}
