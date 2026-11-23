use std::{iter::Peekable, vec::IntoIter};

use ratatui::{style::Style};
use serde::{Serialize, Deserialize};

use crate::{lang::expression::ExprKind};

pub type Tokens = Peekable<IntoIter<Token>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSpace {
    Routine,
    Command,
    Menu,
    Var,
}

const WHITESPACE: &[char] = &[
    ' ', ',', '(', ')', '{', '}', '\n', '\t', ';', ':', '\r',
];

type Chars<'a> = Peekable<std::str::Chars<'a>>;

fn token(chars: &mut Chars, space: TokenSpace, from: usize) -> Token {
    let c = chars.peek().unwrap();
    let mut str = String::new();
    let mut span = Span::new(from);

    // String literal
    if *c == '\"' {
        chars.next();
        span.to += 1;

        loop {
            span.to += 1;
            let Some(c) = chars.next() else {
                return Token{ span, kind:TokKind::String(str.clone()) };
            };
            if c == '\"' {
                return Token{ span, kind:TokKind::String(str.clone()) };
            }
            str.push(c);
        }
    }

    // TokKind
    loop {
        let Some(c) = chars.peek() else {
            break
        };
        if WHITESPACE.contains(&c) {
            break
        }
        let c = chars.next().unwrap();
        span.to += 1;
        str.push(c);
    }

    Token{ span, kind:TokKind::from_str(str.as_str(), space) }
}

pub fn tokenize(str: String, space: TokenSpace) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = str.chars().into_iter().peekable();
    let mut from = 0;

    while let Some(c) = chars.peek() {
        // Comment
        if *c == '#' {
            return tokens;
        }

        if WHITESPACE.contains(c) {
            chars.next();
            from += 1;
            continue
        }

        let token = token(&mut chars, space, from);
        from = token.span.to;
        tokens.push(token);
    }

    tokens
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span{
    pub from: usize,
    pub to: usize,
}
impl Span {
    pub fn new(from: usize) -> Self {
        Self{ from, to:from }
    }
    pub fn contains(&self, c: usize) -> bool {
        c >= self.from && c <= self.to
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Token {
    pub span: Span,
    pub kind: TokKind,
}
impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.kind.fmt(f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokKind {
    Number(i32),
    Keyword(Keyword),
    Operator(Operator),
    String(String),
}
impl TokKind {
    pub fn from_str(str: &str, space: TokenSpace) -> Self {
        if let Ok(number) = str.parse::<i32>() {
            return TokKind::Number(number)
        }

        if space == TokenSpace::Command && let Some(keyword) = Keyword::from_str_command(&str.to_lowercase()) {
            return TokKind::Keyword(keyword)
        }

        if space == TokenSpace::Menu && let Some(keyword) = Keyword::from_str_menu(&str.to_lowercase()) {
            return TokKind::Keyword(keyword)
        }

        if let Some(keyword) = Keyword::from_str(&str.to_lowercase()) {
            return TokKind::Keyword(keyword)
        }

        if let Some(operator) = Operator::from_str(str) {
            return TokKind::Operator(operator)
        }

        return TokKind::String(str.into())
    }

    pub const fn color(&self) -> Style {
        match self {
            TokKind::Number(_) => STYLE_PRIMITIVE,
            TokKind::Operator(_) => STYLE_OPERATOR,
            TokKind::String(_) => STYLE_STRING,
            TokKind::Keyword(kw) => kw.color(),
        }
    }
}
impl std::fmt::Display for TokKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use TokKind::*;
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
    NoOp, Halt, 
    Throw, Alert,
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
    Item, Count,

    // Operators
    Add, Sub, Mul, Div, Mod, Neg,
    Gt, Gte, Lt, Lte, Eq, Neq, 
    And, Or, Not,
    Sqrt, Sin, Cos, Tan,

    // Command
    Order, Assign,
    Eval, Help,
    New, Edit, Finish, Editing,
    Remove, Replace, Insert,
    Pause, Unpause, Cam,
    Memset, Memfree, Memclear,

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
            "alert" => Alert,

            "label" | "lbl" => Label,
            "jump" | "jmp" => Jump,
            "if" => If,
            "line" | "ln" => Line,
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

            "move" | "mov" => Move,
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
            "count" => Count,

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

            "memset" => Memset,
            "memfree" => Memfree,
            "memclear" => Memclear,
            
            "new" => New,
            "edit" => Edit,
            "finish" => Finish,
            "add" => Add,
            "insert" => Insert,
            "remove" => Remove,
            "replace" => Replace,
            "editing" => Editing,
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
            Move | Turn | Toward | Pos | Target | Charge | Wall => STYLE_WORLD,
            PickUp | Drop | Use | Item => STYLE_ITEM,
            Add|Sub|Mul|Div|Mod|Neg|Lt|Lte|Gt|Gte|Eq|Neq|And|Or|Not => STYLE_OPERATOR,
            Sqrt|Sin|Cos|Tan => STYLE_OPERATOR,
            _ => STYLE_COMMAND
        }
    }
}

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