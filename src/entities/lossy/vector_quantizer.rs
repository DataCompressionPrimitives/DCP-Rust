use crate::entities::bit::BitStreamCodecSupport;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

/// Vector quantizer using k-means codebook training and index assignment.
pub struct VectorQuantizer;

impl VectorQuantizer {
    pub fn write_to(
        out: &mut dyn BitOutputStream,
        vectors: &[Vec<f64>],
        codebook_size: i32,
        iterations: i32,
    ) -> Result<()> {
        if vectors.is_empty() {
            BitStreamCodecSupport::write_int(out, 0)?;
            BitStreamCodecSupport::write_int(out, 0)?;
            BitStreamCodecSupport::write_int(out, 1)?;
            return Ok(());
        }
        let dimension = vectors[0].len();
        if dimension == 0 {
            return Err(DcpError::invalid_argument(
                "Vector dimension must be positive.",
            ));
        }
        if codebook_size < 1 || codebook_size > 256 {
            return Err(DcpError::invalid_argument(format!(
                "Codebook size must be 1-256: {codebook_size}"
            )));
        }
        if iterations < 0 {
            return Err(DcpError::invalid_argument("Iterations cannot be negative."));
        }
        let actual_size = (codebook_size as usize).min(vectors.len());
        let mut centroids = vec![vec![0.0; dimension]; actual_size];
        for (cluster, centroid) in centroids.iter_mut().enumerate() {
            centroid.copy_from_slice(&vectors[cluster][..dimension]);
        }
        let mut assignments = vec![0usize; vectors.len()];
        for _ in 0..iterations as usize {
            let mut sums = vec![vec![0.0; dimension]; actual_size];
            let mut counts = vec![0usize; actual_size];
            for (index, vector) in vectors.iter().enumerate() {
                let nearest = Self::nearest(&centroids, vector);
                assignments[index] = nearest;
                counts[nearest] += 1;
                for dim in 0..dimension {
                    sums[nearest][dim] += vector[dim];
                }
            }
            for cluster in 0..actual_size {
                if counts[cluster] > 0 {
                    for dim in 0..dimension {
                        centroids[cluster][dim] = sums[cluster][dim] / counts[cluster] as f64;
                    }
                }
            }
        }
        for (index, vector) in vectors.iter().enumerate() {
            assignments[index] = Self::nearest(&centroids, vector);
        }
        let bits_per_index = if actual_size <= 1 {
            1
        } else {
            32 - ((actual_size - 1) as u32).leading_zeros() as i32
        };
        BitStreamCodecSupport::write_int(out, vectors.len() as i32)?;
        BitStreamCodecSupport::write_int(out, dimension as i32)?;
        BitStreamCodecSupport::write_int(out, actual_size as i32)?;
        BitStreamCodecSupport::write_int(out, bits_per_index)?;
        for centroid in &centroids {
            for &value in centroid {
                BitStreamCodecSupport::write_double(out, value)?;
            }
        }
        for &assignment in &assignments {
            BitStreamCodecSupport::write_unsigned(out, assignment as i64, bits_per_index as usize)?;
        }
        Ok(())
    }

    fn nearest(centroids: &[Vec<f64>], vector: &[f64]) -> usize {
        let mut best_index = 0;
        let mut best_distance = Self::distance(&centroids[0], vector);
        for (index, centroid) in centroids.iter().enumerate().skip(1) {
            let distance = Self::distance(centroid, vector);
            if distance < best_distance {
                best_distance = distance;
                best_index = index;
            }
        }
        best_index
    }

    fn distance(first: &[f64], second: &[f64]) -> f64 {
        let mut sum = 0.0;
        for dim in 0..first.len() {
            let difference = first[dim] - second[dim];
            sum += difference * difference;
        }
        sum
    }

    pub fn read_from(input: &mut dyn BitInputStream) -> Result<Vec<Vec<f64>>> {
        let vector_count = BitStreamCodecSupport::read_int(input)?;
        let dimension = BitStreamCodecSupport::read_int(input)?;
        let codebook_size = BitStreamCodecSupport::read_int(input)?;
        if vector_count == 0 && dimension == 0 {
            return Ok(Vec::new());
        }
        if vector_count < 0 || dimension < 1 || codebook_size < 1 || codebook_size > 256 {
            return Err(DcpError::invalid_argument(
                "Invalid vector quantizer header.",
            ));
        }
        let bits_per_index = BitStreamCodecSupport::read_int(input)?;
        if bits_per_index < 1 || bits_per_index > 8 {
            return Err(DcpError::invalid_argument("Invalid vector index width."));
        }
        let mut centroids = vec![vec![0.0; dimension as usize]; codebook_size as usize];
        for centroid in centroids.iter_mut() {
            for value in centroid.iter_mut() {
                *value = BitStreamCodecSupport::read_double(input)?;
            }
        }
        let mut result = vec![vec![0.0; dimension as usize]; vector_count as usize];
        for row in result.iter_mut() {
            let cluster = BitStreamCodecSupport::read_unsigned(input, bits_per_index as usize)?;
            if cluster < 0 || cluster >= codebook_size as i64 {
                return Err(DcpError::invalid_argument(format!(
                    "Vector index out of range: {cluster}"
                )));
            }
            row.copy_from_slice(&centroids[cluster as usize]);
        }
        Ok(result)
    }
}
