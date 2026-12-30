//! Radio framing, FT8 LDPC, APRS Base-91 and XOR fountain coding entities.

pub mod aprs_base91;
pub mod ft8_crc_frame;
pub mod ft8_ldpc;
pub mod xor_fountain_codec;

pub use aprs_base91::AprsBase91;
pub use ft8_crc_frame::Ft8CrcFrame;
pub use ft8_ldpc::Ft8Ldpc;
pub use xor_fountain_codec::{Decoder, Hint, StreamCodec, Symbol};
pub use xor_fountain_codec::{
    Decoder as XorFountainCodecDecoder, Hint as XorFountainCodecHint,
    StreamCodec as XorFountainCodecStreamCodec, Symbol as XorFountainCodecSymbol, XorFountainCodec,
};
