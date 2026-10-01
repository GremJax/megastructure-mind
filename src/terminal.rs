use std::{io, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, execute, terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode}};
use ratatui::{Frame, Terminal, layout::{Constraint, Direction, Layout, Rect}, prelude::CrosstermBackend, style::{Color, Style, Stylize}, text::{Line, Span, Text}, widgets::{Block, Borders, Paragraph, Wrap}
};

use crate::{audio, drone::{Drone, DroneOrder, SignalId}, event::MessageLines, gamestate::{ErrorAlert, GameState}, item, lang::{expression::{EvalContext, Expect, Expr, PositionExpr}, routine::Routine}, pos, world::{self, Position, Tile, World}};

pub struct Camera {
    pub position: Position,
    pub cursor: Position,
}

#[derive(Default)]
pub enum SelectedSide {
    #[default] Left,
    Right
}

#[derive(Default)]
pub struct UiState {
    pub side: SelectedSide,

    pub command: String,
    pub last_command: String,
    pub command_output: String,
    pub command_cursor: usize,
    
    pub side_cursor: (usize, usize),
    pub sidebar_scroll: u16,
    pub view_panel: ViewCommand,

    pub world_area: Rect, 

    pub message: MessageLines,
    pub message_index: usize,
}


#[derive(Clone, Debug, Default)]
pub struct Lines<'a> {
    pub lines: Vec<Line<'a>>,
    pub current_line: Vec<Span<'a>>
}
impl<'a> Lines<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, span: Span<'a>) {
        self.current_line.push(span)
    }
    
    pub fn add_raw<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T) {
        self.add(Span::raw(content))
    }
    
    pub fn add_styled<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T, style: Style) {
        self.add(Span::styled(content, style))
    }
    
    pub fn add_color<T: Into<std::borrow::Cow<'a, str>>>(&mut self, content: T, color: Color) {
        self.add_styled(content, Style::default().fg(color))
    }
    
    pub fn add_all(&mut self, spans: Vec<Span<'a>>) {
        for span in spans {
            self.add(span)
        }
    }

    pub fn next_line(&mut self) {
        let line = Line::from(self.current_line.clone());
        self.lines.push(line);
        self.current_line.clear();
    }

    pub fn into_text(mut self) -> Text<'a> {
        self.next_line();
        self.lines.into()
    }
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

// fn try_autocomplete(ui: &mut UiState, game_state: &GameState) {
//     let command = &mut ui.command;

//     let Some(prefix) = command.split_whitespace().last() else {
//         *command = ui.last_command.clone();
//         return;
//     };

//     // Find matches
//     let mut matches= command::COMMAND_KEYWORDS
//         .iter().copied()
//         .chain(game_state.named_inputs.iter().map(|(s,_)| s.as_str()))
//         .filter(|s| s.starts_with(prefix));

//     let Some(first_match) = matches.next() else {
//         return;
//     };

//     // Only autocomplete if there is exactly one match.
//     if matches.next().is_none() {
//         let start = command.len() - prefix.len();
//         command.truncate(start);
//         command.push_str(first_match);
//         command.push(' ');
//     }
// }

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn delete_word_back(ui: &mut UiState) {
    // Skip any trailing spaces first
    while ui.command_cursor > 0 {
        let byte_idx = char_to_byte_idx(&ui.command, ui.command_cursor - 1);
        if ui.command[byte_idx..].starts_with(' ') {
            ui.command.remove(byte_idx);
            ui.command_cursor -= 1;
        } else {
            break;
        }
    }
    // Then delete the word
    while ui.command_cursor > 0 {
        let byte_idx = char_to_byte_idx(&ui.command, ui.command_cursor - 1);
        if ui.command[byte_idx..].starts_with(' ') {
            break;
        }
        ui.command.remove(byte_idx);
        ui.command_cursor -= 1;
    }
}

fn right_side_keys(key: KeyCode, shift: bool, ctrl: bool, camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState) {
    
}

