//! Progressive Gaussian-splat LOD streaming with fountain symbols.

use dcp::entities::graphics::{Cluster, GaussianSplatLod};
use dcp::entities::radio::xor_fountain_codec::Decoder;
use dcp::entities::radio::XorFountainCodec;
use dcp::{DcpError, Result as DcpResult};

use super::teapot_obj::TeapotObj;
use super::teapot_splat_lod_example::TeapotSplatLodExample;

const CLUSTER_SIZE: usize = 512;
const RESIDUAL_HEADER_BYTES: usize = 4;
const SPATIAL_COMPONENTS: usize = 3;
const RESIDUAL_SYMBOL_OVERHEAD: usize = 3;
const SYMBOL_SEED: i64 = 0x7E47_05BE_EF;

pub struct TeapotSplatFountainExample;

pub struct PointSet {
    pub point_count: i32,
    pub refined_clusters: i32,
    pub max_abs_error: f64,
}

pub struct Result {
    pub splat_count: i32,
    pub cluster_count: i32,
    pub source_block_count: i32,
    pub symbol_count: i32,
    pub block_size_bytes: i32,
    pub after_parents: PointSet,
    pub after_two_residuals: PointSet,
    pub full_recovery: PointSet,
    pub full_round_trip: bool,
}

impl TeapotSplatFountainExample {
    pub fn run() -> DcpResult<Result> {
        let vertices = TeapotObj::load()?.vertices;
        let splats = TeapotSplatLodExample::load_splats(&vertices)?;
        let clusters = GaussianSplatLod::build_clusters(&splats, CLUSTER_SIZE as i32)?;
        let cluster_count = clusters.len();
        let source_block_count = cluster_count * 2;
        let block_size =
            RESIDUAL_HEADER_BYTES + CLUSTER_SIZE * SPATIAL_COMPONENTS * std::mem::size_of::<f64>();
        let mut source = vec![0u8; source_block_count * block_size];
        for cluster in 0..cluster_count {
            let parent = serialize_parent(&clusters[cluster], block_size);
            let residuals = serialize_residuals(&clusters[cluster], block_size);
            source[cluster * block_size..(cluster + 1) * block_size].copy_from_slice(&parent);
            source[(cluster_count + cluster) * block_size
                ..(cluster_count + cluster + 1) * block_size]
                .copy_from_slice(&residuals);
        }
        let symbol_count = source_block_count * RESIDUAL_SYMBOL_OVERHEAD;
        let symbols = XorFountainCodec::encode(&source, block_size, symbol_count, SYMBOL_SEED)?;
        let mut decoder = Decoder::new(source_block_count, block_size)?;
        for index in 0..cluster_count {
            decoder.add_symbol(&symbols[index])?;
        }
        let after_parents = decoder.decode_partial();
        let parent_points = evaluate(&after_parents, &clusters, cluster_count)?;
        for index in cluster_count..cluster_count + 2 {
            decoder.add_symbol(&symbols[index])?;
        }
        let after_two_residuals = decoder.decode_partial();
        let partial_points = evaluate(&after_two_residuals, &clusters, cluster_count)?;
        for index in cluster_count + 2..source_block_count {
            decoder.add_symbol(&symbols[index])?;
        }
        let full_blocks = decoder.decode_partial();
        let full_points = evaluate(&full_blocks, &clusters, cluster_count)?;
        for index in source_block_count..symbols.len() {
            decoder.add_symbol(&symbols[index])?;
        }
        let final_blocks = decoder.decode_partial();
        let final_points = evaluate(&final_blocks, &clusters, cluster_count)?;
        let mut exact =
            final_points.point_count == splats.len() as i32 && final_points.max_abs_error == 0.0;
        for block in 0..source_block_count {
            let start = block * block_size;
            let expected = &source[start..start + block_size];
            exact = exact
                && final_blocks[block]
                    .as_ref()
                    .map(|data| data.as_slice() == expected)
                    .unwrap_or(false);
        }
        Ok(Result {
            splat_count: splats.len() as i32,
            cluster_count: cluster_count as i32,
            source_block_count: source_block_count as i32,
            symbol_count: symbol_count as i32,
            block_size_bytes: block_size as i32,
            after_parents: parent_points,
            after_two_residuals: partial_points,
            full_recovery: full_points,
            full_round_trip: exact,
        })
    }
}

