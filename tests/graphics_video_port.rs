use dcp::entities::graphics::{
    BlendshapeMask, GaussianSplatLod, GaussianSplatLodCluster, GaussianSplatLodSplat,
    MeshletClusterPage, Morton3D, MotionMatchingIndex, OctahedralNormal, OctahedralNormalTransform,
    PoseSpaceDeformation, QuaternionSpline, SmallestThreeQuaternion,
    SmallestThreeQuaternionTransform, SphericalHarmonicProbe, SplatAttributeAtlas,
    TextureBlockTranscoder, TextureBlockTranscoderFormat, VirtualTextureMipDelta,
};
use dcp::entities::transform::BitStreamTransform;
use dcp::entities::video::{FilmGrainSideChannel, LatentTemporalConditioner};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};

fn write_be_f32(output: &mut dyn BitOutputStream, value: f32) {
    output.write_bytes(&value.to_bits().to_be_bytes()).unwrap();
}

fn read_be_f32(input: &mut dyn BitInputStream) -> f32 {
    let mut bytes = [0u8; 4];
    input.read_bytes(&mut bytes).unwrap();
    f32::from_bits(u32::from_be_bytes(bytes))
}

#[test]
fn blendshape_masks() {
    let groups = vec![vec![0, 1], vec![2, 3, 4]];
    assert!(BlendshapeMask::is_valid(0, &groups).unwrap());
    assert!(BlendshapeMask::is_valid((1 << 0) | (1 << 4), &groups).unwrap());
    assert!(!BlendshapeMask::is_valid((1 << 0) | (1 << 1), &groups).unwrap());
    assert_eq!(
        BlendshapeMask::enforce((1 << 0) | (1 << 1) | (1 << 2) | (1 << 4), &groups).unwrap(),
        (1 << 0) | (1 << 2)
    );
    assert_eq!(
        BlendshapeMask::combine(1 << 0, (1 << 1) | (1 << 2), &groups).unwrap(),
        (1 << 0) | (1 << 2)
    );
    assert!(BlendshapeMask::is_valid(-1, &groups).is_err());
    assert!(BlendshapeMask::is_valid(0, &[vec![]]).is_err());
    assert!(BlendshapeMask::is_valid(0, &[vec![-1]]).is_err());
    assert!(BlendshapeMask::is_valid(0, &[vec![31]]).is_err());
    assert!(BlendshapeMask::is_valid(0, &[vec![1, 1]]).is_err());
    assert!(BlendshapeMask::combine(-1, 0, &groups).is_err());
    assert!(BlendshapeMask::combine(0, -1, &groups).is_err());
}

