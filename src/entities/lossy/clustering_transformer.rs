use super::{java_max_f64, java_min_f64};
use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// One-dimensional k-means clustering transformer storing centroids and cluster assignments.
pub struct ClusteringTransformer;

impl ClusteringTransformer {
    pub fn write_to(
        out: &mut dyn BitOutputStream,
        values: &[f64],
        cluster_count: i32,
        iterations: i32,
    ) -> Result<()> {
        if cluster_count < 1 || cluster_count > 256 {
            return Err(DcpError::invalid_argument(format!(
                "Cluster count must be 1-256: {cluster_count}"
            )));
        }
        if iterations < 0 {
            return Err(DcpError::invalid_argument("Iterations cannot be negative."));
        }
        let mut minimum = f64::INFINITY;
        let mut maximum = f64::NEG_INFINITY;
        for &value in values {
            minimum = java_min_f64(minimum, value);
            maximum = java_max_f64(maximum, value);
        }
        if values.is_empty() {
            minimum = 0.0;
            maximum = 0.0;
        }
        let actual_clusters = 1usize.max((cluster_count as usize).min(values.len()));
        let mut centroids = vec![0.0; actual_clusters];
        for (index, centroid) in centroids.iter_mut().enumerate() {
            *centroid = if actual_clusters == 1 {
                (minimum + maximum) / 2.0
            } else {
                minimum + ((maximum - minimum) * index as f64) / (actual_clusters - 1) as f64
            };
        }
        let mut assignments = vec![0usize; values.len()];
        for _ in 0..iterations as usize {
            let mut sums = vec![0.0; actual_clusters];
            let mut counts = vec![0usize; actual_clusters];
            for (index, &value) in values.iter().enumerate() {
                let assignment = Self::nearest(&centroids, value);
                assignments[index] = assignment;
                sums[assignment] += value;
                counts[assignment] += 1;
            }
            for cluster in 0..actual_clusters {
                if counts[cluster] > 0 {
                    centroids[cluster] = sums[cluster] / counts[cluster] as f64;
                }
            }
        }
        for (index, &value) in values.iter().enumerate() {
            assignments[index] = Self::nearest(&centroids, value);
        }
        let bits_per_cluster = if actual_clusters <= 1 {
            1
        } else {
            32 - ((actual_clusters - 1) as u32).leading_zeros() as i32
        };
        BitStreamCodecSupport::write_int(out, values.len() as i32)?;
        BitStreamCodecSupport::write_int(out, actual_clusters as i32)?;
        BitStreamCodecSupport::write_int(out, bits_per_cluster)?;
        for &centroid in &centroids {
            BitStreamCodecSupport::write_double(out, centroid)?;
        }
        for &assignment in &assignments {
            BitStreamCodecSupport::write_unsigned(
                out,
                assignment as i64,
                bits_per_cluster as usize,
            )?;
        }
        Ok(())
    }

    fn nearest(centroids: &[f64], value: f64) -> usize {
        let mut best_index = 0;
        let mut best_distance = (value - centroids[0]).abs();
        for (index, &centroid) in centroids.iter().enumerate().skip(1) {
            let distance = (value - centroid).abs();
            if distance < best_distance {
                best_distance = distance;
                best_index = index;
            }
        }
        best_index
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<f64>> {
        let count = BitStreamCodecSupport::read_int(input)?;
        let cluster_count = BitStreamCodecSupport::read_int(input)?;
        let bits_per_cluster = BitStreamCodecSupport::read_int(input)?;
        if count < 0
            || cluster_count < 1
            || cluster_count > 256
            || bits_per_cluster < 1
            || bits_per_cluster > 8
        {
            return Err(DcpError::invalid_argument("Invalid clustering header."));
        }
        let mut centroids = vec![0.0; cluster_count as usize];
        for centroid in centroids.iter_mut() {
            *centroid = BitStreamCodecSupport::read_double(input)?;
        }
        let mut result = vec![0.0; count as usize];
        for value in result.iter_mut() {
            let cluster = BitStreamCodecSupport::read_unsigned(input, bits_per_cluster as usize)?;
            if cluster < 0 || cluster >= cluster_count as i64 {
                return Err(DcpError::invalid_argument(format!(
                    "Cluster index out of range: {cluster}"
                )));
            }
            *value = centroids[cluster as usize];
        }
        Ok(result)
    }
}
