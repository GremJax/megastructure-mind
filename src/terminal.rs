use std::{io, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, execute, terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode}};
use ratatui::{Frame, Terminal, layout::{Constraint, Direction, Layout, Rect}, prelude::CrosstermBackend, widgets::{Block, Borders, Paragraph, Wrap}};

use crate::{audio, building::BuildingKind, command::{self, EvaluateContext, PositionProvider, ViewCommand}, drone::{Drone, DroneOrder}, gamestate::{ErrorAlert, GameState}, item, pos, routine::Routine, world::{self, Position, Tile, World}};

pub struct Camera {
    pub position: Position,
    pub cursor: Position,
}

#[derive(Default)]
pub struct UiState {
    pub command: String,
    pub last_command: String,
    pub command_output: String,
    pub cursor_pos: usize,

    pub world_area: Rect, 

    pub message: String,
    pub message_index: usize,

    pub sidebar_scroll: u16,

    pub view_panel: ViewCommand,
}

pub const TICK_RATE: Duration = Duration::from_millis(60);
pub const FRAME_RATE: Duration = Duration::from_millis(20);

pub type TerminalInst = Terminal<CrosstermBackend<io::Stdout>>;

pub fn game_loop(game_state:&mut GameState, terminal: &mut TerminalInst) -> std::io::Result<()> {
    let mut camera = Camera {
        position: pos!(0,0),
        cursor: pos!(0,0),
    };

    let mut ui_state = UiState::default();

    let mut should_quit = false;
    let mut last_tick = Instant::now();

    while !should_quit {
        // game update at fixed rate
        if last_tick.elapsed() >= TICK_RATE {
            update_game(game_state, &mut ui_state, &mut camera);
            last_tick = Instant::now();
        }

        // input handling
        handle_input(
            &mut camera,
            &mut ui_state,
            game_state,
            &mut should_quit
        )?;

        // draw world
        terminal.draw(|frame| {
            render(frame, &game_state, &camera, &mut ui_state);
        })?;

        thread::sleep(FRAME_RATE);
    }
    Ok(())
}

pub fn init() -> std::io::Result<TerminalInst> {
    enable_raw_mode()?;

    let mut stdout = io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen
    )?;

    let backend = CrosstermBackend::new(stdout);
    Terminal::new(backend)
}

pub fn dtor(terminal: &mut TerminalInst) -> std::io::Result<()> {
    disable_raw_mode()?;

    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen
    )?;

    Ok(())
}

pub fn start_game_loop(game_state:&mut GameState) -> std::io::Result<()> {
    let mut terminal = init()?;
    
    game_loop(game_state, &mut terminal)?;

    dtor(&mut terminal)?;

    Ok(())
}

fn update_game(game_state:&mut GameState, ui_state:&mut UiState, camera:&mut Camera) {
    game_state.tick(ui_state, camera);
    game_state.process_events(ui_state, camera);
}

