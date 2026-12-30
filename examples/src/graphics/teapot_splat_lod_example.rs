//! Real-world 3D Gaussian-splat LOD showcase built from the Utah teapot mesh.

use dcp::entities::graphics::{GaussianSplatLod, Splat, SplatAttributeAtlas};
use dcp::Result as DcpResult;

use super::teapot_obj::TeapotObj;

pub struct TeapotSplatLodExample;

pub struct Result {
    pub splat_count: i32,
    pub cluster_count: i32,
    pub atlas_width: i32,
    pub atlas_height: i32,
    pub residuals_exact: bool,
    pub wavelet_error: f64,
}

impl TeapotSplatLodExample {
    pub fn load_splats(vertices: &[[f64; 3]]) -> DcpResult<Vec<Splat>> {
        let mut splats = Vec::with_capacity(vertices.len());
        for vertex in vertices {
            let position = [vertex[0] as f32, vertex[1] as f32, vertex[2] as f32];
            splats.push(Splat::new(
                &position,
                &[0.05f32, 0.05f32, 0.05f32],
                0,
                0.8f32,
                &position,
            )?);
        }
        Ok(splats)
    }

    pub fn run() -> DcpResult<Result> {
        let vertices = TeapotObj::load()?.vertices;
        let splats = Self::load_splats(&vertices)?;
        let clusters = GaussianSplatLod::build_clusters(&splats, 32)?;
        let mut exact = true;
        for cluster in &clusters {
            let reconstructed = cluster.reconstruct_child_positions();
            let children = cluster.children();
            let mut index = 0usize;
            while exact && index < children.len() {
                let expected = children[index].position();
                for axis in 0..3 {
                    if (expected[axis] - reconstructed[index][axis]).abs() > 1.0e-5f32 {
                        exact = false;
                        break;
                    }
                }
                index += 1;
            }
        }
        let atlas = SplatAttributeAtlas::from_splats(&splats)?;
        let inverse = atlas.wavelet_forward()?.wavelet_inverse()?;
        let mut max_error = 0.0f64;
        for channel in 0..atlas.channels() {
            let original = atlas.plane(channel)?;
            let restored = inverse.plane(channel)?;
            for index in 0..original.len() {
                max_error = max_error.max((original[index] - restored[index]).abs() as f64);
            }
        }
        Ok(Result {
            splat_count: splats.len() as i32,
            cluster_count: clusters.len() as i32,
            atlas_width: atlas.width(),
            atlas_height: atlas.height(),
            residuals_exact: exact,
            wavelet_error: max_error,
        })
    }
}