fn left_side_keys(key: KeyCode, shift: bool, ctrl: bool, camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState) {
    let speed = 1;
    match key {
        KeyCode::PageDown => {
            try_autocomplete(ui, game_state);
            ui.command_cursor = ui.command.chars().count();
        }

        KeyCode::Left if ctrl => {
            if ui.command_cursor > 0 {
                ui.command_cursor -= 1;
            }
        }
        KeyCode::Right if ctrl => {
            if ui.command_cursor < ui.command.chars().count() {
                ui.command_cursor += 1;
            }
        }
        KeyCode::Up if ctrl => {
            ui.command_cursor = 0;
        }
        KeyCode::Down if ctrl => {
            ui.command_cursor = ui.command.chars().count() - 1;
        }

        KeyCode::Left => {
            let new_pos = pos!(camera.cursor.x - speed, camera.cursor.y);
            game_state.cursor_target = Expr::Position(PositionExpr::Coord(new_pos));
        }
        KeyCode::Right => {
            let new_pos = pos!(camera.cursor.x + speed, camera.cursor.y);
            game_state.cursor_target = Expr::Position(PositionExpr::Coord(new_pos));
        }
        KeyCode::Up => {
            let new_pos = pos!(camera.cursor.x, camera.cursor.y - speed);
            game_state.cursor_target = Expr::Position(PositionExpr::Coord(new_pos));
        }
        KeyCode::Down => {
            let new_pos = pos!(camera.cursor.x, camera.cursor.y + speed);
            game_state.cursor_target = Expr::Position(PositionExpr::Coord(new_pos));
        }

        KeyCode::Backspace | KeyCode::Char('w') if ctrl => {
            delete_word_back(ui);
        }
        KeyCode::Backspace => {
            if ui.command_cursor > 0 {
                let byte_idx = char_to_byte_idx(&ui.command, ui.command_cursor - 1);
                ui.command.remove(byte_idx);
                ui.command_cursor -= 1;
            }
        }

        KeyCode::Delete => {
            if ui.command_cursor < ui.command.chars().count() {
                let byte_idx = char_to_byte_idx(&ui.command, ui.command_cursor);
                ui.command.remove(byte_idx);
                // command_cursor stays the same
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
            ui.command_cursor = 0;
        }

        KeyCode::Char(c) => {
            let byte_idx = char_to_byte_idx(&ui.command, ui.command_cursor);
            ui.command.insert(byte_idx, c);
            ui.command_cursor += 1;
        }

        _ => {}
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

                audio::play_sfx("click.wav");

                match key.code {

                    KeyCode::Esc => {
                        *should_quit=true;
                    }
                    
                    KeyCode::Tab => {
                        ui.side = match ui.side {
                            SelectedSide::Left => SelectedSide::Right,
                            SelectedSide::Right => SelectedSide::Left
                        }
                    }
                    
                    other => {
                        match ui.side {
                            SelectedSide::Left => left_side_keys(other, shift, ctrl, camera, ui, game_state),
                            SelectedSide::Right => right_side_keys(other, shift, ctrl, camera, ui, game_state)
                        }
                    }
                }
            }

            _ => {}
        }
    }

    // Update cursor pos
    let context = EvalContext{
        camera: Some(&camera), origin: Some(&camera.cursor), ..Default::default()
    };
    let new_cursor = game_state.eval_expr(game_state.cursor_target.clone(), &context).unwrap().expect().unwrap();
    camera.cursor = new_cursor;
    
    // Update camera pos
    let context = EvalContext{
        camera: Some(&camera), origin: Some(&camera.position), ..Default::default()
    };
    let new_camera = game_state.eval_expr(game_state.camera_target.clone(), &context).unwrap().expect().unwrap();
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
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(75),
            Constraint::Percentage(25),
        ])
        .split(frame.area());

    let left_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(4),
        ])
        .split(main_chunks[0]);

    let right_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(60),
            Constraint::Percentage(40),
        ])
        .split(main_chunks[1]);

    let world_area = left_chunks[0];
    let command_area = left_chunks[1];
    let sidebar_area = right_chunks[0];
    let message_area = right_chunks[1];

    ui_state.world_area = world_area.clone();

    draw_world(
        frame,
        world_area,
        game_state,
        ui_state,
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

fn get_symbol(game_state: &GameState, position: &Position) -> (char, Style) {

    // Fog
    if !game_state.world.is_tile_known(position) {
        return ('~', Style::default().dark_gray());
    }

    // Drone
    if game_state.does_drone_exist(position) {
        let drone_id = game_state.pos_to_drone.get(position).unwrap().iter().min().unwrap();
        let drone = game_state.get_drone(*drone_id).unwrap();

        if drone.is_cancer() {
            return ('&', Style::default().red());
        } else {
            return (drone.get_symbol(), Style::default().white());
        };
    }

    // Tile
    let tile = game_state.world.get_tile(position);

    // Wall
    if matches!(tile, Tile::Wall) {
        return ('#', Style::default().gray().on_dark_gray());
    }
    
    // Item
    if game_state.world.chunks.items.contains_key(position) {
        let inv = game_state.world.chunks.items.get(position).unwrap();
        return inv.ground_icon(&game_state.registry);
    }

    // Tile
    return (' ', Style::default());
}

fn draw_world(
    frame: &mut Frame,
    area: Rect,
    game_state: &GameState,
    ui: &UiState,
    camera: &Camera,
) {
    let millis = millis();

    let world = &game_state.world;

    let blink = (millis / 500) % 2 == 0;

    let width = area.width as i32;
    let height = area.height as i32;

    let mut lines = Vec::new();

    for screen_y in 0..height {

        let mut line = Vec::new();

        let mut prev_style = None;
        let mut current_span = Vec::new();

        for screen_x in 0..width {

            let world_x = camera.position.x + screen_x - width/2;
            let world_y = camera.position.y + screen_y - height/2;
            let position = Position{x:world_x, y:world_y};

            let (symbol, mut style) = get_symbol(game_state, &position);

            // Cursor
            if blink 
                && world_x == camera.cursor.x
                && world_y == camera.cursor.y
            {
                style = Style::new().black().on_white();
            }
            
            // Signal
            else if blink 
                && game_state.world.is_tile_known(&position) 
                && matches!(game_state.world.get_tile(&position), Tile::Ground) 
                && game_state.signals.contains_key(&position) 
            {
                style = style.on_cyan();
            }

            // First style of line
            if prev_style.is_none() {
                prev_style = Some(style);
            }
            
            // New style: add to line
            else if style != prev_style.unwrap() {
                let string: String = current_span.clone().into_iter().collect();
                let span = Span::styled(string, prev_style.unwrap());
                line.push(span);

                prev_style = Some(style);
                current_span.clear();
            }

            current_span.push(symbol);

        }

        // Push final span
        let string: String = current_span.clone().into_iter().collect();
        let span = Span::styled(string, prev_style.unwrap());
        line.push(span);

        let line = Line::from(line);
        lines.push(line);
    }

    let color = if matches!(ui.side, SelectedSide::Left) {
        Color::White
    } else {
        Color::Green
    };

    frame.render_widget(
        Paragraph::new(lines)
        .block(
            Block::default()
                .fg(color)
                .title("World")
                .borders(Borders::ALL)
        ),
        area,
    );
}

fn get_stats<'a>(
    game_state: &'a GameState,
    camera: &'a Camera,
) -> Lines<'a> {
    let mut stats = Lines::new();
    stats.add_raw(format!("CURSOR POS: ({}, {})", camera.cursor.x, camera.cursor.y));
    stats.next_line();

    let chunk_pos = world::world_to_chunk(&camera.cursor);
    stats.add_raw(format!("CHUNK POS: ({}, {})", chunk_pos.x, chunk_pos.y));
    stats.next_line();
    
    let rel_pos = world::world_to_relative(&camera.cursor);
    stats.add_raw(format!("CHUNK RELATIVE POS: ({}, {})", rel_pos.x, rel_pos.y));
    stats.next_line();

    stats.next_line();
    stats.add_raw(format!("TILE TYPE: {}", game_state.get_tile_type(&camera.cursor)));
    stats.next_line();
    
    match game_state.world.get_tile(&camera.cursor) {
        Tile::Ground => {

            if let Some(items) = game_state.world.chunks.items.get(&camera.cursor) {
                stats.add_raw("Items:");
                stats.next_line();

                for stack in &items.items {
                    let Ok(item) = game_state.registry.get_item(&stack.id) else { continue };

                    stats.add_raw(format!("{}: {}", item.name, stack.count));
                    stats.next_line();
                }
            }

        }
        _ => {}
    }

    stats.next_line();
    stats.add_styled("NAMES:", Style::default().white().on_yellow());
    stats.next_line();

    // for (name, expr) in &game_state.named_inputs {
    //     stats.add_color(format!("{}: {}", name, expr), Color::Yellow);
    //     stats.next_line();
    // }

    if let Some(drones) = game_state.pos_to_drone.get(&camera.cursor) {
        stats.next_line();
        stats.add_raw("Drones:");
        stats.next_line();  

        for id in drones {
            let Ok(drone) = game_state.get_drone(*id) else { continue };
            // let order_message = match &drone.order {
            //     DroneOrder::None => format!("No order"),
            //     DroneOrder::Order(order) => {
            //         format!("Order: {}", order)
            //     }
            //     DroneOrder::Routine{routine, line} => {
            //         let order = game_state.get_order(*routine, *line, drone.is_cancer()).unwrap();
            //         format!("Order: {}", order)
            //     }
            // };
            // stats.add_raw(format!("Drone {}: {}", id, order_message));
            // stats.next_line();  

            if let Some(item) = &drone.held_item {
                let item_name = &game_state.registry.get_item(&item.id).unwrap().name;

                stats.add_raw(format!("\tHolding {}: {}", item_name, item.count));
                stats.next_line();  
            }
        }
    }

    if let Some(signals) = game_state.signals.get(&camera.cursor) {
        stats.next_line();  
        stats.add_styled("Signals:", Style::default().white().on_cyan());
        stats.next_line();  

        for signal in signals {
            let color = if matches!(signal.id, SignalId::Cancer) {
                Color::Red
            } else {
                Color::Cyan
            };

            stats.add_color(format!("{}: {}", signal.id, signal.end - game_state.tick), color);
            stats.next_line();  
        }
    }
    
    stats.next_line();  
    stats.add_styled("ERRORS:", Style::default().black().on_red());
    stats.next_line();  

    for err in &game_state.errors {
        stats.add_styled(format!("Drone {}: {}", err.id, err.error), Style::default().red());
        stats.next_line();  
    }

    stats
}

