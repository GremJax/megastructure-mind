use ratatui::{style::Style, text::Span};

use crate::{display::{self, *}, drone::{Drone, DroneId}, gamestate::GameState, item::ItemId, lang::{expression::{Expr, PositionExpr}, lexer::{self, STYLE_COMMAND, STYLE_ERROR, STYLE_ITEM, STYLE_JUMP, STYLE_OPERATOR, STYLE_PRIMITIVE, STYLE_VAR, STYLE_WORLD}, parser, routine::{Routine, RoutineId}}, terminal::Camera, world::Tile};

macro_rules! span {
    ($content:expr) => {
        span!($content, Style::new())
    };
    ($content:expr, $style:expr) => {
        ScreenComponent::Static(StaticSpan::new($content, $style))
    };
    (select $content:expr, $style:expr, $sfn:expr) => {
        ScreenComponent::Selectable(SelectableSpan::new($content, $style.underlined(), $style.reversed(), Box::new($sfn)))
    }
}

macro_rules! set_screen {
    ($builder:expr) => {
        move |_,_,sb| sb.set_screen_builder(Box::new($builder))
    }
}

pub fn data_back() -> ScreenComponent {
    span!(
        select format!("Back"), 
        Style::new(),
        set_screen!(data())
    )
}

pub fn spans_to_components<'a>(spans: Vec<Span<'a>>) -> Vec<ScreenComponent> {
    spans.into_iter().map(|s| s.into()).collect()
}

pub fn routine_edit(id: RoutineId) -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    move |_,gs,_| {
        let mut lines = Vec::new();
        let id = id;

        lines.push(vec![span!(select format!{"Confirm"}, STYLE_COMMAND, move |_,gs,sb| {
            gs.confirm_editing_routine().unwrap();
            sb.set_screen_builder(Box::new(routine(id)));
        })]);
        lines.push(vec![span!(select format!{"Cancel"}, STYLE_ERROR, move |_,gs,sb| {
            gs.finish_editing_routine();
            sb.set_screen_builder(Box::new(routine(id)));
        })]);
        lines.push(vec![]);

        let mut errors = Vec::new();

        let mut i = 0usize;
        for line_idx in 0..gs.edit_routine_lines.lines().len() {
            let line = gs.edit_routine_lines.lines()[line_idx].clone();
            let cursor = gs.edit_routine_lines.cursor().0 == line_idx;

            // Error
            let parsed = match parser::parse_routine_line(line.clone()) {
                Ok(p) => p,
                Err(e) => {
                    let mut span = vec![Span::styled(line.clone(), STYLE_ERROR)];
                
                    if cursor {
                        display::insert_cursor(&mut span, gs.edit_routine_lines.cursor().1);
                    }

                    span.insert(0, Span::styled(format!("{i} "), STYLE_ERROR));
                    errors.push((i, e));
                    i += 1;

                    lines.push(spans_to_components(span));
                    continue
                }
            };
            let mut line = lexer::line(line.clone(), lexer::TokenSpace::Routine);
            if cursor {
                display::insert_cursor(&mut line, gs.edit_routine_lines.cursor().1);
            }
            let mut line = spans_to_components(line);

            // Insert line numbers
            match parsed {
                parser::ParsedRoutineLine::Inst(_) => {
                    line.insert(0, span!(format!("{i} ")));
                    i += 1;
                }
                parser::ParsedRoutineLine::Empty => {
                    line.insert(0, span!(format!("  ")));
                }
                _ => {}
            }

            lines.push(line);
        }

        lines.push(vec![]);
        if errors.is_empty() {
            lines.push(vec![span!(format!("No errors."), STYLE_ERROR)]);
        } else {
            lines.push(vec![span!(format!("ERRORS:"), STYLE_ERROR)]);
            for (i, error) in errors {
                lines.push(vec![span!(format!("{i}: {error:?}"), STYLE_ERROR)]);
            }
        }

        Screen { title: format!("Edit routine {id}"), lines }
    }
}

