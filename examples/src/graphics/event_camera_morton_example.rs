//! Sparse event-camera stream with Morton ordering and quadtree timestamp deltas.

use std::cmp::Ordering;

use dcp::entities::bit::Bit;
use dcp::entities::graphics::Morton3D;
use dcp::entities::primitives::Base128Varint;
use dcp::entities::specialized::event_camera_quadtree::{self, Event};
use dcp::io::impls::ByteArrayBitOutputStream;
use dcp::io::BitOutputStream;
use dcp::Result as DcpResult;

const WIDTH: i32 = 64;
const HEIGHT: i32 = 64;
const EVENT_COUNT: i32 = 512;
const PREFIX_EVENTS: usize = 64;
const MINIMUM_BLOCK: i32 = 4;
const MAXIMUM_BLOCK: i32 = 32;
const TIME_RESOLUTION_BITS: u32 = 10;
const RAW_BYTES_PER_EVENT: i32 = 4 * 2 + 8 + 1;
const EVENT_CLUSTERS: i32 = 4;
const CLUSTER_SPACING: i32 = 12;
const CLUSTER_JITTER: i32 = 3;
const TIME_STEP: i32 = 4;

pub struct EventCameraMortonExample;

pub struct Result {
    pub event_count: i32,
    pub block_count: i32,
    pub temporal_prefix_distance: f64,
    pub morton_prefix_distance: f64,
    pub raw_bytes: i32,
    pub encoded_bytes: i32,
    pub round_trip: bool,
}

impl EventCameraMortonExample {
    pub fn run() -> DcpResult<Result> {
        let events = generate_events();
        let mut temporal = events.clone();
        temporal.sort_by_key(|event| event.timestamp);
        let temporal_prefix_distance = average_prefix_distance(&temporal);
        let morton = morton_order(&events)?;
        let morton_prefix_distance = average_prefix_distance(&morton);
        let encoded =
            event_camera_quadtree::encode(&morton, WIDTH, HEIGHT, MINIMUM_BLOCK, MAXIMUM_BLOCK)?;
        let decoded = event_camera_quadtree::decode(&encoded);
        let round_trip = same_event_multiset(&events, &decoded);
        let encoded_bytes = estimate_serialized_bytes(&encoded)?;
        Ok(Result {
            event_count: events.len() as i32,
            block_count: encoded.block_count() as i32,
            temporal_prefix_distance,
            morton_prefix_distance,
            raw_bytes: events.len() as i32 * RAW_BYTES_PER_EVENT,
            encoded_bytes,
            round_trip,
        })
    }
}

fn generate_events() -> Vec<Event> {
    let mut events = Vec::with_capacity(EVENT_COUNT as usize);
    for index in 0..EVENT_COUNT {
        let cluster = index % EVENT_CLUSTERS;
        let drift = index / 32;
        let center_x = (CLUSTER_SPACING + cluster * CLUSTER_SPACING + drift) % WIDTH;
        let center_y = (18 + ((cluster * 11) % 24) + drift / 2) % HEIGHT;
        let jitter = CLUSTER_JITTER * 2 + 1;
        let x = clamp(
            center_x + ((index * 7) % jitter) - CLUSTER_JITTER,
            0,
            WIDTH - 1,
        );
        let y = clamp(
            center_y + ((index * 11) % jitter) - CLUSTER_JITTER,
            0,
            HEIGHT - 1,
        );
        let timestamp = i64::from(index) * i64::from(TIME_STEP) + (i64::from(index) * 13 % 5);
        events.push(Event::new(x, y, timestamp, index & 1 == 0));
    }
    events
}

