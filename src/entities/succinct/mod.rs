//! Succinct rank/select, wavelet tree and compressed query support.

pub mod compressed_query_support;
pub mod rank_select_bit_vector;
pub mod wavelet_tree;

pub use compressed_query_support::CompressedQuerySupport;
pub use rank_select_bit_vector::RankSelectBitVector;
pub use wavelet_tree::WaveletTree;
