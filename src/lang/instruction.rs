use serde::{Deserialize, Serialize};

use crate::lang::expression::Expr;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instruction {
    NoOp, Halt,
    Throw{err: Expr},

    Jump{dest: Expr},
    If{cond: Expr, dest: Expr},

    Set{var: Expr, value: Expr},
    Push{var: Expr, value: Expr},
    Pop{var: Expr},

    Send{freq: Expr, value: Expr},

    Turn{dir: Expr},
    Move{pos: Expr},
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OrderDrone{drone: Expr, inst: Instruction},
}