#[test]
fn morton_encode_decode_and_sort() {
    let points = [
        [0, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
        [(1 << 21) - 1, (1 << 20) - 1, (1 << 19) - 1],
    ];
    for point in points {
        let code = Morton3D::encode(point[0], point[1], point[2]).unwrap();
        assert_eq!(Morton3D::decode(code).unwrap(), point.to_vec());
    }
    let x = [3, 0, 1, 2];
    let y = [0, 1, 0, 1];
    let z = [0, 1, 2, 0];
    let order = Morton3D::sort_order(&x, &y, &z).unwrap();
    assert_eq!(order.len(), 4);
    let mut previous = -1i64;
    for &index in &order {
        let code = Morton3D::encode(x[index], y[index], z[index]).unwrap();
        assert!(code >= previous);
        previous = code;
    }
    assert_eq!(order, vec![1, 0, 3, 2]);
    assert!(Morton3D::sort_order(&[], &[], &[]).unwrap().is_empty());
    assert!(Morton3D::encode(-1, 0, 0).is_err());
    assert!(Morton3D::encode(1 << 21, 0, 0).is_err());
    assert!(Morton3D::decode(-1).is_err());
    assert!(Morton3D::sort_order(&[0], &[0, 1], &[0]).is_err());
}

#[test]
fn gaussian_splat_morton_sort_and_lod_residuals() {
    let splats = vec![
        GaussianSplatLodSplat::new(&[3.0, 0.0, 1.0], &[1.0, 1.0, 1.0], 1, 0.5, &[1.0, 2.0, 3.0])
            .unwrap(),
        GaussianSplatLodSplat::new(&[0.0, 0.0, 0.0], &[2.0, 2.0, 2.0], 2, 0.8, &[2.0, 4.0, 6.0])
            .unwrap(),
        GaussianSplatLodSplat::new(&[1.0, 2.0, 3.0], &[3.0, 3.0, 3.0], 3, 0.3, &[3.0, 6.0, 9.0])
            .unwrap(),
        GaussianSplatLodSplat::new(
            &[2.0, 1.0, 2.0],
            &[4.0, 4.0, 4.0],
            4,
            0.9,
            &[4.0, 8.0, 12.0],
        )
        .unwrap(),
    ];
    let sorted = GaussianSplatLod::sort_by_morton(&splats).unwrap();
    assert_eq!(sorted.len(), 4);
    let clusters: Vec<GaussianSplatLodCluster> =
        GaussianSplatLod::build_clusters(&splats, 2).unwrap();
    assert_eq!(clusters.len(), 2);
    for cluster in &clusters {
        assert_eq!(cluster.child_count(), 2);
        let reconstructed = cluster.reconstruct_child_positions();
        let children = cluster.children();
        for child in 0..children.len() {
            let original_position = children[child].position();
            assert_eq!(original_position, reconstructed[child]);
            assert_eq!(reconstructed[child].len(), 3);
        }
        assert_eq!(cluster.position_residuals()[0].len(), 3);
    }
    assert!(GaussianSplatLod::build_clusters(&[], 2).unwrap().is_empty());
    assert!(GaussianSplatLod::build_clusters(&splats, 0).is_err());

    let mut position = splats[0].position();
    position[0] = 99.0;
    assert_eq!(splats[0].position()[0], 3.0);
    assert!(GaussianSplatLodSplat::new(&[0.0, 0.0], &[1.0, 1.0, 1.0], 0, 0.5, &[0.0]).is_err());
    assert!(GaussianSplatLodSplat::new(&[0.0, 0.0, 0.0], &[1.0, 1.0, 1.0], 0, 0.5, &[]).is_ok());
    let mismatched = vec![
        GaussianSplatLodSplat::new(&[0.0; 3], &[0.0; 3], 0, 0.5, &[0.0, 0.0]).unwrap(),
        GaussianSplatLodSplat::new(&[0.0; 3], &[0.0; 3], 0, 0.5, &[0.0, 0.0, 0.0]).unwrap(),
    ];
    assert!(GaussianSplatLod::build_clusters(&mismatched, 2).is_err());
}

#[test]
fn quaternion_spline_slerp() {
    let identity = [0.0f32, 0.0, 0.0, 1.0];
    let rotation = [
        0.0f32,
        (std::f64::consts::PI / 4.0).sin() as f32,
        0.0,
        (std::f64::consts::PI / 4.0).cos() as f32,
    ];
    let start = QuaternionSpline::slerp(&identity, &rotation, 0.0).unwrap();
    for index in 0..4 {
        assert!((start[index] - identity[index]).abs() < 1.0e-5);
    }
    let end = QuaternionSpline::slerp(&identity, &rotation, 1.0).unwrap();
    for index in 0..4 {
        assert!((end[index] - rotation[index]).abs() < 1.0e-5);
    }
    let halfway = QuaternionSpline::slerp(&identity, &rotation, 0.5).unwrap();
    let norm = (halfway.iter().map(|value| value * value).sum::<f32>()).sqrt();
    assert!((norm - 1.0).abs() < 1.0e-5);
    assert!(halfway[1] > 0.0 && halfway[3] > 0.0);
    let negated = [0.0f32, -rotation[1], 0.0, -rotation[3]];
    let same_arc = QuaternionSpline::slerp(&identity, &negated, 0.5).unwrap();
    assert!((halfway[1] - same_arc[1]).abs() < 1.0e-5);
    assert!((halfway[3] - same_arc[3]).abs() < 1.0e-5);
    assert!(QuaternionSpline::slerp(&identity, &[0.0; 3], 0.5).is_err());
    assert!(QuaternionSpline::slerp(&identity, &rotation, -0.1).is_err());
    assert!(QuaternionSpline::slerp(&identity, &rotation, 1.1).is_err());
    assert!(QuaternionSpline::slerp(&[0.0; 4], &rotation, 0.5).is_err());
}

#[test]
fn smallest_three_quaternion_accuracy_and_validation() {
    let quaternions: [[f32; 4]; 6] = [
        [0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.5, 0.5, 0.5, 0.5],
        [0.1, -0.3, 0.7, -0.5],
        [
            -std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
            0.0,
            0.0,
        ],
        [0.0, 0.0, 0.999, 0.04],
    ];
    let expected_packed = [
        -2145384445i32,
        -2145384445,
        -629760604,
        491862330,
        -2145386496,
        -2027943934,
    ];
    for (q, &expected) in quaternions.into_iter().zip(expected_packed.iter()) {
        let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        let packed =
            SmallestThreeQuaternion::pack(q[0] / norm, q[1] / norm, q[2] / norm, q[3] / norm)
                .unwrap();
        assert_eq!(packed, expected);
        let unpacked = SmallestThreeQuaternion::unpack(packed);
        let dot =
            (unpacked[0] * q[0] + unpacked[1] * q[1] + unpacked[2] * q[2] + unpacked[3] * q[3])
                .abs()
                / norm;
        assert!(dot > 0.995, "Quaternion dot too low: {dot}");
        let unpacked_norm = (unpacked.iter().map(|value| value * value).sum::<f32>()).sqrt();
        assert!((unpacked_norm - 1.0).abs() < 0.01);
    }
    assert!(SmallestThreeQuaternion::pack(0.0, 0.0, 0.0, 0.0).is_err());
    assert!(SmallestThreeQuaternion::pack(f32::NAN, 0.0, 0.0, 1.0).is_err());
}

#[test]
fn octahedral_normal_accuracy_and_validation() {
    let normals: [[f32; 3]; 8] = [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.48, -0.64, 0.6],
        [-0.3, 0.4, -0.8660254],
    ];
    let expected_packed = [
        524800, 1048575, 525311, 524288, 1048064, 512, 329358, 947331,
    ];
    for (normal, &expected) in normals.into_iter().zip(expected_packed.iter()) {
        let packed = OctahedralNormal::pack(normal[0], normal[1], normal[2], 10).unwrap();
        assert_eq!(packed, expected);
        let unpacked = OctahedralNormal::unpack(packed, 10).unwrap();
        let dot = unpacked[0] * normal[0] + unpacked[1] * normal[1] + unpacked[2] * normal[2];
        assert!(dot > 0.999, "Normal dot too low: {dot}");
    }
    let zero =
        OctahedralNormal::unpack(OctahedralNormal::pack(0.0, 0.0, 0.0, 10).unwrap(), 10).unwrap();
    assert!((zero[2] - 1.0).abs() < 0.01);
    assert!(OctahedralNormal::pack(0.0, 0.0, 1.0, 1).is_err());
    assert!(OctahedralNormal::unpack(0, 16).is_err());
    assert!(OctahedralNormal::pack(f32::NAN, 0.0, 1.0, 8).is_err());
}

