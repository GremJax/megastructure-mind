use ratatui::style::Style;

use crate::{display::*, drone::DroneId, gamestate::GameState, lang::lexer::{STYLE_ITEM, STYLE_WORLD}, terminal::Camera, world::Tile};

macro_rules! span {
    ($content:expr) => {
        span!($content, Style::new())
    };
    ($content:expr, $style:expr) => {
        ScreenComponent::Static(StaticSpan::new($content, $style))
    };
    (select $content:expr, $ustyle:expr, $sstyle:expr, $sfn:expr) => {
        ScreenComponent::Selectable(SelectableSpan::new($content, $ustyle, $sstyle, $sfn))
    }
}

pub fn data_back() -> ScreenComponent {
    span!(
        select format!("Back"), 
        Style::new(), Style::new().black().on_white(),
        |_,_,sb| sb.set_screen_builder(data())
    )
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

                    let entry = format!("- {}: {}", item.name, stack.count);
                    lines.push(vec![ span!(entry, STYLE_ITEM) ]);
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

                let entry = format!("- {}: {}", id, drone.id);
                lines.push(vec![ span!(entry, STYLE_WORLD) ]);
            }

            lines.push(vec![]);
        }

        // Links
        lines.push(vec![ 
            span!(select format!("Globals"), Style::new().yellow(), Style::new().white().on_yellow(), |_, _, sb| {
                sb.set_screen_builder(globals());
            })
        ]);

        lines.push(vec![ 
            span!(select format!("DoNothing"), Style::new().red(), Style::new().white().on_red(), |_, _, _| {
                
            })
        ]);

        Screen { title: format!("Data"), lines }
    }
}