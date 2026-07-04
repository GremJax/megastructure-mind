use rand::{Rng, RngExt, SeedableRng};
use rand::rngs::SmallRng;

use crate::world::{self, Biome, Chunk, ChunkPos, Tile, World};

// --- Data structures ---

#[derive(Clone, Debug)]
struct Room {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Room {
    fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

// --- BSP splitting ---

/// Recursively split a region into rooms.
/// Returns a flat list of leaf rooms.
fn bsp_split(
    x: i32, y: i32, w: i32, h: i32,
    depth: u32,
    rng: &mut SmallRng,
    rooms: &mut Vec<Room>,
) {
    const MIN_ROOM: i32 = 5;     // minimum room dimension
    const MAX_DEPTH: u32 = 4;    // controls room count (~2^depth rooms)
    const PADDING: i32 = 1;      // wall padding inside each leaf

    // Stop splitting: too small or deep enough
    if depth >= MAX_DEPTH || w < MIN_ROOM * 2 + 1 || h < MIN_ROOM * 2 + 1 {
        // Shrink slightly to leave wall border, then record room
        let rx = x + PADDING;
        let ry = y + PADDING;
        let rw = (w - PADDING * 2).max(MIN_ROOM);
        let rh = (h - PADDING * 2).max(MIN_ROOM);
        rooms.push(Room { x: rx, y: ry, w: rw, h: rh });
        return;
    }

    // Prefer splitting along the longer axis, with some randomness
    let split_horizontal = if w > h + 4 {
        false
    } else if h > w + 4 {
        true
    } else {
        rng.random_bool(0.5)
    };

    if split_horizontal {
        // split along Y
        let split = rng.random_range(MIN_ROOM..(h - MIN_ROOM));
        bsp_split(x, y,          w, split,         depth + 1, rng, rooms);
        bsp_split(x, y + split,  w, h - split,     depth + 1, rng, rooms);
    } else {
        // split along X
        let split = rng.random_range(MIN_ROOM..(w - MIN_ROOM));
        bsp_split(x,          y, split,     h, depth + 1, rng, rooms);
        bsp_split(x + split,  y, w - split, h, depth + 1, rng, rooms);
    }
}

// --- Hallway carving ---

/// Carve an L-shaped hallway between two room centers into the tile grid.
/// `tiles` is row-major: tiles[y * width + x]
fn carve_hallway(
    tiles: &mut Vec<Tile>,
    from: (i32, i32),
    to: (i32, i32),
    width: i32,
    height: i32,
    rng: &mut SmallRng,
) {
    let (mut cx, mut cy) = from;
    let (tx, ty) = to;

    // Randomly choose elbow direction (horizontal-first or vertical-first)
    let h_first = rng.random_bool(0.5);

    let step_x = |cx: &mut i32, target: i32, cy: i32, tiles: &mut Vec<Tile>| {
        while *cx != target {
            *cx += if target > *cx { 1 } else { -1 };
            set_floor(tiles, *cx, cy, width, height);
        }
    };
    let step_y = |cy: &mut i32, target: i32, cx: i32, tiles: &mut Vec<Tile>| {
        while *cy != target {
            *cy += if target > *cy { 1 } else { -1 };
            set_floor(tiles, cx, *cy, width, height);
        }
    };

    // Can't use two closures that both borrow tiles mutably, so inline it:
    if h_first {
        while cx != tx {
            cx += if tx > cx { 1 } else { -1 };
            set_floor(tiles, cx, cy, width, height);
        }
        while cy != ty {
            cy += if ty > cy { 1 } else { -1 };
            set_floor(tiles, cx, cy, width, height);
        }
    } else {
        while cy != ty {
            cy += if ty > cy { 1 } else { -1 };
            set_floor(tiles, cx, cy, width, height);
        }
        while cx != tx {
            cx += if tx > cx { 1 } else { -1 };
            set_floor(tiles, cx, cy, width, height);
        }
    }
}

fn set_floor(tiles: &mut Vec<Tile>, x: i32, y: i32, width: i32, height: i32) {
    if x >= 0 && y >= 0 && x < width && y < height {
        tiles[(y * width + x) as usize] = Tile::Ground;
    }
}

// --- Cross-chunk doorway seed ---
// Two adjacent chunks need to agree on where their shared doorway is.
// We seed from both chunk positions together so the result is symmetric.

fn edge_seed(world: &World, a: &ChunkPos, b: &ChunkPos) -> u64 {
    // Canonical order: smaller chunk first, so a↔b == b↔a
    let (p, q) = if (a.x, a.y) <= (b.x, b.y) { (a, b) } else { (b, a) };
    let mut h = world.chunk_seed(p) ^ world.chunk_seed(q).wrapping_mul(0x517cc1b727220a95);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h ^ (h >> 31)
}

/// Carve a single-tile doorway on a shared edge.
/// `side`: 0=top, 1=right, 2=bottom, 3=left (from this chunk's perspective)
fn carve_doorway(
    world: &World,
    tiles: &mut Vec<Tile>,
    side: u8,
    neighbor_pos: &ChunkPos,
    this_pos: &ChunkPos,
    chunk_w: i32,
    chunk_h: i32,
) {
    let seed = edge_seed(world, this_pos, neighbor_pos);
    let mut rng = SmallRng::seed_from_u64(seed);

    match side {
        0 => { // top edge: y=0, random x
            let x = rng.random_range(1..(chunk_w - 1));
            set_floor(tiles, x, 0, chunk_w, chunk_h);
        }
        1 => { // right edge: x=chunk_w-1, random y
            let y = rng.random_range(1..(chunk_h - 1));
            set_floor(tiles, chunk_w - 1, y, chunk_w, chunk_h);
        }
        2 => { // bottom edge: y=chunk_h-1, random x
            let x = rng.random_range(1..(chunk_w - 1));
            set_floor(tiles, x, chunk_h - 1, chunk_w, chunk_h);
        }
        3 => { // left edge: x=0, random y
            let y = rng.random_range(1..(chunk_h - 1));
            set_floor(tiles, 0, y, chunk_w, chunk_h);
        }
        _ => {}
    }
}

// --- Main generation ---
impl World {
        
