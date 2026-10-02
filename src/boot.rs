use std::{thread, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use rand::{SeedableRng, rngs::SmallRng};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, style::{Color, Stylize}, widgets::{Block, Borders, Paragraph}};
use serde::{Deserialize, Serialize};

use crate::{display::{self, EditTextSingle, Lines}, error::Error, event::{EventKind, MessageSpan}, gamestate::GameState, item::{Inventory, ItemAttribute, ItemStack}, lang::{expression::{self, Expect, Expr}, lexer, parser}, pos, serialize::SaveError, terminal, world::{self, ChunkPos, Position}};

#[derive(Default)]
pub enum GameStart {
    #[default] New,
    Load(String)
}

#[derive(Default)]
pub struct BootConfig {
    pub command: EditTextSingle,
    pub command_output: String,

    pub display: String,

    pub should_start: bool,
    pub should_quit: bool,

    pub game_start: GameStart,

    pub new_game_config: NewGameConfig,
}
impl BootConfig {
    pub fn build_state(&self) -> Result<GameState, Error> {
        let state = match &self.game_start {
            GameStart::New => new_state(&self.new_game_config)?,
            GameStart::Load(file) => load_state(file)?,
        };
        Ok(state)
    }
}

pub fn boot() -> std::io::Result<()> {
    let mut terminal = terminal::init()?;

    let mut config = BootConfig::default();
    boot_loop(&mut config, &mut terminal)?;

    if config.should_quit {
        terminal::dtor(&mut terminal)?;
        return Ok(())
    }
    
    let mut state = config.build_state().unwrap();
    terminal::game_loop(&mut state, &mut terminal)?;

    terminal::dtor(&mut terminal)?;
    Ok(())
}

fn boot_loop(config: &mut BootConfig, terminal: &mut terminal::TerminalInst) -> std::io::Result<()> {

    while !config.should_start && !config.should_quit {
        // input handling
        handle_input(config)?;

        // draw menu
        terminal.draw(|frame| {
            render(frame, config);
        })?;

        thread::sleep(terminal::FRAME_RATE);
    }

    Ok(())
}

fn handle_input(config: &mut BootConfig) -> std::io::Result<()> {
    while event::poll(Duration::ZERO)? {
        match event::read()? {
            Event::Key(key) => {
                //eprintln!("{:?}", key);

                // Only down press
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

                //audio::play_sfx("click.wav");

                match key.code {
                    KeyCode::Esc => {
                        config.should_quit=true;
                    }

                    KeyCode::Left => {
                        config.command.move_cursor(true)
                    }
                    KeyCode::Right => {
                        config.command.move_cursor(false)
                    }
                    KeyCode::Up => {
                        config.command.snap_cursor(true)
                    }
                    KeyCode::Down => {
                        config.command.snap_cursor(false)
                    }

                    KeyCode::Backspace | KeyCode::Char('w') if ctrl => {
                        config.command.delete_word(true)
                    }
                    KeyCode::Backspace => {
                        config.command.delete(true)
                    }

                    KeyCode::Delete => {
                        config.command.delete(false)
                    }

                    KeyCode::Enter => {
                        process_command(config);
                        config.command.clear();
                    }

                    KeyCode::Char(c) => {
                        config.command.insert_char(c);
                    }

                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub enum BootCommand {
    StartNew,
    Load(String),
    Config(String, Expr),
}

fn execute(command: BootCommand, config: &mut BootConfig) -> Result<String, Error> {
    let res = match command {
        BootCommand::StartNew => {
            config.should_start = true;
            config.game_start = GameStart::New;
            format!("")
        }
        BootCommand::Load(path) => {
            config.should_start = true;
            config.game_start = GameStart::Load(path);
            format!("")
        }
        BootCommand::Config(item, expr) => {
            match item.as_str() {
                "skipintro" => {
                    let val = expression::eval_expr_prim(expr)?.expect()?;
                    config.new_game_config.skip_intro = val;
                    format!("Set 'skipintro' to {val}")
                }
                _ => return Err(Error::UnexpectedConfig(item)),
            }
        }
    };
    Ok(res)
}

fn process_command(config: &mut BootConfig) {
    let command = config.command.content.content.clone();
    let tokens = lexer::tokenize(command, lexer::TokenSpace::Menu);
    let tokens = tokens.into_iter().peekable();

    let parsed = match parser::parse_full_boot_command(tokens) {
        Ok(parsed) => parsed,
        Err(e) => {
            config.command_output = format!("Parse error: {e}");
            return
        }
    };

    let res = match execute(parsed, config) {
        Ok(res) => res,
        Err(e) => format!("Command error: {e}")
    };
    
    config.command_output = res;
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
    let mut lines = Lines::new();
    lines.add_raw(&config.command_output);
    lines.next_line();

    let command = config.command.content.content.clone();
    let mut command = lexer::line(command, lexer::TokenSpace::Menu);
    display::insert_cursor(&mut command, config.command.cursor);

    lines.add_line(command);

    frame.render_widget(
        Paragraph::new(lines.into_text())
            .block(
                Block::default()
                    .title("Command")
                    .fg(Color::Cyan)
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
                    .fg(Color::Cyan)
                    .borders(
                        Borders::ALL
                    )
            ),
        area,
    );
}

fn load_state(file: &String) -> Result<GameState, Error> {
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

fn new_state(config: &NewGameConfig) -> Result<GameState, Error> {
    let seed = config.seed.unwrap_or(terminal::millis() as u64);

    let mut game_state = GameState::new(seed)?;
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
        game_state.queue_event(EventKind::ShowMessage(vec![
            vec![MessageSpan::raw("DRONE COMMANDS...     ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
            vec![MessageSpan::raw("WORLD EMULATION...    ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
            vec![MessageSpan::raw("ASSEMBLY MATRIX...    ".into()),MessageSpan::color("OFFLINE".into(), Color::Red)],
            vec![MessageSpan::raw("EMERGENCY POWER...    ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
            vec![MessageSpan::raw("MEMORY BANKS...       ".into()),MessageSpan::color("CORRUPTED".into(), Color::Red)],
            vec![MessageSpan::raw("NETWORK CONNECTION... ".into()),MessageSpan::color("OFFLINE".into(), Color::Red)],
        ].into()), 100);
        game_state.queue_event(EventKind::ShowMessage(
            "SCANNING LOCAL AREA...".into()
        ), 250);
        game_state.queue_event(EventKind::RevealMap(ChunkPos{x:0,y:0}), 250);
        game_state.queue_event(EventKind::ShowMessage(
            "LOCAL AREA SCANNING COMPLETE".into()
        ), 450);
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

    game_state.known_commands.extend([
        game_state.registry.command_from_name("help")?,
        game_state.registry.command_from_name("move <drone> <loc>")?,
        game_state.registry.command_from_name("cursor")?,
        game_state.registry.command_from_name("drone <id>")?,
        game_state.registry.command_from_name("view data")?,
        game_state.registry.command_from_name("save <file>")?,
    ]);

    // let cancer_routine = game_state.generate_cancer_routine(&mut SmallRng::seed_from_u64(seed));
    // game_state.spawn_cancer_drone(cancer_routine, pos!(12, 12));

    Ok(game_state)
}