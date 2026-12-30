/// Minimal entropy-model interface for quantized latent residuals.
pub trait LatentEntropyModel {
    fn alphabet_size(&self) -> i32;

    fn probability(&self, symbol: i32) -> f64;
}
