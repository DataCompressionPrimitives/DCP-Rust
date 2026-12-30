//! Minimal baseline-JPEG encoder for 8-bit grayscale images.

use dcp::entities::lossy::ScalarQuantizer;
use dcp::entities::signal::DiscreteCosineTransform;
use dcp::util::ZigZagUtil;
use dcp::{DcpError, Result};

const QUANTIZATION: [i32; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

const DC_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const DC_VALUES: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

const AC_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
const AC_VALUES: [u8; 162] = [
    0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07,
    0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0,
    0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28,
    0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89,
    0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
    0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5,
    0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8,
    0xf9, 0xfa,
];

pub struct JpegEncoder;

impl JpegEncoder {
    pub fn encode(width: i32, height: i32, pixels: &[i32]) -> Result<Vec<u8>> {
        if width <= 0 || height <= 0 {
            return Err(DcpError::invalid_argument(
                "Invalid grayscale image dimensions.",
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| DcpError::invalid_argument("Invalid grayscale image dimensions."))?;
        if pixels.len() != expected {
            return Err(DcpError::invalid_argument(
                "Invalid grayscale image dimensions.",
            ));
        }
        let zigzag = ZigZagUtil::zigzag_order(8)?;
        let mut dc_codes = [0u32; 256];
        let mut dc_lengths = [0u8; 256];
        let mut ac_codes = [0u32; 256];
        let mut ac_lengths = [0u8; 256];
        build_huffman(&DC_BITS, &DC_VALUES, &mut dc_codes, &mut dc_lengths)?;
        build_huffman(&AC_BITS, &AC_VALUES, &mut ac_codes, &mut ac_lengths)?;
        let mut out = Vec::new();
        write_marker(&mut out, 0xD8);
        write_app0(&mut out);
        write_dqt(&mut out, &zigzag);
        write_sof0(&mut out, width, height);
        write_dht(&mut out, 0x00, &DC_BITS, &DC_VALUES);
        write_dht(&mut out, 0x10, &AC_BITS, &AC_VALUES);
        write_sos(&mut out);
        {
            let mut bits = JpegBitWriter::new(&mut out);
            let mut block = [0.0f64; 64];
            let mut coefficients = [0i32; 64];
            let mut previous_dc = 0i32;
            let mut block_y = 0i32;
            while block_y < height {
                let mut block_x = 0i32;
                while block_x < width {
                    for y in 0..8i32 {
                        for x in 0..8i32 {
                            let px = (width - 1).min(block_x + x);
                            let py = (height - 1).min(block_y + y);
                            block[(y * 8 + x) as usize] =
                                f64::from((pixels[(py * width + px) as usize] & 0xFF) - 128);
                        }
                    }
                    let transformed = DiscreteCosineTransform::forward_2d(&block, 8)?;
                    for natural in 0..64usize {
                        coefficients[natural] = ScalarQuantizer::quantize(
                            transformed[natural],
                            f64::from(QUANTIZATION[natural]),
                        )?;
                    }
                    let dc = coefficients[0];
                    encode_block(
                        &mut bits,
                        dc - previous_dc,
                        &coefficients,
                        &zigzag,
                        &dc_codes,
                        &dc_lengths,
                        &ac_codes,
                        &ac_lengths,
                    );
                    previous_dc = dc;
                    block_x += 8;
                }
                block_y += 8;
            }
            bits.finish();
        }
        write_marker(&mut out, 0xD9);
        Ok(out)
    }
}

fn build_huffman(
    bits: &[u8],
    values: &[u8],
    codes: &mut [u32; 256],
    lengths: &mut [u8; 256],
) -> Result<()> {
    let mut code: u32 = 0;
    let mut value_index = 0usize;
    for length in 1..=16usize {
        for _ in 0..bits[length - 1] {
            if value_index >= values.len() {
                return Err(DcpError::invalid_argument("Invalid Huffman table."));
            }
            let symbol = values[value_index] as usize;
            value_index += 1;
            codes[symbol] = code;
            lengths[symbol] = length as u8;
            code += 1;
        }
        code <<= 1;
    }
    Ok(())
}

fn encode_block(
    bits: &mut JpegBitWriter<'_>,
    dc_difference: i32,
    coefficients: &[i32; 64],
    zigzag: &[usize],
    dc_codes: &[u32; 256],
    dc_lengths: &[u8; 256],
    ac_codes: &[u32; 256],
    ac_lengths: &[u8; 256],
) {
    let dc_category = category(dc_difference) as usize;
    bits.write(dc_codes[dc_category], u32::from(dc_lengths[dc_category]));
    bits.write_magnitude(dc_difference, dc_category as u32);
    let mut zero_run = 0i32;
    for zigzag_index in 1..64usize {
        let value = coefficients[zigzag[zigzag_index]];
        if value == 0 {
            zero_run += 1;
            continue;
        }
        while zero_run >= 16 {
            bits.write(ac_codes[0xF0], u32::from(ac_lengths[0xF0]));
            zero_run -= 16;
        }
        let value_category = category(value) as usize;
        let symbol = ((zero_run as usize) << 4) | value_category;
        bits.write(ac_codes[symbol], u32::from(ac_lengths[symbol]));
        bits.write_magnitude(value, value_category as u32);
        zero_run = 0;
    }
    if zero_run > 0 {
        bits.write(ac_codes[0x00], u32::from(ac_lengths[0x00]));
    }
}

fn category(value: i32) -> i32 {
    let mut magnitude = value.unsigned_abs();
    let mut category = 0i32;
    while magnitude > 0 {
        category += 1;
        magnitude >>= 1;
    }
    category
}

fn write_marker(out: &mut Vec<u8>, marker: u8) {
    out.push(0xFF);
    out.push(marker);
}

fn write_app0(out: &mut Vec<u8>) {
    write_marker(out, 0xE0);
    out.push(0);
    out.push(16);
    out.extend_from_slice(b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00");
}

fn write_dqt(out: &mut Vec<u8>, zigzag: &[usize]) {
    write_marker(out, 0xDB);
    out.push(0);
    out.push(67);
    out.push(0);
    for &index in zigzag {
        out.push(QUANTIZATION[index] as u8);
    }
}

fn write_sof0(out: &mut Vec<u8>, width: i32, height: i32) {
    write_marker(out, 0xC0);
    out.push(0);
    out.push(11);
    out.push(8);
    out.push(((height >> 8) & 0xFF) as u8);
    out.push((height & 0xFF) as u8);
    out.push(((width >> 8) & 0xFF) as u8);
    out.push((width & 0xFF) as u8);
    out.push(1);
    out.push(1);
    out.push(0x11);
    out.push(0);
}

fn write_dht(out: &mut Vec<u8>, table_info: u8, bits: &[u8], values: &[u8]) {
    write_marker(out, 0xC4);
    let length = 3 + 16 + values.len();
    out.push(((length >> 8) & 0xFF) as u8);
    out.push((length & 0xFF) as u8);
    out.push(table_info);
    out.extend_from_slice(bits);
    out.extend_from_slice(values);
}

fn write_sos(out: &mut Vec<u8>) {
    write_marker(out, 0xDA);
    out.push(0);
    out.push(8);
    out.push(1);
    out.push(1);
    out.push(0);
    out.push(0);
    out.push(63);
    out.push(0);
}

struct JpegBitWriter<'a> {
    output: &'a mut Vec<u8>,
    current: u32,
    bit_count: u32,
}

impl<'a> JpegBitWriter<'a> {
    fn new(output: &'a mut Vec<u8>) -> Self {
        Self {
            output,
            current: 0,
            bit_count: 0,
        }
    }

    fn write(&mut self, value: u32, length: u32) {
        if length == 0 {
            return;
        }
        for bit in (0..length).rev() {
            self.current = (self.current << 1) | ((value >> bit) & 1);
            self.bit_count += 1;
            if self.bit_count == 8 {
                self.emit_byte(self.current as u8);
                self.current = 0;
                self.bit_count = 0;
            }
        }
    }

    fn write_magnitude(&mut self, value: i32, length: u32) {
        if length == 0 {
            return;
        }
        let encoded = if value >= 0 {
            value as u32
        } else {
            ((value - 1) as u32) & ((1u32 << length) - 1)
        };
        self.write(encoded, length);
    }

    fn finish(&mut self) {
        if self.bit_count > 0 {
            let padding = 8 - self.bit_count;
            self.write((1u32 << padding) - 1, padding);
        }
    }

    fn emit_byte(&mut self, value: u8) {
        self.output.push(value);
        if value == 0xFF {
            self.output.push(0x00);
        }
    }
}
