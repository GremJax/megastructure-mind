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
    pub battery: i32,
    pub held_item: Option<ItemStack>,
}

impl Drone {

    pub fn new(id:DroneId, pos:Position) -> Self {
        Drone{
            id, pos,
            flags: 0,
            order: None,
            routine_depth: Vec::new(),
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
        panic!("WASNT A ROUTINE IDX AT DEPTH {}", depth)
    }

    pub fn inc_routine_idx(&mut self) {
        let Some(DroneOrderIndex::RoutineIdx(idx)) = self.routine_depth.last_mut() else {
            panic!("AAAAAA THE LAST WASNT A ROUTINE")
        };
        *idx += 1;
    }
/*
    pub fn get_next_order(&self, game_state: &GameState) -> Option<Order> {
        if self.routine_depth.is_empty() {
            return None
        }

        let mut current = Order::NoOp;
        for index in &self.routine_depth {
            let next = match &current {
                Order::Do(routine) => {
                    let routine = game_state.get_routine(routine.id).unwrap();
                    routine.orders.get(*index).unwrap().clone()
                }
                Order::Loop(sub) | Order::If(_, sub) | 
                Order::While(_, sub) => {
                    *sub.clone()
                }
                other => other.clone()
            };
            current = next;
        }

        Some(current)
    } */

}

pub struct DroneGroup {
    pub name: String,
    pub id: DroneGroupId,
    pub drone_ids: Vec<DroneId>,
    pub routine: RoutineInstance,
}