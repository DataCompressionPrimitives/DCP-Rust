use crate::entities::bit::BitStreamSerializable;
use crate::io::{BitInputStream, BitOutputStream};
use crate::util::ZigZagUtil;
use crate::{DcpError, Result};

/// Protobuf/Thrift-style base-128 varint (7 data bits per byte, LSB group first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Base128Varint {
    value: i64,
    signed: bool,
}

impl Base128Varint {
    pub fn write_unsigned(output: &mut dyn BitOutputStream, value: i64) -> Result<()> {
        let mut remaining = value as u64;
        while (remaining & !0x7F) != 0 {
            output.write_byte(((remaining & 0x7F) | 0x80) as u8)?;
            remaining >>= 7;
        }
        output.write_byte(remaining as u8)
    }

    pub fn read_unsigned(input: &mut dyn BitInputStream) -> Result<i64> {
        let mut result: u64 = 0;
        let mut shift: u32 = 0;
        while shift <= 63 {
            let current = input.read_byte()?;
            if shift == 63 {
                if (current & 0x7E) != 0 {
                    return Err(DcpError::invalid_argument(
                        "Base-128 varint overflows 64 bits.",
                    ));
                }
                result |= ((current & 1) as u64) << 63;
            } else {
                result |= ((current & 0x7F) as u64) << shift;
            }
            if (current & 0x80) == 0 {
                return Ok(result as i64);
            }
            shift += 7;
        }
        Err(DcpError::invalid_argument("Base-128 varint is too long."))
    }

    pub fn write_signed(output: &mut dyn BitOutputStream, value: i64) -> Result<()> {
        Self::write_unsigned(output, ZigZagUtil::zigzag_encode_long(value))
    }

    pub fn read_signed(input: &mut dyn BitInputStream) -> Result<i64> {
        Ok(ZigZagUtil::zigzag_decode_long(Self::read_unsigned(input)?))
    }

    pub const fn of_unsigned(value: i64) -> Self {
        Self {
            value,
            signed: false,
        }
    }

    pub const fn of_signed(value: i64) -> Self {
        Self {
            value,
            signed: true,
        }
    }

    pub const fn value(&self) -> i64 {
        self.value
    }

    pub const fn is_signed(&self) -> bool {
        self.signed
    }
}

impl BitStreamSerializable for Base128Varint {
    fn read_from(&self, input: &mut dyn BitInputStream) -> Result<Self> {
        Ok(Self {
            value: if self.signed {
                Self::read_signed(input)?
            } else {
                Self::read_unsigned(input)?
            },
            signed: self.signed,
        })
    }

    fn write_to(&self, output: &mut dyn BitOutputStream) -> Result<()> {
        if self.signed {
            Self::write_signed(output, self.value)
        } else {
            Self::write_unsigned(output, self.value)
        }
    }
}

impl std::fmt::Display for Base128Varint {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.value)
    }
}
