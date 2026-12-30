use crate::entities::graphics::morton3d::Morton3D;
use crate::entities::lossy::{java_max_f32, java_round_float};
use crate::{DcpError, Result};

const SPATIAL_COMPONENTS: usize = 3;

/// 3D Gaussian splat cluster-LOD primitives: Morton ordering and parent proxy splats with child
/// position residuals.
pub struct GaussianSplatLod;

/// Immutable Gaussian splat subset used for LOD clustering.
#[derive(Clone, Debug)]
pub struct Splat {
    position: Vec<f32>,
    scale: Vec<f32>,
    packed_rotation: i32,
    opacity: f32,
    spherical_harmonics: Vec<f32>,
}

impl Splat {
    pub fn new(
        position: &[f32],
        scale: &[f32],
        packed_rotation: i32,
        opacity: f32,
        spherical_harmonics: &[f32],
    ) -> Result<Self> {
        if position.len() != SPATIAL_COMPONENTS {
            return Err(DcpError::invalid_argument(format!(
                "Position must contain {SPATIAL_COMPONENTS} components."
            )));
        }
        if scale.len() != SPATIAL_COMPONENTS {
            return Err(DcpError::invalid_argument(format!(
                "Scale must contain {SPATIAL_COMPONENTS} components."
            )));
        }
        Ok(Self {
            position: position.to_vec(),
            scale: scale.to_vec(),
            packed_rotation,
            opacity,
            spherical_harmonics: spherical_harmonics.to_vec(),
        })
    }

    pub fn position(&self) -> Vec<f32> {
        self.position.clone()
    }

    pub fn scale(&self) -> Vec<f32> {
        self.scale.clone()
    }

    pub fn packed_rotation(&self) -> i32 {
        self.packed_rotation
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn spherical_harmonics(&self) -> Vec<f32> {
        self.spherical_harmonics.clone()
    }
}

/// Immutable cluster with parent proxy and exact child position residuals.
#[derive(Clone, Debug)]
pub struct Cluster {
    parent: Splat,
    children: Vec<Splat>,
    position_residuals: Vec<Vec<f32>>,
}

impl Cluster {
    fn new(parent: Splat, children: Vec<Splat>, position_residuals: Vec<Vec<f32>>) -> Self {
        Self {
            parent,
            children,
            position_residuals,
        }
    }

    pub fn parent(&self) -> &Splat {
        &self.parent
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    pub fn children(&self) -> Vec<Splat> {
        self.children.clone()
    }

    pub fn position_residuals(&self) -> Vec<Vec<f32>> {
        self.position_residuals.clone()
    }

    /// Reconstructs exact child positions as parent position plus residual.
    pub fn reconstruct_child_positions(&self) -> Vec<Vec<f32>> {
        let parent_position = &self.parent.position;
        let mut positions = vec![vec![0.0f32; SPATIAL_COMPONENTS]; self.position_residuals.len()];
        for (index, residual) in self.position_residuals.iter().enumerate() {
            for axis in 0..SPATIAL_COMPONENTS {
                positions[index][axis] = parent_position[axis] + residual[axis];
            }
        }
        positions
    }
}

impl GaussianSplatLod {
    pub fn sort_by_morton(splats: &[Splat]) -> Result<Vec<Splat>> {
        if splats.is_empty() {
            return Ok(Vec::new());
        }
        let mut minimum = [f32::INFINITY; SPATIAL_COMPONENTS];
        let mut maximum = [f32::NEG_INFINITY; SPATIAL_COMPONENTS];
        for splat in splats {
            let position = &splat.position;
            for axis in 0..SPATIAL_COMPONENTS {
                minimum[axis] = java_min_f32(minimum[axis], position[axis]);
                maximum[axis] = java_max_f32(maximum[axis], position[axis]);
            }
        }
        let count = splats.len();
        let mut x = vec![0i32; count];
        let mut y = vec![0i32; count];
        let mut z = vec![0i32; count];
        let maximum_coordinate = (1i32 << Morton3D::BITS_PER_COORDINATE) - 1;
        for (index, splat) in splats.iter().enumerate() {
            let position = &splat.position;
            x[index] = quantize(position[0], minimum[0], maximum[0], maximum_coordinate);
            y[index] = quantize(position[1], minimum[1], maximum[1], maximum_coordinate);
            z[index] = quantize(position[2], minimum[2], maximum[2], maximum_coordinate);
        }
        let order = Morton3D::sort_order(&x, &y, &z)?;
        let mut sorted = Vec::with_capacity(count);
        for index in order {
            sorted.push(splats[index].clone());
        }
        Ok(sorted)
    }

