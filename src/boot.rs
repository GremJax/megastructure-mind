use std::{io, thread, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use rand::{SeedableRng, rngs::SmallRng};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, style::{Color, Stylize}, text::Text, widgets::{Block, Borders, Paragraph}};
use serde::{Deserialize, Serialize};
use ratatui_textarea::TextArea;

use crate::{audio, display::{self, Lines}, error::Error, event::{EventKind, MessageSpan}, gamestate::GameState, item::{Inventory, ItemAttribute, ItemAttributeInstance, ItemStack}, lang::{expression::{self, Expect, Expr}, help::HelpId, lexer::{self, Keyword}, parser}, pos, serialize::SaveError, terminal, title, world::{self, ChunkPos, Position}};

#[derive(Default)]
pub enum GameStart {
    #[default] New,
    Load(String)
}

#[derive(Default)]
pub struct BootConfig<'a> {
    pub command: TextArea<'a>,
    pub command_output: String,

    pub display: String,

    pub should_start: bool,
    pub should_quit: bool,

    pub game_start: GameStart,

    pub new_game_config: NewGameConfig,
}
impl<'a> BootConfig<'a> {
    pub fn build_state(&self) -> Result<GameState<'_>, Error> {
        let state = match &self.game_start {
            GameStart::New => new_state(&self.new_game_config)?,
            GameStart::Load(file) => load_state(file.clone())?,
        };
        Ok(state)
    }
}

pub fn boot() -> std::io::Result<()> {
    audio::init();
    let mut terminal = terminal::init()?;

    audio::play_music("Title1.wav");
    if title::title(&mut terminal)? {
        terminal::dtor(&mut terminal)?;
        return Ok(())
    };
    audio::stop_all();

    loop {
        audio::play_music("Menu1.wav");
        let mut config = BootConfig::default();
        boot_loop(&mut config, &mut terminal)?;
        audio::stop_all();

        if config.should_quit {
            break
        }
        
        let mut state = config.build_state().unwrap();
        terminal::game_loop(&mut state, &mut terminal)?;
        audio::stop_all();
    }

    terminal::dtor(&mut terminal)?;
    Ok(())
}

