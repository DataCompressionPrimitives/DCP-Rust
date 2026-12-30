//! Compresses and reconstructs a real TP53 DNA fragment as unique DNA symbols.

use dcp::entities::symbol::SymbolSequenceCodec;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::Result;

use super::dna_symbol::DNASymbol;

pub const TP53_FRAGMENT: &str = concat!(
    "CTCAAAAGTCTAGAGCCACCGTCCAGGGAGCAGGTAGCTGCTGGGCTCCGGGGACACTTTGCGTTCGGGC",
    "TGGGAGCGTGCTTTCCACGACGGTGACACGCTTCCCTGGATTGGCAGCCAGACTGCCTTCCGGGTCACTG",
    "CCATGGAGGAGCCGCAGTCAGATCCTAGCGTCGAGCCCCCTCTGAGTCAGGAAACATTTTCAGACCTATG",
    "GAAACTACTTCCTGAAAACAACGTTCTGTCCCCCTTGCCGTCCCAAGCAATGGATGATTTGATGCTGTCC",
    "CCGGACGATATTGAACAATGGTTCACTGAAGACCCAGGTCCAGATGAAGCTCCCAGAATGCCAGAGGCTG",
    "CTCCCCCCGTGGCCCCTGCACCAGCAGCTCCTACACCGGCGGCCCCTGCACCAGCCCCCTCCTGGCCCCT",
    "GTCATCTTCTGTCCCTTCCCAGAAAACCTACCAGGGCAGCTACGGTTTCCGTCTGGGCTTCTTGCATTCT",
    "GGGACAGCCA"
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub bases: usize,
    pub encoded_bytes: usize,
    pub round_trip: bool,
}

pub fn strand(dna: &str) -> Result<Vec<DNASymbol>> {
    dna.chars().map(DNASymbol::from_base).collect()
}

pub fn bases(symbols: &[DNASymbol]) -> String {
    symbols.iter().map(DNASymbol::base).collect()
}

pub fn encode(dna: &str) -> Result<Vec<u8>> {
    let codec = SymbolSequenceCodec::new(DNASymbol::from_key);
    let symbols = strand(dna)?;
    let mut output = ByteArrayBitOutputStream::new();
    codec.write_to(&mut output, &symbols)?;
    output.into_bytes()
}

pub fn decode(encoded: &[u8]) -> Result<String> {
    let codec = SymbolSequenceCodec::new(DNASymbol::from_key);
    let mut input = ByteArrayBitInputStream::new(encoded);
    let symbols = codec.read_from(&mut input)?;
    Ok(bases(&symbols))
}

pub fn run() -> Result<Summary> {
    let encoded = encode(TP53_FRAGMENT)?;
    let decoded = decode(&encoded)?;
    Ok(Summary {
        bases: TP53_FRAGMENT.chars().count(),
        encoded_bytes: encoded.len(),
        round_trip: decoded == TP53_FRAGMENT,
    })
}
