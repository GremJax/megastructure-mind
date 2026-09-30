use serde::{Deserialize, Serialize};

use crate::lang::instruction::Instruction;

pub type RoutineId = usize;
pub type RoutineLine = usize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    name: String,
    line: RoutineLine
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Routine {
    id: RoutineId,
    instructions: Vec<Instruction>,
    labels: Vec<Label>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JumpDest {
    Line(RoutineLine),
    Label(String),
    Routine(RoutineId, Option<RoutineLine>)
}