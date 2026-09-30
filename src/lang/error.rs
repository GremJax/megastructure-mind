use std::fmt::Display;

use crate::lang::{expression::{EvalExpr, Expr, ExprKind}, lexer::Token};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    InvalidType(Expr, ExprKind),
    UnexpectedInstruction(Token),
    UnexpectedExpression(Token),
    UnexpectedCommand(Token),
    UnexpectedLabel(Token),
    Eof(&'static str),
    ExtraTokens(Vec<Token>),
}
impl Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use ParseError::*;
        match self {
            InvalidType(got, expected) => write!(f, "'{got}' can never be type: {expected}"),
            UnexpectedInstruction(got) => write!(f, "Unexpected instruction: {got}"),
            UnexpectedExpression(got) => write!(f, "Unexpected expression: {got}"),
            UnexpectedCommand(got) => write!(f, "Unexpected command: {got}"),
            UnexpectedLabel(got) => write!(f, "Unexpected label: {got}"),
            Eof(expected) => write!(f, "No more tokens while parsing {expected}"),
            ExtraTokens(got) => write!(f, "Unexpected extra tokens: {got:?}"),
        }
    }
}
impl std::error::Error for ParseError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeError {
    Context(ContextError),
    InvalidType(EvalExpr, ExprKind),
    VariableNotFound(String),
}
impl Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use RuntimeError::*;
        match self {
            Context(e) => write!(f, "Context error: {e}"),
            InvalidType(got, expected) => write!(f, "Got '{got:?}' where type {expected} was expected"),
            VariableNotFound(var) => write!(f, "Variable not found: {var}"),
        }
    }
}
impl std::error::Error for RuntimeError {}

impl From<RuntimeError> for crate::command::RuntimeError {
    fn from(err: RuntimeError) -> Self {
        crate::command::RuntimeError::Runtime(err)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextError {
    Drone, 
    Camera,
    Origin,
}
impl Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use ContextError::*;
        match self {
            Drone => write!(f, "No source drone"),
            Camera => write!(f, "No source camera"),
            Origin => write!(f, "No source position"),
        }
    }
}
impl std::error::Error for ContextError {}
impl From<ContextError> for RuntimeError {
    fn from(err: ContextError) -> Self {
        Self::Context(err)
    }
} 