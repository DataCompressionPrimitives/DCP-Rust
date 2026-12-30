//! Audio RVQ coding and sinusoidal vocoder entities.

pub mod factorized_rvq;
pub mod semantic_audio_rvq;
pub mod sinusoidal_vocoder;

pub use factorized_rvq::{FactorizedRvq, FactorizedRvqResult};
pub use semantic_audio_rvq::{Frame as SemanticAudioRvqFrame, SemanticAudioRvq};
pub use sinusoidal_vocoder::{Frame as SinusoidalVocoderFrame, Sinusoid, SinusoidalVocoder};
