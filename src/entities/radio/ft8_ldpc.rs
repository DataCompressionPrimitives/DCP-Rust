use crate::{DcpError, Result};

/// FT8/FT4 LDPC(174,91) systematic encoder and parity-check verifier.
pub struct Ft8Ldpc;

const ROW_BITS: &[&[usize]] = &[
    &[3, 30, 58, 90, 91, 95, 152],
    &[4, 31, 59, 92, 114, 145],
    &[5, 23, 60, 93, 121, 150],
    &[6, 32, 61, 94, 95, 142],
    &[7, 24, 62, 82, 92, 95, 147],
    &[5, 31, 63, 96, 125, 137],
    &[4, 33, 64, 77, 97, 106, 153],
    &[8, 34, 65, 98, 138, 145],
    &[9, 35, 66, 99, 106, 125],
    &[10, 36, 66, 86, 100, 138, 157],
    &[11, 37, 67, 101, 104, 154],
    &[12, 38, 68, 102, 148, 161],
    &[7, 39, 69, 81, 103, 113, 144],
    &[13, 40, 70, 87, 101, 122, 155],
    &[14, 41, 58, 105, 122, 158],
    &[0, 32, 71, 105, 106, 156],
    &[15, 42, 72, 107, 140, 159],
    &[16, 36, 73, 80, 108, 130, 153],
    &[10, 43, 74, 109, 120, 165],
    &[44, 54, 63, 110, 129, 160, 172],
    &[7, 45, 70, 111, 118, 165],
    &[17, 35, 75, 88, 112, 113, 142],
    &[18, 37, 76, 103, 115, 162],
    &[19, 46, 69, 91, 137, 164],
    &[1, 47, 73, 112, 127, 159],
    &[20, 44, 77, 82, 116, 120, 150],
    &[21, 46, 57, 117, 126, 163],
    &[15, 38, 61, 111, 133, 157],
    &[22, 42, 78, 119, 130, 144],
    &[18, 34, 58, 72, 109, 124, 160],
    &[19, 35, 62, 93, 135, 160],
    &[13, 30, 78, 97, 131, 163],
    &[2, 43, 79, 123, 126, 168],
    &[18, 45, 80, 116, 134, 166],
    &[6, 48, 57, 89, 99, 104, 167],
    &[11, 49, 60, 117, 118, 143],
    &[12, 50, 63, 113, 117, 156],
    &[23, 51, 75, 128, 147, 148],
    &[24, 52, 68, 89, 100, 129, 155],
    &[19, 45, 64, 79, 119, 139, 169],
    &[20, 53, 76, 99, 139, 170],
    &[34, 81, 132, 141, 170, 173],
    &[13, 29, 82, 112, 124, 169],
    &[3, 28, 67, 119, 133, 172],
    &[0, 3, 51, 56, 85, 135, 151],
    &[25, 50, 55, 90, 121, 136, 167],
    &[51, 83, 109, 114, 144, 167],
    &[6, 49, 80, 98, 131, 172],
    &[22, 54, 66, 94, 171, 173],
    &[25, 40, 76, 108, 140, 147],
    &[1, 26, 40, 60, 61, 114, 132],
    &[26, 39, 55, 123, 124, 125],
    &[17, 48, 54, 123, 140, 166],
    &[5, 32, 84, 107, 115, 155],
    &[27, 47, 69, 84, 104, 128, 157],
    &[8, 53, 62, 130, 146, 154],
    &[21, 52, 67, 108, 120, 173],
    &[2, 12, 47, 77, 94, 122],
    &[30, 68, 132, 149, 154, 168],
    &[11, 42, 65, 88, 96, 134, 158],
    &[4, 38, 74, 101, 135, 166],
    &[1, 53, 85, 100, 134, 163],
    &[14, 55, 86, 107, 118, 170],
    &[9, 43, 81, 90, 110, 143, 148],
    &[22, 33, 70, 93, 126, 152],
    &[10, 48, 87, 91, 141, 156],
    &[28, 33, 86, 96, 146, 161],
    &[29, 49, 59, 85, 136, 141, 161],
    &[9, 52, 65, 83, 111, 127, 164],
    &[21, 56, 84, 92, 139, 158],
    &[27, 31, 71, 102, 131, 165],
    &[27, 28, 83, 87, 116, 142, 149],
    &[0, 25, 44, 79, 127, 146],
    &[16, 26, 88, 102, 115, 152],
    &[50, 56, 97, 162, 164, 171],
    &[20, 36, 72, 137, 151, 168],
    &[15, 46, 75, 129, 136, 153],
    &[2, 23, 29, 71, 103, 138],
    &[8, 39, 89, 105, 133, 150],
    &[14, 57, 59, 73, 110, 149, 162],
    &[17, 41, 78, 143, 145, 151],
    &[24, 37, 64, 98, 121, 159],
    &[16, 41, 74, 128, 169, 171],
];