#[test]
fn quaternion_and_octahedral_transforms_roundtrip() {
    let quaternions: [[f32; 4]; 3] = [
        [0.0, 0.0, 0.0, 1.0],
        [0.2, -0.4, 0.6, 0.66],
        [0.5, 0.5, 0.5, 0.5],
    ];
    let mut output = ByteArrayBitOutputStream::new();
    for q in quaternions {
        for value in q {
            write_be_f32(&mut output, value);
        }
    }
    let quaternion_bytes = output.into_bytes().unwrap();
    let transform = SmallestThreeQuaternionTransform::new();
    let mut packed_output = ByteArrayBitOutputStream::new();
    transform
        .forward(
            &mut packed_output,
            &mut ByteArrayBitInputStream::new(&quaternion_bytes),
            Some(quaternions.len() as i64),
        )
        .unwrap();
    let packed = packed_output.into_bytes().unwrap();
    assert_eq!(packed.len(), quaternions.len() * 4);
    let mut restored_output = ByteArrayBitOutputStream::new();
    transform
        .inverse(
            &mut restored_output,
            &mut ByteArrayBitInputStream::new(&packed),
            Some(quaternions.len() as i64),
        )
        .unwrap();
    let restored = restored_output.into_bytes().unwrap();
    assert_eq!(restored.len(), quaternion_bytes.len());
    let mut input = ByteArrayBitInputStream::new(&restored);
    for q in quaternions {
        let mut dot = 0.0f64;
        for value in q {
            dot += f64::from(value) * f64::from(read_be_f32(&mut input));
        }
        assert!(dot.abs() > 0.995);
    }
    let mut sink = ByteArrayBitOutputStream::new();
    assert!(transform
        .forward(
            &mut sink,
            &mut ByteArrayBitInputStream::new(&quaternion_bytes),
            None
        )
        .is_err());
    assert!(transform
        .forward(
            &mut sink,
            &mut ByteArrayBitInputStream::new(&quaternion_bytes),
            Some(-1)
        )
        .is_err());

    let normals: [[f32; 3]; 3] = [[0.0, 0.0, 1.0], [0.48, -0.64, 0.6], [-0.3, 0.4, -0.8660254]];
    let mut normal_output = ByteArrayBitOutputStream::new();
    for normal in normals {
        for value in normal {
            write_be_f32(&mut normal_output, value);
        }
    }
    let normal_bytes = normal_output.into_bytes().unwrap();
    let normal_transform = OctahedralNormalTransform::new();
    assert_eq!(normal_transform.bits_per_component(), 10);
    assert!(OctahedralNormalTransform::with_bits(1).is_err());
    assert!(OctahedralNormalTransform::with_bits(16).is_err());
    let mut packed_normals_output = ByteArrayBitOutputStream::new();
    normal_transform
        .forward(
            &mut packed_normals_output,
            &mut ByteArrayBitInputStream::new(&normal_bytes),
            Some(normals.len() as i64),
        )
        .unwrap();
    let packed_normals = packed_normals_output.into_bytes().unwrap();
    assert_eq!(packed_normals.len(), normals.len() * 4);
    assert_eq!(
        packed_normals,
        vec![0, 8, 2, 0, 0, 5, 6, 142, 0, 14, 116, 131]
    );
    assert_eq!(
        packed,
        vec![128, 32, 8, 3, 236, 141, 234, 67, 218, 118, 157, 164]
    );
    let mut restored_normals_output = ByteArrayBitOutputStream::new();
    normal_transform
        .inverse(
            &mut restored_normals_output,
            &mut ByteArrayBitInputStream::new(&packed_normals),
            Some(normals.len() as i64),
        )
        .unwrap();
    let restored_normals = restored_normals_output.into_bytes().unwrap();
    assert_eq!(restored_normals.len(), normal_bytes.len());
    let mut normal_input = ByteArrayBitInputStream::new(&restored_normals);
    for normal in normals {
        let mut dot = 0.0f32;
        for value in normal {
            dot += value * read_be_f32(&mut normal_input);
        }
        assert!(dot > 0.995);
    }
}

