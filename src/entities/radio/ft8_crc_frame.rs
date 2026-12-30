use crate::entities::integrity::Crc;
use crate::{DcpError, Result};

const CRC_ZERO_PADDING_BITS: usize = 5;
const CRC_ZERO_PADDED_BITS: usize = 77 + CRC_ZERO_PADDING_BITS;
const MOST_SIGNIFICANT_BIT: u8 = 0x80;

/// FT8/FT4 77-bit source payload plus 14-bit CRC framing (CRC polynomial 0x6757).
pub struct Ft8CrcFrame;

impl Ft8CrcFrame {
    pub const PAYLOAD_BITS: usize = 77;
    pub const CRC_BITS: usize = 14;
    pub const MESSAGE_BITS: usize = 91;

    pub fn compute_crc(payload_bits: &[bool]) -> Result<i32> {
        if payload_bits.len() != Self::PAYLOAD_BITS {
            return Err(DcpError::invalid_argument(
                "FT8 payload must contain 77 bits.",
            ));
        }
        let mut padded = vec![0u8; (CRC_ZERO_PADDED_BITS + 7) / 8];
        for (bit, &value) in payload_bits.iter().enumerate() {
            if value {
                padded[bit / 8] |= MOST_SIGNIFICANT_BIT >> (bit % 8);
            }
        }
        let crc = Crc::ft8().compute_bits(&padded, CRC_ZERO_PADDED_BITS)?;
        Ok(crc as i32)
    }

    pub fn append_crc(payload_bits: &[bool]) -> Result<Vec<bool>> {
        let crc = Self::compute_crc(payload_bits)?;
        let mut message = vec![false; Self::MESSAGE_BITS];
        message[..Self::PAYLOAD_BITS].copy_from_slice(&payload_bits[..Self::PAYLOAD_BITS]);
        for bit in 0..Self::CRC_BITS {
            message[Self::PAYLOAD_BITS + bit] = ((crc >> (Self::CRC_BITS - 1 - bit)) & 1) != 0;
        }
        Ok(message)
    }

    pub fn verify(message_bits: &[bool]) -> Result<bool> {
        if message_bits.len() != Self::MESSAGE_BITS {
            return Err(DcpError::invalid_argument(
                "FT8 message must contain 91 bits.",
            ));
        }
        let payload = &message_bits[..Self::PAYLOAD_BITS];
        let crc = Self::compute_crc(payload)?;
        for bit in 0..Self::CRC_BITS {
            let expected = ((crc >> (Self::CRC_BITS - 1 - bit)) & 1) != 0;
            if message_bits[Self::PAYLOAD_BITS + bit] != expected {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn published_cq_payload() -> Vec<bool> {
        let message = [0x00u8, 0x00, 0x00, 0x20, 0x4D, 0xEF, 0x1A, 0x8A, 0x19, 0x88];
        let mut payload = vec![false; Ft8CrcFrame::PAYLOAD_BITS];
        for (bit, slot) in payload.iter_mut().enumerate() {
            *slot = ((message[bit / 8] >> (7 - (bit % 8))) & 1) != 0;
        }
        payload
    }

    #[test]
    fn published_cq_payload_crc() {
        let payload = published_cq_payload();
        assert_eq!(Ft8CrcFrame::compute_crc(&payload).unwrap(), 0xB2E);
        let message = Ft8CrcFrame::append_crc(&payload).unwrap();
        let mut crc = 0i32;
        for &bit in &message[Ft8CrcFrame::PAYLOAD_BITS..Ft8CrcFrame::MESSAGE_BITS] {
            crc = (crc << 1) | i32::from(bit);
        }
        assert_eq!(crc, 0xB2E);
        assert!(Ft8CrcFrame::verify(&message).unwrap());
    }

    #[test]
    fn crc_frame_roundtrip_and_errors() {
        let mut payload = vec![false; Ft8CrcFrame::PAYLOAD_BITS];
        for (bit, slot) in payload.iter_mut().enumerate() {
            *slot = (bit * 37) % 5 == 0;
        }
        let crc = Ft8CrcFrame::compute_crc(&payload).unwrap();
        assert!((0..(1 << Ft8CrcFrame::CRC_BITS)).contains(&crc));
        let mut message = Ft8CrcFrame::append_crc(&payload).unwrap();
        assert_eq!(message.len(), Ft8CrcFrame::MESSAGE_BITS);
        assert_eq!(&message[..Ft8CrcFrame::PAYLOAD_BITS], &payload[..]);
        assert!(Ft8CrcFrame::verify(&message).unwrap());
        message[3] = !message[3];
        assert!(!Ft8CrcFrame::verify(&message).unwrap());
        assert!(Ft8CrcFrame::compute_crc(&vec![false; 76]).is_err());
        assert!(Ft8CrcFrame::append_crc(&vec![false; 76]).is_err());
        assert!(Ft8CrcFrame::verify(&vec![false; 90]).is_err());
    }
}
