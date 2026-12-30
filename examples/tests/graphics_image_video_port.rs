use dcp::entities::bit::BitStreamCodec;
use dcp::entities::codes::{LzCodec, RangeCodec};
use dcp::entities::signal::DiscreteCosineTransform;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::util::ZigZagUtil;
use dcp_examples::common::fixture_path;
use dcp_examples::graphics::event_camera_morton_example::EventCameraMortonExample;
use dcp_examples::graphics::teapot_graph_compression_example::TeapotGraphCompressionExample;
use dcp_examples::graphics::teapot_mesh_compression_example::TeapotMeshCompressionExample;
use dcp_examples::graphics::teapot_obj::TeapotObj;
use dcp_examples::graphics::teapot_splat_fountain_example::TeapotSplatFountainExample;
use dcp_examples::graphics::teapot_splat_lod_example::TeapotSplatLodExample;
use dcp_examples::image::jpeg2000_encoder::Jpeg2000Encoder;
use dcp_examples::image::jpeg2000_example::Jpeg2000Example;
use dcp_examples::image::jpeg_encoder::JpegEncoder;
use dcp_examples::image::jpeg_encoding_example::JpegEncodingExample;
use dcp_examples::image::lvq_image_example::LvqImageExample;
use dcp_examples::image::png_decoder::PngDecoder;
use dcp_examples::image::png_decoding_example::PngDecodingExample;
use dcp_examples::image::png_writer::PngWriter;
use dcp_examples::video::mp4_bp_frame_example::Mp4BpFrameExample;
use dcp_examples::video::next_gen_video_example::NextGenVideoExample;
use dcp_examples::video::vvc_frame_codec::VvcFrameCodec;
use dcp_examples::video::vvc_frame_example::VvcFrameExample;

fn read_fixture(relative: &str) -> Vec<u8> {
    std::fs::read(fixture_path(relative)).unwrap()
}

#[test]
fn teapot_obj_loads_vertices_and_faces() {
    let mesh = TeapotObj::load().unwrap();
    assert_eq!(mesh.vertices.len(), 3644);
    assert_eq!(mesh.face_count, 6320);
    assert_eq!(mesh.faces.len(), 6320);
}

#[test]
fn event_camera_morton_coherence_and_round_trip() {
    let result = EventCameraMortonExample::run().unwrap();
    assert_eq!(result.event_count, 512);
    assert!(result.block_count > 0);
    assert!(result.morton_prefix_distance < result.temporal_prefix_distance);
    assert!(result.encoded_bytes < result.raw_bytes);
    assert!(result.round_trip);
}

#[test]
fn teapot_mesh_morton_for_round_trip() {
    let statistics = TeapotMeshCompressionExample::run().unwrap();
    assert!(statistics.vertex_count > 100);
    assert!(statistics.face_count > 100);
    assert!(statistics.round_trip);
    assert!(statistics.compressed_bytes < statistics.raw_bytes);
}

#[test]
fn teapot_graph_morton_csr_round_trip_and_rejections() {
    let result = TeapotGraphCompressionExample::run().unwrap();
    assert!(result.vertex_count > 100);
    assert!(result.triangle_count > 100);
    assert!(result.undirected_edge_count > 100);
    assert!(result.round_trip);
    assert!(result.compressed_bytes < result.raw_bytes);
    assert!(TeapotGraphCompressionExample::decode(&[]).is_err());
    assert!(TeapotGraphCompressionExample::decode(&[0u8; 4]).is_err());
    assert!(TeapotGraphCompressionExample::decode(&[0u8; 20]).is_err());
    let bad_rows = vec![vec![1, 3], vec![0, 2]];
    assert!(TeapotGraphCompressionExample::encode(&bad_rows, 4).is_err());
}

#[test]
fn teapot_splat_lod_residuals_and_wavelet_atlas() {
    let result = TeapotSplatLodExample::run().unwrap();
    assert!(result.splat_count > 100);
    assert!(result.cluster_count > 0);
    assert!(result.atlas_width > 0 && result.atlas_height > 0);
    assert!(result.residuals_exact);
    assert!(
        result.wavelet_error < 1.0e-3,
        "wavelet error too high: {}",
        result.wavelet_error
    );
}

