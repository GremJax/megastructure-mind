use rand::RngExt;

use crate::{command::Order, gamestate::{GameState, Routines}, item::ItemStack, routine::RoutineInstance, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;

pub const FLAG_PAUSED: Flag = 0b0000_0001;

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum DroneAction {
    Charge,
    Use,
    PickUp, Drop,

}

#[derive(Debug, Clone)]
pub struct Drone {
    pub id: DroneId,
    pub pos: Position,
    pub flags: Flag,
    pub order: Option<Order>,
    pub routine_index: usize,
    pub battery: i32,
    pub held_item: Option<ItemStack>,
}

impl Drone {

    pub fn new(id:DroneId, pos:Position) -> Self {
        Drone{
            id, pos,
            flags: 0,
            order: None,
            routine_index: 0,
            battery: 100,
            held_item: None,
        }
    }

    pub fn chance_decrease_battery(&mut self, chance:f64) -> bool {
        let mut rng = rand::rng();
        let result = rng.random_bool(chance);
        if result {
            self.battery -= 1;
        }
        result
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