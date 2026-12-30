//! Unique DNA base symbols built on the DCP symbol multiton.

use dcp::entities::bit::BitStreamSerializable;
use dcp::entities::primitives::UnsignedInteger;
use dcp::entities::symbol::{Symbol, SymbolMultiton, SymbolState};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result};

/// One singleton-valued symbol per DNA base. Every base uses index value 0;
/// uniqueness is carried by the multiton key and symbol key.
#[derive(Clone, Copy, Debug)]
pub struct DNASymbol {
    state: SymbolState,
    base: char,
    key: i32,
}

impl DNASymbol {
    const fn new(base: char, key: i32) -> Self {
        Self {
            state: SymbolState::new(0),
            base,
            key,
        }
    }

    #[allow(non_upper_case_globals)]
    pub const A: DNASymbol = DNASymbol::new('A', 0);
    #[allow(non_upper_case_globals)]
    pub const C: DNASymbol = DNASymbol::new('C', 1);
    #[allow(non_upper_case_globals)]
    pub const G: DNASymbol = DNASymbol::new('G', 2);
    #[allow(non_upper_case_globals)]
    pub const T: DNASymbol = DNASymbol::new('T', 3);

    pub fn alphabet() -> SymbolMultiton<char, DNASymbol> {
        let mut symbols = SymbolMultiton::new(|base| Self::create(*base));
        for base in ['A', 'C', 'G', 'T'] {
            symbols.intern(base).expect("known DNA base is valid");
        }
        symbols
    }

    pub fn from_index(index: i32) -> Result<Self> {
        Self::from_key(index)
    }

    pub fn from_key(key: i32) -> Result<Self> {
        match key {
            0 => Ok(Self::A),
            1 => Ok(Self::C),
            2 => Ok(Self::G),
            3 => Ok(Self::T),
            _ => Err(DcpError::invalid_argument(format!(
                "Unknown DNA symbol key: {key}"
            ))),
        }
    }

    pub fn from_base(base: char) -> Result<Self> {
        match base {
            'A' => Ok(Self::A),
            'C' => Ok(Self::C),
            'G' => Ok(Self::G),
            'T' => Ok(Self::T),
            _ => Err(DcpError::invalid_argument(format!(
                "Unknown DNA base: {base}"
            ))),
        }
    }

    fn create(base: char) -> Result<Self> {
        match Self::from_base(base) {
            Ok(symbol) => Ok(symbol),
            Err(_) => Err(DcpError::invalid_argument(format!(
                "Unknown DNA base: {base}"
            ))),
        }
    }

    pub fn base(&self) -> char {
        self.base
    }

    pub fn key(&self) -> i32 {
        self.key
    }
}

impl PartialEq for DNASymbol {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.base == other.base
    }
}

impl Eq for DNASymbol {}

impl std::fmt::Display for DNASymbol {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.base)
    }
}

impl Symbol for DNASymbol {
    fn symbol_state(&self) -> &SymbolState {
        &self.state
    }

    fn symbol_state_mut(&mut self) -> &mut SymbolState {
        &mut self.state
    }

    fn key(&self) -> i32 {
        self.key
    }
}

impl BitStreamSerializable for DNASymbol {
    fn read_from(&self, bit_input_stream: &mut dyn BitInputStream) -> Result<Self> {
        let key = UnsignedInteger::read_with_size(bit_input_stream, 2)?.value() as i32;
        Self::from_key(key)
    }

    fn write_to(&self, bit_output_stream: &mut dyn BitOutputStream) -> Result<()> {
        UnsignedInteger::new(i64::from(self.key), 2)?.write_to(bit_output_stream)
    }
}