#[test]
fn teapot_splat_fountain_progressive_reconstruction() {
    let result = TeapotSplatFountainExample::run().unwrap();
    assert_eq!(result.cluster_count, result.after_parents.point_count);
    assert_eq!(0, result.after_parents.refined_clusters);
    assert!(result.after_two_residuals.point_count > result.after_parents.point_count);
    assert_eq!(2, result.after_two_residuals.refined_clusters);
    assert_eq!(result.splat_count, result.full_recovery.point_count);
    assert_eq!(result.full_recovery.max_abs_error, 0.0);
    assert!(result.full_round_trip);
}

#[test]
fn png_round_trip_all_filters_and_invalid_input() {
    let width = 20;
    let height = 20;
    let pixels = PngDecodingExample::sample_image(width, height);
    let png = PngWriter::write_rgb(width, height, &pixels, Some(&[0, 1, 2, 3, 4])).unwrap();
    let image = PngDecoder::decode(&png).unwrap();
    assert_eq!(width, image.width);
    assert_eq!(height, image.height);
    for index in 0..pixels.len() {
        assert_eq!(pixels[index], image.argb[index] & 0xFFFFFF);
        assert_eq!(0xFF, (image.argb[index] as u32) >> 24);
    }
    assert!(png.len() > 8);
    assert!(PngDecoder::decode(&[1, 2, 3]).is_err());
    assert!(PngDecoder::decode(&png[..png.len() - 20]).is_err());
    let summary = PngDecodingExample::run().unwrap();
    assert_eq!(16, summary.width);
    assert_eq!(12, summary.height);
    assert!(summary.pixels_match);
}

#[test]
fn pngsuite_basn2c08_matches_reference_pixels() {
    let png = read_fixture("public/pngsuite/basn2c08.png");
    let decoded = PngDecoder::decode(&png).unwrap();
    assert_eq!(32, decoded.width);
    assert_eq!(32, decoded.height);
    let expected: [(usize, u32); 6] = [
        (0, 0xFFFFFFFF),
        (32 * 32 - 1, 0xFF000000),
        (16 * 32 + 16, 0xFFEFFFFF),
        (1 * 32 + 1, 0xFFFFFFDE),
        (7 * 32 + 15, 0xFFFFFF10),
        (24 * 32 + 8, 0xFFF7F7F7),
    ];
    for (index, argb) in expected {
        assert_eq!(argb as i32, decoded.argb[index]);
    }
    let mut sum_r = 0i64;
    let mut sum_g = 0i64;
    let mut sum_b = 0i64;
    for &pixel in &decoded.argb {
        let value = pixel as u32;
        assert_eq!(0xFF, value >> 24);
        sum_r += i64::from((value >> 16) & 0xFF);
        sum_g += i64::from((value >> 8) & 0xFF);
        sum_b += i64::from(value & 0xFF);
    }
    assert_eq!(195_840, sum_r);
    assert_eq!(195_840, sum_g);
    assert_eq!(195_840, sum_b);
}

#[test]
fn jpeg_encoder_produces_decodable_baseline_grayscale() {
    let width = 64;
    let height = 48;
    let pixels = JpegEncodingExample::sample_grayscale(width, height);
    let jpeg = JpegEncoder::encode(width, height, &pixels).unwrap();
    assert_eq!(0xFF, jpeg[0]);
    assert_eq!(0xD8, jpeg[1]);
    assert_eq!(0xFF, jpeg[jpeg.len() - 2]);
    assert_eq!(0xD9, jpeg[jpeg.len() - 1]);
    assert!(jpeg.len() < pixels.len());
    let decoded = decode_jpeg_gray(&jpeg);
    assert_eq!(width as usize, decoded.width);
    assert_eq!(height as usize, decoded.height);
    let mut error = 0u64;
    for index in 0..pixels.len() {
        error += (pixels[index] - i32::from(decoded.gray[index])).unsigned_abs() as u64;
    }
    let mean_error = error as f64 / pixels.len() as f64;
    assert!(
        mean_error < 12.0,
        "mean absolute error too high: {mean_error}"
    );
}