fn try_autocomplete(ui: &mut UiState, game_state: &GameState) {
    let command = &mut ui.command;

    let Some(prefix) = command.split_whitespace().last() else {
        *command = ui.last_command.clone();
        return;
    };

    // Find matches
    let mut matches= command::COMMAND_KEYWORDS
        .iter().copied()
        .chain(game_state.named_inputs.iter().map(|(s,_)| s.as_str()))
        .filter(|s| s.starts_with(prefix));

    let Some(first_match) = matches.next() else {
        return;
    };

    // Only autocomplete if there is exactly one match.
    if matches.next().is_none() {
        let start = command.len() - prefix.len();
        command.truncate(start);
        command.push_str(first_match);
        command.push(' ');
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn delete_word_back(ui: &mut UiState) {
    // Skip any trailing spaces first
    while ui.cursor_pos > 0 {
        let byte_idx = char_to_byte_idx(&ui.command, ui.cursor_pos - 1);
        if ui.command[byte_idx..].starts_with(' ') {
            ui.command.remove(byte_idx);
            ui.cursor_pos -= 1;
        } else {
            break;
        }
    }
    // Then delete the word
    while ui.cursor_pos > 0 {
        let byte_idx = char_to_byte_idx(&ui.command, ui.cursor_pos - 1);
        if ui.command[byte_idx..].starts_with(' ') {
            break;
        }
        ui.command.remove(byte_idx);
        ui.cursor_pos -= 1;
    }
}

fn handle_input(camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState, should_quit:&mut bool) -> std::io::Result<()> {
    while event::poll(Duration::ZERO)? {

        match event::read()? {

            Event::Key(key) => {
                //eprintln!("{:?}", key);

                // Only down press
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                let shift = key.modifiers.contains(KeyModifiers::SHIFT);
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL); 

                let speed = if shift { 5 } else { 1 };

                audio::play_sfx("click.wav");

                match key.code {

                    KeyCode::Esc => {
                        *should_quit=true;
                    }
                    
                    KeyCode::Tab => {
                        try_autocomplete(ui, game_state);
                        ui.cursor_pos = ui.command.chars().count();
                    }

                    KeyCode::Left if ctrl => {
                        if ui.cursor_pos > 0 {
                            ui.cursor_pos -= 1;
                        }
                    }
                    KeyCode::Right if ctrl => {
                        if ui.cursor_pos < ui.command.chars().count() {
                            ui.cursor_pos += 1;
                        }
                    }
                    KeyCode::Up if ctrl => {
                        if ui.cursor_pos > 0 {
                            ui.sidebar_scroll -= 1;
                        }
                    }
                    KeyCode::Down if ctrl => {
                        ui.sidebar_scroll += 1;
                    }

                    KeyCode::Left => {
                        let new_pos = pos!(camera.cursor.x - speed, camera.cursor.y);
                        game_state.cursor_target = PositionProvider::Coord(new_pos);
                    }
                    KeyCode::Right => {
                        let new_pos = pos!(camera.cursor.x + speed, camera.cursor.y);
                        game_state.cursor_target = PositionProvider::Coord(new_pos);
                    }
                    KeyCode::Up => {
                        let new_pos = pos!(camera.cursor.x, camera.cursor.y - speed);
                        game_state.cursor_target = PositionProvider::Coord(new_pos);
                    }
                    KeyCode::Down => {
                        let new_pos = pos!(camera.cursor.x, camera.cursor.y + speed);
                        game_state.cursor_target = PositionProvider::Coord(new_pos);
                    }

                    KeyCode::Backspace | KeyCode::Char('w') if ctrl => {
                        delete_word_back(ui);
                    }
                    KeyCode::Backspace => {
                        if ui.cursor_pos > 0 {
                            let byte_idx = char_to_byte_idx(&ui.command, ui.cursor_pos - 1);
                            ui.command.remove(byte_idx);
                            ui.cursor_pos -= 1;
                        }
                    }

                    KeyCode::Delete => {
                        if ui.cursor_pos < ui.command.chars().count() {
                            let byte_idx = char_to_byte_idx(&ui.command, ui.cursor_pos);
                            ui.command.remove(byte_idx);
                            // cursor_pos stays the same
                        }
                    }

                    KeyCode::Enter => {

                        process_command(
                            ui.command.clone(),
                            game_state,
                            ui,
                            camera
                        );

                        ui.last_command = ui.command.clone();
                        ui.command.clear();
                        ui.cursor_pos = 0;
                    }

                    KeyCode::Char(c) => {
                        let byte_idx = char_to_byte_idx(&ui.command, ui.cursor_pos);
                        ui.command.insert(byte_idx, c);
                        ui.cursor_pos += 1;
                    }

                    _ => {}
                }
            }

            _ => {}
        }
    }

    // Update cursor pos
    let context = EvaluateContext{
        camera: Some(&camera), origin: Some(&camera.cursor), ..Default::default()
    };
    let new_cursor = game_state.evaluate_pos(&game_state.cursor_target, &context).unwrap();
    camera.cursor = new_cursor;
    
    // Update camera pos
    let context = EvaluateContext{
        camera: Some(&camera), origin: Some(&camera.position), ..Default::default()
    };
    let new_camera = game_state.evaluate_pos(&game_state.camera_target, &context).unwrap();
    camera.position = new_camera;

    Ok(())
}

fn process_command(command: String, game_state:&mut GameState, ui_state:&mut UiState, camera:&mut Camera) {
    
    let result = match command::handle_command(command, game_state, camera, ui_state) {
        Err(err) => format!("{}",err),
        Ok(res) => res,
    };
    ui_state.command_output = result;
}

fn render(
    frame: &mut Frame,
    game_state: &GameState,
    camera: &Camera,
    ui_state: &mut UiState,
) {

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(4),
        ])
        .split(frame.area());

    let top_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(75),
            Constraint::Percentage(25),
        ])
        .split(main_chunks[0]);

    let side_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(60),
            Constraint::Percentage(40),
        ])
        .split(top_chunks[1]);

    let world_area = top_chunks[0];
    let sidebar_area = side_chunks[0];
    let message_area = side_chunks[1];
    let command_area = main_chunks[1];

    ui_state.world_area = world_area.clone();

    draw_world(
        frame,
        world_area,
        game_state,
        camera
    );

    draw_sidebar(
        frame,
        sidebar_area,
        game_state,
        camera,
        ui_state,
    );

    draw_message(
        frame,
        message_area,
        ui_state,
    );

    draw_command(
        frame,
        command_area,
        ui_state
    );
}

pub fn millis() -> u128 {
    SystemTime::now()
        .duration_since(
            UNIX_EPOCH
        )
        .unwrap()
        .as_millis()
}

