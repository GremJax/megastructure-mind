use crate::{command::Order, gamestate::{GameState, Routines}, routine::RoutineInstance, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;

pub const FLAG_PAUSED: Flag = 0b0000_0001;

pub enum OrderStatus {
    Working,
    Completed,
    Error,
    Break,
}

pub struct Drone {
    pub id: DroneId,
    pub pos: Position,
    pub flags: Flag,
    pub order: Option<Order>,
    pub routine_index: usize,
}

impl Drone {

    pub fn new(id:DroneId, pos:Position) -> Self {
        Drone{
            id, pos,
            flags: 0,
            order: None,
            routine_index: 0,
        }
    }

    pub fn tick(&mut self, routines: &Routines) {
        if self.check_flag(FLAG_PAUSED) { return }

        match self.order.clone() {
            Some(order) => {
                let result = self.execute_order(order, routines);
                match result {
                    OrderStatus::Completed => self.order = None,
                    OrderStatus::Error => self.set_flag(FLAG_PAUSED),
                    _ => {}
                }
            }
            None => {}
        }
    }

    pub fn try_move(&mut self, x_tiles:i32, y_tiles:i32) {
        self.pos = Position{x:self.pos.x + x_tiles, y:self.pos.y + y_tiles}
    }

    pub fn execute_order(&mut self, order: Order, routines: &Routines) -> OrderStatus {
        use Order::*;
        match order {
            Break => OrderStatus::Break,
            NoOp => OrderStatus::Completed,
            Move(pos) => {
                if pos.x > self.pos.x {
                    self.try_move(1, 0);
                } else if pos.x < self.pos.x {
                    self.try_move(-1, 0);
                }
                if pos.y > self.pos.y {
                    self.try_move(0, 1);
                } else if pos.y < self.pos.y {
                    self.try_move(0, -1);
                }
                if pos == self.pos {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Loop(order) => {
                match self.execute_order(*order, routines) {
                    OrderStatus::Error => OrderStatus::Error,
                    OrderStatus::Break => OrderStatus::Completed,
                    _ => OrderStatus::Working,
                }
            }
            Do(routine) => {
                let routine = routines.get(&routine.id).unwrap();
                let order = routine.orders.get(self.routine_index).unwrap();
                let status = self.execute_order(order.clone(), routines);

                match status {
                    OrderStatus::Completed => {
                        self.routine_index += 1;
                    }
                    OrderStatus::Error => {
                        return OrderStatus::Error
                    }
                    _ => {}
                }

                if routine.orders.len() <= self.routine_index {
                    self.routine_index = 0;
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            _ => todo!()// OrderStatus::Completed 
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