#[test]
fn jpeg_encoder_on_libjpeg_turborig_fixture() {
    let source = read_fixture("public/libjpeg-turbo/testorig.jpg");
    assert!(source.len() > 1000);
    assert_eq!(0xFF, source[0]);
    assert_eq!(0xD8, source[1]);
    let original = decode_jpeg_gray(&source);
    assert_eq!(227, original.width);
    assert_eq!(149, original.height);
    let gray: Vec<i32> = original
        .gray
        .iter()
        .map(|&value| i32::from(value))
        .collect();
    let jpeg = JpegEncoder::encode(227, 149, &gray).unwrap();
    let decoded = decode_jpeg_gray(&jpeg);
    assert_eq!(227, decoded.width);
    assert_eq!(149, decoded.height);
    let mut error = 0u64;
    for index in 0..gray.len() {
        error += (gray[index] - i32::from(decoded.gray[index])).unsigned_abs() as u64;
    }
    let mean_error = error as f64 / gray.len() as f64;
    assert!(
        mean_error < 12.0,
        "existing-image JPEG error too high: {mean_error}"
    );
    assert!(jpeg.len() < gray.len());
}

#[test]
fn jpeg2000_wavelet_round_trip_and_public_image() {
    let width = 64;
    let height = 48;
    let pixels = JpegEncodingExample::sample_grayscale(width, height);
    let encoded = Jpeg2000Encoder::encode(width, height, &pixels, 3, 6.0).unwrap();
    let decoded = Jpeg2000Encoder::decode(&encoded).unwrap();
    assert_eq!(pixels.len(), decoded.len());
    let psnr = Jpeg2000Example::psnr(&pixels, &decoded).unwrap();
    assert!(psnr > 25.0, "JPEG 2000 example PSNR too low: {psnr}");
    assert!(encoded.len() < pixels.len());
    assert!(Jpeg2000Encoder::encode(width, height, &pixels, 5, 6.0).is_err());
    assert!(Jpeg2000Encoder::decode(b"bad").is_err());

    let source = read_fixture("public/libjpeg-turbo/testorig.jpg");
    let image = decode_jpeg_gray(&source);
    let gray: Vec<i32> = image.gray.iter().map(|&value| i32::from(value)).collect();
    let crop = sample_crop(
        &gray,
        image.width,
        image.height,
        width as usize,
        height as usize,
        20,
        10,
    );
    let encoded = Jpeg2000Encoder::encode(width, height, &crop, 3, 8.0).unwrap();
    let decoded = Jpeg2000Encoder::decode(&encoded).unwrap();
    let psnr = Jpeg2000Example::psnr(&crop, &decoded).unwrap();
    assert!(psnr > 20.0, "public-image JPEG 2000 PSNR too low: {psnr}");
    assert!(encoded.len() < crop.len());
}

#[test]
fn lvq_image_round_trip_and_public_image() {
    let width = 64;
    let height = 48;
    let pixels = LvqImageExample::sample_image(width, height);
    let encoded = LvqImageExample::encode(width, height, &pixels, 4, 32, 4).unwrap();
    let decoded = LvqImageExample::decode(&encoded).unwrap();
    assert_eq!(pixels.len(), decoded.len());
    let psnr = LvqImageExample::psnr(&pixels, &decoded).unwrap();
    assert!(psnr > 20.0, "PSNR too low: {psnr}");
    assert!(encoded.len() < pixels.len() / 2);

    let source = read_fixture("public/libjpeg-turbo/testorig.jpg");
    let image = decode_jpeg_gray(&source);
    let gray: Vec<i32> = image.gray.iter().map(|&value| i32::from(value)).collect();
    let crop = sample_crop(
        &gray,
        image.width,
        image.height,
        width as usize,
        height as usize,
        20,
        10,
    );
    let encoded = LvqImageExample::encode(width, height, &crop, 4, 32, 4).unwrap();
    let decoded = LvqImageExample::decode(&encoded).unwrap();
    let psnr = LvqImageExample::psnr(&crop, &decoded).unwrap();
    assert!(psnr > 18.0, "public-image LVQ PSNR too low: {psnr}");
    assert!(encoded.len() < crop.len() / 2);
}

