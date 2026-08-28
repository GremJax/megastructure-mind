use std::cmp::max;
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display};

use serde::{Deserialize, Serialize};

use crate::building::BuildingKind;
use crate::command::{Condition, ContextError, DirectionProvider, EvaluateContext, Expression, JumpDestProvider, OrderProvider, PositionProvider, RuntimeError, SignalProvider};
use crate::drone::{DRONE_STACK_SIZE, DroneAction, DroneId, DroneOrder};
use crate::gamestate::{GameState, Tick};
use crate::item::{ItemStack, ItemUseContext};
use crate::{pos, world};
use crate::world::{Tile, Position};

pub type RoutineId = u32;
pub type RoutineVariable = String;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VariableDefinitions {
    pub variables: Vec<(RoutineVariable, Vec<Expression>)>,
}

impl VariableDefinitions {
    pub fn is_empty(&self) -> bool {
        self.variables.is_empty()
    }

    pub fn get(&self, var:&RoutineVariable) -> Result<&Vec<Expression>, ContextError> {
        self.get_optional(var).ok_or(ContextError::Variable(var.clone()))
    }
    
    pub fn get_optional(&self, var:&RoutineVariable) -> Option<&Vec<Expression>> {
        self.variables.iter()
            .find(|(name, _)| name == var)
            .map(|(_, stack)| stack)
    }
    
    pub fn get_mut(&mut self, var:&RoutineVariable) -> Option<&mut Vec<Expression>> {
        self.variables.iter_mut()
            .find(|(name, _)| name == var)
            .map(|(_, stack)| stack)
    }

    pub fn set(&mut self, var:&RoutineVariable, expr:Expression) {
        let Some(stack) = self.get_mut(var) else {
            self.variables.push((var.clone(), vec![expr]));
            return
        };

        stack.pop();
        stack.push(expr);
    }

    pub fn pop(&mut self, var:&RoutineVariable) {
        let Some(stack) = self.get_mut(var) else {
            return
        };

        stack.pop();
    }

    pub fn push(&mut self, var:&RoutineVariable, expr:Expression) {
        let Some(stack) = self.get_mut(var) else {
            self.variables.push((var.clone(), vec![expr]));
            return
        };

        stack.push(expr);
    }

    pub fn depth(&mut self, var:&RoutineVariable) -> usize {
        self.get_optional(var).map_or(0, |stack| stack.iter().count())
    }
}

pub type RoutineLine = usize;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Routine {
    pub id: RoutineId,
    pub name: String,
    pub orders: Vec<Order>,

    //#[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<(RoutineLine, String)>,
}
impl Routine {
    pub fn get_label_dest(&self, label:&String) -> Result<JumpDest, RuntimeError> {
        let line = self.labels.iter()
            .find(|(_, lbl)| *lbl == *label)
            .map(|(line, _)| line.clone())
            .ok_or(RuntimeError::LabelNotFound(label.clone()))?;

        Ok(JumpDest{ routine: Some(self.id), line: Some(line) })
    }

    pub fn get_line_label(&self, line: &RoutineLine) -> Option<&String> {
        self.labels.iter()
            .find(|(l, _)| *l == *line)
            .map(|(_, label)| label)
    }

    pub fn remove_label(&mut self, label: String) {
        self.labels.retain(|(_, lbl)| *lbl != label);
    }

