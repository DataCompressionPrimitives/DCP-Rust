use super::quadtree::{self, Block};
use crate::{DcpError, Result as DcpResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub x: i32,
    pub y: i32,
    pub timestamp: i64,
    pub polarity: bool,
}

impl Event {
    pub fn new(x: i32, y: i32, timestamp: i64, polarity: bool) -> Self {
        Self {
            x,
            y,
            timestamp,
            polarity,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Result {
    width: i32,
    height: i32,
    minimum_block_size: i32,
    maximum_block_size: i32,
    block_x: Vec<i32>,
    block_y: Vec<i32>,
    block_size: Vec<i32>,
    block_event_counts: Vec<i32>,
    block_first_timestamp: Vec<i64>,
    event_x: Vec<i32>,
    event_y: Vec<i32>,
    timestamp_deltas: Vec<i64>,
    polarity: Vec<bool>,
}

impl Result {
    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn minimum_block_size(&self) -> i32 {
        self.minimum_block_size
    }

    pub fn maximum_block_size(&self) -> i32 {
        self.maximum_block_size
    }

    pub fn block_count(&self) -> usize {
        self.block_x.len()
    }

    pub fn event_count(&self) -> usize {
        self.event_x.len()
    }

    pub fn block_x(&self) -> Vec<i32> {
        self.block_x.clone()
    }

    pub fn block_y(&self) -> Vec<i32> {
        self.block_y.clone()
    }

    pub fn block_size(&self) -> Vec<i32> {
        self.block_size.clone()
    }

    pub fn block_event_counts(&self) -> Vec<i32> {
        self.block_event_counts.clone()
    }

    pub fn block_first_timestamp(&self) -> Vec<i64> {
        self.block_first_timestamp.clone()
    }

    pub fn event_x(&self) -> Vec<i32> {
        self.event_x.clone()
    }

    pub fn event_y(&self) -> Vec<i32> {
        self.event_y.clone()
    }

    pub fn timestamp_deltas(&self) -> Vec<i64> {
        self.timestamp_deltas.clone()
    }

    pub fn polarity(&self) -> Vec<bool> {
        self.polarity.clone()
    }
}

pub fn encode(
    events: &[Event],
    width: i32,
    height: i32,
    minimum_block_size: i32,
    maximum_block_size: i32,
) -> DcpResult<Result> {
    for event in events {
        if event.x < 0 || event.x >= width || event.y < 0 || event.y >= height {
            return Err(DcpError::invalid_argument(
                "Event coordinates are outside the sensor.",
            ));
        }
    }
    let blocks = quadtree::partition(
        width,
        height,
        minimum_block_size,
        maximum_block_size,
        |block| contains_event(events, block),
    )?;
    let mut assigned: Vec<Vec<Event>> = vec![Vec::new(); blocks.len()];
    for event in events {
        let block_index = find_block(&blocks, event.x, event.y);
        if block_index < 0 {
            return Err(DcpError::invalid_argument(
                "No quadtree block contains an event.",
            ));
        }
        assigned[block_index as usize].push(*event);
    }
    let mut block_x = vec![0i32; blocks.len()];
    let mut block_y = vec![0i32; blocks.len()];
    let mut block_size = vec![0i32; blocks.len()];
    let mut counts = vec![0i32; blocks.len()];
    let mut first_timestamps = vec![0i64; blocks.len()];
    let mut event_x = vec![0i32; events.len()];
    let mut event_y = vec![0i32; events.len()];
    let mut deltas = vec![0i64; events.len()];
    let mut polarities = vec![false; events.len()];
    let mut write = 0usize;
    for block in 0..blocks.len() {
        let definition = &blocks[block];
        block_x[block] = definition.x;
        block_y[block] = definition.y;
        block_size[block] = definition.size;
        let block_events = &mut assigned[block];
        block_events.sort_by_key(|event| event.timestamp);
        counts[block] = block_events.len() as i32;
        if block_events.is_empty() {
            continue;
        }
        first_timestamps[block] = block_events[0].timestamp;
        let mut previous = 0i64;
        for event in block_events.iter() {
            event_x[write] = event.x;
            event_y[write] = event.y;
            deltas[write] = event.timestamp.wrapping_sub(previous);
            polarities[write] = event.polarity;
            previous = event.timestamp;
            write += 1;
        }
    }
    Ok(Result {
        width,
        height,
        minimum_block_size,
        maximum_block_size,
        block_x,
        block_y,
        block_size,
        block_event_counts: counts,
        block_first_timestamp: first_timestamps,
        event_x,
        event_y,
        timestamp_deltas: deltas,
        polarity: polarities,
    })
}

pub fn decode(result: &Result) -> Vec<Event> {
    let mut events = vec![Event::new(0, 0, 0, false); result.event_count()];
    let mut read = 0usize;
    for block in 0..result.block_count() {
        let mut timestamp = 0i64;
        let count = result.block_event_counts[block];
        for _ in 0..count {
            timestamp = timestamp.wrapping_add(result.timestamp_deltas[read]);
            events[read] = Event::new(
                result.event_x[read],
                result.event_y[read],
                timestamp,
                result.polarity[read],
            );
            read += 1;
        }
    }
    events
}

fn contains_event(events: &[Event], block: &Block) -> bool {
    for event in events {
        if event.x >= block.x
            && event.x < block.x + block.size
            && event.y >= block.y
            && event.y < block.y + block.size
        {
            return true;
        }
    }
    false
}

fn find_block(blocks: &[Block], x: i32, y: i32) -> i32 {
    for (index, block) in blocks.iter().enumerate() {
        if x >= block.x && x < block.x + block.size && y >= block.y && y < block.y + block.size {
            return index as i32;
        }
    }
    -1
}