fn boot_loop(config: &mut BootConfig, terminal: &mut terminal::TerminalInst) -> std::io::Result<()> {

    while !config.should_start && !config.should_quit {
        // input handling
        handle_input(config)?;

        // draw menu
        terminal.draw(|frame| {
            render(frame, config).unwrap();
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

                    KeyCode::Enter => {
                        process_command(config);
                        config.command = TextArea::default();
                    }

                    _ => {
                        config.command.input(key);
                    }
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
            let res = format!("Set '{item}' to {expr}");
            match item.as_str() {
                "skipintro" => {
                    let val = expression::eval_expr_prim(expr)?.expect()?;
                    config.new_game_config.skip_intro = val;
                }
                "seed" => {
                    let val: i32 = expression::eval_expr_prim(expr)?.expect()?;
                    config.new_game_config.seed = Some(val as u64);
                }
                "allknowledge" => {
                    let val = expression::eval_expr_prim(expr)?.expect()?;
                    config.new_game_config.all_knowledge = val;
                }
                _ => return Err(Error::UnexpectedConfig(item)),
            }
            res
        }
    };
    Ok(res)
}

fn process_command(config: &mut BootConfig) {
    let command = config.command.lines()[0].clone();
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

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(main_chunks[0]);

    let menu_area = top[0];
    let saves_area = top[1];
    let command_area = main_chunks[1];

    draw_menu(
        frame,
        menu_area,
        config,
        saves_area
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

    let command = config.command.lines()[0].clone();
    let command = parser::parse_for_screens(command, lexer::TokenSpace::Menu, Some(config.command.cursor().1));

    lines.add_line(command.0);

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

fn draw_menu(
    frame: &mut Frame,
    menu_area: Rect,
    config: &BootConfig,
    saves_area: Rect,
) {
    let mut ngc = format!("- Seed: {}\n- SkipIntro: {}\n- AllKnowledge: {}\n",
        config.new_game_config.seed.map(|s| format!("{}",s)).unwrap_or("random".into()),
        config.new_game_config.skip_intro,
        config.new_game_config.all_knowledge,
    );

    ngc += "
Use command 'start' to start new game with given config.
Use command 'config <name> <value>' to configure settings.
    ";

    frame.render_widget(
        Paragraph::new(ngc)
            .block(
                Block::default()
                    .title("New Game Config")
                    .fg(Color::Cyan)
                    .borders(
                        Borders::ALL
                    )
            ),
        menu_area,
    );

    let saves_display = if let Ok(saves) = crate::serialize::read_headers() {
        let mut saves_display = String::new();
        for (path, header) in saves {
            let name = path.file_name().unwrap().display();
            let s = header.playtime.as_secs();
            let (h,m,s) = (s/3600,(s%3600)/60,s%60);
            saves_display += &format!("- {name}: Playtime- {h:0>2}:{m:0>2}:{s:0>2}\n");
        }

        saves_display += "
Use command 'load <name>' to load a save file.
        ";

        saves_display
    } else {
        format!("No save files found.")
    };

    frame.render_widget(
        Paragraph::new(saves_display)
            .block(
                Block::default()
                    .title("Saves")
                    .fg(Color::Cyan)
                    .borders(
                        Borders::ALL
                    )
            ),
        saves_area,
    )
}

fn load_state<'a>(file: String) -> Result<GameState<'a>, Error> {
    let mut state = GameState::load(file)?;
    state.init()?;
    Ok(state)
}

#[derive(Debug, Default, Clone)]
pub struct NewGameConfig {
    pub name: String,
    pub seed: Option<u64>,
    pub skip_intro: bool,
    pub all_knowledge: bool,
}

fn intro_sequence(game_state: &mut GameState) -> Result<(), Error> {
    let nines = "9\0\0\0".repeat(30);
    game_state.queue_event(EventKind::PlayMusic("Background2.wav".into()), 0);
    game_state.queue_event(EventKind::ShowMessage(vec![
        vec![MessageSpan::raw("SECONDS SINCE PREVIOUS ACTIVATION... ".into())],
        vec![MessageSpan::raw(nines.into())],
    ].into()), 0);
    game_state.queue_event(EventKind::ShowMessage(
        "ACTIVATING ANTIBODY RESTORATION SEQUENCE...".into()
    ), 50);
    game_state.queue_event(EventKind::ShowMessage(vec![
        vec![MessageSpan::raw("DRONE COMMANDS...     ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
        vec![MessageSpan::raw("WORLD EMULATION...    ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
        vec![MessageSpan::raw("ASSEMBLY MATRIX...    ".into()),MessageSpan::color("OFFLINE".into(), Color::Red)],
        vec![MessageSpan::raw("EMERGENCY POWER...    ".into()),MessageSpan::color("ONLINE".into(), Color::Cyan)],
        vec![MessageSpan::raw("MEMORY BANKS...       ".into()),MessageSpan::color("CORRUPTED".into(), Color::Red)],
        vec![MessageSpan::raw("NETWORK CONNECTION... ".into()),MessageSpan::color("OFFLINE".into(), Color::Red)],
    ].into()), 70);
    game_state.queue_event(EventKind::ShowMessage(
        "SCANNING LOCAL AREA...".into()
    ), 140);
    game_state.queue_event(EventKind::RevealMap(ChunkPos{x:0,y:0}), 140);
    game_state.queue_event(EventKind::ShowMessage(vec![
        vec![MessageSpan::raw("LOCAL AREA SCANNING COMPLETE".into())],
        vec![],
        vec![MessageSpan::raw("NO CANCER DETECTED".into())],
    ].into()), 190);

    let log = game_state.registry.log(&"boot_tutorial".into())?;
    game_state.queue_event(EventKind::ShowMessage(log.message.clone()), 230);

    Ok(())
}

fn new_state(config: &NewGameConfig) -> Result<GameState<'_>, Error> {
    let seed = config.seed.unwrap_or(terminal::millis() as u64);

    let mut game_state = GameState::new(seed)?;
    game_state.try_generate(ChunkPos{x:0,y:0});
    game_state.world.set_changed(&pos!(0,0));

    game_state.spawn_drone(pos!(2,2), false);
    game_state.spawn_drone(pos!(2,1), false);
    game_state.spawn_drone(pos!(1,1), false);
    game_state.spawn_drone(pos!(1,2), false);

    if config.skip_intro {
        game_state.world.known_chunks.insert(ChunkPos{x:0,y:0}, world::KnownChunk::Full);
    } else {
        intro_sequence(&mut game_state)?;
    }
    
    game_state.world.chunks.items.remove(&pos!(7,4));
    game_state.put_item_on_ground(
        &pos!(7,4), 
        &ItemStack{
            id: "hammer".into(), 
            count:1,
            ..Default::default()
        }
    );
    game_state.put_item_on_ground(
        &pos!(8,12), 
        &ItemStack{
            id: "junk".into(), 
            count:5,
            ..Default::default()
        }
    );
    game_state.put_item_on_ground(
        &pos!(8,12), 
        &ItemStack{
            id: "snips".into(), 
            count:1,
            ..Default::default()
        }
    );

    game_state.put_item_on_ground(
        &pos!(10,5), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("intro0".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(11,7), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("intro1".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(9,1), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("intro2".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(3,12), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("intro3".into())
            ]
        }
    );
    
    game_state.put_item_on_ground(
        &pos!(13,14), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("routine_editing".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(14,14), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("comparisons".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(12,14), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("charge".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(12,12), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("hammer".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(11,12), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("if".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(10,12), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("jump".into())
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(6,7), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("movcrsr".into())
            ]
        }
    );
    
    game_state.put_item_on_ground(
        &pos!(15,5), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("recipe_drone".into()),
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(14,5), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("welder".into()),
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(13,5), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("circuit".into()),
            ]
        }
    );
    game_state.put_item_on_ground(
        &pos!(12,5), 
        &ItemStack{
            id: "data_log".into(), 
            count:1,
            attributes: vec![
                ItemAttributeInstance::DataLog("snips".into()),
            ]
        }
    );
    
    game_state.put_item_on_ground(
        &pos!(10,10), 
        &ItemStack{
            id: "gun".into(), 
            count:1,
            attributes: vec![]
        }
    );
    
    game_state.put_item_on_ground(
        &pos!(10,11), 
        &ItemStack{
            id: "explosive".into(), 
            count:1,
            attributes: vec![]
        }
    );


    if config.all_knowledge {
        for id in game_state.registry.help.keys() {
            game_state.known_help.push(id.clone())
        }
    } else {
        game_state.known_help.extend([
            HelpId::Command(Keyword::Help),
            HelpId::Command(Keyword::Order),
            HelpId::Instruction(Keyword::Move),
            HelpId::Expression(Keyword::Pos),
            HelpId::Expression(Keyword::Cursor),
            HelpId::Expression(Keyword::Drone),
            HelpId::Expression(Keyword::Any),
            HelpId::Expression(Keyword::Item),
            HelpId::Instruction(Keyword::PickUp),
            HelpId::Instruction(Keyword::Drop),
            HelpId::Instruction(Keyword::Use),
            HelpId::Item("junk".into()),
            HelpId::Item("metal_plate".into()),
            HelpId::Item("data_log".into()),
            HelpId::Log("boot_tutorial".into()),
        ]);
    }

    game_state.start_time = Some(std::time::SystemTime::now());
    
    let cancer_routine = game_state.generate_cancer_routine(&mut SmallRng::seed_from_u64(seed));
    game_state.spawn_cancer_drone(cancer_routine, pos!(12, 12));

    Ok(game_state)
}