#[test]
fn mp4_bp_frames_round_trip_and_public_pan() {
    let mut frames = Vec::new();
    for frame in 0..8 {
        frames.push(Mp4BpFrameExample::sample_frame(frame));
    }
    let encoded = Mp4BpFrameExample::encode(&frames).unwrap();
    let decoded = Mp4BpFrameExample::decode(&encoded).unwrap();
    for index in 0..frames.len() {
        assert_eq!(frames[index], decoded[index], "frame {index}");
    }
    assert!(encoded.len() < frames.len() * 1024 / 2);
    assert!(Mp4BpFrameExample::encode(&frames[..3]).is_err());
    assert!(Mp4BpFrameExample::decode(b"bad").is_err());

    let source = read_fixture("public/libjpeg-turbo/testorig.jpg");
    let image = decode_jpeg_gray(&source);
    let gray: Vec<i32> = image.gray.iter().map(|&value| i32::from(value)).collect();
    let mut frames = Vec::new();
    for frame in 0..8i32 {
        let crop = sample_crop(
            &gray,
            image.width,
            image.height,
            32,
            32,
            frame * 3,
            frame * 2,
        );
        frames.push(crop.iter().map(|&value| value as u8).collect());
    }
    let encoded = Mp4BpFrameExample::encode(&frames).unwrap();
    let decoded = Mp4BpFrameExample::decode(&encoded).unwrap();
    for index in 0..frames.len() {
        assert_eq!(frames[index], decoded[index], "public image frame {index}");
    }
    assert!(encoded.len() < 8192);
}

#[test]
fn vvc_style_intra_frames_round_trip_and_public_image() {
    let width = 64;
    let height = 48;
    let pixels = JpegEncodingExample::sample_grayscale(width, height);
    let encoded = VvcFrameCodec::encode(width, height, &pixels, 6.0).unwrap();
    let decoded = VvcFrameCodec::decode(&encoded).unwrap();
    assert_eq!(pixels.len(), decoded.len());
    let psnr = VvcFrameExample::psnr(&pixels, &decoded).unwrap();
    assert!(psnr > 25.0, "VVC example PSNR too low: {psnr}");
    assert!(encoded.len() < pixels.len());
    assert!(VvcFrameCodec::encode(width, height, &pixels, 0.0).is_err());
    assert!(VvcFrameCodec::decode(b"bad").is_err());

    let source = read_fixture("public/libjpeg-turbo/testorig.jpg");
    let image = decode_jpeg_gray(&source);
    let gray: Vec<i32> = image.gray.iter().map(|&value| i32::from(value)).collect();
    let crop = sample_crop(
        &gray,
        image.width,
        image.height,
        width as usize,
        height as usize,
        20,
        10,
    );
    let encoded = VvcFrameCodec::encode(width, height, &crop, 8.0).unwrap();
    let decoded = VvcFrameCodec::decode(&encoded).unwrap();
    let psnr = VvcFrameExample::psnr(&crop, &decoded).unwrap();
    assert!(psnr > 20.0, "public-image VVC PSNR too low: {psnr}");
    assert!(encoded.len() < crop.len());
    let summary = VvcFrameExample::run().unwrap();
    assert!(summary.psnr > 25.0);
}

#[test]
fn next_gen_video_pipeline_combines_all_components() {
    let result = NextGenVideoExample::run().unwrap();
    assert_eq!(8, result.frame_count);
    assert!(result.mp4_exact);
    assert!(result.mp4_bytes > 0);
    assert_eq!(32 * 32, result.latent_values);
    assert!(result.latent_max_error >= 0);
    assert_eq!(32 * 32, result.grain_samples);
    assert!(
        result.vvc_psnr > 18.0,
        "VVC PSNR too low: {}",
        result.vvc_psnr
    );
}