const GENERATOR: [[u64; 2]; 83] = [
    [0x0000000004194E70, 0x8DF98F57A84F93FE],
    [0x0000000003B0E132, 0x712E12C99AA49899],
    [0x0000000006E132C8, 0x17D93BE320850DEE],
    [0x0000000000D9FA0B, 0xC2C6696E99F63FB1],
    [0x00000000004FED27, 0xF7020CAFE81A3C1D],
    [0x00000000003BE666, 0x08DC439F6AE1EA45],
    [0x00000000014DB157, 0xF1E501B7A7F0D4ED],
    [0x000000000302A7D7, 0xAF9AECB69D86461F],
    [0x0000000007103CC7, 0x218877693C425748],
    [0x0000000003BAE4E0, 0x47407136ED72B18C],
    [0x000000000585C088, 0x14615FCCB909A43E],
    [0x0000000000C50649, 0x18FE3056FAE2F519],
    [0x0000000003B238F4, 0x18150390F00D895C],
    [0x0000000007FDE65C, 0x06541A0FD7DA3D97],
    [0x0000000003353950, 0xAC7C992D15FB38B8],
    [0x00000000062121B4, 0x4FF42D8E289B1D0C],
    [0x00000000006FFB9C, 0xA0A68D0D9A58E138],
    [0x0000000000ADA441, 0x831B645CCC4A4B97],
    [0x00000000014D44E0, 0x69EF40EB32A44D87],
    [0x0000000002789379, 0xBFD28E5F30DEB5CA],
    [0x0000000004CE2391, 0xCE86CBE9E42704A0],
    [0x0000000000C8CDBA, 0x88CBB2B10DDA78F4],
    [0x00000000004ED896, 0xB98FD7705C36FB5C],
    [0x0000000002447E19, 0xEFA1FDEF752757DA],
    [0x000000000413A11F, 0x7205B3AFBAB75AFF],
    [0x00000000055F0CBE, 0x24265BA3AB8A254D],
    [0x00000000015A8072, 0x5E0762D3695EDEE8],
    [0x000000000623A552, 0x9EB810C3B0B349B0],
    [0x000000000475D0D0, 0x9ED99C85EB38C676],
    [0x0000000003A9C223, 0x39D13BC166210097],
    [0x000000000037FC1D, 0x0A2E1B81AD2E0934],
    [0x0000000001D9BA0B, 0xC2C6616E99F61FB1],
    [0x0000000004D252D1, 0x4770BE54E1924216],
    [0x0000000005E14FA3, 0x2984E4BBF44B0852],
    [0x0000000001331D73, 0x6EFC5AE715D94A44],
    [0x000000000237918F, 0x7F22B81A60C0A20C],
    [0x0000000001FD9674, 0x2D5F4D86397037DF],
    [0x0000000006F43A40, 0xF94160A9CB8D0517],
    [0x0000000007E6BE67, 0x91E34FD4CDDD0A09],
    [0x00000000078130A2, 0x3F4A48654723A676],
    [0x000000000220808A, 0xC0C0CB7CAE6EB809],
    [0x0000000000447E18, 0xEFA5FDEF152757DA],
    [0x0000000005C7F78D, 0xB183B94FD8503C60],
    [0x0000000002D7F53D, 0x6665BBDDE4ECCD48],
    [0x00000000024D380B, 0x56329FB2F66E483B],
    [0x0000000000CA2684, 0x2DF273ED46B663E8],
    [0x000000000128FB15, 0x6E2019787738A001],
    [0x0000000002B238FC, 0x38150390F005895C],
    [0x00000000015C7249, 0x1F96EA8F16A9BFD0],
    [0x00000000035AA852, 0x05337A3AAEF4AE13],
    [0x00000000050C5694, 0x6A713FF49527B642],
    [0x000000000086172C, 0x31C465C151EC03AC],
    [0x000000000779A520, 0xC0BF701099ED9758],
    [0x0000000003F4E062, 0xA192D4E0AC1B7000],
    [0x0000000001B49F2B, 0x968FEF266F83CF43],
    [0x0000000005FD9676, 0x2D5F0D8639703FDF],
    [0x0000000003F70C11, 0x862C1E6662BEA584],
    [0x0000000005033659, 0x7F6D7E4FA9332093],
    [0x0000000005D91B92, 0xD5E23E62FA662669],
    [0x0000000006F6CEDD, 0x1DF72062CDAB04DA],
    [0x0000000006CD380B, 0x56329F36F66E481B],
    [0x0000000004D6A357, 0x6AFB83F94055AFE2],
    [0x00000000072C90E3, 0xBC112C398B6BE9E1],
    [0x000000000278A6D4, 0x121545C36E5399A9],
    [0x00000000045C5A83, 0xD6A33EA220EFBB87],
    [0x00000000011418E4, 0xE788B4A33D6825B4],
    [0x000000000109DC1C, 0x7F1572A61C7738C0],
    [0x0000000002EC935B, 0x6EB8F8428C0D2709],
    [0x0000000003355BCE, 0xA594F73734A84F2B],
    [0x0000000004AC0A43, 0x416BA451C6EB45D5],
    [0x0000000005C67010, 0x67834E195391D58A],
    [0x0000000007A198EB, 0x6A30B03F4ABA93A3],
    [0x00000000036D11DD, 0x2125CACB099E7CE4],
    [0x000000000531B5E5, 0xE3D9862FDF5733FF],
    [0x0000000002E586C3, 0x503EFB2A54844D10],
    [0x000000000788F883, 0x4243C07E4F66EC05],
    [0x0000000000FDDA9B, 0x27DC6964EB986ADD],
    [0x0000000007E5C35E, 0x3852864E8152E81A],
    [0x000000000529A219, 0x814F560AF99171A6],
    [0x00000000064C4ECE, 0x3E1E9DC62AEBA898],
    [0x0000000003DD9C59, 0x780C36A3321D74B1],
    [0x000000000132275D, 0x6F5A25CA33E8FA16],
    [0x0000000003046642, 0xBACA5FDDAAEB4B00],
];

