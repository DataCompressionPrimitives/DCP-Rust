//! Composable graph compression showcase on the Utah teapot mesh.

use std::collections::BTreeSet;

use dcp::entities::bit::{BitStreamCodec, BitStreamSerializable};
use dcp::entities::codes::RangeCodec;
use dcp::entities::graphics::Morton3D;
use dcp::entities::primitives::{Base128Varint, UnsignedInteger};
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::io::{BitInputStream, BitOutputStream};
use dcp::{DcpError, Result as DcpResult};

use super::teapot_obj::TeapotObj;

const MAGIC: [u8; 8] = *b"DCPGRAPH";
const VERSION: i64 = 1;
const MORTON_BITS: i32 = 10;
const MORTON_MAXIMUM: i32 = (1 << MORTON_BITS) - 1;

pub struct TeapotGraphCompressionExample;

pub struct Result {
    pub vertex_count: i32,
    pub triangle_count: i32,
    pub undirected_edge_count: i32,
    pub directed_adjacency_count: i32,
    pub raw_bytes: i32,
    pub compressed_bytes: i32,
    pub round_trip: bool,
}

impl TeapotGraphCompressionExample {
    pub fn run() -> DcpResult<Result> {
        let mesh = TeapotObj::load()?;
        let vertex_count = mesh.vertices.len();
        let mut unordered: Vec<BTreeSet<i32>> = vec![BTreeSet::new(); vertex_count];
        for face in &mesh.faces {
            for edge in 0..3usize {
                let first = face[edge];
                let second = face[(edge + 1) % 3];
                if first == second {
                    continue;
                }
                unordered[first as usize].insert(second);
                unordered[second as usize].insert(first);
            }
        }
        let order = morton_order(&mesh.vertices)?;
        let mut new_index = vec![0i32; vertex_count];
        for (index, &vertex) in order.iter().enumerate() {
            new_index[vertex] = index as i32;
        }
        let mut adjacency: Vec<Vec<i32>> = Vec::with_capacity(vertex_count);
        let mut directed_count: i32 = 0;
        for &vertex in &order {
            let mut remapped = BTreeSet::new();
            for &neighbor in &unordered[vertex] {
                remapped.insert(new_index[neighbor as usize]);
            }
            let row: Vec<i32> = remapped.into_iter().collect();
            directed_count += row.len() as i32;
            adjacency.push(row);
        }
        let encoded = Self::encode(&adjacency, directed_count)?;
        let decoded = Self::decode(&encoded)?;
        let mut round_trip = decoded.len() == adjacency.len();
        for index in 0..adjacency.len() {
            if !round_trip {
                break;
            }
            round_trip = adjacency[index] == decoded[index];
        }
        let raw_bytes = vertex_count as i32 * 4 + directed_count * 4;
        Ok(Result {
            vertex_count: vertex_count as i32,
            triangle_count: mesh.faces.len() as i32,
            undirected_edge_count: directed_count / 2,
            directed_adjacency_count: directed_count,
            raw_bytes,
            compressed_bytes: encoded.len() as i32,
            round_trip,
        })
    }

    pub fn encode(adjacency: &[Vec<i32>], directed_count: i32) -> DcpResult<Vec<u8>> {
        let varint_data = {
            let mut varints = ByteArrayBitOutputStream::new();
            for row in adjacency {
                Base128Varint::write_unsigned(&mut varints, row.len() as i64)?;
            }
            for row in adjacency {
                let mut previous: i32 = -1;
                for &neighbor in row {
                    if neighbor <= previous || neighbor >= adjacency.len() as i32 {
                        return Err(DcpError::invalid_argument(
                            "Adjacency rows must be sorted and in range.",
                        ));
                    }
                    Base128Varint::write_unsigned(&mut varints, i64::from(neighbor - previous))?;
                    previous = neighbor;
                }
            }
            varints.into_bytes()?
        };
        let compressed =
            encode_with_codec(&RangeCodec, &varint_data, Some(varint_data.len() as i64))?;
        let mut output = ByteArrayBitOutputStream::new();
        output.write_bytes(&MAGIC)?;
        UnsignedInteger::new(VERSION, 8)?.write_to(&mut output)?;
        UnsignedInteger::new(adjacency.len() as i64, 32)?.write_to(&mut output)?;
        UnsignedInteger::new(i64::from(directed_count), 32)?.write_to(&mut output)?;
        UnsignedInteger::new(varint_data.len() as i64, 32)?.write_to(&mut output)?;
        UnsignedInteger::new(compressed.len() as i64, 32)?.write_to(&mut output)?;
        output.write_bytes(&compressed)?;
        output.into_bytes()
    }

