use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::command::{Condition, ItemProvider, NumberProvider, OrderProvider, PositionProvider};
use crate::drone::DroneAction;
use crate::gamestate::GameState;
use crate::{command::{Expression, Order, RuntimeError}, };

pub type RoutineId = u32;
pub type RoutineVariable = String;

#[derive(Debug, Clone, Default)]
pub struct Routine {
    pub id: RoutineId,
    pub orders: Vec<Order>,
    pub variables: HashSet<RoutineVariable>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RoutineInstance {
    pub id: RoutineId,
    pub inputs: HashMap<RoutineVariable, Expression>,
}

impl GameState {
    pub fn recalculate_variables(&mut self, id:RoutineId) -> Result<(), RuntimeError> {
        let routine = self.get_routine(id)?;

        // Recalculate
        let mut variables = Vec::new();
        for order in &routine.orders {
            for variable in self.get_variables(order)? {
                variables.push(variable);
            }
        }
        
        // Add to routine
        let routine = self.get_routine_mut(id)?;
        routine.variables.clear();
        for variable in variables {
            routine.variables.insert(variable);
        }

        Ok(())
    }

    pub fn get_cond_variables(&self, cond:&Condition) -> Result<Vec<RoutineVariable>, RuntimeError> {
        use Condition::*;
        match cond {
            Equal(num1, num2) | LTE(num1, num2) | LT(num1, num2) => {
                let mut vars = Vec::new();
                if let NumberProvider::Variable(var) = num1 { 
                    vars.push(var.clone());
                }
                if let NumberProvider::Variable(var) = num2 { 
                    vars.push(var.clone());
                }
                return Ok(vars)
            }
            And(cond1, cond2) | Or(cond1, cond2) => {
                let mut cond1_vars = self.get_cond_variables(cond1)?;
                let mut cond2_vars = self.get_cond_variables(cond2)?;
                cond1_vars.append(&mut cond2_vars);
                return Ok(cond1_vars)
            }
            Not(cond) => return self.get_cond_variables(cond),
            //IsTile(position_provider, tile) => todo!(),
            //OrderMatches(order_provider, order_provider1) => todo!(),
            //Has(item_provider) => todo!(),
            Variable(var) => return Ok(vec![var.clone()]),
            _ => return Ok(Vec::new())
        }
        Ok(Vec::new())
    }

    pub fn get_variables(&self, order:&Order) -> Result<Vec<RoutineVariable>, RuntimeError> {
        use Order::*;
        match order {
            Move(pos) => if let PositionProvider::Variable(var) = pos {
                return Ok(vec![var.clone()])
            }
            Loop(order) | Switch(order) => match order.as_ref() {
                OrderProvider::OrderOf(_) => return Ok(Vec::new()),
                OrderProvider::Variable(var) => return Ok(vec![var.clone()]),
                OrderProvider::Order(order) => return self.get_variables(order),
            }
            While(cond, order) | If(cond, order) => {
                let mut order_vars = match order.as_ref() {
                    OrderProvider::OrderOf(_) => Vec::new(),
                    OrderProvider::Variable(var) => vec![var.clone()],
                    OrderProvider::Order(order) => self.get_variables(order)?,
                };
                let mut cond_vars = self.get_cond_variables(cond)?;
                order_vars.append(&mut cond_vars);
                return Ok(order_vars)
            }
            Do(inst) => {
                let routine = self.get_routine(inst.id)?;
                let undefined = routine.variables.iter()
                    .filter(|v| !inst.inputs.contains_key(*v))
                    .cloned().collect();
                return Ok(undefined)
            }
            Act(DroneAction::PickUp(item)) | 
            Act(DroneAction::Drop(item)) | 
            Act(DroneAction::Use(item)) => {
                if let ItemProvider::Variable(var) = item {
                    return Ok(vec![var.clone()])
                }
            }
            _ => return Ok(Vec::new())
            //Send(_) => todo!(),
            //Throw(_) => todo!(),
            //Break => todo!(),
        }
        Ok(Vec::new())
    }
}

pub type SignalId = u32;