fn morton_order(events: &[Event]) -> DcpResult<Vec<Event>> {
    let mut maximum_timestamp = 0i64;
    for event in events {
        maximum_timestamp = maximum_timestamp.max(event.timestamp);
    }
    let mut x = Vec::with_capacity(events.len());
    let mut y = Vec::with_capacity(events.len());
    let mut time = Vec::with_capacity(events.len());
    let time_maximum = (1i32 << TIME_RESOLUTION_BITS) - 1;
    for event in events {
        x.push(event.x);
        y.push(event.y);
        time.push(if maximum_timestamp == 0 {
            0
        } else {
            java_round(event.timestamp as f64 / maximum_timestamp as f64 * f64::from(time_maximum))
                as i32
        });
    }
    let order = Morton3D::sort_order(&x, &y, &time)?;
    let mut sorted = Vec::with_capacity(events.len());
    for index in order {
        sorted.push(events[index]);
    }
    Ok(sorted)
}

fn average_prefix_distance(events: &[Event]) -> f64 {
    let limit = PREFIX_EVENTS.min(events.len());
    if limit < 2 {
        return 0.0;
    }
    let mut total = 0.0f64;
    for index in 1..limit {
        total += f64::from((events[index].x - events[index - 1].x).abs())
            + f64::from((events[index].y - events[index - 1].y).abs());
    }
    total / (limit - 1) as f64
}

fn same_event_multiset(expected: &[Event], actual: &[Event]) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    let left = sorted_copy(expected);
    let right = sorted_copy(actual);
    for index in 0..left.len() {
        if left[index].x != right[index].x
            || left[index].y != right[index].y
            || left[index].timestamp != right[index].timestamp
            || left[index].polarity != right[index].polarity
        {
            return false;
        }
    }
    true
}

fn sorted_copy(events: &[Event]) -> Vec<Event> {
    let mut copy = events.to_vec();
    copy.sort_by(|first, second| {
        first
            .timestamp
            .cmp(&second.timestamp)
            .then_with(|| first.x.cmp(&second.x))
            .then_with(|| first.y.cmp(&second.y))
            .then(Ordering::Equal)
    });
    copy
}

fn estimate_serialized_bytes(result: &event_camera_quadtree::Result) -> DcpResult<i32> {
    let mut output = ByteArrayBitOutputStream::new();
    Base128Varint::write_unsigned(&mut output, i64::from(result.width()))?;
    Base128Varint::write_unsigned(&mut output, i64::from(result.height()))?;
    Base128Varint::write_unsigned(&mut output, i64::from(result.minimum_block_size()))?;
    Base128Varint::write_unsigned(&mut output, i64::from(result.maximum_block_size()))?;
    Base128Varint::write_unsigned(&mut output, result.block_count() as i64)?;
    Base128Varint::write_unsigned(&mut output, result.event_count() as i64)?;
    let block_x = result.block_x();
    let block_y = result.block_y();
    let block_size = result.block_size();
    let counts = result.block_event_counts();
    let first_timestamps = result.block_first_timestamp();
    for block in 0..result.block_count() {
        Base128Varint::write_unsigned(&mut output, i64::from(block_x[block]))?;
        Base128Varint::write_unsigned(&mut output, i64::from(block_y[block]))?;
        Base128Varint::write_unsigned(&mut output, i64::from(block_size[block]))?;
        Base128Varint::write_unsigned(&mut output, i64::from(counts[block]))?;
        Base128Varint::write_unsigned(&mut output, first_timestamps[block])?;
    }
    let event_x = result.event_x();
    let event_y = result.event_y();
    let deltas = result.timestamp_deltas();
    let polarities = result.polarity();
    for index in 0..result.event_count() {
        Base128Varint::write_unsigned(&mut output, i64::from(event_x[index]))?;
        Base128Varint::write_unsigned(&mut output, i64::from(event_y[index]))?;
        Base128Varint::write_unsigned(&mut output, deltas[index])?;
        output.write_bit(if polarities[index] {
            Bit::TRUE
        } else {
            Bit::FALSE
        })?;
    }
    output.flush_bits()?;
    Ok(output.into_bytes()?.len() as i32)
}

fn clamp(value: i32, minimum: i32, maximum: i32) -> i32 {
    value.max(minimum).min(maximum)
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
