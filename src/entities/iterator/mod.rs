//! Iterator adapters and permutations.

pub mod interleaving_iterator;
pub mod slurm_iterator;
pub mod zig_zag_iterator;

pub use interleaving_iterator::InterleavingIterator;
pub use slurm_iterator::SlurmIterator;
pub use zig_zag_iterator::ZigZagIterator;