#[test]
fn public_video_and_image_fixtures_round_trip_with_core_codecs() {
    let mp4 = read_fixture("public/videolan/90rotation.mp4");
    assert!(mp4.len() > 1000);
    assert_eq!(b"ftyp", &mp4[4..8]);
    assert!(round_trip_core_codecs(&mp4));

    let vvc = read_fixture("public/videolan/bbb_360p.vvc");
    assert!(vvc.len() > 1000);
    assert!(vvc.windows(4).any(|window| window == [0, 0, 0, 1]));
    assert!(round_trip_core_codecs(&vvc));

    let j2k = read_fixture("public/openjpeg/gray.j2k");
    assert!(j2k.len() > 20);
    assert_eq!(0xFF, j2k[0]);
    assert_eq!(0x4F, j2k[1]);
    assert!(round_trip_core_codecs(&j2k));

    let jpeg = read_fixture("public/libjpeg-turbo/testorig.jpg");
    assert!(jpeg.len() > 1000);
    assert_eq!(0xFF, jpeg[0]);
    assert_eq!(0xD8, jpeg[1]);
    assert!(round_trip_core_codecs(&jpeg));
}

fn round_trip_core_codecs(payload: &[u8]) -> bool {
    let codecs: [&dyn BitStreamCodec<Option<i64>>; 2] = [&RangeCodec, &LzCodec];
    for codec in codecs {
        let mut encoded = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(payload);
        codec
            .encode_to(&mut encoded, &mut input, Some(payload.len() as i64))
            .unwrap();
        let encoded = encoded.into_bytes().unwrap();
        let mut output = ByteArrayBitOutputStream::new();
        let mut input = ByteArrayBitInputStream::new(&encoded);
        codec
            .decode_from(&mut input, &mut output, Some(payload.len() as i64))
            .unwrap();
        if output.into_bytes().unwrap() != payload {
            return false;
        }
    }
    true
}

fn sample_crop(
    source: &[i32],
    source_width: usize,
    source_height: usize,
    target_width: usize,
    target_height: usize,
    offset_x: i32,
    offset_y: i32,
) -> Vec<i32> {
    let mut result = vec![0i32; target_width * target_height];
    for y in 0..target_height {
        for x in 0..target_width {
            let sx = (source_width as i32 - 1).min((offset_x + x as i32).max(0)) as usize;
            let sy = (source_height as i32 - 1).min((offset_y + y as i32).max(0)) as usize;
            result[y * target_width + x] = source[sy * source_width + sx];
        }
    }
    result
}

struct DecodedJpeg {
    width: usize,
    height: usize,
    gray: Vec<u8>,
}

fn decode_jpeg_gray(data: &[u8]) -> DecodedJpeg {
    let image = decode_jpeg_rgb(data);
    let mut gray = vec![0u8; image.width * image.height];
    for index in 0..gray.len() {
        let r = i32::from(image.rgb[index][0]);
        let g = i32::from(image.rgb[index][1]);
        let b = i32::from(image.rgb[index][2]);
        gray[index] = ((299 * r + 587 * g + 114 * b + 500) / 1000) as u8;
    }
    DecodedJpeg {
        width: image.width,
        height: image.height,
        gray,
    }
}

struct DecodedRgb {
    width: usize,
    height: usize,
    rgb: Vec<[u8; 3]>,
}

#[derive(Clone)]
struct JpegComponent {
    id: u8,
    h: usize,
    v: usize,
    quant_id: usize,
}

struct ScanComponent {
    comp_index: usize,
    dc_id: usize,
    ac_id: usize,
}

struct Huffman {
    by_length: Vec<Vec<(u32, u8)>>,
}

