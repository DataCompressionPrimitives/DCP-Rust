use crate::{DcpError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub x: i32,
    pub y: i32,
    pub size: i32,
}

impl Block {
    pub fn new(x: i32, y: i32, size: i32) -> Self {
        Self { x, y, size }
    }
}

fn is_power_of_two(value: i32) -> bool {
    value > 0 && (value & (value - 1)) == 0
}

fn split<F: Fn(&Block) -> bool>(
    block: Block,
    minimum_block_size: i32,
    split_predicate: &F,
    blocks: &mut Vec<Block>,
) {
    if block.size > minimum_block_size && split_predicate(&block) {
        let half = block.size / 2;
        split(
            Block::new(block.x, block.y, half),
            minimum_block_size,
            split_predicate,
            blocks,
        );
        split(
            Block::new(block.x + half, block.y, half),
            minimum_block_size,
            split_predicate,
            blocks,
        );
        split(
            Block::new(block.x, block.y + half, half),
            minimum_block_size,
            split_predicate,
            blocks,
        );
        split(
            Block::new(block.x + half, block.y + half, half),
            minimum_block_size,
            split_predicate,
            blocks,
        );
    } else {
        blocks.push(block);
    }
}

pub fn partition<F: Fn(&Block) -> bool>(
    width: i32,
    height: i32,
    minimum_block_size: i32,
    maximum_block_size: i32,
    split_predicate: F,
) -> Result<Vec<Block>> {
    if width <= 0
        || height <= 0
        || minimum_block_size < 1
        || maximum_block_size < minimum_block_size
    {
        return Err(DcpError::invalid_argument("Invalid quadtree dimensions."));
    }
    if !is_power_of_two(minimum_block_size) || !is_power_of_two(maximum_block_size) {
        return Err(DcpError::invalid_argument(
            "Quadtree block sizes must be powers of two.",
        ));
    }
    if width % maximum_block_size != 0
        || height % maximum_block_size != 0
        || maximum_block_size % minimum_block_size != 0
    {
        return Err(DcpError::invalid_argument(
            "Quadtree image dimensions must align to block sizes.",
        ));
    }
    let mut blocks = Vec::new();
    let mut y = 0;
    while y < height {
        let mut x = 0;
        while x < width {
            split(
                Block::new(x, y, maximum_block_size),
                minimum_block_size,
                &split_predicate,
                &mut blocks,
            );
            x += maximum_block_size;
        }
        y += maximum_block_size;
    }
    Ok(blocks)
}
