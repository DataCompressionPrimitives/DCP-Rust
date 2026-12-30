use dcp::entities::bit::{Bit, BitBuffer, BitStreamCodecSupport};
use dcp::io::impls::{
    ByteArrayBitInputStream, ByteArrayBitOutputStream, ChannelBitInputStream,
    ChannelBitOutputStream,
};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::util::BitUtil;

#[test]
fn byte_array_bit_stream_roundtrip_and_metrics() {
    let mut output = ByteArrayBitOutputStream::new();
    for value in [true, false, true, true, false, false, true, true] {
        output.write_bit(Bit::value_of(value)).unwrap();
    }
    output.write_byte(0xA5).unwrap();
    output.write_bytes(&[0x01, 0x02, 0x03]).unwrap();
    output.flush_bits().unwrap();
    assert_eq!(output.metrics().bits_written(), 8 + 8 + 24);
    assert_eq!(output.metrics().bytes_written(), 4);
    assert_eq!(output.metrics().flushes(), 1);
    let bytes = output.to_byte_array().unwrap();
    assert_eq!(bytes, vec![0b1011_0011, 0xA5, 0x01, 0x02, 0x03]);

    let mut input = ByteArrayBitInputStream::new(&bytes);
    for expected in [true, false, true, true, false, false, true, true] {
        assert_eq!(input.read_bit().unwrap().value(), expected);
    }
    assert_eq!(input.read_byte().unwrap(), 0xA5);
    let mut tail = [0u8; 3];
    input.read_bytes(&mut tail).unwrap();
    assert_eq!(tail, [0x01, 0x02, 0x03]);
    assert_eq!(input.metrics().bytes_read(), 4);
    assert_eq!(input.metrics().bits_read(), 40);
}

#[test]
fn byte_array_input_reports_eof() {
    let mut input = ByteArrayBitInputStream::new(&[]);
    assert!(input.read_bit().is_err());
    assert!(input.read_byte().is_err());
}

#[test]
fn bit_util_writes_big_endian_fields() {
    let mut output = ByteArrayBitOutputStream::new();
    BitUtil::write_unsigned_long(&mut output, 0b1011, 4).unwrap();
    BitUtil::write_unsigned_long(&mut output, 0x3FF, 3).unwrap();
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert_eq!(BitUtil::read_unsigned_long(&mut input, 4).unwrap(), 0b1011);
    assert_eq!(BitUtil::read_unsigned_long(&mut input, 3).unwrap(), 0b111);
}

#[test]
fn bit_buffer_big_endian_layout_and_append() {
    let buffer = BitBuffer::from_bit_string("10110").unwrap();
    assert_eq!(buffer.size_in_bits(), 5);
    assert!(buffer.get_bit(0).unwrap().value());
    assert!(!buffer.get_bit(1).unwrap().value());
    assert_eq!(buffer.to_string(), "10110");
    let sub = buffer.sub_buffer(1, 4).unwrap();
    assert_eq!(sub.to_string(), "011");
    let appended = buffer
        .append(&BitBuffer::from_bit_string("01").unwrap())
        .unwrap();
    assert_eq!(appended.to_string(), "1011001");
    assert!(buffer.get_bit(5).is_err());
}

#[test]
fn codec_support_packs_primitives_and_little_endian() {
    let mut output = ByteArrayBitOutputStream::new();
    BitStreamCodecSupport::write_int(&mut output, -12345).unwrap();
    BitStreamCodecSupport::write_double(&mut output, 3.5).unwrap();
    BitStreamCodecSupport::write_doubles(&mut output, &[1.0, -2.0, 0.25]).unwrap();
    BitStreamCodecSupport::write_little_endian(&mut output, 0x0102_0304_0506_0708, 8).unwrap();
    let bytes = output.into_bytes().unwrap();
    let mut input = ByteArrayBitInputStream::new(&bytes);
    assert_eq!(BitStreamCodecSupport::read_int(&mut input).unwrap(), -12345);
    assert_eq!(BitStreamCodecSupport::read_double(&mut input).unwrap(), 3.5);
    assert_eq!(
        BitStreamCodecSupport::read_doubles(&mut input).unwrap(),
        vec![1.0, -2.0, 0.25]
    );
    assert_eq!(
        BitStreamCodecSupport::read_little_endian(&mut input, 8).unwrap(),
        0x0102_0304_0506_0708
    );
}

#[test]
fn channel_streams_meter_aligned_bytes() {
    let mut output = ChannelBitOutputStream::new(Vec::new());
    output.write_byte(0x12).unwrap();
    output.write_bytes(&[0x34, 0x56]).unwrap();
    output.write_bit(Bit::TRUE).unwrap();
    output.flush_bits().unwrap();
    assert_eq!(output.metrics().bytes_written(), 3);
    let bytes = output.into_inner().unwrap();
    assert_eq!(bytes, vec![0x12, 0x34, 0x56, 0x80]);

    let mut input = ChannelBitInputStream::new(bytes.as_slice());
    assert_eq!(input.read_byte().unwrap(), 0x12);
    let mut rest = [0u8; 2];
    input.read_bytes(&mut rest).unwrap();
    assert_eq!(rest, [0x34, 0x56]);
    assert!(input.read_bit().unwrap().value());
    assert_eq!(input.metrics().bytes_read(), 3);
    assert_eq!(input.metrics().bits_read(), 25);
}
