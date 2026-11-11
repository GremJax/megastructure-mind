use serde::{Deserialize, Serialize};

use crate::{error::{Error, LookupError}, lang::{error::ParseError, instruction::Instruction, parser}};

pub type RoutineId = usize;
pub type RoutineLine = usize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub name: String,
    pub line: RoutineLine
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Routine {
    pub id: RoutineId,
    pub instructions: Vec<Instruction>,
    pub labels: Vec<Label>,

    pub plaintext: Vec<String>,
    #[serde(skip)]
    pub parse_error: Option<ParseError>,
}
impl Default for Routine {
    fn default() -> Self {
        Routine {
            id: Default::default(),
            instructions: Default::default(),
            labels: Default::default(),
            plaintext: vec!["".into()],
            parse_error: Default::default(),
        }
    }
}

impl Routine {
    pub fn inst(&self, line: RoutineLine) -> Result<&Instruction, Error> {
        if let Some(err) = &self.parse_error {
            return Err(Error::Parse(err.clone()))
        }
        if line >= self.instructions.len() {
            return Err(Error::RoutineIndexOOB(line));
        }
        Ok(&self.instructions[line])
    }

    pub fn line_of(&self, label: String) -> Result<RoutineLine, LookupError> {
        self.labels.iter()
            .find(|l| l.name == label)
            .map(|l| l.line)
            .ok_or(LookupError::NoSuchLabel(label, self.id))
    }

    pub fn update_from_plaintext(&mut self) {
        self.instructions.clear();
        self.labels.clear();

        let mut i = 0usize;
        for line in &self.plaintext {
            let parsed = match parser::parse_routine_line(line.clone()) {
                Ok(p) => p,
                Err(err) => {
                    self.parse_error = Some(err);
                    continue
                }
            };
            match parsed {
                parser::ParsedRoutineLine::Empty => {},
                parser::ParsedRoutineLine::Label(name) => {
                    let label = Label { name, line: i };
                    self.labels.push(label);
                }
                parser::ParsedRoutineLine::Inst(inst) => {
                    self.instructions.push(inst);
                    i += 1;
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JumpDest {
    Line(RoutineLine, RoutineId),
    Label(String, RoutineId),
    Routine(RoutineId, Option<RoutineLine>)
}
impl std::fmt::Display for JumpDest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JumpDest::Line(line,_) => write!(f, "line {line}"),
            JumpDest::Label(label,_) => write!(f, "label {label}"),
            JumpDest::Routine(rtn, line) => write!(f, "rtn {rtn}"),
        }
    }
}