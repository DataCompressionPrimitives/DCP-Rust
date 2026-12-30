//! Coordinate function stored as quantized tensor-train cores and evaluated by contraction.

use dcp::entities::lossy::group_wise_quantizer::{Format, GroupWiseQuantizer};
use dcp::entities::lossy::tensor_train_packing::{Core, TensorTrainPacking};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::Result as DcpResult;

const GRID_SIZE: usize = 16;
const RANK: usize = 3;
const GROUP_SIZE: i32 = 16;
const QUERY_X: [usize; 6] = [0, 3, 8, 12, 15, 5];
const QUERY_Y: [usize; 6] = [0, 7, 8, 4, 15, 11];
const PI: f64 = std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct Result {
    pub grid_size: i32,
    pub parameter_count: i32,
    pub packed_bytes: i32,
    pub query_count: i32,
    pub max_abs_error: f64,
    pub core_versus_dense_error: f64,
    pub pack_round_trip: bool,
}

pub fn run() -> DcpResult<Result> {
    let first = Core::new(1, GRID_SIZE as i32, RANK as i32, first_core_values())?;
    let second = Core::new(RANK as i32, GRID_SIZE as i32, 1, second_core_values())?;
    let quantized = vec![quantize_core(&first)?, quantize_core(&second)?];
    let mut output = ByteArrayBitOutputStream::new();
    TensorTrainPacking::pack(&mut output, &quantized)?;
    let packed = output.into_bytes()?;
    let mut input = ByteArrayBitInputStream::new(&packed);
    let unpacked = TensorTrainPacking::unpack(&mut input)?;
    let mut pack_round_trip = unpacked.len() == quantized.len();
    for index in 0..quantized.len() {
        if !pack_round_trip {
            break;
        }
        pack_round_trip = quantized[index].values() == unpacked[index].values();
    }
    let dense = TensorTrainPacking::contract(&unpacked)?;
    let mut max_abs_error = 0.0f64;
    let mut core_versus_dense_error = 0.0f64;
    for query in 0..QUERY_X.len() {
        let qx = QUERY_X[query];
        let qy = QUERY_Y[query];
        let x = coordinate(qx);
        let y = coordinate(qy);
        let expected = coordinate_function(x, y);
        let via_core = TensorTrainPacking::contract_at(&unpacked, &[qx as i32, qy as i32])?;
        let via_dense = dense[qx * GRID_SIZE + qy];
        max_abs_error = max_abs_error.max((expected - via_core).abs());
        core_versus_dense_error = core_versus_dense_error.max((via_core - via_dense).abs());
    }
    let parameter_count = (first.left_rank() * first.physical_size() * first.right_rank()
        + second.left_rank() * second.physical_size() * second.right_rank())
        as i32;
    Ok(Result {
        grid_size: GRID_SIZE as i32,
        parameter_count,
        packed_bytes: packed.len() as i32,
        query_count: QUERY_X.len() as i32,
        max_abs_error,
        core_versus_dense_error,
        pack_round_trip,
    })
}

fn first_core_values() -> Vec<f64> {
    let mut values = vec![0.0f64; GRID_SIZE * RANK];
    for x_index in 0..GRID_SIZE {
        let x = coordinate(x_index);
        values[x_index * RANK] = 0.5;
        values[x_index * RANK + 1] = x;
        values[x_index * RANK + 2] = 0.25 * (PI * x).sin();
    }
    values
}

fn second_core_values() -> Vec<f64> {
    let mut values = vec![0.0f64; RANK * GRID_SIZE];
    for y_index in 0..GRID_SIZE {
        let y = coordinate(y_index);
        values[y_index] = 1.0;
        values[GRID_SIZE + y_index] = 0.75 * y;
        values[2 * GRID_SIZE + y_index] = (PI * y).cos();
    }
    values
}

fn quantize_core(core: &Core) -> DcpResult<Core> {
    let source = core.values();
    let float_values: Vec<f32> = source.iter().map(|&value| value as f32).collect();
    let quantized = GroupWiseQuantizer::quantize(&float_values, GROUP_SIZE, Format::Int4, 0)?;
    let restored = GroupWiseQuantizer::dequantize(&quantized);
    let values: Vec<f64> = restored.iter().map(|&value| value as f64).collect();
    Core::new(
        core.left_rank() as i32,
        core.physical_size() as i32,
        core.right_rank() as i32,
        values,
    )
}

fn coordinate(index: usize) -> f64 {
    -1.0 + 2.0 * index as f64 / (GRID_SIZE - 1) as f64
}

fn coordinate_function(x: f64, y: f64) -> f64 {
    0.5 + 0.75 * x * y + 0.25 * (PI * x).sin() * (PI * y).cos()
}
