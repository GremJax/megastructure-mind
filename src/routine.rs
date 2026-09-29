use std::cmp::max;
use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display};

use ratatui::style::{Color, Style};
use ratatui::text::Span;
use serde::{Deserialize, Serialize};

use crate::command::{Condition, ContextError, DirectionProvider, DroneProvider, EvaluateContext, Expression, ItemProvider, JumpDestProvider, OrderProvider, PositionProvider, RuntimeError, SignalProvider, StringProvider};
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

    Define(StringProvider, Box<Expression>),
    Set(StringProvider, Box<Expression>),
    
    PushDef(StringProvider, Box<Expression>),
    PushSet(StringProvider, Box<Expression>),
    Pop(StringProvider),

    Send(SignalProvider),
    Broadcast(SignalProvider),

    Move(PositionProvider),
    Turn(DirectionProvider),
    Act(DroneAction),
    //Join(GroupProvider),

    Throw(StringProvider),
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

fn primitive_span<T: Display>(prim: T) -> Span<'static> {
    Span::styled(format!("{}", prim), STYLE_PRIMITIVE)
}

trait Passthrough<T : Sized> : Sized {
    fn append(&mut self, other: &mut Self);
    
    fn appended(mut self, mut other: Self) -> Self {
        self.append(&mut other);
        self
    }
}
impl<T> Passthrough<T> for Vec<T> {
    fn append(&mut self, other: &mut Self) {
        self.append(other)
    }
}

pub const STYLE_JUMP: Style = Style::new().green();
pub const STYLE_VAR: Style = Style::new().yellow();
pub const STYLE_SETVAR: Style = Style::new().yellow();
pub const STYLE_PRIMITIVE: Style = Style::new().blue();
pub const STYLE_SIGNAL: Style = Style::new().cyan();
pub const STYLE_ITEM: Style = Style::new().magenta();
pub const STYLE_ERROR: Style = Style::new().red();
pub const STYLE_INTERACTION: Style = Style::new().white();