impl Huffman {
    fn build(counts: &[u8], values: &[u8]) -> Self {
        let mut by_length = vec![Vec::new(); 17];
        let mut code = 0u32;
        let mut value_index = 0usize;
        for length in 1..=16usize {
            for _ in 0..counts[length - 1] {
                let symbol = values[value_index];
                value_index += 1;
                by_length[length].push((code, symbol));
                code += 1;
            }
            code <<= 1;
        }
        Self { by_length }
    }

    fn decode(&self, reader: &mut EntropyReader<'_>) -> Result<u8, ()> {
        let mut code = 0u32;
        for length in 1..=16usize {
            code = (code << 1) | u32::from(reader.read_bit()?);
            for &(candidate, symbol) in &self.by_length[length] {
                if candidate == code {
                    return Ok(symbol);
                }
            }
        }
        Err(())
    }
}

struct EntropyReader<'a> {
    data: &'a [u8],
    pos: usize,
    current: u8,
    bits_left: u8,
}

impl<'a> EntropyReader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self {
            data,
            pos,
            current: 0,
            bits_left: 0,
        }
    }

    fn read_entropy_byte(&mut self) -> Result<u8, ()> {
        if self.pos >= self.data.len() {
            return Err(());
        }
        let mut byte = self.data[self.pos];
        self.pos += 1;
        if byte == 0xFF {
            while self.pos < self.data.len() && self.data[self.pos] == 0xFF {
                self.pos += 1;
            }
            if self.pos >= self.data.len() {
                return Err(());
            }
            let next = self.data[self.pos];
            self.pos += 1;
            if next == 0x00 {
                byte = 0xFF;
            } else {
                return Err(());
            }
        }
        Ok(byte)
    }

    fn read_bit(&mut self) -> Result<u8, ()> {
        if self.bits_left == 0 {
            self.current = self.read_entropy_byte()?;
            self.bits_left = 8;
        }
        let bit = (self.current >> (self.bits_left - 1)) & 1;
        self.bits_left -= 1;
        Ok(bit)
    }

    fn read_bits(&mut self, count: usize) -> Result<u32, ()> {
        let mut value = 0u32;
        for _ in 0..count {
            value = (value << 1) | u32::from(self.read_bit()?);
        }
        Ok(value)
    }
}

fn be_u16(data: &[u8], offset: usize) -> usize {
    ((usize::from(data[offset])) << 8) | usize::from(data[offset + 1])
}

