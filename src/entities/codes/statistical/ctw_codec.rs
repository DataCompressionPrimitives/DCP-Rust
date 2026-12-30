use crate::entities::bit::bit_stream_codec::BitStreamCodec;
use crate::entities::bit::BitStreamCodecSupport;
use crate::entities::entropy::ArithmeticCodingEngine;
use crate::io::{BitInputStream, BitOutputStream};
use crate::{DcpError, Result};

const PROBABILITY_SCALE: f64 = 65536.0;
const BINARY_TOTAL: i64 = 65536;

/// Context Tree Weighting (CTW) style codec for byte arrays.
///
/// Bits are coded MSB-first using an adaptive binary context tree of depth `depth`. Each node
/// mixes a Krichevsky-Trofimov estimator with the weighted probability of its two children.
pub struct CtwCodec {
    depth: i32,
}

impl CtwCodec {
    pub fn new() -> Self {
        Self { depth: 8 }
    }

    pub fn with_depth(depth: i32) -> Result<Self> {
        if !(1..=12).contains(&depth) {
            return Err(DcpError::invalid_argument(format!(
                "CTW depth must be in range 1-12. Depth: {depth}"
            )));
        }
        Ok(Self { depth })
    }

    pub fn new_with_depth(depth: i32) -> Result<Self> {
        Self::with_depth(depth)
    }

    pub fn depth(&self) -> i32 {
        self.depth
    }
}

impl Default for CtwCodec {
    fn default() -> Self {
        Self::new()
    }
}

struct Node {
    zero_count: i32,
    one_count: i32,
    log_kt: f64,
    log_pw: f64,
    child_zero: Option<usize>,
    child_one: Option<usize>,
}

impl Node {
    fn new() -> Self {
        Self {
            zero_count: 0,
            one_count: 0,
            log_kt: 0.0,
            log_pw: 0.0,
            child_zero: None,
            child_one: None,
        }
    }
}

struct Model {
    depth: usize,
    nodes: Vec<Node>,
    path: Vec<usize>,
    saved_zero: Vec<i32>,
    saved_one: Vec<i32>,
    saved_log_kt: Vec<f64>,
    saved_log_pw: Vec<f64>,
}

impl Model {
    fn new(depth: usize) -> Self {
        Self {
            depth,
            nodes: vec![Node::new()],
            path: vec![0; depth + 1],
            saved_zero: vec![0; depth + 1],
            saved_one: vec![0; depth + 1],
            saved_log_kt: vec![0.0; depth + 1],
            saved_log_pw: vec![0.0; depth + 1],
        }
    }

    fn root_log_pw(&self) -> f64 {
        self.nodes[0].log_pw
    }

    fn prepare_path(&mut self, history: i64) {
        self.path[0] = 0;
        let mut node = 0usize;
        for depth_index in 1..=self.depth {
            let branch = ((history as u64 >> (depth_index - 1)) & 1) as i32;
            let existing = if branch == 0 {
                self.nodes[node].child_zero
            } else {
                self.nodes[node].child_one
            };
            let child = match existing {
                Some(child) => child,
                None => {
                    let new_index = self.nodes.len();
                    self.nodes.push(Node::new());
                    if branch == 0 {
                        self.nodes[node].child_zero = Some(new_index);
                    } else {
                        self.nodes[node].child_one = Some(new_index);
                    }
                    new_index
                }
            };
            self.path[depth_index] = child;
            node = child;
        }
    }

    fn candidate_log_pw(&mut self, bit: i32) -> f64 {
        self.save_path();
        self.apply_update(bit);
        let result = self.nodes[0].log_pw;
        self.restore_path();
        result
    }

    fn commit(&mut self, bit: i32) {
        self.apply_update(bit);
    }

    fn save_path(&mut self) {
        for depth_index in 0..=self.depth {
            let node = self.path[depth_index];
            self.saved_zero[depth_index] = self.nodes[node].zero_count;
            self.saved_one[depth_index] = self.nodes[node].one_count;
            self.saved_log_kt[depth_index] = self.nodes[node].log_kt;
            self.saved_log_pw[depth_index] = self.nodes[node].log_pw;
        }
    }

    fn restore_path(&mut self) {
        for depth_index in 0..=self.depth {
            let node = self.path[depth_index];
            self.nodes[node].zero_count = self.saved_zero[depth_index];
            self.nodes[node].one_count = self.saved_one[depth_index];
            self.nodes[node].log_kt = self.saved_log_kt[depth_index];
            self.nodes[node].log_pw = self.saved_log_pw[depth_index];
        }
    }

    fn apply_update(&mut self, bit: i32) {
        for depth_index in 0..=self.depth {
            let node = self.path[depth_index];
            let total = self.nodes[node].zero_count + self.nodes[node].one_count;
            let old_count = if bit == 0 {
                self.nodes[node].zero_count
            } else {
                self.nodes[node].one_count
            };
            self.nodes[node].log_kt +=
                (f64::from(old_count) + 0.5).ln() - (f64::from(total) + 1.0).ln();
            if bit == 0 {
                self.nodes[node].zero_count += 1;
            } else {
                self.nodes[node].one_count += 1;
            }
        }
        let log_half = 0.5f64.ln();
        let mut depth_index = self.depth as i32;
        while depth_index >= 0 {
            let node = self.path[depth_index as usize];
            if depth_index as usize == self.depth {
                self.nodes[node].log_pw = self.nodes[node].log_kt;
            } else {
                let child_zero_log_pw = self.nodes[node]
                    .child_zero
                    .map_or(0.0, |child| self.nodes[child].log_pw);
                let child_one_log_pw = self.nodes[node]
                    .child_one
                    .map_or(0.0, |child| self.nodes[child].log_pw);
                let log_kt = self.nodes[node].log_kt;
                self.nodes[node].log_pw = log_add_exp(
                    log_half + log_kt,
                    log_half + child_zero_log_pw + child_one_log_pw,
                );
            }
            depth_index -= 1;
        }
    }
}

