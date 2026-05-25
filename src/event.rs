use crate::{gamestate::GameState, terminal::{Camera, UiState}};


#[derive(Clone, Debug)]
pub enum Event {
    ShowMessage(String),

}

impl Event {
    pub fn execute(self, game_state: &mut GameState, ui: &mut UiState, camera: &mut Camera) {
        use Event::*;
        match self {
            ShowMessage(message) => {
                ui.message_index = 0;
                ui.message = message;
            }
        }
    }
}