    pub fn generate_rooms(&mut self, chunk_pos: ChunkPos) {
        let chunk_w = world::CHUNK_SIZE;
        let chunk_h = world::CHUNK_SIZE;

        // 1. Start fully walled
        let mut tiles = vec![Tile::Wall; (chunk_w * chunk_h) as usize];

        // 2. BSP — deterministic from chunk seed
        let seed = self.chunk_seed(&chunk_pos);
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut rooms: Vec<Room> = Vec::new();
        bsp_split(0, 0, chunk_w, chunk_h, 0, &mut rng, &mut rooms);

        // 3. Carve room floors
        for room in &rooms {
            for ry in room.y..(room.y + room.h) {
                for rx in room.x..(room.x + room.w) {
                    set_floor(&mut tiles, rx, ry, chunk_w, chunk_h);
                }
            }
        }

        // 4. Connect rooms with a minimum spanning tree (sequential pairs after shuffle)
        //    A proper MST (e.g. Prim's) is ideal; sequential shuffle gives a spanning tree
        //    cheaply and is sufficient for roguelikes.
        let mut order: Vec<usize> = (0..rooms.len()).collect();
        // Fisher-Yates with our seeded rng
        for i in (1..order.len()).rev() {
            let j = rng.random_range(0..=i);
            order.swap(i, j);
        }
        for pair in order.windows(2) {
            let from = rooms[pair[0]].center();
            let to   = rooms[pair[1]].center();
            carve_hallway(&mut tiles, from, to, chunk_w, chunk_h, &mut rng);
        }

        // 5. Carve cross-chunk doorways on all 4 edges
        //    The neighbor does the same thing from its side — they agree because edge_seed is symmetric.
        let neighbors = [
            (0u8, ChunkPos { x: chunk_pos.x,     y: chunk_pos.y - 1 }), // top
            (1u8, ChunkPos { x: chunk_pos.x + 1, y: chunk_pos.y     }), // right
            (2u8, ChunkPos { x: chunk_pos.x,     y: chunk_pos.y + 1 }), // bottom
            (3u8, ChunkPos { x: chunk_pos.x - 1, y: chunk_pos.y     }), // left
        ];
        for (side, neighbor_pos) in &neighbors {
            carve_doorway(self, &mut tiles, *side, neighbor_pos, &chunk_pos, chunk_w, chunk_h);
        }

        // 6. Connect the nearest room center to each doorway so it's reachable
        let doorway_positions: Vec<(i32, i32)> = neighbors.iter().map(|(side, neighbor_pos)| {
            let seed = edge_seed(self, &chunk_pos, neighbor_pos);
            let mut drng = SmallRng::seed_from_u64(seed);
            match side {
                0 => (drng.random_range(1..(chunk_w - 1)), 0),
                1 => (chunk_w - 1, drng.random_range(1..(chunk_h - 1))),
                2 => (drng.random_range(1..(chunk_w - 1)), chunk_h - 1),
                3 => (0, drng.random_range(1..(chunk_h - 1))),
                _ => (0, 0),
            }
        }).collect();

        for door in &doorway_positions {
            // Find nearest room center and carve a hallway to it
            if let Some(nearest) = rooms.iter()
                .min_by_key(|r| {
                    let (cx, cy) = r.center();
                    (cx - door.0).abs() + (cy - door.1).abs()
                })
            {
                carve_hallway(&mut tiles, *door, nearest.center(), chunk_w, chunk_h, &mut rng);
            }
        }

        // 7. Store chunk
        let chunk = Chunk {
            id: self.last_chunk_id,
            pos: chunk_pos.clone(),
            tiles,
            biome: Biome::Rooms,
        };

        self.chunks.generated.insert(chunk_pos.clone());
        self.chunks.loaded.insert(chunk_pos, chunk);
        self.last_chunk_id += 1;
    }
}