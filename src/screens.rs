use ratatui::style::Style;

use crate::{display::*, drone::DroneId, gamestate::GameState, item::ItemId, lang::{expression::{Expr, PositionExpr}, lexer::{STYLE_ITEM, STYLE_WORLD}, routine::RoutineId}, terminal::Camera, world::Tile};

macro_rules! span {
    ($content:expr) => {
        span!($content, Style::new())
    };
    ($content:expr, $style:expr) => {
        ScreenComponent::Static(StaticSpan::new($content, $style))
    };
    (select $content:expr, $ustyle:expr, $sstyle:expr, $sfn:expr) => {
        ScreenComponent::Selectable(SelectableSpan::new($content, $ustyle, $sstyle, Box::new($sfn)))
    }
}

pub fn data_back() -> ScreenComponent {
    span!(
        select format!("Back"), 
        Style::new(), Style::new().black().on_white(),
        move |_,_,sb| sb.set_screen_builder(Box::new(data()))
    )
}

pub fn routine(id: RoutineId) -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    move |_,_,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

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
    |_,_,_| {
        let mut lines = Vec::new();

        lines.push(vec![data_back()]);

        Screen { title: format!("Globals"), lines }
    }
}

pub fn data() -> impl Fn(&SidebarState, &GameState, &Camera) -> Screen {
    |sb, gs, cam| { 
        let mut lines = Vec::new();

        // Coordinate data
        lines.push(vec![ span!(format!("Cursor: ({}, {})", cam.cursor.x, cam.cursor.y)) ]);
        
        let chunk_pos = crate::world::world_to_chunk(&cam.cursor);
        lines.push(vec![ span!(format!("Chunk: ({}, {})", chunk_pos.x, chunk_pos.y)) ]);
        
        let tile = gs.get_tile_type(&cam.cursor);
        lines.push(vec![ span!(format!("Tile: {tile}")) ]);

        lines.push(vec![]);

        // Items
        if gs.world.is_tile_known(&cam.cursor) && *gs.world.get_tile(&cam.cursor) == Tile::Ground {
            if let Some(items) = gs.world.chunks.items.get(&cam.cursor) {
                lines.push(vec![ span!(format!("Items:"), STYLE_ITEM) ]);

                for stack in &items.items {
                    let Ok(item) = gs.registry.get_item(&stack.id) else { continue };

                    let indent = format!("- ");
                    let name = format!("{}", item.name);
                    let entry = format!(": {}", stack.count);
                    let item_id = stack.id;

                    let selectable = span!(select name, STYLE_ITEM, STYLE_ITEM.reversed(), move |_,_,sb| sb.set_screen_builder(Box::new(self::item(item_id))));

                    lines.push(vec![ span!(indent, STYLE_ITEM), selectable, span!(entry, STYLE_ITEM) ]);
                }

                lines.push(vec![]);
            }
        }

        // Drones
        if gs.world.is_tile_known(&cam.cursor) && let Some(drones) = gs.pos_to_drone.get(&cam.cursor) {
            lines.push(vec![ span!(format!("Drones:"), STYLE_WORLD) ]);

            let mut drones: Vec<&DroneId> = drones.iter().collect();
            drones.sort();

            for id in drones {
                let drone = gs.get_drone(*id).unwrap();
                let drone_id = *id;

                let indent = format!("- ");
                let name = format!("Drone {}", id);
                let entry = format!(": {:?}", drone.order);

                let selectable = span!(select name, STYLE_WORLD, STYLE_WORLD.reversed(), move |_,gs,sb| {
                    gs.cursor_target = Expr::Position(PositionExpr::Target(Box::new(Expr::Drone(Box::new(Expr::Number(drone_id as i32))))));
                    sb.set_screen_builder(Box::new(self::drone(drone_id)))
                });

                lines.push(vec![ span!(indent, STYLE_WORLD), selectable, span!(entry, STYLE_WORLD) ]);
            }

            lines.push(vec![]);
        }

        // Links
        lines.push(vec![ 
            span!(select format!("Globals"), Style::new().yellow(), Style::new().white().on_yellow(), |_, _, sb| {
                sb.set_screen_builder(Box::new(globals()));
            })
        ]);

        lines.push(vec![ 
            span!(select format!("DoNothing"), Style::new().red(), Style::new().white().on_red(), |_, _, _| {
                
            })
        ]);

        Screen { title: format!("Data"), lines }
    }
}