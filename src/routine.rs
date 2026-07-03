use std::cmp::max;
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display};

use crate::building::BuildingKind;
use crate::command::{Condition, ContextError, EvaluateContext, Expression, JumpDestProvider, OrderProvider, PositionProvider, RuntimeError, SignalProvider};
use crate::drone::DroneAction;
use crate::gamestate::{GameState, Tick};
use crate::item::{ItemStack, ItemUseContext};
use crate::pos;
use crate::world::{Tile, Position};

pub type RoutineId = u32;
pub type RoutineVariable = String;

#[derive(Debug, Clone, Default)]
pub struct VariableDefinitions {
    pub variables: Vec<(RoutineVariable, Expression)>,
}

impl VariableDefinitions {
    pub fn get(&self, var:&RoutineVariable) -> Result<&Expression, ContextError> {
        self.variables.iter()
            .find(|(name, _)| name == var)
            .ok_or(ContextError::Variable(var.clone()))
            .map(|(_,expr)|expr)
    }

    pub fn set(&mut self, var:&RoutineVariable, expr:Expression) {
        for idx in 0..self.variables.len() {
            if var == &self.variables.get(idx).unwrap().0 {
                self.variables.remove(idx);
                self.variables.insert(idx, (var.clone(), expr));
                return
            }
        }
        self.variables.push((var.clone(), expr))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Routine {
    pub id: RoutineId,
    pub name: String,
    pub orders: Vec<Order>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct JumpDest {
    pub routine: Option<RoutineId>,
    pub line: Option<usize>,
}
impl fmt::Display for JumpDest {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut output = "".to_string();

        if let Some(routine) = self.routine {
            output += format!("Routine {}", routine).as_str();
        }
        if let Some(line) = self.line {
            if !output.is_empty() {
                output += ", ";
            }
            output += format!("Line {}", line).as_str();
        }

        write!(f, "{}", output)
    }
}

#[derive(Debug, Clone)]
pub enum OrderStatus {
    Working,
    Completed,
    Break,
    Return,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Order {
    NoOp,
    Wait(Tick, Tick),
    Move(PositionProvider),
    Jump(JumpDestProvider),
    If(Condition, JumpDestProvider),
    Define(String, Box<Expression>),
    Send(SignalProvider),
    Act(DroneAction),
    Throw(String),
    Break, 
}
impl fmt::Display for Order {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Order::*;
        match self {
            NoOp => write!(f, "NoOp"),
            Wait(ticks, _) => write!(f, "Wait {} ticks", ticks),
            Move(pos) => write!(f, "Move to {}", pos),
            Break => write!(f, "Break loop"),
            If(cond, order) => write!(f, "{} if {}", order, cond),
            Act(DroneAction::Charge) => write!(f, "Charge"),
            Jump(dest) => write!(f, "Jump to {}", dest),
            Send(signal) => write!(f, "Send Signal {}", signal),
            Throw(error) => write!(f, "Throw {}", error),
            Act(DroneAction::PickUp(item)) => write!(f, "Pickup {}", item),
            Act(DroneAction::Drop(item)) => write!(f, "Drop {}", item),
            Act(DroneAction::Use(item)) => write!(f, "Use {}", item),
            Define(var, expr) => write!(f, "Defined {} as {}", var, expr),
        }
    }
}

impl GameState {
    pub fn execute_order(&mut self, order: &Order, context: &EvaluateContext) -> Result<OrderStatus, RuntimeError> {
        let id = context.drone()?;
        let camera = context.camera()?;
        let drone = self.get_drone(id)?.clone();

        if drone.battery <= 0 {
            return Err(RuntimeError::BatteryLow)
        }
        
        use Order::*;
        let res = match order {
            Break => OrderStatus::Break,
            NoOp => OrderStatus::Completed,
            Define(variable, expr) => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(variable, *expr.clone());
                OrderStatus::Completed
            }
            Jump(dest) => {
                let dest = self.evaluate_jump_dest(dest, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.jump(dest)?;
                OrderStatus::Working
            }
            Move(pos) => {
                // Move x
                let pos = self.evaluate_pos(&pos, context)?;
                let res_x = if pos.x > drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x + 1, drone.pos.y)))
                } else if pos.x < drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x - 1, drone.pos.y)))
                } else { None };

                // Move y
                let drone_pos = self.get_drone(id)?.pos.clone();
                let res_y = if pos.y > drone_pos.y {
                    Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y + 1)))
                } else if pos.y < drone.pos.y {
                    Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y - 1)))
                } else { None };

                // If both obstructed, cry out in pain
                match (res_x, res_y) {
                    (None, Some(Err(err))) | (Some(Err(err)), None) |
                    (Some(Err(err)), Some(Err(_))) => {
                        return Err(err)
                    }
                    _ => {}
                }

                let drone_pos = self.get_drone(id)?.pos.clone();
                if pos == drone_pos {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Wait(_, end) => {
                if *end < self.tick {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            },
            If(cond, dest) => {
                let cond = self.evaluate_condition(cond, context)?;

                if cond {
                    let dest = self.evaluate_jump_dest(dest, context)?;
                    let drone = self.get_drone_mut(context.drone()?)?;
                    drone.jump(dest)?;
                    OrderStatus::Working
                } else {
                    OrderStatus::Completed
                }
            },
            Send(signal) => {
                let Some(signal) = self.evaluate_signal(signal, context)? else {
                    return Ok(OrderStatus::Completed)
                };
                for tile in self.get_tiles_in_radius(&drone.pos, 3) {
                    self.send_signal(signal.clone(), &tile, 10);
                }
                OrderStatus::Completed
            },
            Act(DroneAction::Charge) => {
                let adjacent = vec![
                    drone.pos.clone(),
                    drone.pos.up(1),
                    drone.pos.down(1),
                    drone.pos.left(1),
                    drone.pos.right(1),
                ];
                let mut found = Vec::new();
                let mut count = 1;

                for pos in adjacent {
                    match self.pos_to_drone.get(&pos) {
                        None => continue,
                        Some(set) => {
                            for id in set {
                                if *id == drone.id { continue }
                                found.push(*id);
                                count += 1;
                            }
                        }
                    }
                }

                if count == 1 { 
                    return Ok(OrderStatus::Completed) 
                }

                let battery = drone.battery / count;
                let remainder = drone.battery % count;

                for id in found {
                    let drone = self.get_drone_mut(id)?;
                    drone.battery += battery
                }

                let self_drone = self.get_drone_mut(drone.id)?;
                self_drone.battery = battery + remainder;

                OrderStatus::Completed
            }
            Act(DroneAction::Drop(item)) => {
                let Some(held_item) = &drone.held_item else {
                    return Ok(OrderStatus::Completed)
                };
                
                let item = self.evaluate_item(&item, context)?;
                
                let to_drop = match (item.id, item.count) {
                    (None, None) => held_item,
                    (Some(id), None) => 
                        if held_item.id == id {
                            held_item
                        } else { return Ok(OrderStatus::Completed) }
                    (None, Some(count)) => &ItemStack{id:held_item.id, count:max(held_item.count, count), ..Default::default()},
                    (Some(id), Some(count)) => 
                        if held_item.id == id {
                            &ItemStack{id:held_item.id, count:max(held_item.count, count), ..Default::default()}
                        } else { return Ok(OrderStatus::Completed) }
                };

                // Add to world
                let tile = self.world.get_tile(&drone.pos).clone();
                match tile {
                    Tile::Building(id) => {
                        let building = self.get_building_mut(id)?;
                        match &mut building.kind {
                            // Add to building inventory
                            BuildingKind::Crafter{inventory, ..} => {
                                inventory.add(to_drop);
                            }
                            _ => return Err(RuntimeError::DestinationFull(drone.pos))
                        }
                    }
                    Tile::Ground => {
                        // Drop item on ground
                        self.put_item_on_ground(&drone.pos, &to_drop);
                    }
                    _ => return Err(RuntimeError::DestinationFull(drone.pos))
                }

                // Remove from drone
                let drone = self.get_drone_mut(id)?;
                if to_drop.count >= held_item.count {
                    drone.held_item = None
                } else {
                    drone.held_item.as_mut().unwrap().count -= to_drop.count
                }

                OrderStatus::Completed
            }
            Act(DroneAction::PickUp(item)) => {
                
                let item = self.evaluate_item(&item, context)?;

                // Get world inventory
                let tile = self.world.get_tile(&drone.pos).clone();
                let inventory = match tile {
                    Tile::Building(id) => {
                        let building = self.get_building_mut(id)?;
                        match &mut building.kind {
                            BuildingKind::Crafter{inventory, ..} => {
                                inventory
                            }
                            _ => return Ok(OrderStatus::Completed)
                        }
                    }
                    Tile::Ground => {
                        let Some(inv) = self.items.get_mut(&drone.pos) else {
                            return Ok(OrderStatus::Completed)
                        };
                        inv
                    }
                    _ => return Ok(OrderStatus::Completed)
                };
                if inventory.items.is_empty() {
                    return Ok(OrderStatus::Completed)
                }

                let to_pickup = match (item.id, item.count) {
                    (None, None) => inventory.items.first().unwrap().clone(),
                    (Some(id), None) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            item.clone()
                        } else { return Ok(OrderStatus::Completed) }
                    }
                    (None, Some(count)) => {
                        let item = inventory.items.first().unwrap();
                        ItemStack{id:item.id, count:max(item.count, count), ..Default::default()}
                    }
                    (Some(id), Some(count)) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            ItemStack{id:item.id, count:max(item.count, count), ..Default::default()}
                        } else { return Ok(OrderStatus::Completed) }
                    }
                };
                
                // Validate Hand
                if let (Some(held_item), Some(id)) = (drone.held_item, item.id) {
                    if held_item.id != id {
                        return Ok(OrderStatus::Completed)
                    }
                };

                // Remove from inventory
                inventory.remove(&to_pickup);

                // Add to drone
                let drone = self.get_drone_mut(id)?;
                match &mut drone.held_item {
                    None => drone.held_item = Some(to_pickup),
                    Some(inv) => inv.count += to_pickup.count,
                }

                OrderStatus::Completed
            }
            Act(DroneAction::Use(item)) => {
                let ordered_item = self.evaluate_item(item, context)?;
                let Some(held_item) = &drone.held_item else {
                    return Ok(OrderStatus::Completed)
                };

                let to_use = match (ordered_item.id, ordered_item.count) {
                    (None, None) => held_item,
                    (Some(id), None) => 
                        if held_item.id == id {
                            held_item
                        } else { return Ok(OrderStatus::Completed) }
                    (None, Some(count)) => &ItemStack{id:held_item.id, count:max(held_item.count, count), ..Default::default()},
                    (Some(id), Some(count)) => 
                        if held_item.id == id {
                            &ItemStack{id:held_item.id, count:max(held_item.count, count), ..Default::default()}
                        } else { return Ok(OrderStatus::Completed) }
                };
                
                let item = self.registry.get_item(&to_use.id)?;
                let context = ItemUseContext {
                    item_stack: to_use.clone(),
                    drone_id: drone.id,
                    position: drone.pos,
                };
                (item.event_use)(self, &context)?;

                OrderStatus::Completed
            },
            Throw(error) => return Err(RuntimeError::Throw(error.clone())),
        };
        Ok(res)
    }
}

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Hash)]
pub enum SignalId {
    Signal(u32),
    #[default] Cancer
}
impl Display for SignalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use SignalId::*;
        match self {
            Signal(signal) => write!(f,"{}",signal),
            Cancer => write!(f, "CANCER")
        }
    }
}
impl From<u32> for SignalId {
    fn from(value: u32) -> Self {
        SignalId::Signal(value)
    }
}