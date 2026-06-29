use rand::prelude::*;

use std::{collections::{HashMap, HashSet}, fmt};

use crate::{building::{self, BuildingId}, gamestate::{GameState, Registry}, item::{Inventory, ItemPool, ItemPoolEntry}};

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

#[derive(Debug, Clone, Eq, Hash, PartialEq, PartialOrd, Ord)]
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

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub enum Tile {
    Wall,
    Empty,
    Ground,
    Building(BuildingId),
}

impl GameState {
    pub fn get_tile_type(&self, pos:&Position) -> &str {
        if !self.is_tile_known(pos) {
            return "Unknown"
        }
        use building::BuildingKind::*;
        use building::CrafterKind::*;
        
        let tile = self.world.get_tile(pos);
        match tile {
            Tile::Wall => "Wall",
            Tile::Ground => "Ground",
            Tile::Empty => "Empty",
            Tile::Building(id) => {
                let building = self.get_building(*id).unwrap();
                match &building.kind {
                    Charger => "Charger",
                    Pylon(_) => "Pylon",
                    Crafter { kind, .. } => match kind {
                        Generator => "Generator",
                        Assembler => "Assembler",
                    },
                }
            },
            //_ => todo!()
        }
    }

    pub fn  get_tile_icon(&self, pos:&Position) -> &str {
        if !self.is_tile_known(pos) {
            return "~"
        }
        use building::BuildingKind::*;
        use building::CrafterKind::*;
        
        let tile = self.world.get_tile(pos);
        match tile {
            Tile::Wall => "#",
            Tile::Ground => " ",
            Tile::Empty => "_",
            Tile::Building(id) => {
                let building = self.get_building(*id).unwrap();
                match &building.kind {
                    Charger => "↯",
                    Pylon(_) => "P",//"◈",
                    Crafter { kind, .. } => match kind {
                        Generator => "G",//"❋",
                        Assembler => "A",//"⚙",
                    },
                }
            },
            //_ => todo!()
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub enum Biome {
    Maze,
    Random,
    Rooms,
}

pub type ChunkId = i32;

pub const CHUNK_SIZE: i32 = 16;

pub struct Chunk {
    pub id:ChunkId,
    pub pos: ChunkPos,
    pub tiles: Vec<Tile>,
    pub biome: Biome,
}

pub fn tile_index(x: i32, y: i32, width: i32) -> usize {
    (y * width + x) as usize
}

pub fn index_pos(idx: usize, width: i32) -> RelativePos {
    let width = width as usize;
    let x = idx % width;
    let y = idx / width;
    RelativePos{x:x as i32,y:y as i32}
}

impl GameState {
    pub fn try_generate(&mut self, chunk: ChunkPos) {
        self.world.try_generate(chunk, &self.registry, &mut self.items);
    }
}

#[derive(Default)]
pub struct World {
    pub chunks: HashMap<ChunkPos, Chunk>,
    pub generated: HashSet<ChunkPos>,
    pub chunk_width: i32,
    pub chunk_height: i32,

    pub last_chunk_id: ChunkId,
    pub seed: u64,
}

impl World {
    pub fn new(chunk_width:i32, chunk_height:i32, seed: u64) -> Self {
        World {
            chunks:HashMap::new(),
            generated:HashSet::new(),
            chunk_width,chunk_height,
            last_chunk_id:0,
            seed,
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

    pub fn try_generate(&mut self, chunk: ChunkPos, registry: &Registry, items: &mut HashMap<Position, Inventory>) {
        if !self.generated.contains(&chunk) {
            self.generate_rooms(chunk.clone());
            self.litter_items(chunk, registry, items);
        }
    }

    pub fn litter_items(&mut self, chunk: ChunkPos, registry: &Registry, items: &mut HashMap<Position, Inventory>) {
        let mut rng = SmallRng::seed_from_u64(self.chunk_seed(&chunk));
        let pool = ItemPool {
            items: vec![
                ItemPoolEntry{item:registry.item_from_name("junk").unwrap(), chance:0.5, count:20},
                ItemPoolEntry{item:registry.item_from_name("metal_plate").unwrap(), chance:0.25, count:5},
                ItemPoolEntry{item:registry.item_from_name("spring").unwrap(), chance:0.1, count:1},
            ]
        };
        
        let chunk = self.chunks.get(&chunk).unwrap();
        for idx in 0..chunk.tiles.len() {
            let tile = chunk.tiles.get(idx).unwrap();
            match tile {
                Tile::Ground => {
                    let relative_pos = index_pos(idx, self.chunk_width);
                    let world_pos = self.relative_to_world(&relative_pos, &chunk.pos);

                    let query = pool.query(&mut rng);
                    items.insert(world_pos, Inventory{items:query});
                }
                _ => {}
            }
        }
    }

    pub fn generate_tile(&self, biome: &Biome, x:i32, y:i32, chunk_pos:&ChunkPos, rng:&mut ThreadRng) -> Tile {
        match biome {
            Biome::Random => {
                if rng.random_bool(1.0 / 6.0) {
                    Tile::Wall
                } else {
                    Tile::Ground
                }
            }
            Biome::Maze => {
                if self.is_maze_wall(x, y, chunk_pos, CHUNK_SIZE) {
                    Tile::Wall
                } else {
                    Tile::Ground
                }
            }
            _ => todo!()
        }
    }

    pub fn is_maze_wall(&self, x: i32, y: i32, chunk_pos: &ChunkPos, chunk_size: i32) -> bool {
        // Seed from chunk position only - so all tiles in a chunk share the same line
        let seed = self.chunk_seed(chunk_pos);
        let mut chunk_rng = SmallRng::seed_from_u64(seed);

        let is_horizontal = chunk_rng.random_bool(0.5);
        // Pick the wall line's fixed coordinate within [0, chunk_size)
        let wall_line = chunk_rng.random_range(0..chunk_size);

        // Local coords within the chunk
        let local_x = x.rem_euclid(chunk_size);
        let local_y = y.rem_euclid(chunk_size);

        if is_horizontal {
            local_y == wall_line   // one full row of walls
        } else {
            local_x == wall_line   // one full column of walls
        }
    }

    /// Mix chunk coordinates into a stable u64 seed.
    pub fn chunk_seed(&self, chunk_pos: &ChunkPos) -> u64 {
        let cx = chunk_pos.x as u64;
        let cy = chunk_pos.y as u64;

        // Szudzik pairing with wrapping arithmetic
        let paired = if cx >= cy {
            cx.wrapping_mul(cx).wrapping_add(cx).wrapping_add(cy)
        } else {
            cy.wrapping_mul(cy).wrapping_add(cx)
        };

        // xor-shift mix to spread bits
        let mut h = paired ^ 0x9e3779b97f4a7c15 ^ self.seed;
        h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
        h ^ (h >> 31)
    }

    pub fn generate(&mut self, chunk_pos:ChunkPos, registry: &Registry) {
        let mut rng = rand::rng();

        let biome = Biome::Maze;

        let mut chunk = Chunk {
            id: self.last_chunk_id,
            pos: chunk_pos.clone(),
            tiles: Vec::new(),
            biome: biome.clone(),
        };

        // Add random walls
        for y in 0..self.chunk_height {
            for x in 0..self.chunk_width {
                let tile = self.generate_tile(&biome, x, y, &chunk_pos, &mut rng);
                chunk.tiles.push(tile)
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