pub fn routine(id: RoutineId) -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    move |_,gs,_| {
        let mut lines = Vec::new();
        let id = id;

        lines.push(vec![data_back()]);
        lines.push(vec![span!(select format!{"Edit"}, STYLE_COMMAND, move |_,gs,sb| {
            gs.start_editing_routine(id).unwrap();
            sb.set_screen_builder(Box::new(routine_edit(id)));
        })]);
        lines.push(vec![]);

        let routine = gs.get_routine(id).unwrap();
        let plaintext = &routine.plaintext;

        if plaintext.is_empty() {
            lines.push(vec![span!(format!("--"))]);
        }

        let mut errors = Vec::new();

        let mut i = 0usize;
        for line in plaintext {
            
            // Error
            let parsed = match parser::parse_routine_line(line.clone()) {
                Ok(p) => p,
                Err(e) => {
                    lines.push(vec![span!(format!("{i}"), STYLE_ERROR), span!(format!("  {line}"), STYLE_ERROR)]);
                    errors.push((i, e));
                    i += 1;
                    continue
                }
            };
            let line = lexer::line(line.clone(), lexer::TokenSpace::Routine);
            let mut line: Vec<ScreenComponent> = line.into_iter().map(|s| s.into()).collect();

            // Insert line numbers
            match parsed {
                parser::ParsedRoutineLine::Inst(_) => {
                    line.insert(0, span!(format!("{i} ")));
                    i += 1;
                }
                parser::ParsedRoutineLine::Empty => {
                    line.insert(0, span!(format!("  ")))
                }
                _ => {}
            }

            lines.push(line);
        }

        lines.push(vec![]);
        if errors.is_empty() {
            lines.push(vec![span!(format!("No errors."), STYLE_ERROR)]);
        } else {
            lines.push(vec![span!(format!("ERRORS:"), STYLE_ERROR)]);
            for (i, error) in errors {
                lines.push(vec![span!(format!("{i}: {error:?}"), STYLE_ERROR)]);
            }
        }

        Screen { title: format!("Routine {id}"), lines }
    }
}

pub fn drone(id: DroneId) -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    move |_,_,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        Screen { title: format!("Drone {id}"), lines }
    }
}

pub fn item(id: ItemId) -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    move |_,gs,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        let item = gs.registry.get_item(&id).unwrap();

        Screen { title: format!("Item '{}'", item.name), lines }
    }
}

pub fn globals() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |_,gs,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        for stack in &gs.globals.stacks {
            
            let name = &stack.name;
            let value = stack.get().unwrap();

            let indent = format!("- ");
            let colon = format!(": ");

            //let editable_name = span!(edit name, STYLE_VAR, STYLE_VAR.reversed(), );
            //let value_editable = span!(edit value, STYLE_COMMAND, STYLE_COMMAND.reversed(), );

            lines.push(vec![ 
                span!(indent, STYLE_VAR), 
                span!(format!("{name}"), STYLE_VAR), 
                span!(colon, STYLE_VAR), 
                span!(format!("{value}"), STYLE_PRIMITIVE) 
            ]);
        }

        Screen { title: format!("Globals"), lines }
    }
}

pub fn routines() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |_,gs,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        let mut routines: Vec<&Routine> = gs.routines.values().collect();
        routines.sort_by(|d1, d2| d1.id.cmp(&d2.id));

        for routine in routines {
            let id = routine.id;

            let indent = format!("- ");
            let name = format!("Routine {id}");
            let entry = format!(": Idk what to put here");

            let selectable = span!(select name, STYLE_JUMP, set_screen!(self::routine(id)));

            lines.push(vec![ span!(indent, STYLE_JUMP), selectable, span!(entry, STYLE_JUMP) ]);
        }

        Screen { title: format!("Routines"), lines }
    }
}

