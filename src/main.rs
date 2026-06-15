use crate::{building::{Building, BuildingKind, CrafterKind}, event::Event, gamestate::{GameState, Registry}, item::{Inventory, ItemStack}, power::{PowerGrid, PowerGridConnection}, world::{CHUNK_SIZE, ChunkPos, Position, World}};

pub mod drone;
pub mod routine;
pub mod gamestate;
pub mod world;
pub mod terminal;
pub mod command;
pub mod event;
pub mod item;
pub mod room;
pub mod recipe;
pub mod building;
pub mod power;

fn main() -> std::io::Result<()> {
    println!("Hello, world!");

    let mut registry = Registry::new();
    registry.init();

    let seed = terminal::millis() as u64;
    let world = World::new(CHUNK_SIZE, CHUNK_SIZE, seed, &registry);

    let mut game_state = GameState::new(world, registry);
    game_state.spawn_drone(pos!(2,2));
    game_state.spawn_drone(pos!(2,1));
    game_state.spawn_drone(pos!(1,1));
    game_state.spawn_drone(pos!(1,2));

    game_state.queue_event(Event::ShowMessage(
        "Whats going on...".into()
    ), 50);
    game_state.queue_event(Event::ShowMessage(
        "Where am I?".into()
    ), 100);

    game_state.known_chunks.insert(ChunkPos{x:0,y:0}, world::KnownChunk::Full);

    game_state.put_item_on_ground(
        &pos!(4,2), 
        ItemStack{
            id: game_state.registry.item_from_name("test_item").unwrap(), 
            count:15
        }
    );

    let grid = PowerGrid{
        id: 0,
        power: 100,
    };
    game_state.grids.insert(0, grid);

    let generator_connection = PowerGridConnection{
        id: 0,
        grid: 0,
        connections: vec![1],
    };
    game_state.grid_connections.insert(0, generator_connection);

    let charger_connection = PowerGridConnection{
        id: 1,
        grid: 0,
        connections: vec![0],
    };
    game_state.grid_connections.insert(1, charger_connection);

    let generator = Building {
        power: Some(0),
        kind: BuildingKind::Crafter{
            recipe: Some(game_state.registry.recipe_from_name("test_power_gen").unwrap()),
            end: 0,
            inventory: Inventory::new(),
            kind: CrafterKind::Generator,
        },
    };
    let charger = Building {
        power: Some(1),
        kind: BuildingKind::Charger
    };

    game_state.create_building(pos!(10, 5), generator);
    game_state.create_building(pos!(5, 10), charger);

    println!("Finished main setup");

    terminal::game_loop(&mut game_state)
}