impl Ft8Ldpc {
    pub const MESSAGE_BITS: usize = 91;
    pub const PARITY_BITS: usize = 83;
    pub const CODEWORD_BITS: usize = 174;

    pub fn parity_bits(message_bits: &[bool]) -> Result<Vec<bool>> {
        if message_bits.len() != Self::MESSAGE_BITS {
            return Err(DcpError::invalid_argument(
                "FT8 LDPC message must contain 91 bits.",
            ));
        }
        let mut high: u64 = 0;
        let mut low: u64 = 0;
        for (bit, &value) in message_bits.iter().enumerate() {
            if !value {
                continue;
            }
            let position = Self::MESSAGE_BITS - 1 - bit;
            if position >= 64 {
                high |= 1u64 << (position - 64);
            } else {
                low |= 1u64 << position;
            }
        }
        let mut parity = vec![false; Self::PARITY_BITS];
        for (row, parity_slot) in parity.iter_mut().enumerate() {
            let ones =
                (high & GENERATOR[row][0]).count_ones() ^ (low & GENERATOR[row][1]).count_ones();
            *parity_slot = (ones & 1) != 0;
        }
        Ok(parity)
    }

    pub fn encode(message_bits: &[bool]) -> Result<Vec<bool>> {
        let parity = Self::parity_bits(message_bits)?;
        let mut codeword = Vec::with_capacity(Self::CODEWORD_BITS);
        codeword.extend_from_slice(&message_bits[..Self::MESSAGE_BITS]);
        codeword.extend_from_slice(&parity);
        Ok(codeword)
    }