fn log_add_exp(first: f64, second: f64) -> f64 {
    if first == f64::NEG_INFINITY {
        return second;
    }
    if second == f64::NEG_INFINITY {
        return first;
    }
    let maximum = first.max(second);
    maximum + (-(first - second).abs()).exp().ln_1p()
}

fn scaled_zero_probability(before_log_pw: f64, zero_log_pw: f64) -> i64 {
    let mut probability_zero = (zero_log_pw - before_log_pw).exp();
    if probability_zero.is_nan() || probability_zero <= 0.0 {
        probability_zero = 1.0 / PROBABILITY_SCALE;
    } else if probability_zero >= 1.0 {
        probability_zero = 1.0 - (1.0 / PROBABILITY_SCALE);
    }
    let mut scaled = (probability_zero * PROBABILITY_SCALE).round() as i64;
    if scaled < 1 {
        scaled = 1;
    }
    if scaled >= BINARY_TOTAL {
        scaled = BINARY_TOTAL - 1;
    }
    scaled
}

impl BitStreamCodec<Option<i64>> for CtwCodec {
    fn encode_to(
        &self,
        bit_output_stream: &mut dyn BitOutputStream,
        bit_input_stream: &mut dyn BitInputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "CTW length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        BitStreamCodecSupport::write_unsigned(bit_output_stream, i64::from(self.depth), 8)?;
        let mut model = Model::new(self.depth as usize);
        let history_mask = (1i64 << self.depth) - 1;
        let mut history: i64 = 0;
        {
            let mut encoder = ArithmeticCodingEngine::Encoder::new(&mut *bit_output_stream);
            let mut index: i64 = 0;
            while index < hint {
                let input_byte = i32::from(bit_input_stream.read_byte()?);
                for bit_index in (0..=7i32).rev() {
                    let bit = (input_byte >> bit_index) & 1;
                    model.prepare_path(history);
                    let before = model.root_log_pw();
                    let zero_after = model.candidate_log_pw(0);
                    let _ = model.candidate_log_pw(1);
                    let zero_weight = scaled_zero_probability(before, zero_after);
                    if bit == 0 {
                        encoder.encode(0, zero_weight, BINARY_TOTAL)?;
                    } else {
                        encoder.encode(zero_weight, BINARY_TOTAL, BINARY_TOTAL)?;
                    }
                    model.commit(bit);
                    history = ((history << 1) | i64::from(bit)) & history_mask;
                }
                index += 1;
            }
            encoder.finish()?;
        }
        BitStreamCodecSupport::write_unsigned(bit_output_stream, 0, 32)?;
        Ok(())
    }

    fn decode_from(
        &self,
        bit_input_stream: &mut dyn BitInputStream,
        bit_output_stream: &mut dyn BitOutputStream,
        hint: Option<i64>,
    ) -> Result<()> {
        let hint = match hint {
            Some(value) if value >= 0 => value,
            _ => {
                return Err(DcpError::invalid_argument(
                    "CTW length hint must be non-negative.",
                ))
            }
        };
        if hint == 0 {
            return Ok(());
        }
        let stream_depth = BitStreamCodecSupport::read_unsigned(bit_input_stream, 8)? as i32;
        if !(1..=12).contains(&stream_depth) {
            return Err(DcpError::invalid_argument(format!(
                "CTW depth out of range. Depth: {stream_depth}"
            )));
        }
        let mut model = Model::new(stream_depth as usize);
        let history_mask = (1i64 << stream_depth) - 1;
        let mut history: i64 = 0;
        let mut decoder = ArithmeticCodingEngine::Decoder::new(bit_input_stream)?;
        let mut byte_index: i64 = 0;
        while byte_index < hint {
            let mut value: i32 = 0;
            for _bit_index in (0..=7i32).rev() {
                model.prepare_path(history);
                let before = model.root_log_pw();
                let zero_after = model.candidate_log_pw(0);
                let _ = model.candidate_log_pw(1);
                let zero_weight = scaled_zero_probability(before, zero_after);
                let symbol_value = decoder.value(BINARY_TOTAL)?;
                let bit: i32;
                if symbol_value < zero_weight {
                    bit = 0;
                    decoder.update(0, zero_weight, BINARY_TOTAL)?;
                } else {
                    bit = 1;
                    decoder.update(zero_weight, BINARY_TOTAL, BINARY_TOTAL)?;
                }
                model.commit(bit);
                history = ((history << 1) | i64::from(bit)) & history_mask;
                value = (value << 1) | bit;
            }
            bit_output_stream.write_byte(value as u8)?;
            byte_index += 1;
        }
        Ok(())
    }
}