fn get_routine_string(
    routine: &Routine,
) -> Lines<'_> {
    let mut string = Lines::new();

    // for (index, order) in routine.orders.iter().enumerate() {
    //     if let Some(label) = routine.get_line_label(&index) {
    //         string.add_color(format!("{}:", label), Color::Yellow);
    //         string.next_line();
    //     }

    //     string.add_raw(format!("{}: ", index));
    //     string.add_all(order.get_span());
    //     string.next_line();
    // }

    string.add(Span::raw("\nCommands: Finish, Add [order], Replace [index] [order], Remove [index?], Insert [index?] [order]\n"));

    string
}

fn get_drone_order_string<'a>(
    game_state: &'a GameState,
    drone: &'a Drone,
) -> Lines<'a> {
    let mut string = Lines::new();

    let DroneOrder::Routine{routine, line} = drone.order else {
        return string
    };

    let routine = if drone.is_cancer() {
        game_state.cancer_routines.get(&routine).unwrap()
    } else {
        game_state.get_routine(routine).unwrap()
    };

    // for (index, order) in routine.orders.iter().enumerate() {
    //     if let Some(label) = routine.get_line_label(&index) {
    //         string.add_color(format!("{}:", label), Color::Yellow);
    //         string.next_line();
    //     }

    //     if index == line {
    //         string.add(Span::raw(">"))
    //     } else {
    //         string.add(Span::raw(" "))
    //     }

    //     string.add_raw(format!("{}: ", index));
    //     string.add_all(order.get_span());
    //     string.next_line();
    // }

    string
}

