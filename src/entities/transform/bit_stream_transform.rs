use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Invertible bit-stream pre-/post-filter stage.
///
/// `forward` transforms input into output; `inverse` restores the original stream. The hint
/// carries any stage-specific framing information (for example a byte count or cutoff).
pub trait BitStreamTransform<H> {
    fn forward(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()>;

    fn inverse(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()>;
}

impl<H, T: BitStreamTransform<H> + ?Sized> BitStreamTransform<H> for Box<T> {
    fn forward(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()> {
        self.as_ref().forward(output, input, hint)
    }

    fn inverse(
        &self,
        output: &mut dyn BitOutputStream,
        input: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()> {
        self.as_ref().inverse(output, input, hint)
    }
}
