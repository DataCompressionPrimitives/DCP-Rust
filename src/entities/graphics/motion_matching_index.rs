use crate::{DcpError, Result};

/// Immutable feature index for nearest-neighbour motion-matching queries.
#[derive(Clone, Debug)]
pub struct MotionMatchingIndex {
    features: Vec<Vec<f32>>,
    dimensions: usize,
}

/// Immutable nearest-neighbour match result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    index: usize,
    distance: f64,
}

impl Match {
    fn new(index: usize, distance: f64) -> Self {
        Self { index, distance }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn distance(&self) -> f64 {
        self.distance
    }
}

impl MotionMatchingIndex {
    pub fn new(features: &[Vec<f32>]) -> Result<Self> {
        if features.is_empty() {
            return Err(DcpError::invalid_argument(
                "Features must not be null or empty.",
            ));
        }
        let dimensions = features[0].len();
        if dimensions == 0 {
            return Err(DcpError::invalid_argument(
                "Feature dimension must be positive.",
            ));
        }
        let mut copied = Vec::with_capacity(features.len());
        for row in features {
            if row.len() != dimensions {
                return Err(DcpError::invalid_argument(
                    "Feature rows must have equal dimensions.",
                ));
            }
            for &value in row {
                if !value.is_finite() {
                    return Err(DcpError::invalid_argument("Feature values must be finite."));
                }
            }
            copied.push(row.clone());
        }
        Ok(Self {
            features: copied,
            dimensions,
        })
    }

    pub fn size(&self) -> usize {
        self.features.len()
    }

    pub fn dimensions(&self) -> usize {
        self.dimensions
    }

    pub fn find_nearest(&self, query: &[f32]) -> Result<Match> {
        if query.len() != self.dimensions {
            return Err(DcpError::invalid_argument(
                "Query must match the feature dimension.",
            ));
        }
        for &value in query {
            if !value.is_finite() {
                return Err(DcpError::invalid_argument("Query values must be finite."));
            }
        }
        let mut best = 0usize;
        let mut best_distance = distance(&self.features[0], query);
        for (row, feature) in self.features.iter().enumerate().skip(1) {
            let candidate = distance(feature, query);
            if candidate < best_distance {
                best_distance = candidate;
                best = row;
            }
        }
        Ok(Match::new(best, best_distance))
    }
}

fn distance(a: &[f32], b: &[f32]) -> f64 {
    let mut squared = 0.0f64;
    for index in 0..a.len() {
        let difference = f64::from(a[index]) - f64::from(b[index]);
        squared += difference * difference;
    }
    squared.sqrt()
}
