use num_bigint::BigInt;
use num_traits::ToPrimitive;

use crate::entities::bit::{BitStreamCodecSupport, BitStreamSerializable};
use crate::entities::constants::{BITS_IN_AN_INT, BITS_IN_A_BYTE, BITS_IN_A_LONG};
use crate::entities::primitives::{BigInteger, Boolean, Decimal, Integer, UnsignedInteger};
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const TAG_NULL: i32 = 0;
const TAG_BOOLEAN: i32 = 1;
const TAG_INTEGER: i32 = 2;
const TAG_LONG: i32 = 3;
const TAG_DOUBLE: i32 = 4;
const TAG_STRING: i32 = 5;
const TAG_BYTES: i32 = 6;
const LONG_VALUE_BITS: usize = BITS_IN_A_LONG + 1;

/// Rust representation of the simple object values supported by [`ObjectSerDe`].
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectValue {
    Null,
    Boolean(bool),
    Integer(i32),
    Long(i64),
    Double(f64),
    String(String),
    Bytes(Vec<u8>),
}

impl From<bool> for ObjectValue {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}

impl From<i32> for ObjectValue {
    fn from(value: i32) -> Self {
        Self::Integer(value)
    }
}

impl From<i64> for ObjectValue {
    fn from(value: i64) -> Self {
        Self::Long(value)
    }
}

impl From<f64> for ObjectValue {
    fn from(value: f64) -> Self {
        Self::Double(value)
    }
}

impl From<String> for ObjectValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for ObjectValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<Vec<u8>> for ObjectValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}

/// Self-describing SerDe for common simple object types using bit-stream primitives.
pub struct ObjectSerDe;

