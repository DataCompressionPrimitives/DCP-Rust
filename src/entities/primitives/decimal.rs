use crate::entities::bit::BitStreamSerializable;
use crate::entities::entropy::EntropyUtil;
use crate::entities::primitives::Boolean;
use crate::entities::primitives::UnsignedInteger;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// IEEE-754 floating-point bit-stream primitive with explicit formats.
#[derive(Debug)]
pub struct Decimal {
    decimal_integral: DecimalIntegral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DecimalFormat {
    Ieee754Half16,
    Bfloat16,
    Ieee754Float32,
    Ieee754Double64,
    Ieee754Quadruple128,
    Ieee754Octuple256,
}

impl DecimalFormat {
    pub const IEEE_754_HALF_16: Self = Self::Ieee754Half16;
    pub const BFLOAT_16: Self = Self::Bfloat16;
    pub const IEEE_754_FLOAT_32: Self = Self::Ieee754Float32;
    pub const IEEE_754_DOUBLE_64: Self = Self::Ieee754Double64;
    pub const IEEE_754_QUADRUPLE_128: Self = Self::Ieee754Quadruple128;
    pub const IEEE_754_OCTUPLE_256: Self = Self::Ieee754Octuple256;

    pub const fn sign_bits(self) -> usize {
        1
    }

    pub const fn exponent_bits(self) -> usize {
        match self {
            Self::Ieee754Half16 => 5,
            Self::Bfloat16 => 8,
            Self::Ieee754Float32 => 8,
            Self::Ieee754Double64 => 11,
            Self::Ieee754Quadruple128 => 15,
            Self::Ieee754Octuple256 => 19,
        }
    }

    pub const fn mantissa_bits(self) -> usize {
        match self {
            Self::Ieee754Half16 => 10,
            Self::Bfloat16 => 7,
            Self::Ieee754Float32 => 23,
            Self::Ieee754Double64 => 52,
            Self::Ieee754Quadruple128 => 112,
            Self::Ieee754Octuple256 => 236,
        }
    }

    pub const fn exponent_bias(self) -> i64 {
        (1i64 << (self.exponent_bits() - 1)) - 1
    }
}

impl std::fmt::Display for DecimalFormat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:?} SignBits: {} ExponentBits: {}, MantissaBits: {}",
            self,
            self.sign_bits(),
            self.exponent_bits(),
            self.mantissa_bits()
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecimalIntegral {
    pub mantissa_value: i64,
    pub exponent_value: i64,
    pub is_negative: bool,
    pub format: DecimalFormat,
}

impl DecimalIntegral {
    pub const fn new(
        is_negative: bool,
        exponent_value: i64,
        mantissa_value: i64,
        format: DecimalFormat,
    ) -> Self {
        Self {
            is_negative,
            exponent_value,
            mantissa_value,
            format,
        }
    }

    pub fn from_long_bits(long_value: i64, format: DecimalFormat) -> Result<Self> {
        let bits = long_value as u64;
        let exponent_bits = format.exponent_bits();
        let mantissa_bits = format.mantissa_bits();
        if exponent_bits + mantissa_bits >= 64 {
            return Err(DcpError::invalid_argument(
                "Decimal format exceeds 64-bit integral representation.",
            ));
        }
        let is_negative = ((bits >> (exponent_bits + mantissa_bits)) & 1) == 1;
        let exponent_value = ((bits >> mantissa_bits)
            & (EntropyUtil::find_maximum_value_representible(exponent_bits)? as u64))
            as i64;
        let mantissa_value =
            (bits & (EntropyUtil::find_maximum_value_representible(mantissa_bits)? as u64)) as i64;
        Ok(Self::new(
            is_negative,
            exponent_value,
            mantissa_value,
            format,
        ))
    }

    pub fn from_f64(double_value: f64) -> Result<Self> {
        Self::from_long_bits(
            double_value.to_bits() as i64,
            DecimalFormat::IEEE_754_DOUBLE_64,
        )
    }

    pub fn from_f32(float_value: f32) -> Result<Self> {
        Self::from_long_bits(
            float_value.to_bits() as i64,
            DecimalFormat::IEEE_754_FLOAT_32,
        )
    }
}

impl Default for DecimalIntegral {
    fn default() -> Self {
        Self::from_f64(0.0).expect("zero double is representable")
    }
}

impl std::fmt::Display for DecimalIntegral {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Sign: {} Exponent: {} Mantissa: {} Format: {}",
            if self.is_negative { "-" } else { "+" },
            self.exponent_value,
            self.mantissa_value,
            self.format
        )
    }
}

#[derive(Clone, Debug)]
pub struct IntegralDecimal {
    decimal_integral: DecimalIntegral,
    decimal_value: Option<f64>,
}

