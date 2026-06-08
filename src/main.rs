use crate::{event::Event, gamestate::GameState, world::{ChunkPos, Position, World}};

pub mod drone;
pub mod routine;
pub mod gamestate;
pub mod world;
pub mod terminal;
pub mod command;
pub mod event;
pub mod item;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");

    let mut world = World::new(16, 16);
    world.generate(ChunkPos{x:0,y:0});
    world.generate(ChunkPos{x:-1,y:0});

    let mut game_state = GameState::new(world);
    game_state.spawn_drone(pos!(0,0));
    game_state.spawn_drone(pos!(0,1));
    game_state.spawn_drone(pos!(1,1));
    game_state.spawn_drone(pos!(1,0));

    //println!("Got here");

    game_state.try_move(0, pos!(-1, 0));
    
    //println!("Got here");

    println!("{:?}", game_state.pos_to_drone);

    game_state.queue_event(Event::ShowMessage(
        "Whats going on...".into()
    ), 50);
    game_state.queue_event(Event::ShowMessage(
        "Where am I?".into()
    ), 100);

    game_state.known_chunks.insert(ChunkPos{x:0,y:0}, world::KnownChunk::Full);

    game_state.create_item(&pos!(2,2), item::hash_name("testitem"), 15);

    println!("Finished main setup");

    terminal::game_loop(&mut game_state)
}
