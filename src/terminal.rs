use std::{io, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use crossterm::{event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, execute, terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode}};
use ratatui::{Frame, Terminal, layout::{Constraint, Direction, Layout, Rect}, prelude::CrosstermBackend, style::{Color, Style, Stylize}, text::{Line, Span, Text}, widgets::{Block, Borders, Paragraph, Wrap}
};

use crate::{audio, drone::{Drone, DroneOrder, SignalId}, event::MessageLines, gamestate::{ErrorAlert, GameState}, item, lang::{command, expression::{EvalContext, Expect, Expr, PositionExpr}, lexer, parser, routine::{self, Routine}}, pos, display::{self, EditTextSingle, Lines, Screen, SidebarState}, world::{self, Position, Tile, World}};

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

    pub last_command: String,
    pub command_output: String,
    pub command: EditTextSingle,
    
    pub sidebar: SidebarState,

    pub world_area: Rect, 

    pub message: MessageLines,
    pub message_index: usize,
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

        // Build screen
        let screen = ui_state.sidebar.build_screen(game_state, &camera);

        // input handling
        handle_input(
            &mut camera,
            &mut ui_state,
            game_state,
            &mut should_quit,
            &screen,
        )?;

        // draw world
        terminal.draw(|frame| {
            render(frame, &game_state, &camera, &mut ui_state, &screen);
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

fn edit_routine_keys(key: KeyCode, shift: bool, ctrl: bool, ui: &mut UiState, game_state: &mut GameState, screen: &Screen) {
    match key {
        KeyCode::Left if ctrl => {
            ui.sidebar.move_cursor(false, screen)
        }
        KeyCode::Right if ctrl => {
            ui.sidebar.move_cursor(true, screen)
        }
        KeyCode::Up if ctrl => {
            ui.sidebar.move_cursor(false, screen)
        }
        KeyCode::Down if ctrl => {
            ui.sidebar.move_cursor(true, screen)
        }
        KeyCode::Enter if ctrl => {
            ui.sidebar.select(game_state, screen)
        }

        KeyCode::Left => {
            game_state.edit_routine_lines.move_cursor_x(true);
        }
        KeyCode::Right => {
            game_state.edit_routine_lines.move_cursor_x(false);
        }
        KeyCode::Up => {
            game_state.edit_routine_lines.move_cursor_y(true);
        }
        KeyCode::Down => {
            game_state.edit_routine_lines.move_cursor_y(false);
        }

        KeyCode::Backspace | KeyCode::Char('w') if ctrl => {
            game_state.edit_routine_lines.delete_word(true);
        }
        KeyCode::Backspace => {
            game_state.edit_routine_lines.delete(true);
        }

        KeyCode::Delete => {
            game_state.edit_routine_lines.delete(false);
        }

        KeyCode::Enter => {
            game_state.edit_routine_lines.new_line();
        }

        KeyCode::Char(c) => {
            game_state.edit_routine_lines.insert_char(c);
        }

        _ => {}
    }
}

fn right_side_keys(key: KeyCode, shift: bool, ctrl: bool, camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState, screen: &Screen) {
    if game_state.editing_routine.is_some() {
        edit_routine_keys(key, shift, ctrl, ui, game_state, screen);
        return
    }
    match key {
        KeyCode::Left => {
            ui.sidebar.move_cursor(false, screen)
        }
        KeyCode::Right => {
            ui.sidebar.move_cursor(true, screen)
        }
        KeyCode::Up => {
            ui.sidebar.move_cursor(false, screen)
        }
        KeyCode::Down => {
            ui.sidebar.move_cursor(true, screen)
        }

        KeyCode::Enter => {
            ui.sidebar.select(game_state, screen)
        }

        _ => {}
    }
}

fn left_side_keys(key: KeyCode, shift: bool, ctrl: bool, camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState) {
    let speed = 1;
    match key {
        KeyCode::Left if ctrl => {
            ui.command.move_cursor(true)
        }
        KeyCode::Right if ctrl => {
            ui.command.move_cursor(false)
        }
        KeyCode::Up if ctrl => {
            ui.command.snap_cursor(true)
        }
        KeyCode::Down if ctrl => {
            ui.command.snap_cursor(false)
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
            ui.command.delete_word(true)
        }
        KeyCode::Backspace => {
            ui.command.delete(true)
        }

        KeyCode::Delete => {
            ui.command.delete(false)
        }

        KeyCode::Enter => {
            let command = ui.command.content.content.clone();

            process_command(
                command.clone(),
                game_state,
                ui,
                camera
            );

            ui.last_command = command;
            ui.command.clear();
        }

        KeyCode::Char(c) => {
            ui.command.insert_char(c);
        }

        _ => {}
    }
}

fn handle_input(camera: &mut Camera, ui: &mut UiState, game_state:&mut GameState, should_quit:&mut bool, screen: &Screen) -> std::io::Result<()> {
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
                            SelectedSide::Right => right_side_keys(other, shift, ctrl, camera, ui, game_state, screen)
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
    let result = command::execute_command(command, game_state, ui_state, camera);
    ui_state.command_output = result;
}

fn render(
    frame: &mut Frame,
    game_state: &GameState,
    camera: &Camera,
    ui_state: &mut UiState,
    screen: &Screen,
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
        ui_state,
        camera,
        screen,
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
    let mut lines = Lines::new();

    lines.add_raw(&ui_state.command_output);
    lines.next_line();
    
    let command = ui_state.command.content.content.clone();
    let mut command = lexer::line(command, lexer::TokenSpace::Command);
    display::insert_cursor(&mut command, ui_state.command.cursor);

    lines.add_line(command);
    
    let color = if matches!(ui_state.side, SelectedSide::Left) {
        Color::White
    } else {
        Color::Green
    };

    frame.render_widget(

        Paragraph::new(lines.into_text())
            .block(
                Block::default()
                    .fg(color)
                    .title("Command")
                    .borders(Borders::ALL)
            ),

        area,
    );
}

fn draw_sidebar(
    frame: &mut Frame,
    area: Rect,
    game_state: &GameState,
    ui: &UiState,
    camera: &Camera,
    screen: &Screen,
) {
    let title = screen.title.clone();

    let color = if matches!(ui.side, SelectedSide::Right) {
        Color::White
    } else {
        Color::Green
    };

    let lines = screen.to_lines(ui.sidebar.cursor);

    frame.render_widget(
        Paragraph::new(lines.into_text())
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(title)
                .fg(color)
                .borders(Borders::ALL)
        ),
        area,
    );
}