#[test]
fn motion_matching_index_and_spherical_probe() {
    let index = MotionMatchingIndex::new(&[
        vec![0.0f32, 0.0],
        vec![1.0, 0.0],
        vec![4.0, 5.0],
        vec![1.0, 1.0],
    ])
    .unwrap();
    assert_eq!(index.size(), 4);
    assert_eq!(index.dimensions(), 2);
    let nearest = index.find_nearest(&[0.9, 0.1]).unwrap();
    assert_eq!(nearest.index(), 1);
    assert!((nearest.distance() - 0.02f64.sqrt()).abs() < 1.0e-6);
    let tie = index.find_nearest(&[0.5, 0.0]).unwrap();
    assert_eq!(tie.index(), 0);
    assert!(MotionMatchingIndex::new(&[]).is_err());
    assert!(MotionMatchingIndex::new(&[vec![]]).is_err());
    assert!(MotionMatchingIndex::new(&[vec![1.0], vec![1.0, 2.0]]).is_err());
    assert!(MotionMatchingIndex::new(&[vec![f32::NAN]]).is_err());
    assert!(index.find_nearest(&[1.0]).is_err());
    assert!(index.find_nearest(&[f32::NAN, 0.0]).is_err());

    let dc = [1.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let constant_probe = SphericalHarmonicProbe::new(&dc).unwrap();
    assert!(
        (constant_probe.evaluate(0.0, 0.0, 1.0).unwrap() - 0.28209479177387814).abs() < 1.0e-12
    );
    let directional = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let probe = SphericalHarmonicProbe::new(&directional).unwrap();
    let along_x = probe.evaluate(1.0, 0.0, 0.0).unwrap();
    let opposite = probe.evaluate(-1.0, 0.0, 0.0).unwrap();
    assert!((along_x + opposite).abs() < 1.0e-12);
    assert!(along_x > 0.0);
    assert!(SphericalHarmonicProbe::new(&[0.0; 8]).is_err());
    assert!(
        SphericalHarmonicProbe::new(&[f32::NAN, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]).is_err()
    );
    assert!(probe.evaluate(f32::NAN, 0.0, 0.0).is_err());
    assert!(probe.evaluate(0.0, 0.0, 0.0).is_err());
    let mut copy = constant_probe.coefficients();
    copy[0] = 99.0;
    assert_eq!(constant_probe.coefficients()[0], 1.0);
}

#[test]
fn splat_attribute_atlas_wavelet_and_validation() {
    let splats = vec![
        GaussianSplatLodSplat::new(&[1.0, 2.0, 3.0], &[0.1, 0.2, 0.3], 1, 0.5, &[1.0, 2.0, 3.0])
            .unwrap(),
        GaussianSplatLodSplat::new(&[2.0, 3.0, 4.0], &[0.4, 0.5, 0.6], 2, 0.7, &[4.0, 5.0, 6.0])
            .unwrap(),
        GaussianSplatLodSplat::new(&[3.0, 4.0, 5.0], &[0.7, 0.8, 0.9], 3, 0.9, &[7.0, 8.0, 9.0])
            .unwrap(),
    ];
    let atlas = SplatAttributeAtlas::from_splats(&splats).unwrap();
    assert_eq!(atlas.channels(), 10);
    assert_eq!(atlas.width(), 2);
    assert_eq!(atlas.height(), 2);
    let forward = atlas.wavelet_forward().unwrap();
    let inverse = forward.wavelet_inverse().unwrap();
    for channel in 0..atlas.channels() {
        let original = atlas.plane(channel).unwrap();
        let restored = inverse.plane(channel).unwrap();
        for index in 0..original.len() {
            assert!((original[index] - restored[index]).abs() < 0.01);
        }
        let mut copy = atlas.plane(channel).unwrap();
        copy[0] = 99.0;
        assert_ne!(atlas.plane(channel).unwrap()[0], 99.0);
    }
    // Odd-length plane remains byte-for-byte unchanged.
    let odd = SplatAttributeAtlas::new(3, 1, 1, &[vec![1.5, -2.25, 3.75]]).unwrap();
    assert_eq!(
        odd.wavelet_forward().unwrap().plane(0).unwrap(),
        vec![1.5, -2.25, 3.75]
    );
    // Empty splats still yield a 1x1 atlas.
    let empty = SplatAttributeAtlas::from_splats(&[]).unwrap();
    assert_eq!(
        (empty.width(), empty.height(), empty.channels()),
        (1, 1, 10)
    );
    assert!(SplatAttributeAtlas::new(0, 1, 1, &[vec![0.0]]).is_err());
    assert!(SplatAttributeAtlas::new(1, 1, 0, &[]).is_err());
    assert!(SplatAttributeAtlas::new(1, 1, 1, &[vec![1.0, 2.0]]).is_err());
    assert!(atlas.plane(-1).is_err());
    assert!(atlas.plane(10).is_err());
}

#[test]
fn meshlet_page_local_indices_and_positions() {
    let global_indices = [10, 11, 10, 12];
    let mut global_positions = vec![0.0f32; 39];
    for vertex in 0..13usize {
        global_positions[vertex * 3] = vertex as f32;
        global_positions[vertex * 3 + 1] = vertex as f32 * 2.0;
        global_positions[vertex * 3 + 2] = vertex as f32 * -1.0;
    }
    let page = MeshletClusterPage::build(3, 4, &global_indices, &global_positions).unwrap();
    assert_eq!(page.page_id(), 3);
    assert_eq!(page.vertex_count(), 3);
    assert_eq!(page.local_indices(), vec![0, 1, 0, 2]);
    assert_eq!(page.predictors(), vec![0, 1, 0, 2]);
    assert_eq!(page.position(1).unwrap(), vec![11.0, 22.0, -11.0]);
    assert_eq!(page.position(2).unwrap(), vec![12.0, 24.0, -12.0]);
    assert!(MeshletClusterPage::build(-1, 4, &global_indices, &global_positions).is_err());
    assert!(MeshletClusterPage::build(0, 0, &global_indices, &global_positions).is_err());
    assert!(MeshletClusterPage::build(0, 4, &global_indices, &[0.0; 2]).is_err());
    assert!(MeshletClusterPage::build(0, 4, &[-1], &global_positions).is_err());
    assert!(MeshletClusterPage::build(0, 1, &[0, 1], &global_positions).is_err());
    assert!(page.position(-1).is_err());
    assert!(page.position(3).is_err());
}

#[test]
fn texture_block_transcoder_and_mip_delta() {
    let selectors: Vec<i32> = (0..16).map(|index| index % 4).collect();
    let block = TextureBlockTranscoder::new(0xF800, 0x07E0, &selectors).unwrap();
    for format in [
        TextureBlockTranscoderFormat::BC7,
        TextureBlockTranscoderFormat::ASTC,
        TextureBlockTranscoderFormat::ETC2,
        TextureBlockTranscoderFormat::Bc7,
    ] {
        let payload = block.transcode(format);
        assert_eq!(payload.len(), 9);
        assert_eq!(payload[0] as i32, format.tag());
        let restored = TextureBlockTranscoder::from_transcoded(&payload).unwrap();
        assert_eq!(block.endpoint0(), restored.endpoint0());
        assert_eq!(block.endpoint1(), restored.endpoint1());
        assert_eq!(selectors, restored.selectors());
    }
    assert!(TextureBlockTranscoder::new(0x10000, 0, &selectors).is_err());
    assert!(TextureBlockTranscoder::new(0, -1, &selectors).is_err());
    assert!(TextureBlockTranscoder::new(0, 0, &[0; 15]).is_err());
    let mut bad_selectors = selectors.clone();
    bad_selectors[0] = 4;
    assert!(TextureBlockTranscoder::new(0, 0, &bad_selectors).is_err());
    assert!(TextureBlockTranscoder::from_transcoded(&[0; 8]).is_err());
    assert!(TextureBlockTranscoder::from_transcoded(&[9, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());

    let parent = [1u8, 2, 3, 4];
    let child = [1u8, 5, 3, 6];
    let delta = VirtualTextureMipDelta::delta(&parent, &child).unwrap();
    assert_eq!(
        VirtualTextureMipDelta::apply(&parent, &delta).unwrap(),
        child
    );
    assert_eq!(
        VirtualTextureMipDelta::apply(&child, &delta).unwrap(),
        parent
    );
    assert_eq!(
        VirtualTextureMipDelta::delta(&[], &[]).unwrap(),
        Vec::<u8>::new()
    );
    assert!(VirtualTextureMipDelta::delta(&parent, &[0; 2]).is_err());
    assert!(VirtualTextureMipDelta::apply(&parent, &[0; 3]).is_err());
}

#[test]
fn pose_space_deformation() {
    let identity = PoseSpaceDeformation::identity();
    assert_eq!(
        PoseSpaceDeformation::transform_point(&identity, 2.0, 3.0, 4.0).unwrap(),
        vec![2.0, 3.0, 4.0]
    );
    let translation = vec![
        1.0f32, 0.0, 0.0, 10.0, 0.0, 1.0, 0.0, 20.0, 0.0, 0.0, 1.0, 30.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let mixed = PoseSpaceDeformation::blend_matrices(&[identity.clone(), translation], &[0.5, 0.5])
        .unwrap();
    let point = PoseSpaceDeformation::transform_point(&mixed, 1.0, 1.0, 1.0).unwrap();
    for (actual, expected) in point.iter().zip([6.0f32, 11.0, 16.0]) {
        assert!((actual - expected).abs() < 1.0e-5);
    }
    assert!(PoseSpaceDeformation::blend_matrices(&[], &[]).is_err());
    assert!(PoseSpaceDeformation::blend_matrices(&[identity.clone()], &[]).is_err());
    assert!(PoseSpaceDeformation::blend_matrices(&[vec![0.0; 3]], &[1.0]).is_err());
    assert!(PoseSpaceDeformation::blend_matrices(&[identity.clone()], &[-1.0]).is_err());
    assert!(PoseSpaceDeformation::blend_matrices(&[identity.clone()], &[0.0]).is_err());
    assert!(PoseSpaceDeformation::blend_matrices(&[identity.clone()], &[f32::NAN]).is_err());
    assert!(PoseSpaceDeformation::transform_point(&[], 0.0, 0.0, 0.0).is_err());
    assert!(PoseSpaceDeformation::transform_point(&[0.0; 16], 0.0, 0.0, 0.0).is_err());
}

#[test]
fn film_grain_side_channel() {
    let grain = FilmGrainSideChannel::new(100, 64, 42).unwrap();
    assert_eq!(grain.intensity(), 100);
    assert_eq!(grain.correlation(), 64);
    assert_eq!(grain.seed(), 42);
    let first = grain.generate(16).unwrap();
    assert_eq!(&first[..8], &[145, 120, 117, 144, 153, 142, 135, 151]);
    assert_eq!(first, grain.generate(16).unwrap());
    for sample in first {
        assert!((0..=255).contains(&sample));
    }
    let silent = FilmGrainSideChannel::new(0, 64, 1)
        .unwrap()
        .generate(4)
        .unwrap();
    for sample in silent {
        assert_eq!(sample, 128);
    }
    assert!(grain.generate(0).unwrap().is_empty());
    // Seed zero falls back to Mix64 gamma and remains deterministic.
    let zero_seed = FilmGrainSideChannel::new(100, 64, 0)
        .unwrap()
        .generate(8)
        .unwrap();
    let gamma_seed = FilmGrainSideChannel::new(100, 64, dcp::util::Mix64Util::GAMMA)
        .unwrap()
        .generate(8)
        .unwrap();
    assert_eq!(zero_seed, gamma_seed);
    assert!(FilmGrainSideChannel::new(-1, 0, 0).is_err());
    assert!(FilmGrainSideChannel::new(256, 0, 0).is_err());
    assert!(FilmGrainSideChannel::new(0, -1, 0).is_err());
    assert!(FilmGrainSideChannel::new(0, 256, 0).is_err());
    assert!(grain.generate(-1).is_err());
}

#[test]
fn latent_temporal_conditioner() {
    let mut frames = vec![0i16; 32];
    for frame in 0..16usize {
        frames[frame * 2] = (frame * 100) as i16;
        frames[frame * 2 + 1] = (frame as i16).wrapping_mul(-50);
    }
    let latent = LatentTemporalConditioner::downsample8(&frames, 2).unwrap();
    assert_eq!(latent.len(), 4);
    assert_eq!(latent[0], 350);
    assert_eq!(latent[1], -175);
    let expanded = LatentTemporalConditioner::upsample8(&latent, 16, 2).unwrap();
    assert_eq!(expanded.len(), frames.len());
    for frame in 0..16usize {
        assert_eq!(expanded[frame * 2], latent[(frame / 8) * 2] as i16);
    }
    let inter = [1i16, 1, 2, 2, 3, 3];
    let intra = [9i16, 9, 8, 8, 7, 7];
    assert_eq!(
        LatentTemporalConditioner::blend_refresh(&inter, &intra, 2, &[true, false, true]).unwrap(),
        vec![9, 9, 2, 2, 7, 7]
    );
    // Rounding follows Java Math.round (half towards +infinity).
    let rounding = [1i16, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8];
    assert_eq!(
        LatentTemporalConditioner::downsample8(&rounding, 2).unwrap()[0],
        5
    );
    let clamp = LatentTemporalConditioner::upsample8(&[70000], 1, 1).unwrap();
    assert_eq!(clamp[0], i16::MAX);
    let clamp_low = LatentTemporalConditioner::upsample8(&[-70000], 1, 1).unwrap();
    assert_eq!(clamp_low[0], i16::MIN);
    assert!(LatentTemporalConditioner::downsample8(&[0; 3], 2).is_err());
    assert!(LatentTemporalConditioner::downsample8(&frames, 0).is_err());
    assert!(LatentTemporalConditioner::upsample8(&[0; 2], 8, 0).is_err());
    assert!(LatentTemporalConditioner::upsample8(&[], 8, 2).is_err());
    assert!(
        LatentTemporalConditioner::blend_refresh(&inter, &[0; 2], 2, &[true, false, true]).is_err()
    );
    assert!(LatentTemporalConditioner::blend_refresh(&inter, &intra, 2, &[true, false]).is_err());
}