    pub fn decode(encoded: &[u8]) -> DcpResult<Vec<Vec<i32>>> {
        if encoded.len() < MAGIC.len() + 1 + 4 * 4 {
            return Err(DcpError::invalid_argument("Truncated graph stream header."));
        }
        let mut input = ByteArrayBitInputStream::new(encoded);
        let mut magic = [0u8; 8];
        input.read_bytes(&mut magic)?;
        if magic != MAGIC {
            return Err(DcpError::invalid_argument("Invalid graph stream magic."));
        }
        let version = UnsignedInteger::read_with_size(&mut input, 8)?.value();
        if version != VERSION {
            return Err(DcpError::invalid_argument(format!(
                "Unsupported graph stream version: {version}"
            )));
        }
        let vertex_count = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        let directed_count = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        let varint_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        let compressed_length = UnsignedInteger::read_with_size(&mut input, 32)?.value() as i32;
        if vertex_count < 0 || directed_count < 0 || varint_length < 0 || compressed_length < 0 {
            return Err(DcpError::invalid_argument("Invalid graph stream header."));
        }
        let mut compressed = vec![0u8; compressed_length as usize];
        input.read_bytes(&mut compressed)?;
        let varint_data =
            decode_with_codec(&RangeCodec, &compressed, Some(i64::from(varint_length)))?;
        let mut varint_input = ByteArrayBitInputStream::new(&varint_data);
        let mut degrees = vec![0i32; vertex_count as usize];
        let mut total: i64 = 0;
        for degree_slot in degrees.iter_mut() {
            let degree = Base128Varint::read_unsigned(&mut varint_input)?;
            if degree < 0
                || degree > i64::from(vertex_count)
                || total + degree > i64::from(directed_count)
            {
                return Err(DcpError::invalid_argument("Invalid graph degree."));
            }
            *degree_slot = degree as i32;
            total += degree;
        }
        if total != i64::from(directed_count) {
            return Err(DcpError::invalid_argument(
                "Graph degree sum does not match edge count.",
            ));
        }
        let mut adjacency: Vec<Vec<i32>> = Vec::with_capacity(vertex_count as usize);
        for &degree in &degrees {
            let mut row = vec![0i32; degree as usize];
            let mut previous: i32 = -1;
            for slot in row.iter_mut() {
                let delta = Base128Varint::read_unsigned(&mut varint_input)?;
                let next = i64::from(previous) + delta;
                if delta < 1 || delta > i64::from(vertex_count) || next >= i64::from(vertex_count) {
                    return Err(DcpError::invalid_argument("Invalid graph adjacency delta."));
                }
                previous = next as i32;
                *slot = previous;
            }
            adjacency.push(row);
        }
        Ok(adjacency)
    }
}

fn encode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    input: &[u8],
    hint: Option<i64>,
) -> DcpResult<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(input);
    codec.encode_to(&mut output, &mut input_stream, hint)?;
    output.into_bytes()
}

fn decode_with_codec(
    codec: &dyn BitStreamCodec<Option<i64>>,
    encoded: &[u8],
    hint: Option<i64>,
) -> DcpResult<Vec<u8>> {
    let mut output = ByteArrayBitOutputStream::new();
    let mut input_stream = ByteArrayBitInputStream::new(encoded);
    codec.decode_from(&mut input_stream, &mut output, hint)?;
    output.into_bytes()
}

fn morton_order(vertices: &[[f64; 3]]) -> DcpResult<Vec<usize>> {
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            if vertex[axis] < minimum[axis] {
                minimum[axis] = vertex[axis];
            }
            if vertex[axis] > maximum[axis] {
                maximum[axis] = vertex[axis];
            }
        }
    }
    let mut x = Vec::with_capacity(vertices.len());
    let mut y = Vec::with_capacity(vertices.len());
    let mut z = Vec::with_capacity(vertices.len());
    for vertex in vertices {
        x.push(quantize(vertex[0], minimum[0], maximum[0]));
        y.push(quantize(vertex[1], minimum[1], maximum[1]));
        z.push(quantize(vertex[2], minimum[2], maximum[2]));
    }
    Morton3D::sort_order(&x, &y, &z)
}

fn quantize(value: f64, minimum: f64, maximum: f64) -> i32 {
    if maximum <= minimum {
        return 0;
    }
    java_round((value - minimum) / (maximum - minimum) * f64::from(MORTON_MAXIMUM)) as i32
}

fn java_round(value: f64) -> i64 {
    if value.is_nan() {
        return 0;
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            i64::MAX
        } else {
            i64::MIN
        };
    }
    (value + 0.5).floor() as i64
}