fn draw_world(
    frame: &mut Frame,
    area: Rect,
    game_state: &GameState,
    camera: &Camera,
) {
    let millis = millis();

    let world = &game_state.world;

    let blink = (millis / 500) % 2 == 0;

    let width = area.width as i32;
    let height = area.height as i32;

    let mut lines = Vec::new();

    for screen_y in 0..height {

        let mut line = String::new();

        for screen_x in 0..width {

            let world_x = camera.position.x + screen_x - width/2;
            let world_y = camera.position.y + screen_y - height/2;

            // Cursor
            if world_x == camera.cursor.x
                && world_y == camera.cursor.y
                && blink
            {
                line += "█";
                continue;
            }

            let position = Position{x:world_x, y:world_y};

            // Fog
            if !game_state.world.is_tile_known(&position) {
                line += "~";
                continue
            }

            // Drone
            if game_state.does_drone_exist(&position) {
                let icon = if game_state.pos_to_drone.get(&position).unwrap().iter()
                    .find(|id| !game_state.get_drone(**id).unwrap().is_cancer()).is_some() {
                        "@"
                } else { "&" };

                line += icon;
                continue;
            }

            // Blueprints
            if let Some(blueprint) = game_state.blueprints.get(&position) {
                let icon = if blink {
                    "/"
                } else {
                    blueprint.kind.get_icon()
                };
                line += icon;
                continue
            }

            // Tile
            let tile = world.get_tile(
                &Position {
                    x: world_x,
                    y: world_y
                }
            );

            // Signal
            if blink && !matches!(tile, Tile::Wall | Tile::Building(_)) && game_state.signals.contains_key(&position) {
                line += "!";
                continue;
            }
            
            // Item
            if game_state.world.chunks.items.contains_key(&position) {
                let inv = game_state.world.chunks.items.get(&position).unwrap();
                let icon = inv.ground_icon(&game_state.registry);
                line += icon;
                continue;
            }

            // Tile
            line += game_state.get_tile_icon(&position);
        }

        lines.push(line);
    }

    frame.render_widget(
        Paragraph::new(lines.join("\n"))
        .block(
            Block::default()
                .title("World")
                .borders(Borders::ALL)
        ),
        area,
    );
}

fn get_stats(
    game_state: &GameState,
    camera: &Camera,
) -> String {
    let mut stats = String::new();
    stats += format!("CURSOR POS: ({}, {})\n", camera.cursor.x, camera.cursor.y).as_str();

    let chunk_pos = world::world_to_chunk(&camera.cursor);
    stats += format!("CHUNK POS: ({}, {})\n", chunk_pos.x, chunk_pos.y).as_str();
    
    let rel_pos = world::world_to_relative(&camera.cursor);
    stats += format!("CHUNK RELATIVE POS: ({}, {})\n", rel_pos.x, rel_pos.y).as_str();

    stats += format!("\nTILE TYPE: {}\n", game_state.get_tile_type(&camera.cursor)).as_str();
    match game_state.world.get_tile(&camera.cursor) {
        Tile::Building(id) => {
            let building = game_state.get_building(*id).unwrap();
            
            match building.power {
                Some(power) => {
                    let connection = game_state.get_power_grid_connection(power).unwrap();
                    stats += format!("\tGrid: {}\n", connection.grid).as_str();
                }
                None => stats += "\tUnpowered\n",
            }

            match &building.kind {
                BuildingKind::Crafter { recipe, inventory, .. } => {
                    stats += format!("\tStatus: {:?}\n", building.status).as_str();
                    match recipe {
                        Some(recipe) => {
                            let recipe = game_state.registry.get_recipe(recipe).unwrap();
                            stats += format!("\tRecipe: {}\n", recipe.name).as_str();
                        }
                        None => stats += "\tNo recipe set\n",
                    }
                    stats += "\tInventory:\n";
                    for item in &inventory.items {
                        let item_name = &game_state.registry.get_item(&item.id).unwrap().name;
                        stats += format!("\t{}: {}\n", item_name, item.count).as_str();
                    }
                }
                _ => {}
            }
        }
        Tile::Ground => {

            if let Some(items) = game_state.world.chunks.items.get(&camera.cursor) {
                stats += "Items:\n";
                for stack in &items.items {
                    let Ok(item) = game_state.registry.get_item(&stack.id) else { continue };
                    stats += format!("{}: {}\n", item.name, stack.count).as_str();
                }
            }

        }
        _ => {}
    }

    stats += "\nNAMES:\n";
    for (name, expr) in &game_state.named_inputs {
        stats += format!("{}: {}\n", name, expr).as_str();
    }

    if let Some(drones) = game_state.pos_to_drone.get(&camera.cursor) {
        stats += "\nDrones:\n";
        for id in drones {
            let Ok(drone) = game_state.get_drone(*id) else { continue };
            let order_message = match &drone.order {
                DroneOrder::None => format!("No order"),
                DroneOrder::Order(order) => {
                    format!("Order: {}", order)
                }
                DroneOrder::Routine{routine, line} => {
                    let order = game_state.get_order(*routine, *line, drone.is_cancer()).unwrap();
                    format!("Order: {}", order)
                }
            };
            stats += format!("Drone {}: {}\n", id, order_message).as_str();

            if let Some(item) = &drone.held_item {
                let item_name = &game_state.registry.get_item(&item.id).unwrap().name;
                stats += format!("\tHolding {}: {}\n", item_name, item.count).as_str();
            }
        }
    }

    if let Some(signals) = game_state.signals.get(&camera.cursor) {
        stats += "\nSignals:\n";
        for signal in signals {
            stats += format!("{}: {}\n", signal.id, signal.end - game_state.tick).as_str();
        }
    }

    stats += "\nGrids:\n";
    for (id, grid) in &game_state.grids {
        stats += format!("{}- Power: {}\n", id, grid.power).as_str();
    }
    
    stats += "\nERRORS:\n";
    for err in &game_state.errors {
        match err {
            ErrorAlert::DroneError(id, err) => {
                stats += format!("Drone {}: {}\n", id, err).as_str();
            }
            ErrorAlert::BuildingError(id, err) => {
                stats += format!("Building {}: {}\n", id, err).as_str();
            }
        }
    }

    stats
}

