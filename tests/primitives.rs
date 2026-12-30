use num_bigint::BigInt;

use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::primitives::*;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};

fn roundtrip<T>(template: &T, value: &T)
where
    T: BitStreamSerializable + PartialEq + std::fmt::Debug,
{
    let mut output = ByteArrayBitOutputStream::new();
    value.write_to(&mut output).unwrap();
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let decoded = template.read_from(&mut input).unwrap();
    assert_eq!(&decoded, value);
}

fn bit_string<T: BitStreamSerializable>(value: &T) -> String {
    let mut output = ByteArrayBitOutputStream::new();
    value.write_to(&mut output).unwrap();
    let bit_count = output.metrics().bits_written() as usize;
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    let mut result = String::with_capacity(bit_count);
    for _ in 0..bit_count {
        result.push(if input.read_bit().unwrap().value() {
            '1'
        } else {
            '0'
        });
    }
    result
}

#[test]
fn boolean_roundtrips() {
    for value in [false, true] {
        let boolean = Boolean::new(value);
        roundtrip(&Boolean::default(), &boolean);
        assert_eq!(bit_string(&boolean), if value { "1" } else { "0" });
    }
}

#[test]
fn unsigned_and_signed_integers_roundtrip() {
    for width in 1..=63 {
        let max_value: i64 = if width == 63 {
            i64::MAX
        } else {
            (1i64 << width) - 1
        };
        for value in [0i64, 1.min(max_value), 12345.min(max_value), max_value] {
            let unsigned = UnsignedInteger::new(value, width).unwrap();
            roundtrip(&UnsignedInteger::with_size(width).unwrap(), &unsigned);
            assert_eq!(unsigned.value(), value);
        }
    }
    for width in 2..=32 {
        for value in [
            0i64,
            1,
            -1,
            7,
            -7,
            (1i64 << (width - 1)) - 1,
            -(1i64 << (width - 1)) + 1,
        ] {
            let Ok(signed) = Integer::new(value, width) else {
                continue;
            };
            roundtrip(&Integer::with_size(width).unwrap(), &signed);
            assert_eq!(signed.value(), value);
        }
    }
    assert!(UnsignedInteger::new(-1, 4).is_err());
    assert!(UnsignedInteger::new(16, 4).is_err());
    assert!(Integer::new(8, 4).is_err());
}

#[test]
fn var_unsigned_integer_roundtrips() {
    let value = UnsignedInteger::new(0xABC, 12).unwrap();
    let var = VarUnsignedInteger::new(value, 8).unwrap();
    roundtrip(
        &VarUnsignedInteger::new(UnsignedInteger::with_size(12).unwrap(), 8).unwrap(),
        &var,
    );
    assert_eq!(var.size_in_bits(), 12);
    assert!(VarUnsignedInteger::new(UnsignedInteger::with_size(8).unwrap(), 4).is_err());
    assert!(VarUnsignedInteger::new(UnsignedInteger::with_size(8).unwrap(), 8).is_err());
}

#[test]
fn base128_varints_match_protobuf_vectors() {
    let mut output = ByteArrayBitOutputStream::new();
    Base128Varint::write_unsigned(&mut output, 300).unwrap();
    assert_eq!(output.into_bytes().unwrap(), vec![0xAC, 0x02]);
    let bytes = [0xAC, 0x02];
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert_eq!(Base128Varint::read_unsigned(&mut input).unwrap(), 300);

    let mut output = ByteArrayBitOutputStream::new();
    Base128Varint::of_signed(-1).write_to(&mut output).unwrap();
    let bytes = output.into_bytes().unwrap();
    assert_eq!(bytes, vec![0x01]);
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert_eq!(
        Base128Varint::of_signed(0)
            .read_from(&mut input)
            .unwrap()
            .value(),
        -1
    );
}

