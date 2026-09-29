use ratatui::style::{Style};

use crate::{lang::expression::ExprKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSpace {
    Routine,
    Command,
    Menu,
}

const WHITESPACE: &[char] = &[
    ' ', ',', '(', ')', '{', '}', '\n', '\t', ';', ':', '\r',
];

fn next_token(tokens: &mut Vec<Token>, token: &mut String, quote: bool, space: TokenSpace) {
    if !token.is_empty() {
        let t = if quote {
            Token::String(token.clone())
        } else {
            Token::from_str(token.as_str(), space)
        };
        
        tokens.push(t);
        token.clear();
    }
}

pub fn tokenize(str: String, space: TokenSpace) -> Vec<Token> {
    let str = str.to_lowercase();

    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote = false;

    for c in str.chars() {
        // Toggle quote
        if c == '\"' {
            quote = !quote;
            continue
        }

        // Comment
        if c == '#' {
            next_token(&mut tokens, &mut token, quote, space);
            return tokens;
        }

        // End token
        if !quote && WHITESPACE.contains(&c) {
            next_token(&mut tokens, &mut token, quote, space);
            continue
        }

        token.push(c);
    }
    
    next_token(&mut tokens, &mut token, quote, space);

    tokens
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Number(i32),
    Keyword(Keyword),
    Operator(Operator),
    String(String),
    CommandKw(Keyword),
    MenuKw(Keyword),
}
impl Token {
    pub fn from_str(str: &str, space: TokenSpace) -> Self {
        if let Ok(number) = str.parse::<i32>() {
            return Token::Number(number)
        }

        if space == TokenSpace::Command && let Some(keyword) = Keyword::from_str_command(str) {
            return Token::CommandKw(keyword)
        }

        if space == TokenSpace::Menu && let Some(keyword) = Keyword::from_str_menu(str) {
            return Token::MenuKw(keyword)
        }

        if let Some(keyword) = Keyword::from_str(str) {
            return Token::Keyword(keyword)
        }

        if let Some(operator) = Operator::from_str(str) {
            return Token::Operator(operator)
        }

        return Token::String(str.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keyword {
    // Values
    True, False,
    Any, None,
    
    // Variables
    Var, Rawvar, Set, 
    Push, Pop,

    // Control flow
    NoOp, Halt, Throw,
    Label,
    Jump, If,
    Routine, Line,

    // Nested
    Expr, Inst,

    // Drones
    Drone,
    Send, Recv,

    // Positions & Directions
    North, South, East, West,
    Forward, Backward, Left, Right,
    Clockwise, Widdershins,

    // Command
    OrderDrone,

    // Menu
    Start
}
impl Keyword {
    pub fn from_str(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {

            "true" => True,
            "false" => False,
            "any" => Any,
            "none" => None,

            "var" | "variable" | "get" => Var,
            "rawvar" | "getraw" => Rawvar,
            "set" => Set,
            "push" => Push,
            "pop" => Pop,

            "noop" => NoOp,
            "halt" => Halt,
            "throw" => Throw,

            "label" => Label,
            "jump" | "jmp" => Jump,
            "if" => If,
            "line" => Line,
            "routine" | "rtn" => Routine,

            "drone" | "drn" => Drone,
            "send" => Send,
            "recv" | "receive" => Recv,

            "expr" | "expression" => Expr,
            "inst" | "instruction" => Inst,
            
            "north" => North,
            "south" => South,
            "east" => East,
            "west" => West,

            "forward" => Forward,
            "backward" | "back" => Backward,
            "left" => Left,
            "right" => Right,

            "clockwise" => Clockwise,
            "widdershins" => Widdershins,

            _ => return Option::None,
        };
        Some(kw)
    }

    pub fn from_str_command(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {
            "order" => OrderDrone,
            _ => return Option::None,
        };
        Some(kw)
    }

    pub fn from_str_menu(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {
            "start" => Start,
            _ => return Option::None,
        };
        Some(kw)
    }

    pub const fn color(&self) -> Style {
        match self {
            _ => Style::new()
        }
    }
}

pub const OPERATOR_COLOR: Style = Style::new().blue();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operator {
    Add, Sub,
    Mul, Div, Mod,

    And, Or, Not,

    Eq, Neq,
    Lt, Lte,
    Gt, Gte,
}
impl Operator {
    pub fn from_str(str: &str) -> Option<Self> {
        use Operator::*;
        let op = match str {

            "+" => Add,
            "-" => Sub,
            "*" => Mul,
            "/" => Div,
            "%" => Mod,

            "||" | "|" | "or" => Or,
            "&&" | "&" | "and" => And,
            "!" | "not" => Not,

            "==" => Eq,
            "!=" => Neq,
            "<" => Lt,
            "<=" => Lte,
            ">" => Gt,
            ">=" => Gte,

            _ => return None,
        };
        Some(op)
    }

    pub const fn can_be(&self, kind: &ExprKind) -> bool {
        use Operator::*;
        match kind {
            ExprKind::Number => matches!(self, Add | Sub | Mul | Div | Mod),
            ExprKind::Bool => matches!(self, And | Or | Not | Eq | Neq | Lt | Lte | Gt | Gte),
            ExprKind::String => matches!(self, Add),
            _ => false
        }
    }
}