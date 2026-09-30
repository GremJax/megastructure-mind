use std::fmt;

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::{command::{Expression, ItemProvider, ResolvedItem, RuntimeError}, gamestate::{GameState, Routines}, item::ItemStack, routine::{JumpDest, Order, Routine, RoutineId, RoutineVariable, SignalId, VariableDefinitions}, world::Position};

pub type DroneId = u32;
pub type DroneGroupId = u32;

pub type Flag = u8;
pub const FLAG_PAUSED: Flag     = 0b0000_0001;
pub const FLAG_CANCER: Flag     = 0b0000_0010;

pub const DRONE_STACK_SIZE: usize = 32;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default, Serialize, Deserialize)]
pub enum Direction {
    #[default] 
    North,
    East,
    South,
    West
}
impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Direction::*;
        match self {
            North => write!{f,"North"},
            East => write!{f,"East"},
            South => write!{f,"South"},
            West => write!{f,"West"},
        }
    }
}
impl Direction {
    pub const fn turn(&self, rotation: &Rotation) -> Self {
        use Rotation::*;
        use Direction::*;
        
        match (rotation, self) {
            (Clockwise, North) => East, 
            (Clockwise, East) => South,
            (Clockwise, South) => West,
            (Clockwise, West) => North,

            (Widdershins, North) => West, 
            (Widdershins, East) => North,
            (Widdershins, South) => East,
            (Widdershins, West) => South,
        }
    }

    pub const fn forward(&self, origin: &Position, distance: i32) -> Position {
        use Direction::*;
        match self {
            North => origin.up(distance),
            East => origin.right(distance),
            South => origin.down(distance),
            West => origin.left(distance),
        }
    }

    pub const fn sideways(&self, origin: &Position, distance: i32) -> Position {
        use Direction::*;
        match self {
            North => origin.right(distance),
            East => origin.down(distance),
            South => origin.left(distance),
            West => origin.up(distance),
        }
    }

    pub const fn relative(&self, dir: &Direction) -> Self {
        use Direction::*;
        match dir {
            North => *self,
            South => self.reverse(),
            East => self.turn(&Rotation::Clockwise),
            West => self.turn(&Rotation::Widdershins),
        }
    }

    pub const fn reverse(&self) -> Self {
        use Direction::*;
        match self {
            North => South,
            South => North,
            East => West,
            West => East,
        }
    }

    pub const fn is_north(&self) -> bool {
        matches!(self, Direction::North)
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default] 
    Clockwise,
    Widdershins,
}
impl fmt::Display for Rotation {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Rotation::*;
        match self {
            Clockwise => write!{f,"Clockwise"},
            Widdershins => write!{f,"Widdershins"},
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum DroneAction {
    Charge,
    Use(ItemProvider),
    PickUp(ItemProvider), 
    Drop(ItemProvider),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum DroneOrder {
    Routine{routine: RoutineId, line: usize},
    Order(Order),
    #[default] None
}

impl Into<Option<(RoutineId, usize)>> for DroneOrder {
    fn into(self) -> Option<(RoutineId, usize)> {
        match self {
            DroneOrder::Routine{routine, line} => Some((routine, line)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Drone {
    pub id: DroneId,
    pub pos: Position, 
    pub target_pos: Option<Position>,
    pub direction: Direction,

    pub flags: Flag,
    pub order: DroneOrder,
    pub variables: VariableDefinitions,

    pub battery: u32,
    pub health: u8,

    pub held_item: Option<ItemStack>,
    pub casting_signal: Option<SignalId>,
}

pub const MAX_BATTERY: u32 = 1000;
pub const MAX_HEALTH: u8 = 100;

impl Drone {

    pub fn new(id:DroneId, pos:Position) -> Self {
        Drone{
            id, pos,
            battery: MAX_BATTERY,
            health: MAX_HEALTH,
            ..Default::default()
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

    pub fn is_cancer(&self) -> bool {
        self.check_flag(FLAG_CANCER)
    }

    pub fn jump(&mut self, dest:JumpDest) -> Result<(), RuntimeError> {
        let order = match (dest.routine, dest.line) {
            (Some(routine), Some(line)) => DroneOrder::Routine{routine, line},
            (Some(routine), None) => DroneOrder::Routine{routine, line:0},
            (None, Some(line)) => {
                let DroneOrder::Routine{routine, ..} = &self.order else {
                    return Err(RuntimeError::NoRoutine(self.id));
                };
                DroneOrder::Routine{routine:*routine, line}
            }
            (None, None) => DroneOrder::None
        };
        self.order = order;
        Ok(())
    }

    pub fn has_item(&self, item:&ResolvedItem) -> bool {
        let Some(held_item) = &self.held_item else {
            return false
        };

        match (item.id, item.count) {
            (None, None) => true,
            (Some(item), None) => held_item.id == item,
            (None, Some(count)) => held_item.count >= count,
            (Some(item), Some(count)) => held_item.id == item && held_item.count >= count,
        }
    }

    pub fn push(&mut self, var:&RoutineVariable, expr:Expression) -> Result<(), RuntimeError> {
        if let Some(stack) = self.variables.get_optional(var) {
            if stack.iter().count() >= DRONE_STACK_SIZE {
                return Err(RuntimeError::StackOverflow(var.clone()))
            }
        }

        self.variables.push(var, expr);
        Ok(())
    }

    pub fn get_symbol(&self) -> char {
        match self.direction {
            Direction::North => 'U',
            Direction::East => '⊂',
            Direction::South => '∩',
            Direction::West => '⊃',
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DroneGroup {
    pub name: String,
    pub id: DroneGroupId,
    pub drone_ids: Vec<DroneId>,
}