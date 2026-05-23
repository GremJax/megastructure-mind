use crate::{gamestate::GameState, routine::RoutineInstance, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;

pub const FLAG_PAUSED: Flag = 0b0000_0001;

pub struct Drone {
    pub id: DroneId,
    pub pos: Position,
    pub flags: Flag,
}

impl Drone {

    pub fn check_flag(&self, flag:Flag) -> bool {
        (self.flags & flag) != 0
    }
    pub fn set_flag(&mut self, flag:Flag) {
        self.flags |= flag
    }
    pub fn clr_flag(&mut self, flag:Flag) {
        self.flags &= !flag
    }

}

pub struct DroneGroup {
    pub name: String,
    pub id: DroneGroupId,
    pub drone_ids: Vec<DroneId>,
    pub routine: RoutineInstance,
}