    pub fn insert_label(&mut self, label: String, line: Option<RoutineLine>) -> Result<(), RuntimeError> {
        if self.labels.iter()
            .find(|(_, lbl)| *lbl == label).is_some() {
                return Err(RuntimeError::AlreadyExistsLabel(label))
        }

        let line = line.unwrap_or_else(|| self.orders.iter().count());
        self.labels.retain(|(l, _)| *l != line);
        self.labels.push((line, label));
        Ok(())
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct JumpDest {
    //#[serde(default, skip_serializing_if = "Option::is_none")]
    pub routine: Option<RoutineId>,
    //#[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<RoutineLine>,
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
    Jumped,
    Break,
    Return,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum Order {
    NoOp, Halt,
    Wait(Tick, Tick),

    Jump(JumpDestProvider),
    If(Condition, JumpDestProvider),

    Define(String, Box<Expression>),
    Set(String, Box<Expression>),
    
    PushDef(String, Box<Expression>),
    PushSet(String, Box<Expression>),
    Pop(String),

    Send(SignalProvider),
    Broadcast(SignalProvider),

    Move(PositionProvider),
    Turn(DirectionProvider),
    Act(DroneAction),
    //Join(GroupProvider),

    Throw(String),
}
impl fmt::Display for Order {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Order::*;
        match self {
            NoOp => write!(f, "NoOp"),
            Wait(ticks, _) => write!(f, "Wait {} ticks", ticks),
            Halt => write!(f, "Halt"),

            Jump(dest) => write!(f, "Jump to {}", dest),
            If(cond, dest) => write!(f, "If {}: jump to {}", cond, dest),

            Act(DroneAction::PickUp(item)) => write!(f, "Pickup {}", item),
            Act(DroneAction::Drop(item)) => write!(f, "Drop {}", item),
            Act(DroneAction::Use(item)) => write!(f, "Use {}", item),
            Act(DroneAction::Charge) => write!(f, "Charge"),
            Move(pos) => write!(f, "Move to {}", pos),
            Turn(dir) => write!(f, "Turn {}", dir),

            Send(signal) => write!(f, "Send {}", signal),
            Broadcast(signal) => write!(f, "Broadcast {}", signal),

            Throw(error) => write!(f, "Throw {}", error),

            Define(var, expr) => write!(f, "Define {} as {}", var, expr),
            Set(var, expr) => write!(f, "Set {} to {}", var, expr),

            PushDef(var, expr) => write!(f, "Push {} redefining {}", expr, var),
            PushSet(var, expr) => write!(f, "Push {} to {}", expr, var),
            Pop(var) => write!(f, "Pop {}", var),
        }
    }
}

impl GameState {
    pub fn execute_order(&mut self, order: &Order, context: &EvaluateContext) -> Result<OrderStatus, RuntimeError> {
        let id = context.drone()?;
        //let camera = context.camera()?;
        let drone = self.get_drone(id)?.clone();

        if drone.battery <= 0 {
            return Err(RuntimeError::BatteryLow)
        }
        
        use Order::*;
        let res = match order {
            Halt => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.order = DroneOrder::None;
                OrderStatus::Completed
            }
            NoOp => OrderStatus::Completed,

            Define(variable, expr) => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(variable, *expr.clone());
                OrderStatus::Completed
            }
            Set(variable, expr) => {
                let expr = self.evaluate_expr(expr, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(variable, expr);
                OrderStatus::Completed
            }
            PushDef(variable, expr) => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.push(variable, *expr.clone())?;
                OrderStatus::Completed
            }
            PushSet(variable, expr) => {
                let expr = self.evaluate_expr(expr, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.push(variable, expr)?;
                OrderStatus::Completed
            }
            Pop(variable) => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.pop(variable);
                OrderStatus::Completed
            }

            Jump(dest) => {
                let dest = self.evaluate_jump_dest(dest, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.jump(dest)?;
                OrderStatus::Jumped
            }
            If(cond, dest) => {
                let cond = self.evaluate_condition(cond, context)?;

                if cond {
                    let dest = self.evaluate_jump_dest(dest, context)?;
                    let drone = self.get_drone_mut(context.drone()?)?;
                    drone.jump(dest)?;
                    OrderStatus::Jumped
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
            Broadcast(signal) => {
                let signal = self.evaluate_signal(signal, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.casting_signal = signal;
                OrderStatus::Completed
            },

            Move(pos) => {
                let target = match pos {
                    PositionProvider::Coord(pos) => {
                        let drone = self.get_drone_mut(id)?;
                        drone.target_pos = None;
                        
                        pos.clone()
                    }
                    PositionProvider::Variable(_) | PositionProvider::Cursor
                    | PositionProvider::Target(_) => {
                        let drone = self.get_drone_mut(id)?;
                        drone.target_pos = None;

                        self.evaluate_pos(pos, context)?
                    }
                    PositionProvider::DirVec(_) | PositionProvider::Vec(_) => {
                        match drone.target_pos {
                            Some(pos) => pos,
                            None => {
                                let pos = self.evaluate_pos(pos, context)?;
                                
                                let drone = self.get_drone_mut(id)?;
                                drone.target_pos = Some(pos.clone());
                                pos
                            }
                        }
                    }
                };

                // Move x
                let res_x = if target.x > drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x + 1, drone.pos.y)))
                } else if target.x < drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x - 1, drone.pos.y)))
                } else { None };

                // Move y
                let drone_pos = self.get_drone(id)?.pos.clone();
                let res_y = if target.y > drone_pos.y {
                    Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y + 1)))
                } else if target.y < drone.pos.y {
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
                if target == drone_pos {
                    let drone = self.get_drone_mut(id)?;
                    drone.target_pos = None;

                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Turn(dir) => {
                let dir = self.evaluate_direction(&dir, context)?;
                let drone = self.get_drone_mut(id)?;
                drone.direction = dir;
                OrderStatus::Completed
            }

            Wait(_, end) => {
                if *end < self.tick {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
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

                // Add to item override
                self.world.set_changed(&drone.pos);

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
                        let Some(inv) = self.world.chunks.items.get_mut(&drone.pos) else {
                            return Ok(OrderStatus::Completed)
                        };
                        inv
                    }
                    _ => return Ok(OrderStatus::Completed)
                };
                if inventory.items.is_empty() {
                    return Ok(OrderStatus::Completed)
                }

                let mut to_pickup = match (item.id, drone.held_item) {
                    (None, None) => {
                        inventory.items.first().unwrap().clone()
                    }
                    (Some(id), None) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            item.clone()
                        } else { return Ok(OrderStatus::Completed) }
                    }
                    (None, Some(held)) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == held.id) {
                            item.clone()
                        } else { return Ok(OrderStatus::Completed) }
                    }
                    (Some(id), Some(held)) => {
                        if id != held.id {
                            return Ok(OrderStatus::Completed)
                        }
                        
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            item.clone()
                        } else { return Ok(OrderStatus::Completed) }
                    }
                };

                // Limit count
                if let Some(count) = item.count {
                    to_pickup = ItemStack{count:to_pickup.count.max(count), ..to_pickup};
                }

                // Remove from inventory
                inventory.remove(&to_pickup);

                // Add to item override
                self.world.set_changed(&drone.pos);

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

                if let Some(event) = item.event_use {
                    let context = ItemUseContext {
                        item_stack: to_use.clone(),
                        drone_id: drone.id,
                        position: drone.pos,
                    };

                    event(self, &context)?;
                }
                
                OrderStatus::Completed
            },

            Throw(error) => return Err(RuntimeError::Throw(error.clone())),
        };
        Ok(res)
    }
}

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum SignalId {
    Signal(u32),
    Drone(DroneId),
    #[default] Cancer, 
    None,
}
impl Display for SignalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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