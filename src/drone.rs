use rand::RngExt;

use crate::{command::{ItemProvider, Order, ResolvedItem}, gamestate::{GameState, Routines}, item::ItemStack, power::Power, routine::RoutineInstance, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;

pub const FLAG_PAUSED: Flag = 0b0000_0001;

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum DroneAction {
    Charge,
    Use(ItemProvider),
    PickUp(ItemProvider), 
    Drop(ItemProvider),
}

#[derive(Debug, Clone)]
pub enum DroneOrderIndex {
    RoutineIdx(usize),
    Depth(usize),
}

#[derive(Debug, Clone)]
pub struct Drone {
    pub id: DroneId,
    pub pos: Position,
    pub flags: Flag,
    pub order: Option<Order>,
    pub routine_depth: Vec<DroneOrderIndex>,
    pub battery: Power,
    pub held_item: Option<ItemStack>,
}

pub const MAX_BATTERY: Power = 1000;

impl Drone {

    pub fn new(id:DroneId, pos:Position) -> Self {
        Drone{
            id, pos,
            flags: 0,
            order: None,
            routine_depth: Vec::new(),
            battery: MAX_BATTERY,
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

    pub fn get_routine_depth(&self) -> usize {
        let mut depth = 0;

        use DroneOrderIndex::*;
        for index in &self.routine_depth {
            match index {
                Depth(amount) => depth += amount,
                RoutineIdx(_) => depth += 1,
            }
        }
        depth
    }

    pub fn add_depth(&mut self) {
        use DroneOrderIndex::*;

        if let Some(Depth(depth)) = self.routine_depth.last_mut() {
            *depth += 1;
        } else {
            self.routine_depth.push(Depth(1));
        }
    }

    pub fn decrease_depth(&mut self) {
        use DroneOrderIndex::*;

        match self.routine_depth.last_mut() {
            Some(RoutineIdx(_)) => {
                self.routine_depth.pop();
            }
            Some(Depth(depth)) => {
                *depth -= 1;
                if *depth <= 0 {
                    self.routine_depth.pop();
                }
            }
            _ => {}
        }
    }

    pub fn get_routine_idx(&self, depth: usize) -> &usize {
        let mut depth = depth;

        use DroneOrderIndex::*;
        for index in &self.routine_depth {
            match index {
                Depth(amount) => depth -= amount,
                RoutineIdx(idx) => {
                    depth -= 1;
                    if depth <= 0 {
                        return idx;
                    }
                }
            }
        }
        panic!("WASNT A ROUTINE IDX AT DEPTH {}: \n {:?}", depth, self.routine_depth)
    }

    pub fn inc_routine_idx(&mut self) {
        let Some(DroneOrderIndex::RoutineIdx(idx)) = self.routine_depth.last_mut() else {
            panic!("LAST DEPTH WASNT ROUTINE: {:?}", self.routine_depth)
        };
        *idx += 1;
    }

    pub fn has_item(&self, item:&ResolvedItem) -> bool {
        let Some(held_item) = self.held_item else {
            return false
        };

        match (item.id, item.count) {
            (None, None) => true,
            (Some(item), None) => held_item.id == item,
            (None, Some(count)) => held_item.count >= count,
            (Some(item), Some(count)) => held_item.id == item && held_item.count >= count,
        }
    }
}

pub struct DroneGroup {
    pub name: String,
    pub id: DroneGroupId,
    pub drone_ids: Vec<DroneId>,
    pub routine: RoutineInstance,
}