fn get_routine_string(
    routine: &Routine,
) -> String {
    let mut string = String::new();

    for (index, order) in routine.orders.iter().enumerate() {
        if let Some(label) = routine.get_line_label(&index) {
            string += format!("{}:\n", label).as_str();
        }
        string += format!("{}: {}\n", index, order).as_str();
    }

    string += "\nCommands: Finish, Add [order], Replace [index] [order], Remove [index?], Insert [index?] [order]\n";

    string
}

fn get_drone_order_string(
    game_state: &GameState,
    drone: &Drone,
) -> String {
    let mut string = String::new();

    let DroneOrder::Routine{routine, line} = drone.order else {
        return string
    };

    let routine = if drone.is_cancer() {
        game_state.cancer_routines.get(&routine).unwrap()
    } else {
        game_state.get_routine(routine).unwrap()
    };

    for (index, order) in routine.orders.iter().enumerate() {
        if let Some(label) = routine.get_line_label(&index) {
            string += format!("{}:\n", label).as_str();
        }

        if index == line {
            string += ">"
        } else {
            string += " "
        }
        string += format!("{}: {}\n", index, order).as_str();
    }

    string
}

fn draw_sidebar(
    frame: &mut Frame,
    area: Rect,
    game_state: &GameState,
    camera: &Camera,
    ui: &mut UiState,
) {
    let (title, mut string) = match ui.view_panel {
        ViewCommand::Default => ("Data".into(), get_stats(game_state, camera)),
        ViewCommand::Routine(id) => {
            let routine = game_state.get_routine(id).ok().unwrap();
            (format!("Routine {}", id), get_routine_string(routine))
        }
        ViewCommand::DroneOrder(id) => {
            let drone = game_state.get_drone(id).ok().unwrap();
            (format!("Drone {}", id), get_drone_order_string(game_state, drone))
        }
        ViewCommand::Help => ("Help".into(), game_state.get_help().unwrap()),
    };

    let width = area.width as usize;
    let height = area.height as i32;

    let lines: usize = string.split('\n').map(|s| s.chars().count() / width + 1).sum();
    let max_scroll = ((lines as i32) - height).max(0);

    //string += format!("scroll:{}", ui.sidebar_scroll).as_str();
    // Max sidebar scroll with line count
    //ui.sidebar_scroll = ui.sidebar_scroll.min(max_scroll as u16);

    frame.render_widget(
        Paragraph::new(string)
        .wrap(Wrap { trim: false })
        .scroll((ui.sidebar_scroll, 0))
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
        ),
        area,
    );
}

fn draw_message(
    frame: &mut Frame,
    area: Rect,
    ui: &mut UiState,
) {
    if ui.message_index < ui.message.len() {
        ui.message_index += 1;
    }
    let message = ui.message.get(0..ui.message_index).unwrap_or_default();
    
    frame.render_widget(
        Paragraph::new(message)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title("Message")
                .borders(Borders::ALL)
        ),
        area,
    );
}

fn draw_command(
    frame: &mut Frame,
    area: Rect,
    ui_state: &UiState,
) {
    //let millis = millis();
    //let blink = (millis / 500) % 2 == 0; 

    let mut command = ui_state.command.clone();
    //if blink {
        command.insert(char_to_byte_idx(command.as_str(), ui_state.cursor_pos), '|');
    //}

    let text=format!(
        "{}\n> {}",
        ui_state.command_output,
        command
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