impl ObjectSerDe {
    pub fn write_to(
        bit_output_stream: &mut dyn BitOutputStream,
        value: &ObjectValue,
    ) -> Result<()> {
        match value {
            ObjectValue::Null => {
                UnsignedInteger::new(i64::from(TAG_NULL), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
            }
            ObjectValue::Boolean(value) => {
                UnsignedInteger::new(i64::from(TAG_BOOLEAN), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                Boolean::new(*value).write_to(bit_output_stream)?;
            }
            ObjectValue::Integer(value) => {
                UnsignedInteger::new(i64::from(TAG_INTEGER), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                Integer::new(i64::from(*value), BITS_IN_AN_INT + 1)?.write_to(bit_output_stream)?;
            }
            ObjectValue::Long(value) => {
                UnsignedInteger::new(i64::from(TAG_LONG), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                BigInteger::new(BigInt::from(*value), LONG_VALUE_BITS)?
                    .write_to(bit_output_stream)?;
            }
            ObjectValue::Double(value) => {
                UnsignedInteger::new(i64::from(TAG_DOUBLE), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                Decimal::from_f64(*value)?.write_to(bit_output_stream)?;
            }
            ObjectValue::String(value) => {
                UnsignedInteger::new(i64::from(TAG_STRING), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                let bytes = value.as_bytes();
                UnsignedInteger::new(bytes.len() as i64, BITS_IN_AN_INT)?
                    .write_to(bit_output_stream)?;
                BitStreamCodecSupport::write_bytes(bit_output_stream, bytes)?;
            }
            ObjectValue::Bytes(bytes) => {
                UnsignedInteger::new(i64::from(TAG_BYTES), BITS_IN_A_BYTE)?
                    .write_to(bit_output_stream)?;
                UnsignedInteger::new(bytes.len() as i64, BITS_IN_AN_INT)?
                    .write_to(bit_output_stream)?;
                BitStreamCodecSupport::write_bytes(bit_output_stream, bytes)?;
            }
        }
        Ok(())
    }

    pub fn read_from(bit_input_stream: &mut dyn BitInputStream) -> Result<ObjectValue> {
        match Self::decode_value(bit_input_stream) {
            Ok(value) => Ok(value),
            Err(error @ DcpError::InvalidArgument(_)) => Err(error),
            Err(error) => Err(DcpError::invalid_argument(format!(
                "Encoded object truncated. {error}"
            ))),
        }
    }

    fn decode_value(bit_input_stream: &mut dyn BitInputStream) -> Result<ObjectValue> {
        let tag = UnsignedInteger::read_with_size(bit_input_stream, BITS_IN_A_BYTE)?.value() as i32;
        if tag == TAG_NULL {
            return Ok(ObjectValue::Null);
        }
        if tag == TAG_BOOLEAN {
            return Ok(ObjectValue::Boolean(
                Boolean::default().read_from(bit_input_stream)?.value(),
            ));
        }
        if tag == TAG_INTEGER {
            return Ok(ObjectValue::Integer(
                Integer::with_size(BITS_IN_AN_INT + 1)?
                    .read_from(bit_input_stream)?
                    .value() as i32,
            ));
        }
        if tag == TAG_LONG {
            let value = BigInteger::with_size(LONG_VALUE_BITS)?
                .read_from(bit_input_stream)?
                .value()
                .to_i64()
                .ok_or_else(|| DcpError::invalid_argument("Encoded object truncated."))?;
            return Ok(ObjectValue::Long(value));
        }
        if tag == TAG_DOUBLE {
            return Ok(ObjectValue::Double(
                Decimal::default()
                    .read_from(bit_input_stream)?
                    .double_value()?,
            ));
        }
        if tag == TAG_STRING || tag == TAG_BYTES {
            let length_long =
                UnsignedInteger::read_with_size(bit_input_stream, BITS_IN_AN_INT)?.value();
            if !(0..=i32::MAX as i64).contains(&length_long) {
                return Err(DcpError::invalid_argument(format!(
                    "Length out of range: {length_long}"
                )));
            }
            let bytes = BitStreamCodecSupport::read_bytes(bit_input_stream, length_long as usize)?;
            if tag == TAG_STRING {
                return Ok(ObjectValue::String(
                    String::from_utf8_lossy(&bytes).into_owned(),
                ));
            }
            return Ok(ObjectValue::Bytes(bytes));
        }
        Err(DcpError::invalid_argument(format!(
            "Unknown object tag: {tag}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::object::map_ser_de::MapSerDe;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    fn encode_object(value: &ObjectValue) -> Vec<u8> {
        let mut output = ByteArrayBitOutputStream::new();
        ObjectSerDe::write_to(&mut output, value).unwrap();
        output.into_bytes().unwrap()
    }

    fn decode_object(bytes: &[u8]) -> Result<ObjectValue> {
        ObjectSerDe::read_from(&mut ByteArrayBitInputStream::new(bytes))
    }

    #[test]
    fn object_serde_roundtrips_supported_values() {
        let values = vec![
            ObjectValue::Null,
            ObjectValue::Boolean(true),
            ObjectValue::Boolean(false),
            ObjectValue::Integer(-123456),
            ObjectValue::Long(i64::MAX),
            ObjectValue::Long(i64::MIN),
            ObjectValue::Double(std::f64::consts::PI),
            ObjectValue::String("hello object".to_string()),
            ObjectValue::Bytes(vec![1, 2, 3, 255]),
        ];
        for value in values {
            let encoded = encode_object(&value);
            let decoded = decode_object(&encoded).unwrap();
            assert_eq!(decoded, value);
        }
        assert!(decode_object(&[99]).is_err());
        assert!(decode_object(&[5, 10, 0, 0, 0, 1]).is_err());
    }

    #[test]
    fn map_serde_roundtrip_preserves_order() {
        use crate::entities::primitives::UnsignedInteger;
        let u = |value| UnsignedInteger::new(value, 8).unwrap();
        let mut map: MapSerDe<UnsignedInteger, UnsignedInteger> = MapSerDe::new(u(0), u(0));
        assert_eq!(map.put(u(1), u(10)), None);
        assert_eq!(map.put(u(2), u(20)), None);
        assert_eq!(map.put(u(1), u(11)), Some(u(10)));
        let mut output = ByteArrayBitOutputStream::new();
        map.write_to(&mut output).unwrap();
        let bytes = output.into_bytes().unwrap();
        let mut input = ByteArrayBitInputStream::new(&bytes);
        let decoded = MapSerDe::new(u(0), u(0)).read_from(&mut input).unwrap();
        assert_eq!(decoded.size(), 2);
        assert_eq!(decoded.get(&u(1)), Some(&u(11)));
        assert_eq!(decoded.get(&u(2)), Some(&u(20)));
        assert_eq!(
            decoded
                .entry_set()
                .map(|(key, _)| key.value())
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }
}