impl Order {
    pub fn get_span(&self) -> Vec<Span<'_>> {
        match self {
            Order::NoOp => vec![Span::raw("NoOp")],
            Order::Halt => vec![Span::raw("Halt")],
            Order::Wait(ticks, _) => vec![
                Span::raw("Wait "),
                primitive_span(ticks),
                Span::raw(" ticks")
            ],
            Order::Jump(to) => vec![
                Span::styled("Jump to ", STYLE_JUMP)
            ].appended(
                to.get_span()
            ),
            Order::If(cond, to) => vec![
                Span::styled("If (", STYLE_JUMP),
            ].appended(
                cond.get_span()
            ).appended(vec![
                Span::styled(") jump to ", STYLE_JUMP),
            ]).appended(
                to.get_span()
            ),
            Order::Define(var, expr) => vec![
                Span::styled("Define ", STYLE_SETVAR),
            ].appended(
                var.get_span()
            ).appended(vec![
                Span::styled(" to ", STYLE_SETVAR),
            ]).appended(
                expr.get_span()
            ),
            Order::Set(var, expr) => vec![
                Span::styled("Set ", STYLE_SETVAR),
            ].appended(
                var.get_span()
            ).appended(vec![
                Span::styled(" to ", STYLE_SETVAR),
            ]).appended(
                expr.get_span()
            ),
            Order::PushDef(var, expr) => vec![
                Span::styled("Pushdef ", STYLE_SETVAR),
            ].appended(
                expr.get_span()    
            ).appended(vec![
                Span::styled(" to ", STYLE_SETVAR),
            ]).appended(
                var.get_span()
            ),
            Order::PushSet(var, expr) => vec![
                Span::styled("Push ", STYLE_SETVAR),
            ].appended(
                expr.get_span()    
            ).appended(vec![
                Span::styled(" to ", STYLE_SETVAR), 
            ]).appended(
                var.get_span()
            ),
            Order::Pop(var) => vec![
                Span::styled("Pop ", STYLE_SETVAR),
            ].appended(
                var.get_span()
            ),
            Order::Send(signal) => vec![
                Span::styled("Send ", STYLE_SIGNAL),
            ].appended(
                signal.get_span()
            ),
            Order::Broadcast(signal) => vec![
                Span::styled("Broadcast ", STYLE_SIGNAL),
            ].appended(
                signal.get_span()
            ),
            Order::Move(pos) => vec![
                Span::styled("Move ", STYLE_INTERACTION),
            ].appended(
                pos.get_span()
            ),
            Order::Turn(dir) => vec![
                Span::styled("Turn ", STYLE_INTERACTION),
            ].appended(
                dir.get_span()
            ),
            Order::Act(DroneAction::PickUp(item)) => vec![
                Span::styled("Pick up ", STYLE_INTERACTION),
            ].appended(
                item.get_span()
            ),
            Order::Act(DroneAction::Drop(item)) => vec![
                Span::styled("Drop ", STYLE_INTERACTION),
            ].appended(
                item.get_span()
            ),
            Order::Act(DroneAction::Use(item)) => vec![
                Span::styled("Use ", STYLE_INTERACTION),
            ].appended(
                item.get_span()
            ),
            Order::Act(DroneAction::Charge) => vec![
                Span::styled("Charge", STYLE_INTERACTION),
            ],
            Order::Throw(msg) => vec![Span::styled(format!("Throw {}", msg), STYLE_ERROR)],
        }
    }
}
impl Expression {
    fn get_span(&self) -> Vec<Span<'_>> {
        match self {
            Expression::Any => vec![Span::raw("any")],
            Expression::None => vec![Span::raw("none")],
            Expression::Order(order) => order.get_span(),
            Expression::Dest(dest) => dest.get_span(),
            Expression::Position(pos) => pos.get_span(),
            Expression::Signal(sig) => sig.get_span(),
            Expression::Direction(dir) => dir.get_span(),
            Expression::Number(num) => vec![primitive_span(num)],
            Expression::Item(item) => item.get_span(),
            Expression::String(str) => vec![primitive_span(str)],
            Expression::Bool(bool) => vec![primitive_span(bool)],
            Expression::Drone(drone) => drone.get_span(),
            Expression::DroneGroup(_) => todo!(),
            Expression::Condition(cond) => cond.get_span(),
            Expression::Variable(var) => vec![Span::styled(format!("{}", var), STYLE_VAR)],
            Expression::Array(expressions) => todo!(),
        }
    }
}
impl JumpDestProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        match self { 
            JumpDestProvider::Dest(dest) => vec![Span::styled(format!("{}", dest), STYLE_JUMP)],
            JumpDestProvider::DestOf(drone) => vec![Span::styled("destof ", STYLE_PRIMITIVE)].appended(drone.get_span()),
            JumpDestProvider::Label(label) => vec![Span::styled(format!("label {}", label), STYLE_VAR)],
            JumpDestProvider::Variable(var) => vec![Span::styled(format!("{}", var), STYLE_VAR)],
        }
    }
}
impl Condition {
    fn get_span(&self) -> Vec<Span<'_>> {
        match self {
            Condition::Recieve(signal) => vec![Span::styled("recieve ", STYLE_SIGNAL)].appended(signal.get_span()),
            Condition::Variable(var) => vec![Span::styled(format!("{}", var), STYLE_VAR)],
            other => vec![primitive_span(other)]
        }
    }
}
impl SignalProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        match self {
            SignalProvider::Signal(signal_id) => vec![Span::styled(format!("signal {}", signal_id), STYLE_SIGNAL)],
            SignalProvider::Drone(drone) => vec![Span::styled(format!("id signal for {}", drone), STYLE_SIGNAL)],
            SignalProvider::Cancer => vec![Span::styled("cancer", STYLE_SIGNAL)],
            SignalProvider::None => vec![Span::styled("none", STYLE_SIGNAL)],
            SignalProvider::Variable(var) => vec![Span::styled(format!("{}", var), STYLE_VAR)],
        }
    }
}
impl PositionProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        vec![Span::styled(format!("{}", self), STYLE_INTERACTION)]
    }
}
impl DirectionProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        vec![Span::styled(format!("{}", self), STYLE_INTERACTION)]
    }
}
impl StringProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        vec![Span::styled(format!("{}", self), STYLE_VAR)]
    }
}
impl OrderProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        match self {
            OrderProvider::Order(order) => order.get_span(),
            OrderProvider::OrderOf(drone) => vec![
                Span::raw("order of ")
            ].appended(
                drone.get_span()
            ),
            OrderProvider::Variable(var) => vec![
                Span::styled(format!("{}", var), STYLE_VAR)
            ]
        }
    }
}
impl DroneProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        vec![Span::styled(format!("{}", self), STYLE_INTERACTION)]
    }
}
impl ItemProvider {
    fn get_span(&self) -> Vec<Span<'_>> {
        vec![Span::styled(format!("{}", self), STYLE_ITEM)]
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
                let variable = self.evaluate_string(variable, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(&variable, *expr.clone());
                OrderStatus::Completed
            }
            Set(variable, expr) => {
                let expr = self.evaluate_expr(expr, context)?;
                let variable = self.evaluate_string(variable, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(&variable, expr);
                OrderStatus::Completed
            }
            PushDef(variable, expr) => {
                let variable = self.evaluate_string(variable, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.push(&variable, *expr.clone())?;
                OrderStatus::Completed
            }
            PushSet(variable, expr) => {
                let expr = self.evaluate_expr(expr, context)?;
                let variable = self.evaluate_string(variable, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.push(&variable, expr)?;
                OrderStatus::Completed
            }
            Pop(variable) => {
                let variable = self.evaluate_string(variable, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.pop(&variable);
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

            Throw(error) => {
                let error = self.evaluate_string(error, context)?;
                return Err(RuntimeError::Throw(error))
            }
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