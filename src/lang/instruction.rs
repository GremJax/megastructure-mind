use serde::{Deserialize, Serialize};

use crate::{audio, drone::{Drone, DroneId, DroneOrder, SignalId}, error::Error, gamestate::{GameState, Tick}, item::{ItemStack, ItemUseContext, ResolvedItem}, lang::{error::RuntimeError, expression::{EvalContext, Expect, Expr, PositionExpr}, routine::{JumpDest, RoutineId, RoutineLine}, variable::{self, Variable}}, pos, world::{Position, Tile}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instruction {
    NoOp, Halt,
    Throw{err: Expr},
    Alert{msg: Expr, snd: Expr},

    Jump{dest: Expr},
    If{cond: Expr},
    Wait{ticks: Expr},

    Do{inst: Expr},
    Macro{var: Variable, args:Vec<Expr>},

    Set{var: Expr, value: Expr},
    Push{var: Expr, value: Expr},
    Pop{var: Expr},
    Free{var: Expr},

    Send{signal: Expr},
    Broadcast{signal: Expr},

    PickUp{item: Expr},
    Drop{item: Expr},
    Use{item: Expr},
    Charge,

    Turn{dir: Expr},
    Move{pos: Expr},
    Step{pos: Expr},
}
impl std::fmt::Display for Instruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Instruction::*;
        match self {
            NoOp => write!(f, "noop"),
            Halt => write!(f, "halt"),
            Throw { err } => write!(f, "throw {err}"),
            Alert { msg, snd } => write!(f, "alert {msg} {snd}"),
            Jump { dest } => write!(f, "jump {dest}"),
            Wait { ticks } => write!(f, "wait {ticks}"),
            If { cond } => write!(f, "if {cond}"),
            Do { inst } => write!(f, "do {inst}"),
            Set { var, value } => write!(f, "set {var}: {value}"),
            Push { var, value } => write!(f, "push {var}: {value}"),
            Pop { var } => write!(f, "pop {var}"),
            Free { var } => write!(f, "free {var}"),
            Send { signal } => write!(f, "send {signal}"),
            Broadcast { signal } => write!(f, "broadcast {signal}"),
            PickUp { item } => write!(f, "pickup {item}"),
            Drop { item } => write!(f, "drop {item}"),
            Use { item } => write!(f, "use {item}"),
            Charge => write!(f, "charge"),
            Turn { dir } => write!(f, "turn {dir}"),
            Step { pos } => write!(f, "step {pos}"),
            Move { pos } => write!(f, "move {pos}"),
            Macro{ var, args } => {
                let mut str = format!("macro {var}");
                for arg in args {
                    str += &format!(" {arg}");
                }
                write!(f, "{str}")
            }
        }
    }
}

pub enum ExecStatus {
    Done,
    Working,
    Skip,
}

