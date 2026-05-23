use std::collections::HashMap;
use std::fmt;

use crate::{command::{Expression, Order, RuntimeError}, drone::{Drone, DroneGroupId, DroneId}, gamestate::GameState, world::{Path, Position}};

pub type RoutineId = u32;
pub type RoutineVariable = u32;

#[derive(Debug)]
pub struct Routine {
    pub id: RoutineId,
    pub name: String,
    pub orders: Vec<Order>,
}

impl Drone {
    
    fn execute_routine(&mut self, gamestate:&mut GameState, routine_inst: &RoutineInstance) -> Result<(), RuntimeError> {
        let routine = gamestate.get_routine(routine_inst.id)?;


        Ok(())
    }

}

#[derive(Debug, Clone)]
pub struct RoutineInstance {
    pub id: RoutineId,
    pub inputs: HashMap<RoutineVariable,Expression>,
}