use std::collections::HashMap;
use std::fmt;

use crate::{drone::{Drone, DroneGroupId, DroneId}, gamestate::GameState, world::{Path, Position}};

pub type RoutineId = u32;
pub type RoutineVariable = u32;

pub enum RoutineError {
    NoSuchRoutine(RoutineId),
    InvalidPosition(Position),
    InvalidPath(Path),
    NameNotFound(String),
}

impl fmt::Display for RoutineError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use RoutineError::*;
        match self {
            NoSuchRoutine(id) => write!(f, "NO SUCH ROUTINE: {}", *id),
            InvalidPosition(position) => write!(f, "INVALID POSITION: ({},{})", position.x, position.y),
            InvalidPath(path) => write!(f, "INVALID PATH: {}", todo!()),
            NameNotFound(name) => write!(f, "NAME NOT FOUND: {}", name),
        }
    }
}

pub struct RoutineCondition {

}

pub enum RoutineInput {
    Routine(RoutineInstance),
    Position(Position),
    Value(i32),
    Bool(bool),
    Drone(DroneId),
    DroneGroup(DroneGroupId),
    Empty,
    Condition(RoutineCondition),
    Variable(RoutineVariable),
}

pub enum RoutineKind {
    NoOp,
    Wait,
    WaitFor,
    Move,
    Goto,
    Switch,
    Scan,
}

pub struct Routine {
    pub id: RoutineId,
    pub name: String,
    pub kind: RoutineKind,
}

impl Drone {
    
    fn execute_routine(&mut self, gamestate:&mut GameState, routine_inst: &RoutineInstance) -> Result<(), RoutineError> {
        let routine = gamestate.get_routine(routine_inst.id)?;


        Ok(())
    }

}

pub struct RoutineInstance {
    pub id: RoutineId,
    pub inputs: HashMap<RoutineVariable,RoutineInput>,
}