use serde::{Deserialize, Serialize};

use crate::{command::RuntimeError, gamestate::{GameState, Tick}, routine::OrderStatus, terminal::{Camera, UiState}, world::{self, ChunkPos}};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EventKind {
    ShowMessage(String),
    RevealMap(ChunkPos),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub kind: EventKind,
    pub start: Tick,
}

impl Event {
    pub fn execute(&self, game_state: &mut GameState, ui: &mut UiState, camera: &mut Camera) -> Result<OrderStatus, RuntimeError> {
        use EventKind::*;
        match &self.kind {
            ShowMessage(message) => {
                ui.message_index = 0;
                ui.message = message.clone();
                Ok(OrderStatus::Completed)
            },
            RevealMap(chunk_pos) => {
                let chunk = game_state.world.chunks.loaded.get(&chunk_pos).unwrap();
                let idx = (game_state.tick - self.start) as usize;
                
                if idx >= chunk.tiles.len() { 
                    game_state.world.known_chunks.insert(chunk_pos.clone(), world::KnownChunk::Full);
                    return Ok(OrderStatus::Completed) 
                }

                let relative = world::index_pos(idx);
                let pos = world::relative_to_world(&relative, &chunk_pos);
                game_state.world.know_tile(pos);

                Ok(OrderStatus::Working)
            }
        }
    }
}