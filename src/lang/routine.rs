use serde::{Deserialize, Serialize};

use crate::{error::{Error, LookupError}, lang::instruction::Instruction};

pub type RoutineId = usize;
pub type RoutineLine = usize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub line: RoutineLine
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Routine {
    pub id: RoutineId,
    pub instructions: Vec<Instruction>,
    pub labels: Vec<Label>,
}
impl Routine {
    pub fn inst(&self, line: RoutineLine) -> Result<&Instruction, Error> {
        if line > self.instructions.len() {
            return Err(Error::RoutineIndexOOB(line));
        }
        Ok(&self.instructions[line])
    }

    pub fn line_of(&self, label: String) -> Result<RoutineLine, LookupError> {
        self.labels.iter()
            .find(|l| l.name == label)
            .map(|l| l.line)
            .ok_or(LookupError::NoSuchLabel(label))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JumpDest {
    Line(RoutineLine),
    Label(String),
    Routine(RoutineId, Option<RoutineLine>)
}