use crate::entities::bit::BitStreamCodec;
use crate::entities::transform::bit_stream_transform::BitStreamTransform;
use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use crate::io::{BitInputStream, BitOutputStream};
use crate::Result;

/// Composes zero or more [`BitStreamTransform`] stages ahead of a terminal [`BitStreamCodec`].
///
/// Encoding applies transforms in list order and then encodes the final transformed stream with
/// the terminal codec. Decoding first invokes the terminal codec and then applies the inverse
/// transforms in reverse order.
pub struct ChainedBitStreamCodec<H> {
    terminal: Box<dyn BitStreamCodec<H>>,
    transforms: Vec<Box<dyn BitStreamTransform<H>>>,
}

impl<H> ChainedBitStreamCodec<H> {
    pub fn new<C>(terminal: C, transforms: Vec<Box<dyn BitStreamTransform<H>>>) -> Self
    where
        C: BitStreamCodec<H> + 'static,
    {
        Self {
            terminal: Box::new(terminal),
            transforms,
        }
    }

    pub fn stage_count(&self) -> usize {
        self.transforms.len()
    }

    pub fn terminal(&self) -> &dyn BitStreamCodec<H> {
        self.terminal.as_ref()
    }
}

impl<H: Clone> BitStreamCodec<H> for ChainedBitStreamCodec<H> {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: H,
    ) -> Result<()> {
        let transforms: Vec<&dyn BitStreamTransform<H>> =
            self.transforms.iter().map(|stage| stage.as_ref()).collect();
        encode_chain(
            self.terminal.as_ref(),
            &transforms,
            bit_output_stream,
            bit_input_stream,
            hint,
        )
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: H,
    ) -> Result<()> {
        let transforms: Vec<&dyn BitStreamTransform<H>> =
            self.transforms.iter().map(|stage| stage.as_ref()).collect();
        decode_chain(
            self.terminal.as_ref(),
            &transforms,
            bit_input_stream,
            bit_output_stream,
            hint,
        )
    }
}

pub(crate) fn encode_chain<H: Clone>(
    terminal: &dyn BitStreamCodec<H>,
    transforms: &[&dyn BitStreamTransform<H>],
    output: &mut dyn BitOutputStream,
    input: &mut dyn BitInputStream,
    hint: H,
) -> Result<()> {
    if transforms.is_empty() {
        return terminal.encode_to(output, input, hint);
    }
    let mut current: Option<Vec<u8>> = None;
    for stage in transforms {
        let stage_hint = hint.clone();
        let mut stage_output = ByteArrayBitOutputStream::new();
        match current.as_deref() {
            None => stage.forward(&mut stage_output, input, stage_hint)?,
            Some(bytes) => {
                let mut stage_input = ByteArrayBitInputStream::new(bytes);
                stage.forward(&mut stage_output, &mut stage_input, stage_hint)?;
            }
        }
        current = Some(stage_output.into_bytes()?);
    }
    let bytes = current.expect("transforms list is non-empty");
    let mut final_input = ByteArrayBitInputStream::new(&bytes);
    terminal.encode_to(output, &mut final_input, hint)
}

pub(crate) fn decode_chain<H: Clone>(
    terminal: &dyn BitStreamCodec<H>,
    transforms: &[&dyn BitStreamTransform<H>],
    input: &mut dyn BitInputStream,
    output: &mut dyn BitOutputStream,
    hint: H,
) -> Result<()> {
    if transforms.is_empty() {
        return terminal.decode_from(input, output, hint);
    }
    let mut terminal_output = ByteArrayBitOutputStream::new();
    terminal.decode_from(input, &mut terminal_output, hint.clone())?;
    let mut current = terminal_output.into_bytes()?;
    for stage in transforms.iter().skip(1).rev() {
        let stage_hint = hint.clone();
        let mut stage_output = ByteArrayBitOutputStream::new();
        {
            let mut stage_input = ByteArrayBitInputStream::new(&current);
            stage.inverse(&mut stage_output, &mut stage_input, stage_hint)?;
        }
        current = stage_output.into_bytes()?;
    }
    let mut final_input = ByteArrayBitInputStream::new(&current);
    transforms[0].inverse(output, &mut final_input, hint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::bit::BitStreamCodecSupport;
    use crate::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};

    struct CopyCodec;

    impl BitStreamCodec<Option<i64>> for CopyCodec {
        fn encode_to(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "CopyCodec")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?)?;
            }
            Ok(())
        }

        fn decode_from(
            &self,
            input: &mut dyn BitInputStream,
            output: &mut dyn BitOutputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "CopyCodec")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?)?;
            }
            Ok(())
        }
    }

    struct XorTransform {
        key: u8,
    }

    impl BitStreamTransform<Option<i64>> for XorTransform {
        fn forward(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "XorTransform")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()? ^ self.key)?;
            }
            Ok(())
        }

        fn inverse(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            self.forward(output, input, hint)
        }
    }

    struct AddTransform {
        key: u8,
    }

    impl BitStreamTransform<Option<i64>> for AddTransform {
        fn forward(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "AddTransform")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?.wrapping_add(self.key))?;
            }
            Ok(())
        }

        fn inverse(
            &self,
            output: &mut dyn BitOutputStream,
            input: &mut dyn BitInputStream,
            hint: Option<i64>,
        ) -> Result<()> {
            let length = BitStreamCodecSupport::checked_int_length(hint, "AddTransform")?;
            for _ in 0..length {
                output.write_byte(input.read_byte()?.wrapping_sub(self.key))?;
            }
            Ok(())
        }
    }

    #[test]
    fn chained_codec_roundtrips_with_zero_and_multiple_stages() {
        let chain = ChainedBitStreamCodec::new(CopyCodec, vec![]);
        assert_eq!(chain.stage_count(), 0);
        let input = vec![0u8, 1, 2, 255, 128];
        let mut output = ByteArrayBitOutputStream::new();
        chain
            .encode_to(
                &mut output,
                &mut ByteArrayBitInputStream::new(&input),
                Some(input.len() as i64),
            )
            .unwrap();
        let encoded = output.into_bytes().unwrap();
        let mut decoded = ByteArrayBitOutputStream::new();
        chain
            .decode_from(
                &mut ByteArrayBitInputStream::new(&encoded),
                &mut decoded,
                Some(input.len() as i64),
            )
            .unwrap();
        assert_eq!(decoded.into_bytes().unwrap(), input);

        let chain = ChainedBitStreamCodec::new(
            CopyCodec,
            vec![
                Box::new(XorTransform { key: 0x5A }),
                Box::new(AddTransform { key: 3 }),
            ],
        );
        assert_eq!(chain.stage_count(), 2);
        let mut output = ByteArrayBitOutputStream::new();
        chain
            .encode_to(
                &mut output,
                &mut ByteArrayBitInputStream::new(&input),
                Some(input.len() as i64),
            )
            .unwrap();
        let encoded = output.into_bytes().unwrap();
        let mut decoded = ByteArrayBitOutputStream::new();
        chain
            .decode_from(
                &mut ByteArrayBitInputStream::new(&encoded),
                &mut decoded,
                Some(input.len() as i64),
            )
            .unwrap();
        assert_eq!(decoded.into_bytes().unwrap(), input);
    }
}