impl GameState<'_> {
    pub fn get_inst(&self, rtn: RoutineId, line: RoutineLine) -> Result<&Instruction, Error> {
        let routine = self.get_routine(rtn)?;
        routine.inst(line)
    }

    pub fn execute_drone(&mut self, id: DroneId, camera: &mut crate::terminal::Camera) -> Result<(), Error> {
        let drone = self.drones.get(&id).unwrap();

        let inst = match &drone.order {
            DroneOrder::None => return Ok(()),
            DroneOrder::Routine{routine, line} => self.get_inst(*routine, *line)?,
            DroneOrder::Order(inst) => inst
        };

        let context = EvalContext {
            camera: Some(camera),
            origin: Some(&drone.pos.clone()),
            drone: Some(id),
            routine: drone.routine().ok(),
            variables: drone.variables.clone(),
            args: vec![],
        };

        let result = self.execute_inst(inst.clone(), &context);
        match result {
            Ok(ExecStatus::Done | ExecStatus::Skip) => {
                let drone = self.get_drone(id)?;
                if let DroneOrder::Routine{routine, line} = &drone.order {
                    let skip = matches!(result, Ok(ExecStatus::Skip));

                    let routine = if drone.is_cancer() {
                        self.cancer_routines.get(routine).unwrap()
                    } else {
                        self.get_routine(*routine)?
                    };

                    let next = if skip {
                        line + 2
                    } else {
                        line + 1
                    };

                    if next >= routine.instructions.len() {
                        // Halt
                        let drone = self.get_drone_mut(id)?;
                        drone.order = DroneOrder::None;

                    } else {
                        // Inc line
                        let drone = self.get_drone_mut(id)?;
                        match &mut drone.order {
                            DroneOrder::Routine{line, ..} => *line = next,
                            _ => unreachable!()
                        }
                    }
                } else {
                    let drone = self.get_drone_mut(id)?;
                    drone.order = DroneOrder::None
                }
            }
            Err(err) => return Err(err),
            _ => {}
        }

        Ok(())
    }

    pub fn jump_drone(&mut self, id: DroneId, dest: JumpDest) -> Result<(), Error> {
        let drone = self.get_drone_mut(id)?;
        match dest {
            JumpDest::Line(line, routine) => {
                drone.order = DroneOrder::Routine{ routine, line };
            },
            JumpDest::Label(label, routine) => {
                let line = self.get_routine(routine)?.line_of(label)?;
                let drone = self.get_drone_mut(id)?;
                drone.order = DroneOrder::Routine{ routine, line };
            },
            JumpDest::Routine(routine, line) => {
                let line = line.unwrap_or(0);
                drone.order = DroneOrder::Routine{ routine, line };
            },
        }
        Ok(())
    }

    pub fn step_drone(&mut self, id: DroneId, target: &Position) -> Result<(), Error> {

        // Move x
        let drone_pos = self.get_drone(id)?.pos.clone();
        let res_x = if target.x > drone_pos.x {
            Some(self.try_move(id, pos!(drone_pos.x + 1, drone_pos.y)))
        } else if target.x < drone_pos.x {
            Some(self.try_move(id, pos!(drone_pos.x - 1, drone_pos.y)))
        } else { None };

        // Move y
        let drone_pos = self.get_drone(id)?.pos.clone();
        let res_y = if target.y > drone_pos.y {
            Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y + 1)))
        } else if target.y < drone_pos.y {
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
        Ok(())
    }

    pub fn execute_inst(&mut self, inst: Instruction, context: &EvalContext) -> Result<ExecStatus, Error> {
        let id = context.drone()?;
        let drone = self.get_drone(id)?.clone();

        if drone.battery <= 0 {
            return Err(Error::BatteryLow)
        }
        
        use Instruction::*;
        let res = match inst {
            Halt => {
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.order = DroneOrder::None;
                ExecStatus::Done
            }
            NoOp => ExecStatus::Done,

            Set{ var, value } => {
                let var = self.eval_expr(var, context)?.expect()?;
                let value = self.eval_expr_raw(value, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.set(&var, value);
                ExecStatus::Done
            }
            Push{ var, value } => {
                let var = self.eval_expr(var, context)?.expect()?;
                let value = self.eval_expr_raw(value, context)?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.push(&var, value);
                ExecStatus::Done
            }
            Pop{ var } => {
                let var = self.eval_expr(var, context)?.expect()?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.pop(&var);
                ExecStatus::Done
            }
            Free{ var } => {
                let var = self.eval_expr(var, context)?.expect()?;
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.variables.free(&var);
                ExecStatus::Done
            }

            Jump{ dest } => {
                let dest: JumpDest = self.eval_expr(dest, context)?.expect()?;
                self.jump_drone(context.drone()?, dest)?;
                ExecStatus::Working
            }
            If{ cond } => {
                let cond = self.eval_expr(cond, context)?.expect()?;
                if cond {
                    ExecStatus::Done
                } else {
                    ExecStatus::Skip
                }
            },
            Wait{ ticks } => {
                // Set wait time
                if drone.wait_end.is_none() {
                    let ticks: i32 = self.eval_expr(ticks, context)?.expect()?;
                    let until = self.tick as i32 + ticks;
                    let drone = self.get_drone_mut(context.drone()?)?;
                    drone.wait_end = Some(until as u64);
                }
                
                // Check wait time
                let drone = self.get_drone(context.drone()?)?;
                if self.tick >= drone.wait_end.unwrap() {
                    let drone = self.get_drone_mut(context.drone()?)?;
                    drone.wait_end = None;
                    ExecStatus::Done
                } else {
                    ExecStatus::Working
                }
            }

            Do { inst } => {
                let inst = self.eval_expr(inst, context)?.expect()?;
                self.execute_inst(inst, context)?
            }
            Macro{ var, args } => {
                let (is_global, var) = match var {
                    variable::Variable::Global(expr) => (true, self.eval_expr(expr, context)?.expect()?),
                    variable::Variable::Local(expr) => (false, self.eval_expr(expr, context)?.expect()?),
                };
                let var = if is_global {
                    self.globals.get(&var).ok_or(RuntimeError::NoSuchVariable(var))?
                } else {
                    context.variables.get(&var).ok_or(RuntimeError::NoSuchVariable(var))?
                };
                let var = var.clone().to_expr();

                let mut eval_args = Vec::new();
                for arg in args {
                    let eval = self.eval_expr_raw(arg, context)?;
                    eval_args.push(eval);
                }

                let context = EvalContext{ args:eval_args, ..context.clone() };
                let inst = self.eval_expr(var, &context)?.expect()?;
                self.execute_inst(inst, &context)?
            }
            
            Send { signal } => {
                let signal: i32 = self.eval_expr(signal, context)?.expect()?;
                let signal = SignalId::Signal(signal as u32);
                let origin = context.origin()?;

                for tile in self.get_tiles_in_radius(&origin, 3) {
                    self.send_signal(signal.clone(), &tile, 10);
                }
                ExecStatus::Done
            },
            Broadcast { signal } => {
                let signal: i32 = self.eval_expr(signal, context)?.expect()?;
                let signal = SignalId::Signal(signal as u32);
                let drone = self.get_drone_mut(context.drone()?)?;
                drone.casting_signal = Some(signal);
                ExecStatus::Done
            },

            Move{ pos } => {
                let origin = if let Some(origin) = drone.origin { 
                    origin 
                } else {
                    let origin = context.origin()?;
                    let drone = self.get_drone_mut(context.drone()?)?;
                    drone.origin = Some(origin.clone());
                    origin.clone()
                };
                
                let target: Position = {
                    let context = EvalContext{ origin:Some(&origin), ..context.clone() };
                    self.eval_expr(pos, &context)?.expect()?
                };

                self.step_drone(id, &target)?;

                let drone_pos = self.get_drone(id)?.pos.clone();
                if target == drone_pos {
                    let drone = self.get_drone_mut(id)?;
                    drone.origin = None;

                    ExecStatus::Done
                } else {
                    ExecStatus::Working
                }
            }
            Step{ pos } => {
                let target = self.eval_expr(pos, &context)?.expect()?;
                self.step_drone(id, &target)?;
                ExecStatus::Done
            }
            Turn{ dir } => {
                let dir = self.eval_expr(dir, context)?.expect()?;
                let drone = self.get_drone_mut(id)?;
                drone.direction = dir;
                ExecStatus::Done
            }

            // Wait(_, end) => {
            //     if *end < self.tick {
            //         ExecStatus::Done
            //     } else {
            //         ExecStatus::Working
            //     }
            // },

            Charge => {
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
                    return Ok(ExecStatus::Done) 
                }

                let battery = drone.battery / count;
                let remainder = drone.battery % count;

                for id in found {
                    let drone = self.get_drone_mut(id)?;
                    drone.battery += battery
                }

                let self_drone = self.get_drone_mut(drone.id)?;
                self_drone.battery = battery + remainder;

                ExecStatus::Done
            }
            Drop{item} => {
                let Some(held_item) = &drone.held_item else {
                    return Ok(ExecStatus::Done)
                };
                
                let item: ResolvedItem = self.eval_expr(item, context)?.expect()?;
                
                let to_drop = match (item.id, item.count) {
                    (None, None) => held_item,
                    (Some(id), None) => 
                        if held_item.id == id {
                            held_item
                        } else { return Ok(ExecStatus::Done) }
                    (None, Some(count)) => &ItemStack{id:held_item.id.clone(), count:held_item.count.max(count), ..Default::default()},
                    (Some(id), Some(count)) => 
                        if held_item.id == id {
                            &ItemStack{id:held_item.id.clone(), count:held_item.count.max(count), ..Default::default()}
                        } else { return Ok(ExecStatus::Done) }
                };

                // Add to world
                let tile = self.world.get_tile(&drone.pos).clone();
                match tile {
                    Tile::Ground => {
                        // Drop item on ground
                        self.put_item_on_ground(&drone.pos, &to_drop);
                    }
                    _ => return Err(Error::DestinationFull(drone.pos))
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

                ExecStatus::Done
            }
            PickUp{item} => {
                
                let ordered: ResolvedItem = self.eval_expr(item, context)?.expect()?;

                // Get world inventory
                let tile = self.world.get_tile(&drone.pos).clone();
                let inventory = match tile {
                    Tile::Ground => {
                        let Some(inv) = self.world.chunks.items.get_mut(&drone.pos) else {
                            return Ok(ExecStatus::Done)
                        };
                        inv
                    }
                    _ => return Ok(ExecStatus::Done)
                };
                if inventory.items.is_empty() {
                    return Ok(ExecStatus::Done)
                }

                let mut to_pickup = match (ordered.id, drone.held_item.as_ref()) {
                    (None, None) => {
                        inventory.items.first().unwrap().clone()
                    }
                    (Some(ordered), None) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == ordered) {
                            item.clone()
                        } else { return Ok(ExecStatus::Done) }
                    }
                    (None, Some(held)) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == held.id) {
                            item.clone()
                        } else { return Ok(ExecStatus::Done) }
                    }
                    (Some(ordered), Some(held)) => {
                        if ordered != held.id {
                            return Ok(ExecStatus::Done)
                        }
                        
                        if let Some(item) = inventory.items.iter().find(|i|i.id == ordered) {
                            item.clone()
                        } else { return Ok(ExecStatus::Done) }
                    }
                };
                let held_count = drone.held_item.as_ref().map_or(0, |h|h.count);

                // Limit count
                if let Some(count) = ordered.count {
                    to_pickup = ItemStack{count:to_pickup.count.max(count), ..to_pickup};
                }
                let item = self.registry.item(&to_pickup.id)?;
                to_pickup.count = to_pickup.count.min(item.max_stack_size - held_count);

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

                ExecStatus::Done
            }
            Use{item} => {
                let ordered_item: ResolvedItem = self.eval_expr(item, context)?.expect()?;
                let Some(held_item) = &drone.held_item else {
                    return Ok(ExecStatus::Done)
                };

                let to_use = match (ordered_item.id, ordered_item.count) {
                    (None, None) => held_item,
                    (Some(id), None) => 
                        if held_item.id == id {
                            held_item
                        } else { return Ok(ExecStatus::Done) }
                    (None, Some(count)) => &ItemStack{id:held_item.id.clone(), count:held_item.count.max(count), ..Default::default()},
                    (Some(id), Some(count)) => 
                        if held_item.id == id {
                            &ItemStack{id:held_item.id.clone(), count:held_item.count.max(count), ..Default::default()}
                        } else { return Ok(ExecStatus::Done) }
                };
                
                let context = ItemUseContext {
                    item_stack: to_use.clone(),
                    drone_id: drone.id,
                    position: drone.pos,
                };

                self.use_item(context)?;
                
                ExecStatus::Done
            },

            Throw{ err } => {
                let error = self.eval_expr(err, context)?.expect()?;
                return Err(Error::Runtime(RuntimeError::Throw(error)))
            }
            Alert{ msg, snd } => {
                let msg: String = self.eval_expr(msg, context)?.expect()?;
                let snd: String = self.eval_expr(snd, context)?.expect()?;

                self.queue_event(crate::event::EventKind::ShowMessage(msg.as_str().into()), self.tick);

                self.cursor_target = Expr::Position(PositionExpr::Target(Box::new(Expr::Drone(Box::new(Expr::Number(context.drone()? as i32))))));
                audio::play_sfx(snd.as_str());

                ExecStatus::Done
            }
        };
        Ok(res)
    }
}