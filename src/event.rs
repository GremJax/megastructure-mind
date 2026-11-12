use ratatui::{style::{Color, Style}, text::{Line, Span}};
use serde::{Deserialize, Serialize};

use crate::{audio, error::Error, gamestate::{GameState, Tick}, lang::instruction::ExecStatus, terminal::{Camera, UiState}, world::{self, ChunkPos}};

#[derive(Debug, Clone, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct MessageSpan {
    pub text: String,
    #[serde(default = "Style::new")]
    pub style: Style,
}
impl MessageSpan {
    pub fn raw(text: String) -> Self {
        MessageSpan{text, style: Style::default()}
    }
    pub fn color(text: String, color: Color) -> Self {
        MessageSpan{text, style: Style::default().fg(color)}
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct MessageLines {
    pub lines: Vec<Vec<MessageSpan>>
}
impl MessageLines {
    pub fn len(&self) -> usize {
        self.lines
            .iter()
            .map(|line| line.iter().map(|span| span.text.len()).sum::<usize>())
            .sum::<usize>()
    }

    pub fn get(&self, mut to: usize) -> Vec<Line<'_>> {
        let mut lines = Vec::new();

        for line in &self.lines {
            let mut spans = Vec::new();
            
            for span in line {
                let len = span.text.len();
                let text: String = span.text.clone().drain(0..to.min(len)).collect();
                spans.push(Span::styled(text, span.style));
                
                if len >= to {
                    // Return when finished
                    let line = Line::from(spans);
                    lines.push(line);
                    return lines;
                }

                to -= len;
            }
            
            let line = Line::from(spans);
            lines.push(line);
        }

        lines
    }
}
impl From<&str> for MessageLines {
    fn from(value: &str) -> Self {
        MessageLines {
            lines: vec![vec![MessageSpan::raw(value.into())]]
        }
    }
}
impl From<Vec<Vec<MessageSpan>>> for MessageLines {
    fn from(lines: Vec<Vec<MessageSpan>>) -> Self {
        MessageLines {lines}
    }
}


#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum EventKind {
    ShowMessage(MessageLines),
    RevealMap(ChunkPos),
    PlayMusic(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub kind: EventKind,
    pub start: Tick,
}

const MAP_SCAN_SPEED: usize = 5;

impl Event {
    pub fn execute(&self, game_state: &mut GameState, ui: &mut UiState, camera: &mut Camera) -> Result<ExecStatus, Error> {
        use EventKind::*;
        match &self.kind {
            ShowMessage(message) => {
                ui.message_index = 0;
                ui.message = message.clone();
                Ok(ExecStatus::Done)
            },
            RevealMap(chunk_pos) => {
                let chunk = game_state.world.chunks.loaded.get(&chunk_pos).unwrap();
                let idx = (game_state.tick - self.start) as usize;
                
                if idx >= chunk.tiles.len()/MAP_SCAN_SPEED { 
                    game_state.world.known_chunks.insert(chunk_pos.clone(), world::KnownChunk::Full);
                    return Ok(ExecStatus::Done) 
                }

                for i in idx*MAP_SCAN_SPEED..(idx+1)*MAP_SCAN_SPEED {
                    let relative = world::index_pos(i);
                    let pos = world::relative_to_world(&relative, &chunk_pos);
                    game_state.world.know_tile(pos);
                }

                if idx % 5 == 0 {
                    audio::play_sfx("load1.wav");
                }

                Ok(ExecStatus::Working)
            }
            PlayMusic(song) => {
                audio::play_music(&song);
                Ok(ExecStatus::Done)
            }
        }
    }
}