use crate::{DcpError, Result};

const BASE: i64 = 91;
const MINIMUM_CHAR: u32 = 33;
const MAXIMUM_CHAR: u32 = 123;

/// APRS Base-91 telemetry/coordinate digit encoding using ASCII 33..123.
pub struct AprsBase91;

impl AprsBase91 {
    pub fn encode(value: i64, digits: i32) -> Result<String> {
        if value < 0 {
            return Err(DcpError::invalid_argument(
                "Base-91 value must be non-negative.",
            ));
        }
        if !(1..=10).contains(&digits) {
            return Err(DcpError::invalid_argument(
                "Base-91 digits must be in range 1-10.",
            ));
        }
        let mut maximum: i64 = 1;
        for _ in 0..digits {
            if maximum > i64::MAX / BASE {
                return Err(DcpError::invalid_argument(
                    "Base-91 digit count is too large.",
                ));
            }
            maximum *= BASE;
        }
        if value >= maximum {
            return Err(DcpError::invalid_argument(
                "Value does not fit in requested Base-91 digits.",
            ));
        }
        let mut characters = vec!['\0'; digits as usize];
        let mut remaining = value;
        for index in (0..digits as usize).rev() {
            let character = MINIMUM_CHAR + (remaining % BASE) as u32;
            characters[index] = char::from_u32(character).ok_or_else(|| {
                DcpError::invalid_argument(format!("Invalid Base-91 character: {character}"))
            })?;
            remaining /= BASE;
        }
        Ok(characters.into_iter().collect())
    }

    pub fn decode(text: &str) -> Result<i64> {
        if text.is_empty() {
            return Err(DcpError::invalid_argument(
                "Base-91 text must not be null or empty.",
            ));
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        if units.len() > 10 {
            return Err(DcpError::invalid_argument("Base-91 text is too long."));
        }
        let mut value: i64 = 0;
        for unit in units {
            let character = unit as u32;
            if !(MINIMUM_CHAR..=MAXIMUM_CHAR).contains(&character) {
                return Err(DcpError::invalid_argument(format!(
                    "Invalid Base-91 character: {character}"
                )));
            }
            let digit = (character - MINIMUM_CHAR) as i64;
            if value > (i64::MAX - digit) / BASE {
                return Err(DcpError::invalid_argument("Base-91 value overflows long."));
            }
            value = value * BASE + digit;
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base91_roundtrip_and_validation() {
        assert_eq!(AprsBase91::encode(0, 4).unwrap(), "!!!!");
        assert_eq!(AprsBase91::decode("!!!!").unwrap(), 0);
        for value in [1i64, 90, 91, 123456, 753570] {
            let encoded = AprsBase91::encode(value, 4).unwrap();
            assert_eq!(encoded.len(), 4);
            assert_eq!(AprsBase91::decode(&encoded).unwrap(), value);
            let first = encoded.chars().next().unwrap() as u32;
            assert!((33..=123).contains(&first));
        }
        assert_eq!(
            AprsBase91::decode(&AprsBase91::encode(123456789, 9).unwrap()).unwrap(),
            123456789
        );
        assert!(AprsBase91::encode(-1, 4).is_err());
        assert!(AprsBase91::encode(0, 0).is_err());
        assert!(AprsBase91::encode(0, 11).is_err());
        assert!(AprsBase91::encode(91 * 91, 2).is_err());
        assert!(AprsBase91::decode("").is_err());
        assert_eq!(AprsBase91::decode("!!!!!").unwrap(), 0);
        assert!(AprsBase91::decode("!!!!!!!!!!!").is_err());
        assert!(AprsBase91::decode("!!!! ").is_err());
    }
}
