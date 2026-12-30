use std::collections::HashMap;

use crate::{DcpError, Result};

const POSITION_COMPONENTS: usize = 3;
const MINIMUM_PREDICTOR_VERTICES: usize = 3;

/// Immutable fixed-capacity meshlet page using high-water-mark local vertex indices and
/// parallelogram-predicted vertex positions.
#[derive(Clone, Debug)]
pub struct MeshletClusterPage {
    page_id: i32,
    local_indices: Vec<i32>,
    positions: Vec<f32>,
    predictors: Vec<i32>,
}

impl MeshletClusterPage {
    pub fn build(
        page_id: i32,
        max_vertices: i32,
        global_indices: &[i32],
        global_positions: &[f32],
    ) -> Result<Self> {
        if page_id < 0 {
            return Err(DcpError::invalid_argument("Page id must be non-negative."));
        }
        if max_vertices <= 0 {
            return Err(DcpError::invalid_argument("Max vertices must be positive."));
        }
        if global_positions.len() % POSITION_COMPONENTS != 0 {
            return Err(DcpError::invalid_argument(
                "Global positions must contain xyz triples.",
            ));
        }
        let global_vertex_count = global_positions.len() / POSITION_COMPONENTS;
        let max_vertices_usize = max_vertices as usize;
        let mut local_by_global: HashMap<i32, i32> = HashMap::new();
        let mut local_indices = vec![0i32; global_indices.len()];
        let mut local_positions = vec![0.0f32; max_vertices_usize * POSITION_COMPONENTS];
        let mut predictors = vec![0i32; global_indices.len()];
        let mut local_count = 0usize;
        for (index, &global_index) in global_indices.iter().enumerate() {
            if global_index < 0 || global_index as usize >= global_vertex_count {
                return Err(DcpError::invalid_argument(
                    "Meshlet global vertex index out of range.",
                ));
            }
            let local = match local_by_global.get(&global_index) {
                Some(&local) => local,
                None => {
                    if local_count >= max_vertices_usize {
                        return Err(DcpError::invalid_argument(
                            "Meshlet page capacity exceeded.",
                        ));
                    }
                    let local = local_count as i32;
                    local_count += 1;
                    local_by_global.insert(global_index, local);
                    let local_usize = local as usize;
                    for axis in 0..POSITION_COMPONENTS {
                        let mut predicted = 0.0f32;
                        let predictor_index;
                        if local_count >= MINIMUM_PREDICTOR_VERTICES {
                            predictor_index = local - 1;
                            let first = local_usize.saturating_sub(2) * POSITION_COMPONENTS;
                            let second = local_usize.saturating_sub(1) * POSITION_COMPONENTS;
                            if global_vertex_count > 0 {
                                predicted = global_positions[first + axis]
                                    + global_positions[second + axis];
                                predicted -= global_positions[local_usize
                                    .saturating_sub(MINIMUM_PREDICTOR_VERTICES)
                                    * POSITION_COMPONENTS
                                    + axis];
                            }
                        } else {
                            predictor_index = -1;
                        }
                        local_positions[local_usize * POSITION_COMPONENTS + axis] = predicted
                            + (global_positions
                                [global_index as usize * POSITION_COMPONENTS + axis]
                                - predicted);
                        predictors[index] = predictor_index;
                    }
                    local
                }
            };
            local_indices[index] = local;
            predictors[index] = local;
        }
        Ok(Self {
            page_id,
            local_indices,
            positions: local_positions[..local_count * POSITION_COMPONENTS].to_vec(),
            predictors,
        })
    }

    pub fn page_id(&self) -> i32 {
        self.page_id
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len() / POSITION_COMPONENTS
    }

    pub fn local_indices(&self) -> Vec<i32> {
        self.local_indices.clone()
    }

    pub fn local_positions(&self) -> Vec<f32> {
        self.positions.clone()
    }

    pub fn predictors(&self) -> Vec<i32> {
        self.predictors.clone()
    }

    pub fn position(&self, local_index: i32) -> Result<Vec<f32>> {
        if local_index < 0 || local_index as usize >= self.vertex_count() {
            return Err(DcpError::index_out_of_bounds(format!(
                "Local vertex index out of range: {local_index}"
            )));
        }
        let base = local_index as usize * POSITION_COMPONENTS;
        Ok(vec![
            self.positions[base],
            self.positions[base + 1],
            self.positions[base + 2],
        ])
    }
}
