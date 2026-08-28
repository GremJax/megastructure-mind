use std::{thread, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use rand::{SeedableRng, rngs::SmallRng};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, widgets::{Block, Borders, Paragraph}};
use serde::{Deserialize, Serialize};

use crate::{building, command::{self, ParseError, RuntimeError}, event::EventKind, gamestate::GameState, item::{Inventory, ItemAttribute, ItemStack}, pos, serialize::SaveError, terminal, world::{self, ChunkPos, Position}};

#[derive(Default)]
pub struct BootConfig {
    pub command: String,
    pub command_output: String,

    pub display: String,

    pub should_start: bool,
    pub new_game_config: NewGameConfig,
}

pub fn boot() -> std::io::Result<()> {
    let mut terminal = terminal::init()?;

    let mut game_state = boot_loop(&mut terminal)?;

    if let Some(state) = &mut game_state {
        terminal::game_loop(state, &mut terminal)?;
    }

    terminal::dtor(&mut terminal)?;
    Ok(())
}

fn boot_loop(terminal: &mut terminal::TerminalInst) -> std::io::Result<Option<GameState>> {
    let mut config = BootConfig::default();
    let mut game_state = None;

    while !config.should_start{
        // input handling
        if let Some(state) = handle_input(&mut config)? {
            game_state = Some(state);
            break
        };

        // draw menu
        terminal.draw(|frame| {
            render(frame, &config);
        })?;

        thread::sleep(terminal::FRAME_RATE);
    }

    Ok(game_state)
}

fn handle_input(config: &mut BootConfig) -> std::io::Result<Option<GameState>> {
    while event::poll(Duration::ZERO)? {

        match event::read()? {

            Event::Key(key) => {
                //eprintln!("{:?}", key);

                // Only down press
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                //audio::play_sfx("click.wav");

                match key.code {

                    KeyCode::Esc => {
                        config.should_start=true;
                        return Ok(None);
                    }

                    KeyCode::Backspace => {
                        config.command.pop();
                    }

                    KeyCode::Enter => {

                        if let Some(state) = process_command(config) {
                            config.should_start = true;
                            return Ok(Some(state));
                        };

                        config.command.clear();

                    }

                    KeyCode::Char(c) => {
                        config.command.push(c);
                    }

                    _ => {}
                }
            }

            _ => {}
        }
    }
    Ok(None)
}

fn process_command(config: &mut BootConfig) -> Option<GameState> {
    let command = config.command.clone();
    let mut tokens = command::tokenize(command);

    let Some(next) = tokens.next() else {
        config.command_output = "PLEASE INPUT VALID COMMAND".into();
        return None;
    };

    let result = match next.as_str() {
        "startnew" => {
            let new_config = config.new_game_config.clone();
            return Some(new_state(&new_config).unwrap())
        }
        "config" => {
            let Ok(name) = command::expect_next(&mut tokens, "Config name") else {
                config.command_output = "MISSING CONFIG NAME".into();
                return None;
            };

            match name.as_str() {
                "skipintro" => {
                    let value = match get_bool_value(&mut tokens) {
                        Ok(val) => val,
                        Err(e) => { 
                            config.command_output = format!("{}", e);
                            return None;
                        }
                    };
                    config.new_game_config.skip_intro = value;
                    format!("Set skipintro to {}", value)
                }
                other => format!("INVALID CONFIG NAME: {}", other)
            }
        }
        "help" => "load, startnew, config <name> <value>".into(),
        "load" => {
            let Ok(filename) = command::expect_next(&mut tokens, "Filename") else {
                config.command_output = "MISSING FILENAME".into();
                return None;
            };

            match load_state(&filename) {
                Ok(state) => return Some(state),
                Err(err) => format!("{}", err)
            }
        }
        other => format!("INVALID COMMAND: {}", other),
    };

    config.command_output = result;
    None
}

fn get_bool_value(tokens: &mut command::Tokens) -> Result<bool, ParseError> {
    match command::expect_next(tokens, "Value")?.as_str() {
        "true" | "t" | "1" => Ok(true),
        "false" | "f" | "0" => Ok(false),
        other => Err(ParseError::Unexpected(command::Expression::String(other.into()), "bool".into()))
    }
}