#[test]
fn unary_and_golomb_family_encodings_and_roundtrips() {
    assert_eq!(bit_string(&UnaryInteger::new(3).unwrap()), "1110");
    for value in [0i64, 1, 2, 3, 4, 5, 7, 8, 13, 31, 100] {
        let unary = UnaryInteger::new(value).unwrap();
        roundtrip(&UnaryInteger::default(), &unary);
    }

    let golomb = GolombInteger::new(4, 3).unwrap();
    assert_eq!(bit_string(&golomb), "1010");
    for parameter in [1i64, 2, 3, 4, 7, 16] {
        for value in [0i64, 1, 2, 3, 4, 5, 8, 13, 31, 100] {
            let item = GolombInteger::new(value, parameter).unwrap();
            roundtrip(&GolombInteger::new(0, parameter).unwrap(), &item);
            assert_eq!(
                item.get_size_in_bits().unwrap() as usize,
                bit_string(&item).len()
            );
        }
    }

    for parameter in 0..=8usize {
        for value in [0i64, 1, 2, 3, 4, 7, 8, 15, 31, 100] {
            let ex = ExponentialGolombInteger::new(value, parameter).unwrap();
            roundtrip(&ExponentialGolombInteger::new(0, parameter).unwrap(), &ex);
            let gamma = GammaGolombInteger::new(value, (parameter as i64).max(1)).unwrap();
            let p = (parameter as i64).max(1);
            roundtrip(&GammaGolombInteger::new(0, p).unwrap(), &gamma);
            let rice = RiceInteger::new(value, parameter).unwrap();
            roundtrip(&RiceInteger::new(0, parameter).unwrap(), &rice);
            let adaptive = AdaptiveRiceInteger::new(value, parameter).unwrap();
            roundtrip(
                &AdaptiveRiceInteger::with_parameter(parameter).unwrap(),
                &adaptive,
            );
        }
    }
    assert!(ExponentialGolombInteger::new(5, 64).is_err());
}

#[test]
fn elias_fibonacci_and_boldi_vigna_roundtrip() {
    assert_eq!(bit_string(&EliasGammaInteger::new(0).unwrap()), "1");
    assert_eq!(bit_string(&EliasGammaInteger::new(1).unwrap()), "010");
    assert_eq!(bit_string(&EliasGammaInteger::new(2).unwrap()), "011");
    assert_eq!(bit_string(&EliasGammaInteger::new(3).unwrap()), "00100");
    assert_eq!(bit_string(&EliasGammaInteger::new(4).unwrap()), "00101");
    assert_eq!(bit_string(&FibonacciInteger::new(0).unwrap()), "11");
    assert_eq!(bit_string(&FibonacciInteger::new(1).unwrap()), "011");

    let values = [
        0i64,
        1,
        2,
        3,
        4,
        5,
        7,
        8,
        13,
        21,
        34,
        100,
        1000,
        i64::MAX / 2,
    ];
    for value in values {
        let gamma = EliasGammaInteger::new(value).unwrap();
        roundtrip(&EliasGammaInteger::default(), &gamma);
        assert_eq!(
            gamma.get_size_in_bits().unwrap() as usize,
            bit_string(&gamma).len()
        );

        let delta = EliasDeltaInteger::new(value).unwrap();
        roundtrip(&EliasDeltaInteger::default(), &delta);
        assert_eq!(
            delta.get_size_in_bits().unwrap() as usize,
            bit_string(&delta).len()
        );

        let omega = EliasOmegaInteger::new(value).unwrap();
        roundtrip(&EliasOmegaInteger::default(), &omega);
        assert_eq!(
            omega.get_size_in_bits().unwrap() as usize,
            bit_string(&omega).len()
        );

        let fib = FibonacciInteger::new(value).unwrap();
        roundtrip(&FibonacciInteger::default(), &fib);
        assert_eq!(
            fib.get_size_in_bits().unwrap() as usize,
            bit_string(&fib).len()
        );

        for parameter in 1..=5 {
            let bv = BoldiVignaInteger::new(value, parameter).unwrap();
            roundtrip(&BoldiVignaInteger::new(0, parameter).unwrap(), &bv);
            assert_eq!(
                bv.get_size_in_bits().unwrap() as usize,
                bit_string(&bv).len()
            );
        }
    }
}

