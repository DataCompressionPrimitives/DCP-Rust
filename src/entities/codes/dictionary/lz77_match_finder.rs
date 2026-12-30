use crate::{DcpError, Result};

const HASH_BITS: usize = 16;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MULTIPLIER: u32 = 0x1E35_A7BD;

/// Result of a longest-match lookup: length and backward distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub length: i32,
    pub distance: i32,
}

impl Match {
    pub const NONE: Match = Match {
        length: 0,
        distance: 0,
    };

    pub fn found(&self) -> bool {
        self.length > 0
    }
}

impl Default for Match {
    fn default() -> Self {
        Self::NONE
    }
}

/// Readable LZ77 sliding-window match finder using 3-byte hash chains.
///
/// Callers insert positions in increasing order and ask for the longest earlier match at each
/// position. The chain length is bounded to keep pathological inputs predictable.
pub struct Lz77MatchFinder<'a> {
    input: &'a [u8],
    window_size: i32,
    minimum_match: i32,
    maximum_match: i32,
    chain_limit: i32,
    head: Vec<i32>,
    previous: Vec<i32>,
}

impl<'a> Lz77MatchFinder<'a> {
    pub fn new(
        input: &'a [u8],
        window_size: i32,
        minimum_match: i32,
        maximum_match: i32,
        chain_limit: i32,
    ) -> Result<Self> {
        if window_size < 1 || minimum_match < 1 || maximum_match < minimum_match || chain_limit < 1
        {
            return Err(DcpError::invalid_argument(
                "Invalid LZ77 match finder parameters.",
            ));
        }
        Ok(Self {
            input,
            window_size,
            minimum_match,
            maximum_match,
            chain_limit,
            head: vec![-1; HASH_SIZE],
            previous: vec![0; input.len()],
        })
    }

    pub fn with_default_chain_limit(
        input: &'a [u8],
        window_size: i32,
        minimum_match: i32,
        maximum_match: i32,
    ) -> Result<Self> {
        Self::new(input, window_size, minimum_match, maximum_match, 64)
    }

    pub fn new_with_default_chain_limit(
        input: &'a [u8],
        window_size: i32,
        minimum_match: i32,
        maximum_match: i32,
    ) -> Result<Self> {
        Self::with_default_chain_limit(input, window_size, minimum_match, maximum_match)
    }

    fn hash(&self, position: usize) -> usize {
        let value = ((self.input[position] as u32) << 16)
            | ((self.input[position + 1] as u32) << 8)
            | (self.input[position + 2] as u32);
        (value.wrapping_mul(HASH_MULTIPLIER) >> (32 - HASH_BITS)) as usize
    }

    pub fn find_longest_match(&self, position: i32) -> Result<Match> {
        if position < 0 || position as usize >= self.input.len() {
            return Err(DcpError::invalid_argument(format!(
                "Position out of range: {position}"
            )));
        }
        let position_index = position as usize;
        if position_index + 3 > self.input.len() {
            return Ok(Match::NONE);
        }
        let maximum_length = self
            .maximum_match
            .min((self.input.len() - position_index) as i32);
        let mut best_length: i32 = 0;
        let mut best_distance: i32 = 0;
        let mut candidate = self.head[self.hash(position_index)];
        let mut chain: i32 = 0;
        while candidate >= 0 && chain < self.chain_limit {
            let candidate_index = candidate as usize;
            if candidate < position && position - candidate <= self.window_size {
                if self.input[candidate_index + best_length as usize]
                    == self.input[position_index + best_length as usize]
                {
                    let mut length: i32 = 0;
                    while length < maximum_length
                        && self.input[candidate_index + length as usize]
                            == self.input[position_index + length as usize]
                    {
                        length += 1;
                    }
                    if length > best_length {
                        best_length = length;
                        best_distance = position - candidate;
                        if length == maximum_length {
                            break;
                        }
                    }
                }
            }
            candidate = self.previous[candidate_index];
            chain += 1;
        }
        if best_length >= self.minimum_match {
            Ok(Match {
                length: best_length,
                distance: best_distance,
            })
        } else {
            Ok(Match::NONE)
        }
    }

    pub fn insert(&mut self, position: i32) -> Result<()> {
        if position < 0 || position as usize >= self.input.len() {
            return Err(DcpError::invalid_argument(format!(
                "Position out of range: {position}"
            )));
        }
        let position_index = position as usize;
        if position_index + 3 > self.input.len() {
            return Ok(());
        }
        let hash = self.hash(position_index);
        self.previous[position_index] = self.head[hash];
        self.head[hash] = position;
        Ok(())
    }
}

/// Alias for the nested Java `Lz77MatchFinder.Match` type.
pub type Lz77Match = Match;
