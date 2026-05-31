use std::collections::HashMap;
use std::fmt;

use crate::{command::{Expression, Order, RuntimeError}, drone::{Drone, DroneGroupId, DroneId}, gamestate::GameState, world::{Path, Position}};

pub type RoutineId = u32;
pub type RoutineVariable = String;

#[derive(Debug, Clone)]
pub struct Routine {
    pub id: RoutineId,
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct RoutineInstance {
    pub id: RoutineId,
    pub inputs: Vec<Expression>,
}

pub type SignalId = u32;