impl IntegralDecimal {
    pub fn new(decimal_integral: DecimalIntegral) -> Self {
        let decimal_value = match decimal_integral.format {
            DecimalFormat::Ieee754Double64 => Self::get_double_value(decimal_integral).ok(),
            DecimalFormat::Ieee754Float32 => {
                Self::get_float_value(decimal_integral).ok().map(f64::from)
            }
            _ => None,
        };
        Self {
            decimal_integral,
            decimal_value,
        }
    }

    pub fn get_float_value(decimal_integral: DecimalIntegral) -> Result<f32> {
        let format = decimal_integral.format;
        if format != DecimalFormat::Ieee754Float32 {
            return Err(DcpError::invalid_argument(
                "Decoded decimal format does not have a float value.",
            ));
        }
        let mut int_value_raw: u32 = 0;
        if decimal_integral.is_negative {
            int_value_raw |= 1u32 << (format.mantissa_bits() + format.exponent_bits());
        }
        int_value_raw |= (decimal_integral.exponent_value as u32) << format.mantissa_bits();
        int_value_raw |= decimal_integral.mantissa_value as u32;
        Ok(f32::from_bits(int_value_raw))
    }

    pub fn get_double_value(decimal_integral: DecimalIntegral) -> Result<f64> {
        let format = decimal_integral.format;
        if format != DecimalFormat::Ieee754Double64 {
            return Err(DcpError::invalid_argument(
                "Decoded decimal format does not have a double value.",
            ));
        }
        let mut long_value_raw: u64 = 0;
        if decimal_integral.is_negative {
            long_value_raw |= 1u64 << (format.mantissa_bits() + format.exponent_bits());
        }
        long_value_raw |= (decimal_integral.exponent_value as u64) << format.mantissa_bits();
        long_value_raw |= decimal_integral.mantissa_value as u64;
        Ok(f64::from_bits(long_value_raw))
    }

    pub fn value(&self) -> Option<f64> {
        self.decimal_value
    }

    pub fn decimal_integral(&self) -> DecimalIntegral {
        self.decimal_integral
    }
}

impl Default for IntegralDecimal {
    fn default() -> Self {
        Self::new(DecimalIntegral::default())
    }
}

impl PartialEq for IntegralDecimal {
    fn eq(&self, other: &Self) -> bool {
        self.decimal_value == other.decimal_value && self.decimal_integral == other.decimal_integral
    }
}

impl std::fmt::Display for IntegralDecimal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(value) = self.decimal_value {
            write!(formatter, "{value}")
        } else {
            write!(formatter, "{}", self.decimal_integral)
        }
    }
}

impl Decimal {
    pub fn from_integral(decimal_integral: DecimalIntegral) -> Self {
        Self { decimal_integral }
    }

    pub fn from_f64(decimal_value: f64) -> Result<Self> {
        Ok(Self::from_integral(DecimalIntegral::from_f64(
            decimal_value,
        )?))
    }

    pub fn from_f32(float_value: f32) -> Result<Self> {
        Ok(Self::from_integral(DecimalIntegral::from_f32(float_value)?))
    }

    pub fn double_value(&self) -> Result<f64> {
        IntegralDecimal::new(self.decimal_integral)
            .value()
            .ok_or_else(|| {
                DcpError::invalid_argument("Decoded decimal format does not have a double value.")
            })
    }

    pub fn decimal_integral(&self) -> DecimalIntegral {
        self.decimal_integral
    }
}

impl Default for Decimal {
    fn default() -> Self {
        Self::from_integral(DecimalIntegral::default())
    }
}

impl BitStreamSerializable for Decimal {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let format = self.decimal_integral.format;
        if format.exponent_bits() > 63 || format.mantissa_bits() > 63 {
            return Err(DcpError::invalid_argument(
                "Decoded decimal format exceeds 64-bit integral representation.",
            ));
        }
        let is_negative = Boolean::default().read_from(bit_input_stream)?.value();
        let exponent_value =
            UnsignedInteger::read_with_size(bit_input_stream, format.exponent_bits())?.value();
        let mantissa_value =
            UnsignedInteger::read_with_size(bit_input_stream, format.mantissa_bits())?.value();
        Ok(Self::from_integral(DecimalIntegral::new(
            is_negative,
            exponent_value,
            mantissa_value,
            format,
        )))
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        let format = self.decimal_integral.format;
        Boolean::new(self.decimal_integral.is_negative).write_to(bit_output_stream)?;
        UnsignedInteger::new(self.decimal_integral.exponent_value, format.exponent_bits())?
            .write_to(bit_output_stream)?;
        UnsignedInteger::new(self.decimal_integral.mantissa_value, format.mantissa_bits())?
            .write_to(bit_output_stream)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.decimal_integral == other.decimal_integral
    }
}

impl PartialEq<f64> for Decimal {
    fn eq(&self, other: &f64) -> bool {
        self.double_value()
            .map(|value| value == *other)
            .unwrap_or(false)
    }
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", IntegralDecimal::new(self.decimal_integral))
    }
}