    pub fn verify(codeword_bits: &[bool]) -> Result<bool> {
        if codeword_bits.len() != Self::CODEWORD_BITS {
            return Err(DcpError::invalid_argument(
                "FT8 codeword must contain 174 bits.",
            ));
        }
        for row in ROW_BITS {
            let mut parity = false;
            for &bit in *row {
                parity ^= codeword_bits[bit];
            }
            if parity {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::radio::ft8_crc_frame::Ft8CrcFrame;

    #[test]
    fn ft8_ldpc_parity_and_verification() {
        let mut message = vec![false; Ft8Ldpc::MESSAGE_BITS];
        for (bit, slot) in message.iter_mut().enumerate() {
            *slot = (bit * 37) % 5 == 0;
        }
        let parity = Ft8Ldpc::parity_bits(&message).unwrap();
        assert_eq!(parity.len(), Ft8Ldpc::PARITY_BITS);
        let mut packed = vec![0u8; 11];
        for (bit, &value) in parity.iter().enumerate() {
            if value {
                packed[bit / 8] |= 0x80u8 >> (bit % 8);
            }
        }
        assert_eq!(
            packed,
            vec![0x0A, 0xD6, 0xC3, 0x50, 0x87, 0x6A, 0xB6, 0xCF, 0x10, 0x75, 0xE0]
        );
        let mut codeword = Ft8Ldpc::encode(&message).unwrap();
        assert_eq!(codeword.len(), Ft8Ldpc::CODEWORD_BITS);
        assert_eq!(&codeword[..Ft8Ldpc::MESSAGE_BITS], &message[..]);
        assert_eq!(&codeword[Ft8Ldpc::MESSAGE_BITS..], &parity[..]);
        assert!(Ft8Ldpc::verify(&codeword).unwrap());
        codeword[173] = !codeword[173];
        assert!(!Ft8Ldpc::verify(&codeword).unwrap());
        let all_zero = vec![false; Ft8Ldpc::MESSAGE_BITS];
        assert!(Ft8Ldpc::verify(&Ft8Ldpc::encode(&all_zero).unwrap()).unwrap());
        assert!(Ft8Ldpc::parity_bits(&all_zero)
            .unwrap()
            .iter()
            .all(|&bit| !bit));
        assert!(Ft8Ldpc::parity_bits(&vec![false; 90]).is_err());
        assert!(Ft8Ldpc::encode(&vec![false; 92]).is_err());
        assert!(Ft8Ldpc::verify(&vec![false; 173]).is_err());
    }

    #[test]
    fn published_cq_payload_parity() {
        let published = [0x00u8, 0x00, 0x00, 0x20, 0x4D, 0xEF, 0x1A, 0x8A, 0x19, 0x88];
        let mut payload = vec![false; Ft8CrcFrame::PAYLOAD_BITS];
        for (bit, slot) in payload.iter_mut().enumerate() {
            *slot = ((published[bit / 8] >> (7 - (bit % 8))) & 1) != 0;
        }
        let message = Ft8CrcFrame::append_crc(&payload).unwrap();
        let codeword = Ft8Ldpc::encode(&message).unwrap();
        assert!(Ft8Ldpc::verify(&codeword).unwrap());
        let mut parity = vec![0u8; 11];
        for bit in 0..Ft8Ldpc::PARITY_BITS {
            if codeword[Ft8Ldpc::MESSAGE_BITS + bit] {
                parity[bit / 8] |= 0x80u8 >> (bit % 8);
            }
        }
        assert_eq!(
            parity,
            vec![0xA8, 0x24, 0x6F, 0x0F, 0x03, 0xA5, 0xBE, 0x9A, 0x42, 0x94, 0xC0]
        );
    }
}