    pub fn build_clusters(splats: &[Splat], cluster_size: i32) -> Result<Vec<Cluster>> {
        if cluster_size <= 0 {
            return Err(DcpError::invalid_argument(format!(
                "Cluster size must be positive: {cluster_size}"
            )));
        }
        if splats.is_empty() {
            return Ok(Vec::new());
        }
        let cluster_size = cluster_size as usize;
        let sorted = Self::sort_by_morton(splats)?;
        let mut clusters = Vec::new();
        let mut start = 0usize;
        while start < sorted.len() {
            let end = sorted.len().min(start + cluster_size);
            clusters.push(build_cluster(&sorted, start, end)?);
            start += cluster_size;
        }
        Ok(clusters)
    }
}

fn build_cluster(sorted: &[Splat], start: usize, end: usize) -> Result<Cluster> {
    let count = end - start;
    let mut position = [0.0f64; SPATIAL_COMPONENTS];
    let mut scale = [0.0f64; SPATIAL_COMPONENTS];
    let mut opacity = 0.0f64;
    let harmonic_count = sorted[start].spherical_harmonics.len();
    let mut harmonics = vec![0.0f64; harmonic_count];
    for splat in &sorted[start..end] {
        if splat.spherical_harmonics.len() != harmonic_count {
            return Err(DcpError::invalid_argument(
                "Splat spherical-harmonic lengths must match.",
            ));
        }
        for axis in 0..SPATIAL_COMPONENTS {
            position[axis] += f64::from(splat.position[axis]);
            scale[axis] += f64::from(splat.scale[axis]);
        }
        opacity += f64::from(splat.opacity);
        for harmonic in 0..harmonic_count {
            harmonics[harmonic] += f64::from(splat.spherical_harmonics[harmonic]);
        }
    }
    let mut parent_position = [0.0f32; SPATIAL_COMPONENTS];
    let mut parent_scale = [0.0f32; SPATIAL_COMPONENTS];
    let mut parent_harmonics = vec![0.0f32; harmonic_count];
    let count_f64 = count as f64;
    for axis in 0..SPATIAL_COMPONENTS {
        parent_position[axis] = (position[axis] / count_f64) as f32;
        parent_scale[axis] = (scale[axis] / count_f64) as f32;
    }
    for harmonic in 0..harmonic_count {
        parent_harmonics[harmonic] = (harmonics[harmonic] / count_f64) as f32;
    }
    let parent = Splat::new(
        &parent_position,
        &parent_scale,
        sorted[start].packed_rotation,
        (opacity / count_f64) as f32,
        &parent_harmonics,
    )?;
    let children = sorted[start..end].to_vec();
    let mut residuals = vec![vec![0.0f32; SPATIAL_COMPONENTS]; count];
    for index in 0..count {
        let child_position = &sorted[start + index].position;
        for axis in 0..SPATIAL_COMPONENTS {
            residuals[index][axis] = child_position[axis] - parent_position[axis];
        }
    }
    Ok(Cluster::new(parent, children, residuals))
}

fn java_min_f32(first: f32, second: f32) -> f32 {
    if first.is_nan() || second.is_nan() {
        return f32::NAN;
    }
    if first == 0.0 && second == 0.0 {
        if first.is_sign_negative() || second.is_sign_negative() {
            return -0.0;
        }
        return 0.0;
    }
    if first < second {
        first
    } else {
        second
    }
}

fn quantize(value: f32, minimum: f32, maximum: f32, maximum_coordinate: i32) -> i32 {
    let span = maximum - minimum;
    if span == 0.0f32 {
        return 0;
    }
    let normalized = (value - minimum) / span;
    let rounded = java_round_float(normalized * maximum_coordinate as f32);
    0i32.max(maximum_coordinate.min(rounded))
}
