//! Utah teapot vertex-column compression via Morton ordering and frame-of-reference coding.

use dcp::entities::codes::FrameOfReference;
use dcp::entities::graphics::Morton3D;
use dcp::io::impls::{ByteArrayBitInputStream, ByteArrayBitOutputStream};
use dcp::Result as DcpResult;

use super::teapot_obj::TeapotObj;

const SCALE: f64 = 1_000_000.0;

pub struct TeapotMeshCompressionExample;

pub struct Statistics {
    pub vertex_count: i32,
    pub face_count: i32,
    pub raw_bytes: i32,
    pub compressed_bytes: i32,
    pub round_trip: bool,
}

impl TeapotMeshCompressionExample {
    pub fn run() -> DcpResult<Statistics> {
        let mesh = TeapotObj::load()?;
        let vertices = &mesh.vertices;
        let face_count = mesh.face_count;
        let count = vertices.len();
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
        let mut mx = Vec::with_capacity(count);
        let mut my = Vec::with_capacity(count);
        let mut mz = Vec::with_capacity(count);
        for vertex in vertices {
            mx.push(quantize(vertex[0], minimum[0], maximum[0]));
            my.push(quantize(vertex[1], minimum[1], maximum[1]));
            mz.push(quantize(vertex[2], minimum[2], maximum[2]));
        }
        let order = Morton3D::sort_order(&mx, &my, &mz)?;
        let mut xs = Vec::with_capacity(count);
        let mut ys = Vec::with_capacity(count);
        let mut zs = Vec::with_capacity(count);
        for &vertex_index in &order {
            let vertex = vertices[vertex_index];
            xs.push(java_round(vertex[0] * SCALE) as i32);
            ys.push(java_round(vertex[1] * SCALE) as i32);
            zs.push(java_round(vertex[2] * SCALE) as i32);
        }
        let encoded = {
            let mut output = ByteArrayBitOutputStream::new();
            FrameOfReference::write_ints(&mut output, &xs, 256)?;
            FrameOfReference::write_ints(&mut output, &ys, 256)?;
            FrameOfReference::write_ints(&mut output, &zs, 256)?;
            output.into_bytes()?
        };
        let mut input = ByteArrayBitInputStream::new(&encoded);
        let restored_x = FrameOfReference::read_ints(&mut input)?;
        let restored_y = FrameOfReference::read_ints(&mut input)?;
        let restored_z = FrameOfReference::read_ints(&mut input)?;
        let round_trip = xs == restored_x && ys == restored_y && zs == restored_z;
        let raw_bytes = count as i32 * 3 * 4;
        Ok(Statistics {
            vertex_count: count as i32,
            face_count,
            raw_bytes,
            compressed_bytes: encoded.len() as i32,
            round_trip,
        })
    }
}

fn quantize(value: f64, minimum: f64, maximum: f64) -> i32 {
    let span = maximum - minimum;
    if span == 0.0 {
        return 0;
    }
    let maximum_coordinate: i32 = (1i32 << Morton3D::BITS_PER_COORDINATE) - 1;
    let rounded = java_round((value - minimum) / span * f64::from(maximum_coordinate));
    rounded.max(0).min(i64::from(maximum_coordinate)) as i32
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
