use crate::{drone::{DroneGroupId, DroneId}, gamestate::RegistryError, item::{ItemAttribute, ItemId, ItemStack}, lang::{error::{ContextError, ParseError, RuntimeError}, routine::RoutineId, variable::VarMemory}, serialize::SaveError, world::Position};

#[derive(Debug)]
pub enum Error {
    Registry(RegistryError),
    Save(SaveError),
    Runtime(RuntimeError),
    Parse(ParseError),
    Lookup(LookupError),
    
    AlreadyExistsLabel(String),
    AlreadyExistsRoutine(RoutineId),

    BatteryLow,
    NoHeldItem(DroneId),
    NoRoutine(DroneId),
    StackOverflow(VarMemory),

    RoutineIndexOOB(usize),
    OOB(RoutineId, usize),
    NotEditingRoutine,

    InvalidPosition(Position),
    DestinationWall(Position),
    DestinationFull(Position),
    TileUnknown(Position),

    ItemIdMismatch(ItemId, ItemId),
    MissingAttribute(ItemStack, ItemAttribute),

    FileNotFound(String),
    UnexpectedConfig(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use Error::*;
        match self {
            Registry(e) => write!(f, "{e}"),
            Save(e) => write!(f, "{e}"),
            Runtime(e) => write!(f, "{e}"),
            Parse(e) => write!(f, "{e}"),
            Lookup(e) => write!(f, "{e}"),

            AlreadyExistsLabel(lbl) => write!(f, "Label '{lbl}' already exists"),
            AlreadyExistsRoutine(rtn) => write!(f, "Routine '{rtn}' already exists"),

            BatteryLow => write!(f, "Out of battery"),
            NoHeldItem(_) => write!(f, "No held item"),
            NoRoutine(_) => write!(f, "No routine set"),
            StackOverflow(mem) => write!(f, "Stack overflow: {}", mem.total_len()),

            RoutineIndexOOB(line) => write!(f, "Line '{line}' out of bounds"),
            OOB(rtn, line) => write!(f, "Line '{line}' out of bounds for routine '{rtn}'"),
            NotEditingRoutine => write!(f, "Not currently editing a routine"),

            InvalidPosition(pos) => write!(f, "Position '{pos}' invalid"),
            DestinationWall(pos) => write!(f, "Position '{pos}' is a wall"),
            DestinationFull(pos) => write!(f, "Position '{pos}' is full"),
            TileUnknown(pos) => write!(f, "Position '{pos}' is unknown"),

            ItemIdMismatch(got, expected) => write!(f, "Got item '{got}' where item '{expected}' was expected"),
            MissingAttribute(stack, attr) => write!(f, "Itemstack '{stack:?}' missing attribute '{attr:?}'"),

            FileNotFound(path) => write!(f, "File '{path}' not found"),
            UnexpectedConfig(str) => write!(f, "No config option for '{str}'"),
        }
    }
}

impl From<LookupError> for Error {
    fn from(e: LookupError) -> Self {
        Self::Lookup(e)
    }
}

impl From<SaveError> for Error {
    fn from(e: SaveError) -> Self {
        Self::Save(e)
    }
}

impl From<RegistryError> for Error {
    fn from(e: RegistryError) -> Self {
        Self::Registry(e)
    }
}

impl From<RuntimeError> for Error {
    fn from(e: RuntimeError) -> Self {
        Self::Runtime(e)
    }
}

impl From<ParseError> for Error {
    fn from(e: ParseError) -> Self {
        Self::Parse(e)
    }
}

#[derive(Debug)]
pub enum LookupError {
    NoSuchDrone(DroneId),
    NoSuchRoutine(RoutineId),
    NoSuchGroup(DroneGroupId),
    NoSuchLabel(String, RoutineId),
    NoSuchGlobal(String),
    NoSuchMacro(String),
}
impl std::fmt::Display for LookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use LookupError::*;
        match self {
            NoSuchDrone(id) => write!(f, "Drone '{id}' does not exist"),
            NoSuchRoutine(id) => write!(f, "Routine '{id}' does not exist"),
            NoSuchGroup(id) => write!(f, "Group '{id}' does not exist"),
            NoSuchLabel(label, rtn) => write!(f, "Label '{label}' does not exist in rtn {rtn}"),
            NoSuchGlobal(var) =>write!(f, "Global '{var}' does not exist"),
            NoSuchMacro(var) =>write!(f, "Command '{var}' does not exist"),
        }
    }
}