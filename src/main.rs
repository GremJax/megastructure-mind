use crate::{building::{Blueprint, Building, BuildingKind, BuildingStatus, CrafterKind}, event::{Event, EventKind}, gamestate::{GameState, Registry}, item::{Inventory, ItemAttribute, ItemStack}, power::{PowerGrid, PowerGridConnection}, world::{CHUNK_SIZE, ChunkPos, Position, World}};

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
pub mod audio;
pub mod serialize;
pub mod boot;

fn load(file: &'static str) -> GameState {
    match GameState::load(file) {
        Ok(state) => state,
        Err(err) => {
            print!("{}",err);
            panic!("HELP")
        }
    }
}

fn main() -> std::io::Result<()> {
    println!("Hello, world!");

    let mut game_state = 
        //new_state();
        load("test1");
        
    game_state.init();

    println!("Finished main setup");

    //audio::init_audio();
    //audio::play_music("Background1.wav");

    terminal::game_loop(&mut game_state)
}

fn new_state() -> GameState {
    let seed = terminal::millis() as u64;
    let mut game_state = GameState::new(seed);
    game_state.try_generate(ChunkPos{x:0,y:0});

    game_state.spawn_drone(pos!(2,2));
    game_state.spawn_drone(pos!(2,1));
    game_state.spawn_drone(pos!(1,1));
    game_state.spawn_drone(pos!(1,2));

    game_state.queue_event(EventKind::ShowMessage(
        "ACTIVATING RESTORATION SEQUENCE...".into()
    ), 50);
    game_state.queue_event(EventKind::ShowMessage(
        "DRONE COMMANDS... ONLINE\nDIGITAL EMULATION... ONLINE\nBUILDING FRAMEWORK... ONLINE\nEMERGENCY POWER... ACTIVE\nMEMORY BANKS... OFFLINE".into()
    ), 100);
    game_state.queue_event(EventKind::ShowMessage(
        "SCANNING LOCAL AREA...".into()
    ), 200);
    game_state.queue_event(EventKind::RevealMap(ChunkPos{x:0,y:0}), 160);
    game_state.queue_event(EventKind::ShowMessage(
        "LOCAL AREA SCANNING COMPLETE".into()
    ), 466);

    //game_state.known_chunks.insert(ChunkPos{x:0,y:0}, world::KnownChunk::Full);

    game_state.put_item_on_ground(
        &pos!(4,2), 
        &ItemStack{
            id: game_state.registry.item_from_name("test_item").unwrap(), 
            count:15,
            ..Default::default()
        }
    );

    game_state.put_item_on_ground(
        &pos!(13,13), 
        &ItemStack{
            id: game_state.registry.item_from_name("data_log").unwrap(), 
            count:1,
            attributes: vec![
                ItemAttribute::DataLog{
                    message: "Log contained routine editing commands".into(),
                    commands: vec![
                        ("routine create".into(), "creates a new routine".into()),
                        ("add <order>".into(), "while editing routine, adds command".into()),
                        ("finish".into(), "finishes editing a routine".into()),
                        ("jump <routine?> <line?>".into(), "jumps drone to line of routine".into()),
                        ("drone <drone> <routine/order>".into(), "gives drone a routine or order".into()),
                    ],
                }
            ]
        }
    );

    let generator = Building {
        power: None,
        kind: BuildingKind::Crafter{
            recipe: Some(game_state.registry.recipe_from_name("test_power_gen").unwrap()),
            end: 0,
            inventory: Inventory::new(),
            kind: CrafterKind::Generator,
        },
        status: BuildingStatus::Idle,
        id:0
    };
    let charger = Building {
        power: None,
        kind: BuildingKind::Charger,
        status: BuildingStatus::Idle,
        id:0
    };

    game_state.create_building(pos!(10, 5), generator);
    game_state.create_building(pos!(5, 10), charger);

    let blueprint = Blueprint {
        kind: BuildingKind::Crafter { recipe: None, end: 0, inventory: Inventory::new(), kind: CrafterKind::Assembler },
        power: None,
        materials: Inventory::new(),
    };
    game_state.blueprints.insert(pos!(10, 8), blueprint);

    game_state.create_connection(0, 1);
    game_state.add_power_in_building(0, 100);

    game_state.known_commands.extend(vec![
        ("help".into(),"display this message".into()),
        ("move <drone> <position>".into(),"moves a drone".into()),
        ("cursor".into(),"cursor position".into()),
    ]);

    game_state
}