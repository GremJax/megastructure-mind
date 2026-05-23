use crate::{gamestate::GameState, world::{ChunkPos, World}};

pub mod drone;
pub mod routine;
pub mod gamestate;
pub mod world;
pub mod terminal;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");

    let mut world = World::new(16, 16);
    world.generate(ChunkPos{x:0,y:0});

    let mut game_state = GameState::new(world);

    terminal::game_loop(&mut game_state)
}