#[test]
fn comma_escape_even_rodeh_levenstein_start_stop_taboo_roundtrip() {
    let comma = CommaInteger::new(3, 2).unwrap();
    assert_eq!(bit_string(&comma), "010011");
    for chunk in [1usize, 2, 3, 5, 8] {
        for value in [0i64, 1, 2, 3, 7, 15, 40, 100] {
            let item = CommaInteger::new(value, chunk).unwrap();
            roundtrip(&CommaInteger::new(0, chunk).unwrap(), &item);
            assert_eq!(
                item.get_size_in_bits().unwrap() as usize,
                bit_string(&item).len()
            );
        }
    }

    let escape = EscapeInteger::new(3, &[2, 2]).unwrap();
    assert_eq!(bit_string(&escape), "1100");
    for blocks in [vec![2usize, 2, 2], vec![3, 5], vec![1, 1, 4]] {
        for value in [0i64, 1, 2, 3, 4, 10, 40] {
            if let Ok(item) = EscapeInteger::new(value, &blocks) {
                if item.get_size_in_bits().is_err() {
                    continue;
                }
                roundtrip(&EscapeInteger::new(0, &blocks).unwrap(), &item);
                assert_eq!(
                    item.get_size_in_bits().unwrap() as usize,
                    bit_string(&item).len()
                );
            }
        }
    }

    let even_rodeh = EvenRodehInteger::new(4).unwrap();
    assert_eq!(bit_string(&even_rodeh), "1000");
    for value in [0i64, 1, 2, 3, 4, 5, 7, 8, 15, 16, 100, 1 << 20] {
        let item = EvenRodehInteger::new(value).unwrap();
        roundtrip(&EvenRodehInteger::default(), &item);
        assert_eq!(
            item.get_size_in_bits().unwrap() as usize,
            bit_string(&item).len()
        );
    }

    assert_eq!(bit_string(&LevensteinInteger::new(1).unwrap()), "10");
    assert_eq!(bit_string(&LevensteinInteger::new(2).unwrap()), "1100");
    for value in [0i64, 1, 2, 3, 4, 7, 8, 15, 16, 100, 1 << 20] {
        let item = LevensteinInteger::new(value).unwrap();
        roundtrip(&LevensteinInteger::default(), &item);
        assert_eq!(
            item.get_size_in_bits().unwrap() as usize,
            bit_string(&item).len()
        );
    }

    for steps in [vec![1usize, 1], vec![1, 2, 3], vec![0, 2, 4], vec![4]] {
        for value in [0i64, 1, 2, 3, 4, 7, 8, 15, 31, 100] {
            if let Ok(item) = StartStopInteger::new(value, &steps) {
                roundtrip(
                    &StartStopInteger::with_default_value(&steps).unwrap(),
                    &item,
                );
                assert_eq!(
                    item.get_size_in_bits().unwrap() as usize,
                    bit_string(&item).len()
                );
            }
        }
    }

    let taboo = TabooInteger::with_default_pattern(1).unwrap();
    assert_eq!(bit_string(&taboo), "0010");
    for pattern in [2i64, 3, 5, 7, 8, 15] {
        for value in [0i64, 1, 2, 3, 4, 7, 8, 15, 40, 100] {
            if let Ok(item) = TabooInteger::with_base(value, pattern) {
                let template = TabooInteger::with_default_pattern(0).unwrap();
                let pattern_template = TabooInteger::new(0, item.taboo_pattern()).unwrap();
                let _ = template;
                roundtrip(&pattern_template, &item);
                assert_eq!(
                    item.get_size_in_bits().unwrap() as usize,
                    bit_string(&item).len()
                );
            }
        }
    }
}

#[test]
fn decimal_big_integers_and_big_decimal_roundtrip() {
    for value in [
        0.0f64,
        -0.0,
        1.0,
        -1.5,
        std::f64::consts::PI,
        f64::INFINITY,
        f64::NAN,
    ] {
        let decimal = Decimal::from_f64(value).unwrap();
        let template = Decimal::default();
        roundtrip(&template, &decimal);
        let mut output = ByteArrayBitOutputStream::new();
        decimal.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = template.read_from(&mut input).unwrap();
        assert_eq!(decoded.decimal_integral(), decimal.decimal_integral());
        if !value.is_nan() {
            assert_eq!(decimal.double_value().unwrap(), value);
        }
    }
    let float = Decimal::from_f32(1.25).unwrap();
    let float_template = Decimal::from_f32(0.0).unwrap();
    roundtrip(&float_template, &float);

    let big = BigUnsignedInteger::new(BigInt::from(0x1234_5678_9ABC_DEF0u64), 80).unwrap();
    roundtrip(&BigUnsignedInteger::with_size(80).unwrap(), &big);
    let signed = BigInteger::new(BigInt::from(-12345678901234567890i128), 96).unwrap();
    roundtrip(&BigInteger::with_size(96).unwrap(), &signed);

    assert_eq!(DecimalNumber::parse("-12.3400").unwrap().scale(), 4);
    assert_eq!(
        DecimalNumber::parse("1.23e3").unwrap().to_plain_string(),
        "1230"
    );
    let big_decimal = BigDecimal::parse("123.45", 24, 8).unwrap();
    let template = BigDecimal::with_sizes(24, 8).unwrap();
    roundtrip(&template, &big_decimal);
    assert_eq!(big_decimal.size_in_bits(), 32);
}
