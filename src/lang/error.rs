use std::fmt::Display;

use crate::{error::LookupError, lang::{expression::{EvalExpr, Expr, ExprKind}, lexer::{Operator, Span, TokKind, Token}}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    InvalidType(Expr, ExprKind),
    UnexpectedInstruction(Token),
    UnexpectedExpression(Token),
    UnexpectedCommand(Token),
    UnexpectedLabel(Token),
    Eof(&'static str),
    ExtraTokens(Vec<Token>),
    Menu,
}
impl Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use ParseError::*;
        match self {
            Empty => write!(f, "Awaiting input..."),
            InvalidType(got, expected) => write!(f, "'{got}' can never be of type '{expected}'"),
            UnexpectedInstruction(got) => write!(f, "'{got}' is not an instruction"),
            UnexpectedExpression(got) => write!(f, "'{got}' is not an expression"),
            UnexpectedCommand(got) => write!(f, "'{got}' is not a command"),
            UnexpectedLabel(got) => write!(f, "'{got}' is not a label"),
            Eof(expected) => write!(f, "Missing '{expected}'"),
            ExtraTokens(got) => {
                let mut str = format!("Leftover tokens: '");
                for tok in got {
                    str += &format!("{tok} ")
                }
                str += "'";
                write!(f, "{str}")
            }
            Menu => write!(f, "Can not evaluate in boot menu")
        }
    }
}
impl std::error::Error for ParseError {}
impl ParseError {
    pub fn span(&self) -> Option<Span> {
        use ParseError::*;
        match self {
            UnexpectedInstruction(tok) | 
            UnexpectedExpression(tok) | 
            UnexpectedCommand(tok) | 
            UnexpectedLabel(tok) => Some(tok.span.clone()),
            ExtraTokens(tokens) => tokens.iter()
                .map(|t|t.span)
                .reduce(|a,b| Span { 
                    from: a.from.min(b.from),
                    to: a.to.max(b.to),
                }),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum RuntimeError {
    Context(ContextError),
    Lookup(LookupError),
    InvalidType(EvalExpr, ExprKind),
    InvalidUnOp(EvalExpr, Operator),
    InvalidBinOp(EvalExpr, Operator, EvalExpr),
    NoSuchVariable(String),
    ExpectedUnsigned(i32),
    DivideByZero,
    NotEditingRoutine,
    Throw(String),
}
impl Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use RuntimeError::*;
        match self {
            Context(e) => write!(f, "Context error: {e}"),
            Lookup(e) => write!(f, "{e}"),
            InvalidType(got, expected) => write!(f, "Got '{got:?}' where type {expected} was expected"),
            InvalidUnOp(expr, op) => write!(f, "Operator '{op:?}' can not execute on '{expr:?}'"),
            InvalidBinOp(lhs, op, rhs) => write!(f, "Operator '{op:?}' can not execute on '{lhs:?}' and '{rhs:?}'"),
            NoSuchVariable(var) => write!(f, "Variable not found: {var}"),
            ExpectedUnsigned(num) => write!(f, "Got '{num}' where an unsigned number was expected"),
            DivideByZero => write!(f, "Attempted to divide by 0"),
            Throw(e) => write!(f, "Threw: {e}"),
            NotEditingRoutine => write!(f, "Not currently editing a routine"),
        }
    }
}
impl std::error::Error for RuntimeError {}

impl From<LookupError> for RuntimeError {
    fn from(e: LookupError) -> Self {
        Self::Lookup(e)
    }
}

impl From<ContextError> for RuntimeError {
    fn from(e: ContextError) -> Self {
        Self::Context(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextError {
    Drone, 
    Camera,
    Origin,
    Routine,
    Arg(usize),
}
impl Display for ContextError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use ContextError::*;
        match self {
            Drone => write!(f, "No source drone"),
            Camera => write!(f, "No source camera"),
            Origin => write!(f, "No source position"),
            Routine => write!(f, "No source routine"),
            Arg(idx) => write!(f, "No arg {idx}"),
        }
    }
}
impl std::error::Error for ContextError {}