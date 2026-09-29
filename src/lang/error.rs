use crate::lang::{expression::{Expr, ExprKind}, lexer::Token};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    InvalidType(Expr, ExprKind),
    UnexpectedInstruction(Token),
    UnexpectedExpression(Token),
    UnexpectedCommand(Token),
    Eof(&'static str),
    ExtraTokens(Vec<Token>),
}