// fn draw_sidebar(
//     frame: &mut Frame,
//     area: Rect,
//     game_state: &GameState,
//     camera: &Camera,
//     ui: &mut UiState,
// ) {
//     // let (title, string) = match ui.view_panel {
//     //     ViewCommand::Default => ("Data".into(), get_stats(game_state, camera)),
//     //     ViewCommand::Routine(id) => {
//     //         let routine = game_state.get_routine(id).ok().unwrap();
//     //         (format!("Routine {}", id), get_routine_string(routine))
//     //     }
//     //     ViewCommand::DroneOrder(id) => {
//     //         let drone = game_state.get_drone(id).ok().unwrap();
//     //         (format!("Drone {}", id), get_drone_order_string(game_state, drone))
//     //     }
//     //     ViewCommand::Help => ("Help".into(), game_state.get_help().unwrap()),
//     // };

//     //let width = area.width as usize;
//     //let height = area.height as i32;

//     //let lines: usize = string.split('\n').map(|s| s.chars().count() / width + 1).sum();
//     //let max_scroll = ((lines as i32) - height).max(0);

//     //string += format!("scroll:{}", ui.sidebar_scroll).as_str();
//     // Max sidebar scroll with line count
//     //ui.sidebar_scroll = ui.sidebar_scroll.min(max_scroll as u16);

//     let color = if matches!(ui.side, SelectedSide::Right) {
//         Color::White
//     } else {
//         Color::Green
//     };

//     frame.render_widget(
//         Paragraph::new(string.into_text())
//         .wrap(Wrap { trim: false })
//         .scroll((ui.sidebar_scroll, 0))
//         .block(
//             Block::default()
//                 .title(title)
//                 .fg(color)
//                 .borders(Borders::ALL)
//         ),
//         area,
//     );
// }

fn draw_message(
    frame: &mut Frame,
    area: Rect,
    ui: &mut UiState,
) {
    if ui.message_index < ui.message.len() {
        ui.message_index += 1;
    }
    
    let message = Text::from(ui.message.get(ui.message_index));

    let color = if matches!(ui.side, SelectedSide::Right) {
        Color::White
    } else {
        Color::Green
    };
    
    frame.render_widget(
        Paragraph::new(message)
        .wrap(Wrap { trim: false })
        .white()
        .block(
            Block::default()
                .fg(color)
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
        command.insert(char_to_byte_idx(command.as_str(), ui_state.command_cursor), '|');
    //}

    let text=format!(
        "{}\n> {}",
        ui_state.command_output,
        command
    );
    
    let color = if matches!(ui_state.side, SelectedSide::Left) {
        Color::White
    } else {
        Color::Green
    };

    frame.render_widget(

        Paragraph::new(text)
            .block(
                Block::default()
                    .fg(color)
                    .title("Command")
                    .borders(
                        Borders::ALL
                    )
            ),

        area,
    );
}