fn decode_jpeg_rgb(data: &[u8]) -> DecodedRgb {
    assert_eq!(&data[..2], &[0xFF, 0xD8]);
    let mut quant_tables: Vec<[u16; 64]> = vec![[0; 64]; 4];
    let mut dc_tables: Vec<Option<Huffman>> = (0..4).map(|_| None).collect();
    let mut ac_tables: Vec<Option<Huffman>> = (0..4).map(|_| None).collect();
    let mut components: Vec<JpegComponent> = Vec::new();
    let mut width = 0usize;
    let mut height = 0usize;
    let mut scan_components: Vec<ScanComponent> = Vec::new();
    let mut entropy_start = 0usize;
    let mut pos = 2usize;
    while pos + 1 < data.len() {
        if data[pos] != 0xFF {
            pos += 1;
            continue;
        }
        let mut marker_pos = pos + 1;
        while marker_pos < data.len() && data[marker_pos] == 0xFF {
            marker_pos += 1;
        }
        if marker_pos >= data.len() {
            break;
        }
        let marker = data[marker_pos];
        pos = marker_pos + 1;
        if marker == 0xD9 {
            break;
        }
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            continue;
        }
        if pos + 2 > data.len() {
            break;
        }
        let length = be_u16(data, pos);
        let payload_start = pos + 2;
        let payload_end = pos + length;
        assert!(payload_end <= data.len(), "truncated JPEG segment");
        let payload = &data[payload_start..payload_end];
        match marker {
            0xDB => {
                let mut index = 0usize;
                while index < payload.len() {
                    let info = payload[index];
                    index += 1;
                    let precision = info >> 4;
                    let table_id = (info & 0x0F) as usize;
                    let table = &mut quant_tables[table_id];
                    for slot in table.iter_mut() {
                        if precision == 0 {
                            *slot = u16::from(payload[index]);
                            index += 1;
                        } else {
                            *slot = u16::from_be_bytes([payload[index], payload[index + 1]]);
                            index += 2;
                        }
                    }
                }
            }
            0xC4 => {
                let mut index = 0usize;
                while index < payload.len() {
                    let info = payload[index];
                    index += 1;
                    let class = info >> 4;
                    let table_id = (info & 0x0F) as usize;
                    let counts = &payload[index..index + 16];
                    index += 16;
                    let total: usize = counts.iter().map(|&value| usize::from(value)).sum();
                    let values = &payload[index..index + total];
                    index += total;
                    let table = Huffman::build(counts, values);
                    if class == 0 {
                        dc_tables[table_id] = Some(table);
                    } else {
                        ac_tables[table_id] = Some(table);
                    }
                }
            }
            0xC0 => {
                assert_eq!(8, payload[0]);
                height = be_u16(payload, 1);
                width = be_u16(payload, 3);
                let count = payload[5] as usize;
                for component in 0..count {
                    let offset = 6 + component * 3;
                    let sampling = payload[offset + 1];
                    components.push(JpegComponent {
                        id: payload[offset],
                        h: usize::from(sampling >> 4),
                        v: usize::from(sampling & 0x0F),
                        quant_id: payload[offset + 2] as usize,
                    });
                }
            }
            0xDA => {
                let count = payload[0] as usize;
                for scan in 0..count {
                    let offset = 1 + scan * 2;
                    let component_id = payload[offset];
                    let tables = payload[offset + 1];
                    let comp_index = components
                        .iter()
                        .position(|component| component.id == component_id)
                        .expect("scan component exists");
                    scan_components.push(ScanComponent {
                        comp_index,
                        dc_id: usize::from(tables >> 4),
                        ac_id: usize::from(tables & 0x0F),
                    });
                }
                entropy_start = payload_end;
                break;
            }
            _ => {}
        }
        pos = payload_end;
    }
    let zigzag = ZigZagUtil::zigzag_order(8).unwrap();
    let max_h = components
        .iter()
        .map(|component| component.h)
        .max()
        .unwrap();
    let max_v = components
        .iter()
        .map(|component| component.v)
        .max()
        .unwrap();
    let mcu_x_count = (width + max_h * 8 - 1) / (max_h * 8);
    let mcu_y_count = (height + max_v * 8 - 1) / (max_v * 8);
    let mut plane_widths = Vec::new();
    let mut plane_heights = Vec::new();
    let mut planes: Vec<Vec<u8>> = Vec::new();
    for component in &components {
        let plane_width = mcu_x_count * component.h * 8;
        let plane_height = mcu_y_count * component.v * 8;
        plane_widths.push(plane_width);
        plane_heights.push(plane_height);
        planes.push(vec![0u8; plane_width * plane_height]);
    }
    let mut predictors = vec![0i32; components.len()];
    let mut reader = EntropyReader::new(data, entropy_start);
    for mcu_y in 0..mcu_y_count {
        for mcu_x in 0..mcu_x_count {
            for scan in &scan_components {
                let component = &components[scan.comp_index];
                let dc_table = dc_tables[scan.dc_id].as_ref().expect("DC table");
                let ac_table = ac_tables[scan.ac_id].as_ref().expect("AC table");
                let quant = &quant_tables[component.quant_id];
                for v in 0..component.v {
                    for h in 0..component.h {
                        let block = decode_jpeg_block(
                            &mut reader,
                            dc_table,
                            ac_table,
                            quant,
                            &zigzag,
                            &mut predictors[scan.comp_index],
                        );
                        let block_x = (mcu_x * component.h + h) * 8;
                        let block_y = (mcu_y * component.v + v) * 8;
                        let plane_width = plane_widths[scan.comp_index];
                        let plane = &mut planes[scan.comp_index];
                        for row in 0..8 {
                            for column in 0..8 {
                                plane[(block_y + row) * plane_width + block_x + column] =
                                    block[row * 8 + column];
                            }
                        }
                    }
                }
            }
        }
    }
    let mut rgb = vec![[0u8; 3]; width * height];
    for y in 0..height {
        for x in 0..width {
            if components.len() == 1 {
                let value = sample_plane(
                    &planes[0],
                    plane_widths[0],
                    plane_heights[0],
                    x,
                    y,
                    1,
                    1,
                    max_h,
                    max_v,
                );
                rgb[y * width + x] = [value, value, value];
            } else {
                let luma = f64::from(sample_plane(
                    &planes[0],
                    plane_widths[0],
                    plane_heights[0],
                    x,
                    y,
                    components[0].h,
                    components[0].v,
                    max_h,
                    max_v,
                ));
                let cb = f64::from(sample_plane(
                    &planes[1],
                    plane_widths[1],
                    plane_heights[1],
                    x,
                    y,
                    components[1].h,
                    components[1].v,
                    max_h,
                    max_v,
                )) - 128.0;
                let cr = f64::from(sample_plane(
                    &planes[2],
                    plane_widths[2],
                    plane_heights[2],
                    x,
                    y,
                    components[2].h,
                    components[2].v,
                    max_h,
                    max_v,
                )) - 128.0;
                let r = luma + 1.402 * cr;
                let g = luma - 0.344_136 * cb - 0.714_136 * cr;
                let b = luma + 1.772 * cb;
                rgb[y * width + x] = [
                    clamp_jpeg_sample(r),
                    clamp_jpeg_sample(g),
                    clamp_jpeg_sample(b),
                ];
            }
        }
    }
    DecodedRgb { width, height, rgb }
}