fn serialize_parent(cluster: &Cluster, block_size: usize) -> Vec<u8> {
    let parent = cluster.parent();
    let position = parent.position();
    let scale = parent.scale();
    let spherical_harmonics = parent.spherical_harmonics();
    let mut buffer = vec![0u8; block_size];
    let mut offset = 0usize;
    for axis in 0..SPATIAL_COMPONENTS {
        buffer[offset..offset + 4].copy_from_slice(&position[axis].to_be_bytes());
        offset += 4;
    }
    for axis in 0..SPATIAL_COMPONENTS {
        buffer[offset..offset + 4].copy_from_slice(&scale[axis].to_be_bytes());
        offset += 4;
    }
    buffer[offset..offset + 4].copy_from_slice(&parent.packed_rotation().to_be_bytes());
    offset += 4;
    buffer[offset..offset + 4].copy_from_slice(&parent.opacity().to_be_bytes());
    offset += 4;
    buffer[offset..offset + 4].copy_from_slice(&(cluster.child_count() as i32).to_be_bytes());
    offset += 4;
    buffer[offset..offset + 4].copy_from_slice(&(spherical_harmonics.len() as i32).to_be_bytes());
    offset += 4;
    for harmonic in spherical_harmonics {
        buffer[offset..offset + 4].copy_from_slice(&harmonic.to_be_bytes());
        offset += 4;
    }
    buffer
}

fn serialize_residuals(cluster: &Cluster, block_size: usize) -> Vec<u8> {
    let parent_position = cluster.parent().position();
    let children = cluster.children();
    let mut buffer = vec![0u8; block_size];
    buffer[0..4].copy_from_slice(&(children.len() as i32).to_be_bytes());
    let mut offset = 4usize;
    for child in &children {
        let child_position = child.position();
        for axis in 0..SPATIAL_COMPONENTS {
            let residual = f64::from(child_position[axis]) - f64::from(parent_position[axis]);
            buffer[offset..offset + 8].copy_from_slice(&residual.to_be_bytes());
            offset += 8;
        }
    }
    buffer
}

fn evaluate(
    blocks: &[Option<Vec<u8>>],
    clusters: &[Cluster],
    cluster_count: usize,
) -> DcpResult<PointSet> {
    let mut points = 0i32;
    let mut refined = 0i32;
    let mut max_abs_error = 0.0f64;
    for cluster in 0..cluster_count {
        let parent_block = match &blocks[cluster] {
            Some(block) => block,
            None => continue,
        };
        if parent_block.len() < 36 {
            return Err(DcpError::invalid_state("Truncated parent cluster block."));
        }
        let mut parent_position = [0.0f64; SPATIAL_COMPONENTS];
        let mut offset = 0usize;
        for axis in 0..SPATIAL_COMPONENTS {
            parent_position[axis] = f64::from(f32::from_be_bytes([
                parent_block[offset],
                parent_block[offset + 1],
                parent_block[offset + 2],
                parent_block[offset + 3],
            ]));
            offset += 4;
        }
        let child_count = read_be_i32(parent_block, 32);
        let residual_block = match &blocks[cluster_count + cluster] {
            Some(block) => block,
            None => {
                points += 1;
                continue;
            }
        };
        if residual_block.len() < 4 {
            return Err(DcpError::invalid_state(
                "Residual block does not match parent cluster.",
            ));
        }
        let residual_count = read_be_i32(residual_block, 0);
        if residual_count != child_count
            || residual_count != clusters[cluster].child_count() as i32
            || residual_count < 0
            || residual_block.len() - 4 < residual_count as usize * SPATIAL_COMPONENTS * 8
        {
            return Err(DcpError::invalid_state(
                "Residual block does not match parent cluster.",
            ));
        }
        let children = clusters[cluster].children();
        let mut residual_offset = 4usize;
        for child in 0..residual_count as usize {
            let expected = children[child].position();
            for axis in 0..SPATIAL_COMPONENTS {
                let residual = f64::from_be_bytes([
                    residual_block[residual_offset],
                    residual_block[residual_offset + 1],
                    residual_block[residual_offset + 2],
                    residual_block[residual_offset + 3],
                    residual_block[residual_offset + 4],
                    residual_block[residual_offset + 5],
                    residual_block[residual_offset + 6],
                    residual_block[residual_offset + 7],
                ]);
                residual_offset += 8;
                let reconstructed = parent_position[axis] + residual;
                max_abs_error =
                    max_abs_error.max((f64::from(expected[axis]) - reconstructed).abs());
            }
            points += 1;
        }
        refined += 1;
    }
    Ok(PointSet {
        point_count: points,
        refined_clusters: refined,
        max_abs_error,
    })
}

fn read_be_i32(data: &[u8], offset: usize) -> i32 {
    i32::from_be_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}
