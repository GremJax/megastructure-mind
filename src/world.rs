use rand::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use std::{collections::{HashMap, HashSet}, fmt};

use crate::{building::{self, BuildingId}, drone::Direction, gamestate::{GameState, Registry}, item::{Inventory, ItemPool, ItemPoolEntry}, serialize::map_as_vec,};

#[derive(Debug, Clone, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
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

    pub fn forward(&self, direction: &Direction, distance: i32) -> Position {
        direction.forward(self, distance)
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

#[derive(Debug, Clone, Eq, Hash, PartialEq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkPos {
    pub x:i32,
    pub y:i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KnownChunk {
    Partial(Vec<i16>),
    Full
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct RelativePos {
    pub x:i32,
    pub y:i32,
}

pub struct Path {
    pub points: Vec<Position>
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Tile {
    Wall,
    Empty,
    Ground,
    Building(BuildingId),
}

impl GameState {
    pub fn get_tile_type(&self, pos:&Position) -> &str {
        if !self.world.is_tile_known(pos) {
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
        if !self.world.is_tile_known(pos) {
            return "~"
        }
        
        let tile = self.world.get_tile(pos);
        match tile {
            Tile::Wall => "#",
            Tile::Ground => " ",
            Tile::Empty => "_",
            Tile::Building(id) => {
                let building = self.get_building(*id).unwrap();
                building.get_icon()
            },
            //_ => todo!()
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Biome {
    Maze,
    Random,
    Rooms,
}

pub type ChunkId = i32;

pub const CHUNK_SIZE: i32 = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub id:ChunkId,
    pub pos: ChunkPos,
    pub tiles: Vec<Tile>,
    pub biome: Biome,
}

pub fn tile_index(x: i32, y: i32) -> usize {
    (y * CHUNK_SIZE + x) as usize
}

pub fn index_pos(idx: usize) -> RelativePos {
    let width = CHUNK_SIZE as usize;
    let x = idx % width;
    let y = idx / width;
    RelativePos{x:x as i32,y:y as i32}
}

impl GameState {
    pub fn try_generate(&mut self, chunk: ChunkPos) {
        self.world.try_generate(chunk, &self.registry);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkOverride {
    pub pos: ChunkPos,
    pub tiles: Vec<usize>,
    pub items: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedChunkOverride {
    pub pos: ChunkPos,
    pub tiles: Vec<(usize, Tile)>,
    pub items: Vec<(usize, Option<Inventory>)>,
}

#[derive(Default, Debug, Clone)]
pub struct LoadedChunks {
    pub loaded: HashMap<ChunkPos, Chunk>,
    pub generated: HashSet<ChunkPos>,

    pub items: HashMap<Position, Inventory>,

    pub changed: Vec<ChunkPos>,
}
impl Serialize for LoadedChunks {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let saved: Vec<SavedChunkOverride> = self.chunk_override.iter()
            .map(|chunk| {
                let chunk_pos = chunk.pos.clone();

                let items = chunk.tiles.iter()
                    .map(|index| {
                        let relative = index_pos(*index);
                        let position = relative_to_world(&relative, &chunk_pos);
                        
                        let item = self.items.get(&position).cloned();
                        (*index, item)
                    }).collect();
                    
                let tiles = chunk.tiles.iter()
                    .map(|index| {
                        let chunk = self.loaded.get(&chunk_pos).unwrap();
                        let tile = chunk.tiles.get(*index).cloned().unwrap();
                        (*index, tile)
                    }).collect();

                SavedChunkOverride{pos:chunk_pos, tiles, items}
            }).collect();
        saved.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for LoadedChunks {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let saved: Vec::<SavedChunkOverride> = Vec::<SavedChunkOverride>::deserialize(deserializer)?;

        let mut items = HashMap::new();
        let mut chunk_override = Vec::new();
        let mut loaded = HashMap::new();
        let mut generated = HashSet::new();

        for chunk in saved {

            chunk_override.push(ChunkOverride{
                pos: chunk.pos.clone(),
                tiles: chunk.tiles.iter().map(|(i,_)|*i).collect(),
                items: chunk.items.iter().map(|(i,_)|*i).collect(),
            });

            chunk.items.iter()
                .for_each(|(index, item)| {
                    let Some(inv) = item else { return };

                    let relative = index_pos(*index);
                    let position = relative_to_world(&relative, &chunk.pos);
                    items.insert(position, inv.clone());
                });
        }

        Ok(LoadedChunks {loaded, generated, items, chunk_override})
    }
}

pub fn chunk_to_world(chunk_pos:&ChunkPos) -> Position {
    Position{x:chunk_pos.x * CHUNK_SIZE, y:chunk_pos.y * CHUNK_SIZE}
}

pub fn world_to_chunk(position:&Position) -> ChunkPos {
    ChunkPos{x:position.x.div_euclid(CHUNK_SIZE), y:position.y.div_euclid(CHUNK_SIZE)}
}

pub fn world_to_relative(position:&Position) -> RelativePos {
    RelativePos{x:position.x.rem_euclid(CHUNK_SIZE), y:position.y.rem_euclid(CHUNK_SIZE)}
}

pub fn pos_to_index(position:&Position) -> usize {
    tile_index(position.x, position.y)
}

pub fn relative_to_world(relative:&RelativePos, chunk_pos:&ChunkPos) -> Position {
    let chunk_world = chunk_to_world(chunk_pos);
    Position{x:relative.x + chunk_world.x, y:relative.y + chunk_world.y}
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct World {
    pub chunks: LoadedChunks,

    #[serde(with = "map_as_vec")]
    pub known_chunks: HashMap<ChunkPos, KnownChunk>,

    pub last_chunk_id: ChunkId,
    pub seed: u64,
}

const CHUNK_REVEAL_CUTOFF: i16 = 250;

impl World {
    pub fn new(seed: u64) -> Self {
        World {
            seed,
            ..Default::default()
        }
    }

    pub fn know_tile(&mut self, pos:Position) {
        let chunk = world_to_chunk(&pos);
        match self.known_chunks.get_mut(&chunk) {
            None => {
                // Insert unknown (negative) up to index, then 1 known (positive)
                let index = -(pos_to_index(&pos) as i16);
                let known = vec![index, 1];

                self.known_chunks.insert(chunk, KnownChunk::Partial(known));
            },
            Some(KnownChunk::Full) => return,
            Some(KnownChunk::Partial(known)) => {
                let index = pos_to_index(&pos) as i16;

                let mut sum = 0;
                let mut run = 0; 
                let mut insert_index = 0;

                // Find place in known
                for i in 0..known.len() - 1 {
                    let val = known[i];
                    sum += val.abs();

                    // Reach correct index
                    if sum <= index { 
                        (run, insert_index) = (val, i);
                        break 
                    }
                }

                if sum <= index {
                    // Already known
                    if run.is_positive() { return }

                    // Insert into middle
                    let diff = sum - index;
                    let before_len = run + diff;
                    let after_len = run - before_len + 1;

                    known.remove(insert_index);
                    known.insert(insert_index, after_len);
                    known.insert(insert_index, 1);
                    known.insert(insert_index, before_len);
                } 
                else {
                    // Add to end
                    known.push(sum - index);
                    known.push(1);
                }

                // Set to full
                if known.iter().filter(|i|i.is_positive()).sum::<i16>() >= CHUNK_REVEAL_CUTOFF {
                    self.known_chunks.insert(chunk, KnownChunk::Full);
                    return
                }

                // Cleanup connected and empty runs
                if known.len() <= 1 { return }

                for i in (0..known.len() - 2).rev() {
                    let val = known[i];

                    if val == 0 {
                        known.remove(i);
                        continue
                    }

                    let prev = known[i + 1];

                    if val.is_positive() && prev.is_positive() {
                        // Merge positive
                        let new = val + prev;
                        known.remove(i);
                        known[i] = new;
                    }
                    else if val.is_negative() && prev.is_negative() {
                        // Merge negative
                        let new = val - prev;
                        known.remove(i);
                        known[i] = new;
                    }
                }
            }
        }
    } 

    pub fn is_tile_known(&self, pos: &Position) -> bool {
        match self.known_chunks.get(&world_to_chunk(pos)) {
            None => false,
            Some(KnownChunk::Full) => true,
            Some(KnownChunk::Partial(known)) => {
                let index = pos_to_index(pos) as i16;

                let mut sum = 0;
                for val in known {
                    sum += val.abs();

                    // If positive in range, return true
                    if sum > index {
                        return val.is_positive()
                    }
                }

                false
            },
        }
    }

    pub fn try_generate(&mut self, chunk: ChunkPos, registry: &Registry) {
        if !self.chunks.generated.contains(&chunk) {
            self.generate_rooms(chunk.clone());
            self.litter_items(chunk, registry);
        }
    }

    pub fn litter_items(&mut self, chunk: ChunkPos, registry: &Registry) {
        let mut rng = SmallRng::seed_from_u64(self.chunk_seed(&chunk));
        let pool = ItemPool {
            items: vec![
                ItemPoolEntry{item:registry.item_from_name("junk").unwrap(), chance:0.5, count:20},
                ItemPoolEntry{item:registry.item_from_name("metal_plate").unwrap(), chance:0.25, count:5},
                ItemPoolEntry{item:registry.item_from_name("spring").unwrap(), chance:0.1, count:1},
            ]
        };
        
        let chunk_override = self.chunks.chunk_override.iter().find(|o| o.pos == chunk);
        let chunk = self.chunks.loaded.get(&chunk).unwrap();
        
        for idx in 0..chunk.tiles.len() {
            if let Some(co) = chunk_override && co.items.contains(&idx) {
                continue
            }

            let tile = chunk.tiles.get(idx).unwrap();
            match tile {
                Tile::Ground => {
                    let relative_pos = index_pos(idx);
                    let world_pos = relative_to_world(&relative_pos, &chunk.pos);

                    let query = pool.query(&mut rng);
                    self.chunks.items.insert(world_pos, Inventory{items:query});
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
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let tile = self.generate_tile(&biome, x, y, &chunk_pos, &mut rng);
                chunk.tiles.push(tile)
            }
        }

        self.chunks.generated.insert(chunk_pos.clone());
        self.chunks.loaded.insert(chunk_pos, chunk);
        self.last_chunk_id += 1;
    }

    pub fn get_tile(&self, pos:&Position) -> &Tile {
        let chunk_pos = world_to_chunk(pos);
        if !self.chunks.generated.contains(&chunk_pos) {
            return &Tile::Empty
        }

        let chunk = self.chunks.loaded.get(&chunk_pos).unwrap();
        let relative_pos = world_to_relative(pos);
        match chunk.tiles.get(tile_index(relative_pos.x, relative_pos.y)) {
            None => &Tile::Empty,
            Some(tile) => tile,
        }
    }
 }