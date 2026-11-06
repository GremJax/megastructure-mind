use std::{iter::Peekable, vec::IntoIter};

use ratatui::{style::Style, text::Span};
use serde::{Serialize, Deserialize};

use crate::{lang::expression::ExprKind};

pub type Tokens = Peekable<IntoIter<Token>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSpace {
    Routine,
    Command,
    Menu,
}

const WHITESPACE: &[char] = &[
    ' ', ',', '(', ')', '{', '}', '\n', '\t', ';', ':', '\r',
];

type Chars<'a> = Peekable<std::str::Chars<'a>>;

fn token_str(chars: &mut Chars, space: TokenSpace) -> (Token, String) {
    let c = chars.peek().unwrap();
    let mut str = String::new();

    // String literal
    if *c == '\"' {
        let mut span_str = String::new();
        span_str.push(*c);
        chars.next();

        loop {
            let Some(c) = chars.next() else {
                return (Token::String(str.clone()), span_str);
            };
            if c == '\"' {
                span_str.push(c);
                return (Token::String(str.clone()), span_str);
            }
            span_str.push(c);
            str.push(c);
        }
    }

    // Token
    loop {
        let Some(c) = chars.peek() else {
            break
        };
        if WHITESPACE.contains(&c) {
            break
        }
        let c = chars.next().unwrap();
        str.push(c);
    }

    (Token::from_str(str.as_str(), space), str)
}

pub fn tokenize(str: String, space: TokenSpace) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = str.chars().into_iter().peekable();

    while let Some(c) = chars.peek() {
        // Comment
        if *c == '#' {
            return tokens;
        }

        if WHITESPACE.contains(c) {
            chars.next();
            continue
        }

        tokens.push(token_str(&mut chars, space).0);
    }

    tokens
}

pub fn line<'a>(str: String, space: TokenSpace) -> Vec<Span<'a>> {
    let mut spans = Vec::new();
    let mut chars = str.chars().into_iter().peekable();
    let mut whitespace = String::new();

    while let Some(c) = chars.peek() {
        // Comment
        if *c == '#' {
            while let Some(c) = chars.next() {
                whitespace.push(c);
            }
            spans.push(Span::styled(whitespace, STYLE_WHITESPACE));
            return spans;
        }

        if WHITESPACE.contains(c) {
            whitespace.push(*c);
            chars.next();
            continue
        } else if !whitespace.is_empty() {
            spans.push(Span::styled(whitespace.clone(), STYLE_WHITESPACE));
            whitespace.clear();
        }

        let (token, str) = token_str(&mut chars, space);
        spans.push(Span::styled(str, token.color()))
    }

    if !whitespace.is_empty() {
        spans.push(Span::styled(whitespace.clone(), STYLE_WHITESPACE));
    }

    spans
}

pub const STYLE_JUMP: Style = Style::new().magenta();
pub const STYLE_STRING: Style = Style::new().yellow();
pub const STYLE_VAR: Style = Style::new().light_yellow();
pub const STYLE_PRIMITIVE: Style = Style::new().blue();
pub const STYLE_OPERATOR: Style = Style::new().light_red();
pub const STYLE_SIGNAL: Style = Style::new().light_cyan();
pub const STYLE_ITEM: Style = Style::new().light_magenta();
pub const STYLE_RECIPE: Style = Style::new().light_magenta();
pub const STYLE_WORLD: Style = Style::new().light_blue();
pub const STYLE_ERROR: Style = Style::new().red();
pub const STYLE_COMMAND: Style = Style::new().light_green();
pub const STYLE_WHITESPACE: Style = Style::new().dark_gray();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Token {
    Number(i32),
    Keyword(Keyword),
    Operator(Operator),
    String(String),
}
impl Token {
    pub fn from_str(str: &str, space: TokenSpace) -> Self {
        if let Ok(number) = str.parse::<i32>() {
            return Token::Number(number)
        }

        if space == TokenSpace::Command && let Some(keyword) = Keyword::from_str_command(&str.to_lowercase()) {
            return Token::Keyword(keyword)
        }

        if space == TokenSpace::Menu && let Some(keyword) = Keyword::from_str_menu(&str.to_lowercase()) {
            return Token::Keyword(keyword)
        }

        if let Some(keyword) = Keyword::from_str(&str.to_lowercase()) {
            return Token::Keyword(keyword)
        }

        if let Some(operator) = Operator::from_str(str) {
            return Token::Operator(operator)
        }

        return Token::String(str.into())
    }