fn render(frame: &mut Frame, config: &BootConfig) -> std::io::Result<()> {
    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(4),
        ])
        .split(frame.area());

    let world_area = main_chunks[0];
    let command_area = main_chunks[1];

    draw_world(
        frame,
        world_area,
        config
    );

    draw_command(
        frame,
        command_area,
        config
    );

    Ok(())
}

fn draw_command(
    frame: &mut Frame,
    area: Rect,
    config: &BootConfig,
) {
    let text=format!(
        "{}\n> {}",
        config.command_output,
        config.command
    );

    frame.render_widget(
        Paragraph::new(text)
            .block(
                Block::default()
                    .title("Command")
                    .borders(
                        Borders::ALL
                    )
            ),
        area,
    );
}

fn draw_world(
    frame: &mut Frame,
    area: Rect,
    config: &BootConfig,
) {
    let display = format!(
        "New Game Config:\n
        \t- Seed: {}\n
        \t- SkipIntro: {}\n",
        config.new_game_config.seed.map(|s| format!("{}",s)).unwrap_or("Random".into()),
        config.new_game_config.skip_intro,
    );

    frame.render_widget(
        Paragraph::new(display)
            .block(
                Block::default()
                    .title("Boot Menu")
                    .borders(
                        Borders::ALL
                    )
            ),
        area,
    );
}

fn load_state(file: &String) -> Result<GameState, RuntimeError> {
    let mut state = GameState::load(file)?;
    state.init()?;
    Ok(state)
}

#[derive(Debug, Default, Clone)]
pub struct NewGameConfig {
    pub name: String,
    pub seed: Option<u64>,
    pub skip_intro: bool,
}

fn new_state(config: &NewGameConfig) -> Result<GameState, RuntimeError> {
    let seed = config.seed.unwrap_or(terminal::millis() as u64);

    let mut game_state = GameState::new(seed);
    game_state.try_generate(ChunkPos{x:0,y:0});

    game_state.spawn_drone(pos!(2,2));
    game_state.spawn_drone(pos!(2,1));
    game_state.spawn_drone(pos!(1,1));
    game_state.spawn_drone(pos!(1,2));

    if config.skip_intro {
        game_state.world.known_chunks.insert(ChunkPos{x:0,y:0}, world::KnownChunk::Full);
    } else {
        // Intro sequence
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
    }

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
                        game_state.registry.command_from_name("routine create")?,
                        game_state.registry.command_from_name("add <order>")?,
                        game_state.registry.command_from_name("finish")?,
                        game_state.registry.command_from_name("routine <id>")?,
                        game_state.registry.command_from_name("setroutine <drone> <routine>")?,
                    ],
                }
            ]
        }
    );

    let generator = building::Building {
        power: None,
        kind: building::BuildingKind::Crafter{
            recipe: Some(game_state.registry.recipe_from_name("test_power_gen").unwrap()),
            end: 0,
            inventory: Inventory::new(),
            kind: building::CrafterKind::Generator,
        },
        status: building::BuildingStatus::Idle,
        id:0
    };
    let charger = building::Building {
        power: None,
        kind: building::BuildingKind::Charger,
        status: building::BuildingStatus::Idle,
        id:0
    };

    game_state.create_building(pos!(10, 5), generator);
    game_state.create_building(pos!(5, 10), charger);

    let blueprint = building::Blueprint {
        kind: building::BuildingKind::Crafter { recipe: None, end: 0, inventory: Inventory::new(), kind: building::CrafterKind::Assembler },
        power: None,
        materials: Inventory::new(),
    };
    game_state.blueprints.insert(pos!(10, 8), blueprint);

    game_state.create_connection(0, 1)?;
    game_state.add_power_in_building(0, 100)?;

    game_state.known_commands.extend([
        game_state.registry.command_from_name("help")?,
        game_state.registry.command_from_name("move <drone> <loc>")?,
        game_state.registry.command_from_name("cursor")?,
        game_state.registry.command_from_name("drone <id>")?,
        game_state.registry.command_from_name("view data")?,
        game_state.registry.command_from_name("save <file>")?,
    ]);

    let cancer_routine = game_state.generate_cancer_routine(&mut SmallRng::seed_from_u64(seed));
    game_state.spawn_cancer_drone(cancer_routine, pos!(12, 12));

    Ok(game_state)
}