pub fn drones() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |_,gs,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        let mut drones: Vec<&Drone> = gs.drones.values().collect();
        drones.sort_by(|d1, d2| d1.id.cmp(&d2.id));

        for drone in drones {
            let id = drone.id;
            let pos = &drone.pos;
            let order = &drone.order;

            let indent = format!("- ");
            let name = format!("Drone {id}");
            let entry = format!(": {}, Order: '{}'", pos, order);

            let selectable = span!(select name, STYLE_WORLD, set_screen!(self::drone(id)));

            lines.push(vec![ span!(indent, STYLE_WORLD), selectable, span!(entry, STYLE_WORLD) ]);
        }

        Screen { title: format!("Drones"), lines }
    }
}

pub fn data() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |sb, gs, cam| { 
        let mut lines = Vec::new();

        // Coordinate data
        lines.push(vec![ span!(format!("Pos: ({}, {})", cam.cursor.x, cam.cursor.y)) ]);
        
        let chunk_pos = crate::world::world_to_chunk(&cam.cursor);
        lines.push(vec![ span!(format!("Chunk: ({}, {})", chunk_pos.x, chunk_pos.y)) ]);
        
        let tile = gs.get_tile_type(&cam.cursor);
        lines.push(vec![ span!(format!("Tile: {tile}")) ]);

        lines.push(vec![ span!(format!("Cursor: {}", gs.cursor_target)) ]);
        lines.push(vec![ span!(format!("Cam: {}", gs.camera_target)) ]);

        lines.push(vec![]);

        // Items
        if gs.world.is_tile_known(&cam.cursor) && *gs.world.get_tile(&cam.cursor) == Tile::Ground {
            if let Some(items) = gs.world.chunks.items.get(&cam.cursor) {
                lines.push(vec![ span!(format!("Items"), STYLE_ITEM) ]);

                for stack in &items.items {
                    let Ok(item) = gs.registry.get_item(&stack.id) else { continue };

                    let indent = format!("- ");
                    let name = format!("{}", item.name);
                    let entry = format!(": {}", stack.count);
                    let item_id = stack.id;

                    let selectable = span!(select name, STYLE_ITEM, set_screen!(self::item(item_id)));

                    lines.push(vec![ span!(indent, STYLE_ITEM), selectable, span!(entry, STYLE_ITEM) ]);
                }

                lines.push(vec![]);
            }
        }

        // Drones
        lines.push(vec![ span!(select format!("Drones"), STYLE_WORLD, set_screen!(drones())) ]);

        if gs.world.is_tile_known(&cam.cursor) && let Some(drones) = gs.pos_to_drone.get(&cam.cursor) {
            let mut drones: Vec<&DroneId> = drones.iter().collect();
            drones.sort();

            for id in drones {
                let drone = gs.get_drone(*id).unwrap();
                let drone_id = *id;

                let indent = format!("- ");
                let name = format!("Drone {}", id);
                let entry = format!(": {}", drone.order);

                let selectable = span!(select name, STYLE_WORLD, move |_,gs,sb| {
                    gs.cursor_target = Expr::Position(PositionExpr::Target(Box::new(Expr::Drone(Box::new(Expr::Number(drone_id as i32))))));
                    sb.set_screen_builder(Box::new(self::drone(drone_id)))
                });

                lines.push(vec![ span!(indent, STYLE_WORLD), selectable, span!(entry, STYLE_WORLD) ]);
            }
        }
        lines.push(vec![]);

        // Links
        lines.push(vec![ 
            span!(select format!("Globals"), STYLE_VAR, set_screen!(globals()))
        ]);
        lines.push(vec![]);

        lines.push(vec![ 
            span!(select format!("Routines"), STYLE_JUMP, set_screen!(routines()))
        ]);
        lines.push(vec![]);

        lines.push(vec![ 
            span!(select format!("DoNothing"), Style::new().red(), |_, _, _| {
                
            })
        ]);

        Screen { title: format!("Data"), lines }
    }
}