    pub const fn color(&self) -> Style {
        match self {
            Token::Number(_) => STYLE_PRIMITIVE,
            Token::Operator(_) => STYLE_OPERATOR,
            Token::String(_) => STYLE_STRING,
            Token::Keyword(kw) => kw.color(),
        }
    }
}
impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Token::*;
        match self {
            Number(t) => write!(f, "{t}"),
            String(t) => write!(f, "{t}"),
            Keyword(t) => write!(f, "{t:?}"),
            Operator(t) => write!(f, "{t:?}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Keyword {
    // Values
    True, False,
    Any, None,
    Name, Myself, Of,
    Wall,

    // Variables
    Var, Rawvar, Global,
    Set, Push, Pop, Free,
    Len,
    Macro, Arg,
    MakeMacro,

    // Control flow
    NoOp, Halt, Throw,
    Label,
    Jump, If,
    Routine, Line,
    Wait, Until,

    // Nested
    Expr, Inst, Do,

    // Drones
    Drone,
    Send, Recv, Signal, Broadcast,
    Move, Step, Turn,
    Pos, Toward,
    Charge, PickUp, Drop, Use,

    // Positions & Directions
    North, South, East, West,
    Forward, Backward, Left, Right,
    Clockwise, Widdershins,
    Cursor, CursorPos, Target,

    // Items
    Item,

    // Operators
    Add, Sub, Mul, Div, Mod, Neg,
    Gt, Gte, Lt, Lte, Eq, Neq, 
    And, Or, Not,
    Sqrt, Sin, Cos, Tan,

    // Command
    Order, Assign,
    Eval, Help,
    New, Edit, Finish,
    Remove, Replace, Insert,
    Pause, Unpause, Cam,

    // Menu
    Start, Load, Save, Config
}
impl Keyword {
    pub fn from_str(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {
            "help" => Help,

            "true" => True,
            "false" => False,
            "any" => Any,
            "none" => None,

            "name" => Name,
            "self" => Myself,
            "of" => Of,
            "wall" => Wall,

            "var" | "variable" | "get" => Var,
            "global" => Global,
            "rawvar" | "getraw" => Rawvar,
            "set" => Set,
            "push" => Push,
            "pop" => Pop,
            "free" => Free,
            "len" | "length" => Len,
            
            "macro" => Macro,
            "arg" => Arg,

            "wait" => Wait,
            "until" => Until,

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
            "broadcast" | "bcast" => Broadcast,
            "recv" | "receive" => Recv,
            "signal" | "sig" => Signal,

            "charge" => Charge,
            "pickup" => PickUp,
            "drop" => Drop,
            "use" => Use,

            "move" => Move,
            "step" => Step,
            "turn" => Turn, 
            "toward" | "twrd" => Toward,
            "pos" | "position" => Pos,

            "cursor" => Cursor,
            "cursorpos" => CursorPos,
            "target" | "tgt" => Target,

            "expr" | "expression" => Expr,
            "inst" | "instruction" => Inst,
            "do" => Do,
            
            "north" => North,
            "south" => South,
            "east" => East,
            "west" => West,

            "forward" => Forward,
            "backward" => Backward,
            "left" => Left,
            "right" => Right,

            "item" => Item,

            "clockwise" => Clockwise,
            "widdershins" => Widdershins,

            "add" => Add,
            "sub" => Sub,
            "mul" => Mul,
            "div" => Div,
            "mod" | "rem" => Mod,
            "neg" => Neg,
            "gt" => Gt,
            "gte" => Gte,
            "lt" => Lt,
            "lte" => Lte,
            "eq" => Eq,
            "neq" => Neq,
            "and" => And,
            "or" => Or,
            "not" => Not,

            "sqrt" => Sqrt,
            "sin" => Sin,
            "cos" => Cos,
            "tan" => Tan,

            _ => return Option::None,
        };
        Some(kw)
    }

    pub fn from_str_command(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {
            "cursor" => Cursor,
            "cam" | "camera" => Cam,

            "macro" => Macro,
            "makemacro" => MakeMacro,
            "order" => Order,
            "assign" => Assign,
            "load" => Load,
            "save" => Save,
            "set" => Set,
            "eval" | "evaluate" => Eval,
            "pause" => Pause,
            "unpause" => Unpause,
            
            "new" => New,
            "edit" => Edit,
            "finish" => Finish,
            "add" => Add,
            "insert" => Insert,
            "remove" => Remove,
            "replace" => Replace,
            _ => return Option::None,
        };
        Some(kw)
    }

    pub fn from_str_menu(str: &str) -> Option<Self> {
        use Keyword::*;
        let kw = match str {
            "start" => Start,
            "load" => Load,
            "config" => Config,
            _ => return Option::None,
        };
        Some(kw)
    }

    pub const fn color(&self) -> Style {
        use Keyword::*;
        match self {
            True | False => STYLE_PRIMITIVE,
            Jump | If | Line | Routine | Label => STYLE_JUMP,
            Set | Push | Pop | Free | Var | Global | Rawvar | Name => STYLE_VAR,
            Expr | Inst | NoOp | Halt | Do | Throw | Wait => STYLE_OPERATOR,
            Drone | Send | Recv => STYLE_SIGNAL,
            North | South | East | West | Forward | Backward | Left | Right | Clockwise | Widdershins
                => STYLE_WORLD,
            Move | Turn | Toward | Pos | Target | Charge => STYLE_WORLD,
            PickUp | Drop | Use | Item => STYLE_ITEM,
            Cam | Cursor => STYLE_COMMAND,
            Order | Assign | Eval | Pause | Unpause => STYLE_COMMAND,
            New | Edit | Finish | Remove | Insert | Replace => STYLE_COMMAND,
            Start | Load | Config | Save | Macro | Arg | MakeMacro => STYLE_COMMAND,
            Add|Sub|Mul|Div|Mod|Neg|Lt|Lte|Gt|Gte|Eq|Neq|And|Or|Not => STYLE_OPERATOR,
            _ => Style::new()
        }
    }
}

pub const OPERATOR_COLOR: Style = Style::new().blue();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Operator {
    Add, Sub,
    Mul, Div, Mod,

    And, Or, Not,

    Eq, Neq,
    Lt, Lte,
    Gt, Gte,
    
    Pow, Sqrt,
    Sin, Cos, Tan,
}
impl std::fmt::Display for Operator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Operator::Add => write!(f, "+"),
            Operator::Sub => write!(f, "-"),
            Operator::Mul => write!(f, "*"),
            Operator::Div => write!(f, "/"),
            Operator::Mod => write!(f, "%"),
            Operator::And => write!(f, "&&"),
            Operator::Or => write!(f, "||"),
            Operator::Not => write!(f, "!"),
            Operator::Eq => write!(f, "=="),
            Operator::Neq => write!(f, "!="),
            Operator::Lt => write!(f, "<"),
            Operator::Lte => write!(f, "<="),
            Operator::Gt => write!(f, ">"),
            Operator::Gte => write!(f, ">="),
            
            Operator::Pow => write!(f, "^"),
            Operator::Sqrt => write!(f, "sqrt"),
            Operator::Sin => write!(f, "sin"),
            Operator::Cos => write!(f, "cos"),
            Operator::Tan => write!(f, "tan"),
        }
    }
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