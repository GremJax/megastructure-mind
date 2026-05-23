use crate::{command::Order, gamestate::GameState, routine::RoutineInstance, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;

pub const FLAG_PAUSED: Flag = 0b0000_0001;

pub struct Drone {
    pub id: DroneId,
    pub pos: Position,
    pub flags: Flag,
    pub order: Option<Order>,
}

impl Drone {

    pub fn tick(&mut self) {
        match self.order.clone() {
            Some(Order::Move(pos)) => {
                if self.pos.x > pos.x {
                    self.pos.x -= 1;
                } else if self.pos.x < pos.x {
                    self.pos.x += 1;
                }
                if self.pos.y > pos.y {
                    self.pos.y -= 1;
                } else if self.pos.y < pos.y {
                    self.pos.y += 1;
                }
                if self.pos == pos {
                    self.order = None
                }
            }
            None => {}
            _ => todo!()
        }
    }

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