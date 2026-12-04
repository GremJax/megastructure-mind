use std::fmt::{self, write};

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::{error::Error, gamestate::{GameState, Routines, Tick}, item::{DroneUpgrade, ItemStack, ResolvedItem}, lang::{instruction::Instruction, routine::{RoutineId, RoutineLine}, variable::VarMemory}, world::Position};

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum DroneId {
    Drn(u32),
    Cancer(u32),
}
impl Default for DroneId {
    fn default() -> Self {
        DroneId::Drn(0)
    }
}
impl fmt::Display for DroneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DroneId::Drn(id) => write!(f, "{id}"),
            DroneId::Cancer(id) => write!(f, "X{id}"),
        }
    }
}
impl DroneId {
    pub fn num(&self) -> i32 {
        match self {
            DroneId::Drn(id)| DroneId::Cancer(id) => *id as i32
        }
    }
}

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

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum DroneOrder {
    Routine{routine: RoutineId, line: RoutineLine},
    Order(Instruction),
    #[default] None
}
impl DroneOrder {
    pub fn routine(&self) -> Option<usize> {
        match self {
            DroneOrder::Routine{routine, ..} => Some(*routine),
            _ => None
        }
    }
}
impl std::fmt::Display for DroneOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DroneOrder::Routine { routine, line } => write!(f, "rtn {routine} line {line}"),
            DroneOrder::Order(inst) => write!(f, "{inst}"),
            DroneOrder::None => write!(f, "none"),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Drone {
    pub id: DroneId,
    pub pos: Position, 
    pub origin: Option<Position>,
    pub wait_end: Option<Tick>,
    pub direction: Direction,

    pub flags: Flag,
    pub order: DroneOrder,
    pub variables: VarMemory,

    pub battery: u32,
    pub health: u32,

    pub held_item: Option<ItemStack>,
    pub casting_signal: Option<SignalId>,

    pub upgrades: Vec<DroneUpgrade>,
}

pub const MAX_BATTERY: u32 = 1000;
pub const MAX_HEALTH: u32 = 100;
pub const MAX_MEM: u32 = 256;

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
            self.battery = self.battery.saturating_sub(1);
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
    pub fn is_paused(&self) -> bool {
        self.check_flag(FLAG_PAUSED)
    }

    pub fn has_item(&self, item:&ResolvedItem) -> bool {
        let Some(held_item) = &self.held_item else {
            return false
        };

        match (&item.id, item.count) {
            (None, None) => true,
            (Some(item), None) => held_item.id == *item,
            (None, Some(count)) => held_item.count >= count,
            (Some(item), Some(count)) => held_item.id == *item && held_item.count >= count,
        }
    }

    pub fn routine(&self) -> Result<usize, Error> {
        self.order.routine().ok_or(Error::NoRoutine(self.id))
    }

    pub fn get_symbol(&self) -> char {
        match (self.direction, self.is_cancer()) {
            (Direction::North, false) => 'U',   //Uᑌ
            (Direction::East, false) => '⊂',    //⊂ᑕ
            (Direction::South, false) => '∩',   //∩ᑎ
            (Direction::West, false) => '⊃',    //⊃ᑐ

            (Direction::North, true) => 'V',    //Vᐯ
            (Direction::East, true) => '<',     //<ᐸ
            (Direction::South, true) => 'ᐱ',    //ᐱ
            (Direction::West, true) => '>',     //>ᐳ
        }
    }

    pub fn upgrade(&mut self, upgrade: DroneUpgrade) {
        self.upgrades.push(upgrade);
    }

    pub fn max_health(&self) -> u32 {
        let mut max = MAX_HEALTH;
        for upgrade in &self.upgrades {
            match upgrade {
                DroneUpgrade::MoreHealth(val) => max += val,
                _ => {}
            }
        }
        max
    }
    pub fn max_battery(&self) -> u32 {
        let mut max = MAX_BATTERY;
        for upgrade in &self.upgrades {
            match upgrade {
                DroneUpgrade::MoreBattery(val) => max += val,
                _ => {}
            }
        }
        max
    }
    pub fn max_mem(&self) -> u32 {
        let mut max = MAX_MEM;
        for upgrade in &self.upgrades {
            match upgrade {
                DroneUpgrade::MoreMem(val) => max += val,
                _ => {}
            }
        }
        max
    }
}

impl GameState<'_> {
    pub fn damage_drone(&mut self, id: DroneId, damage: u32) -> Result<(), Error> {
        let drone = self.get_drone_mut(id)?;

        // Kill drone
        if drone.health <= damage {
            let drone = drone.clone();
            if let Some(held) = &drone.held_item {
                self.put_item_on_ground(&drone.pos, held);
            }
            self.put_item_on_ground(&drone.pos, &ItemStack{ id: "junk".into(), count: 5, ..Default::default() });

            self.drones.remove(&id);
            self.update_pos_to_drones();

            return Ok(())
        }

        drone.health -= damage;
        drone.battery = drone.battery.saturating_sub(damage * 10);
        Ok(())
    }


}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DroneGroup {
    pub name: String,
    pub id: DroneGroupId,
    pub drone_ids: Vec<DroneId>,
}

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum SignalId {
    Signal(u32),
    Drone(DroneId),
    #[default] Cancer, 
    None,
}
impl std::fmt::Display for SignalId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use SignalId::*;
        match self {
            Signal(signal) => write!(f,"{}",signal),
            Drone(id) => write!(f,"ID: {}", id),
            Cancer => write!(f, "CANCER"),
            None => write!(f, "No signal"),
        }
    }
}
impl From<u32> for SignalId {
    fn from(value: u32) -> Self {
        SignalId::Signal(value)
    }
}