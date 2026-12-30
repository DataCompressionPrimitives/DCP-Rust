//! Fixed, indexed and sparse serializable arrays.

pub mod array;
pub mod indexed_array;
pub mod sparse_array;
pub mod sparse_array_support;

pub use array::Array;
pub use indexed_array::IndexedArray;
pub use sparse_array::SparseArray;
pub use sparse_array_support::SparseArraySupport;
