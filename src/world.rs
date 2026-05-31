use rand::prelude::*;

use std::{collections::{HashMap, HashSet}, fmt};

#[derive(Debug, Clone, Default, Eq, Hash, PartialEq)]
pub struct Position {
    pub x:i32,
    pub y:i32,
}
impl Position {
    pub fn distance_to(&self, other: &Position) -> i64 {
        let product: f64 = (other.x * self.x + other.y * self.y).into();
        product.sqrt().round() as i64
    }

    pub fn up(&self, amount:i32) -> Position {
        Position{x:self.x, y:self.y - amount}
    }
    pub fn down(&self, amount:i32) -> Position {
        Position{x:self.x, y:self.y + amount}
    }
    pub fn left(&self, amount:i32) -> Position {
        Position{x:self.x - amount, y:self.y}
    }
    pub fn right(&self, amount:i32) -> Position {
        Position{x:self.x + amount, y:self.y}
    }
}
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

#[macro_export]
macro_rules! pos {
    ($x:expr, $y:expr) => {
        Position {x: $x,y: $y,}
    };
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct ChunkPos {
    pub x:i32,
    pub y:i32,
}

#[derive(Debug, Clone)]
pub enum KnownChunk {
    Partial(HashSet<RelativePos>),
    Full
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct RelativePos {
    pub x:i32,
    pub y:i32,
}

pub struct Path {
    pub points: Vec<Position>
}

pub enum Tile {
    Wall,
    Empty,
    Ground,
}

pub type ChunkId = i32;

pub struct Chunk {
    pub id:ChunkId,
    pub pos: ChunkPos,
    pub tiles: Vec<Tile>,
}

pub fn tile_index(x: i32, y: i32, width: i32) -> usize {
    (y * width + x) as usize
}

pub struct World {
    pub chunks: HashMap<ChunkPos, Chunk>,
    pub generated: HashSet<ChunkPos>,
    pub chunk_width: i32,
    pub chunk_height: i32,

    pub last_chunk_id: ChunkId,
}

impl World {
    pub fn new(chunk_width:i32, chunk_height:i32) -> Self {
        World {
            chunks:HashMap::new(),
            generated:HashSet::new(),
            chunk_width,chunk_height,
            last_chunk_id:0,
        }
    }

    pub fn chunk_to_world(&self, chunk_pos:&ChunkPos) -> Position {
        Position{x:chunk_pos.x * self.chunk_width, y:chunk_pos.y * self.chunk_height}
    }

    pub fn world_to_chunk(&self, position:&Position) -> ChunkPos {
        ChunkPos{x:position.x.div_euclid(self.chunk_width), y:position.y.div_euclid(self.chunk_height)}
    }

    pub fn world_to_relative(&self, position:&Position) -> RelativePos {
        RelativePos{x:position.x.rem_euclid(self.chunk_width), y:position.y.rem_euclid(self.chunk_height)}
    }

    pub fn relative_to_world(&self, relative:&RelativePos, chunk_pos:&ChunkPos) -> Position {
        let chunk_world = self.chunk_to_world(chunk_pos);
        Position{x:relative.x + chunk_world.x, y:relative.y + chunk_world.y}
    }

    pub fn try_generate(&mut self, chunk: ChunkPos) {
        if !self.generated.contains(&chunk) {
            self.generate(chunk)
        }
    }

    pub fn generate(&mut self, chunk_pos:ChunkPos) {
        let mut rng = rand::rng();

        let mut chunk = Chunk {
            id: self.last_chunk_id,
            pos: chunk_pos.clone(),
            tiles: Vec::new(),
        };

        // Add random walls
        for y in 0..self.chunk_height {
            for x in 0..self.chunk_width {
                if rng.random_bool(1.0 / 6.0) {
                    chunk.tiles.push(Tile::Wall)
                } else {
                    chunk.tiles.push(Tile::Ground)
                }
            }
        }

        self.generated.insert(chunk_pos.clone());
        self.chunks.insert(chunk_pos, chunk);
        self.last_chunk_id += 1;
    }

    pub fn get_tile(&self, pos:&Position) -> &Tile {
        let chunk_pos = self.world_to_chunk(pos);
        if !self.generated.contains(&chunk_pos) {
            return &Tile::Empty
        }

        let chunk = self.chunks.get(&chunk_pos).unwrap();
        let relative_pos = self.world_to_relative(pos);
        match chunk.tiles.get(tile_index(relative_pos.x, relative_pos.y, self.chunk_width)) {
            None => &Tile::Empty,
            Some(tile) => tile,
        }
    }
 }