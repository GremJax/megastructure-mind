use std::fmt::Display;

use crate::{command::ParseError, drone::{Rotation}, lang::{instruction::Instruction, lexer::Operator, variable::Variable}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectionExpr {
    North, South, East, West,
    Forward, Backward, Left, Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    // Literals
    Bool(bool),
    Number(i32),
    String(String),
    Direction(DirectionExpr, Option<Box<Expr>>),
    Rotation(Rotation),

    // Operations
    UnOp(Box<Expr>, Operator),
    BinOp(Box<Expr>, Operator, Box<Expr>),

    // Untyped
    Any,
    None,
    Variable(Box<Variable>),

    // Control flow
    Line(Box<Expr>),
    Label(Box<Expr>),
    Routine(Box<Expr>, Option<Box<Expr>>),

    // World
    Recv(Box<Expr>),
    Drone(Box<Expr>),

    // Nested
    Expr(Box<Expr>),
    Instruction(Box<Instruction>),
}
impl Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExprKind {
    Bool,
    Number,
    String,
    Expr,
    Instruction,
    Position,
    Direction,
    JumpDest,
    Drone,
    Item,
}
impl Display for ExprKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

impl Expr {
    pub fn expect_kind(&self, kind: ExprKind) -> Result<&Self, ParseError> {
        if self.can_be(&kind) {
            Ok(self)
        } else {
            Err(ParseError::InvalidType(Box::new(self.clone()), kind))
        }
    }

    pub const fn can_be(&self, kind: &ExprKind) -> bool {
        match (self, kind) {
            (Expr::Bool(_), ExprKind::Bool) => true,
            (Expr::Number(_), ExprKind::Number) => true,
            (Expr::String(_), ExprKind::String) => true,

            (Expr::UnOp(_, op), kind) => op.can_be(kind),
            (Expr::BinOp(_, op, _), kind) => op.can_be(kind),

            (Expr::Variable(_), _) => true,

            (Expr::Line(_), ExprKind::JumpDest) => true, 
            (Expr::Label(_), ExprKind::JumpDest) => true,
            (Expr::Routine(_, _), ExprKind::JumpDest) => true,

            (Expr::Recv(_), ExprKind::Number) => true,
            (Expr::Recv(_), ExprKind::Bool) => true,
            
            (Expr::Direction(_, _), ExprKind::Direction) => true,
            (Expr::Direction(_, _), ExprKind::Position) => true,
            (Expr::Rotation(_), ExprKind::Direction) => true,

            (Expr::Expr(_), ExprKind::Expr) => true,
            (Expr::Instruction(_), ExprKind::Instruction) => true,

            _ => false
        }
    }
}