fn sample_plane(
    plane: &[u8],
    plane_width: usize,
    plane_height: usize,
    x: usize,
    y: usize,
    h: usize,
    v: usize,
    max_h: usize,
    max_v: usize,
) -> u8 {
    let sx = (x * h / max_h).min(plane_width - 1);
    let sy = (y * v / max_v).min(plane_height - 1);
    plane[sy * plane_width + sx]
}

fn clamp_jpeg_sample(value: f64) -> u8 {
    (value + 0.5).floor().max(0.0).min(255.0) as u8
}

fn decode_jpeg_block(
    reader: &mut EntropyReader<'_>,
    dc_table: &Huffman,
    ac_table: &Huffman,
    quant: &[u16; 64],
    zigzag: &[usize],
    predictor: &mut i32,
) -> [u8; 64] {
    let mut coefficients = [0.0f64; 64];
    let dc_symbol = dc_table.decode(reader).unwrap() as usize;
    let dc_difference = if dc_symbol == 0 {
        0
    } else {
        let bits = reader.read_bits(dc_symbol).unwrap();
        extend_jpeg_amplitude(bits, dc_symbol)
    };
    *predictor += dc_difference;
    coefficients[0] = f64::from(*predictor) * f64::from(quant[0]);
    let mut k = 1usize;
    while k < 64 {
        let symbol = ac_table.decode(reader).unwrap();
        let run = usize::from(symbol >> 4);
        let size = usize::from(symbol & 0x0F);
        if size == 0 {
            if run == 15 {
                k += 16;
                continue;
            }
            break;
        }
        k += run;
        if k >= 64 {
            break;
        }
        let bits = reader.read_bits(size).unwrap();
        let value = extend_jpeg_amplitude(bits, size);
        coefficients[zigzag[k]] = f64::from(value) * f64::from(quant[k]);
        k += 1;
    }
    let spatial = DiscreteCosineTransform::inverse_2d(&coefficients, 8).unwrap();
    let mut block = [0u8; 64];
    for index in 0..64 {
        block[index] = clamp_jpeg_sample(spatial[index] + 128.0);
    }
    block
}

fn extend_jpeg_amplitude(bits: u32, size: usize) -> i32 {
    let value = bits as i32;
    if size > 0 && bits < (1u32 << (size - 1)) {
        value - ((1i32 << size) - 1)
    } else {
        value
    }
}
