use std::fmt::Display;

use serde::{Serialize, Deserialize};

use crate::{drone::{Direction, DroneId, Rotation, SignalId}, error::Error, gamestate::GameState, item::ResolvedItem, lang::{error::{ContextError, ParseError, RuntimeError}, instruction::Instruction, lexer::Operator, routine::{JumpDest, RoutineId}, variable::{self, VarMemory, Variable}}, terminal::Camera, world::{Position, Tile}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DirectionExpr {
    World(Direction),
    Relative(Direction),
}
impl Display for DirectionExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DirectionExpr::World(dir) => write!(f, "{dir}"),
            DirectionExpr::Relative(dir) => write!(f, "{}", match dir {
                Direction::North => "forward",
                Direction::East => "right",
                Direction::South => "backward",
                Direction::West => "left",
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PositionExpr {
    Coord(Position),
    Position(Box<Expr>, Box<Expr>),
    Cursor,
    Target(Box<Expr>),
    Direction(Box<Expr>, Box<Expr>)
}
impl Display for PositionExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PositionExpr::Coord(pos) => write!(f, "{pos}"),
            PositionExpr::Position(x, y) => write!(f, "pos ({x}, {y})"),
            PositionExpr::Cursor => write!(f, "cursor"),
            PositionExpr::Target(expr) => write!(f, "target {expr}"),
            PositionExpr::Direction(dir, dist) => write!(f, "toward {dir} {dist}"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expr {
    // Literals
    Bool(bool),
    Number(i32),
    String(String),
    Direction(DirectionExpr),
    Rotation(Rotation),
    Position(PositionExpr),
    Item(Box<Expr>),
    Count(Box<Expr>, Box<Expr>),

    // Operations
    UnOp(Box<Expr>, Operator),
    BinOp(Box<Expr>, Operator, Box<Expr>),
    Len(Box<Expr>),

    // Untyped
    Any,
    #[default] None,
    Variable(Box<Variable>),
    Arg(Box<Expr>),
    Macro(Box<Variable>, Vec<Expr>),

    // Control flow
    Line(Box<Expr>),
    Label(Box<Expr>),
    Routine(Box<Expr>, Option<Box<Expr>>),

    // World
    Recv(Box<Expr>),
    Signal,
    Drone(Box<Expr>),
    Wall,
    Editing,

    // Nested
    Expr(Box<Expr>),
    Instruction(Box<Instruction>),
}
impl Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expr::Bool(v) => write!(f, "{v}"),
            Expr::Number(v) => write!(f, "{v}"),
            Expr::String(v) => write!(f, "\"{v}\""),
            Expr::Direction(v) => write!(f, "{v}"),
            Expr::Rotation(v) => write!(f, "{v}"),
            Expr::Position(v) => write!(f, "{v}"),
            Expr::Item(v) => write!(f, "item {v}"),
            Expr::Count(c, i) => write!(f, "count {c} {i}"),
            Expr::Len(v) => write!(f, "len {v}"),
            Expr::UnOp(expr, op) => write!(f, "{op}{expr}"),
            Expr::BinOp(lhs, op, rhs) => write!(f, "{lhs} {op} {rhs}"),
            Expr::Any => write!(f, "any"),
            Expr::None => write!(f, "none"),
            Expr::Wall => write!(f, "wall"),
            Expr::Editing => write!(f, "editing"),
            Expr::Arg(idx) => write!(f, "arg {idx}"),
            Expr::Variable(var) => write!(f, "{var}"),
            Expr::Line(expr) => write!(f, "line {expr}"),
            Expr::Label(expr) => write!(f, "label {expr}"),
            Expr::Routine(rtn, _) => write!(f, "routine {rtn}"),
            Expr::Recv(v) => write!(f, "recv {v}"),
            Expr::Signal => write!(f, "signal"),
            Expr::Drone(v) => write!(f, "drone {v}"),
            Expr::Expr(v) => write!(f, "expr {v}"),
            Expr::Instruction(v) => write!(f, "inst {v}"),
            Expr::Macro(var, args) => {
                let mut str = format!("macro {var}");
                for arg in args {
                    str += &format!(" {arg}");
                }
                write!(f, "{str}")
            }
        }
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
    pub fn expect_kind(self, kind: ExprKind) -> Result<Self, ParseError> {
        if self.can_be(&kind) {
            Ok(self)
        } else {
            Err(ParseError::InvalidType(self.clone(), kind))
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
            (Expr::Macro(_,_), _) => true,
            (Expr::Arg(_), _) => true,
            (Expr::Len(_), ExprKind::Number) => true,

            (Expr::Line(_), ExprKind::JumpDest) => true, 
            (Expr::Label(_), ExprKind::JumpDest) => true,
            (Expr::Routine(_, _), ExprKind::JumpDest) => true,
            (Expr::Editing, ExprKind::JumpDest) => true,

            (Expr::Any, ExprKind::Item) => true,
            (Expr::None, ExprKind::Item) => true,

            (Expr::Recv(_), ExprKind::Number) => true,
            (Expr::Recv(_), ExprKind::Bool) => true,
            (Expr::Drone(_), ExprKind::Drone) => true,
            (Expr::Wall, ExprKind::Bool) => true,

            (Expr::Position(_), ExprKind::Position) => true,
            
            (Expr::Direction(_), ExprKind::Direction) => true,
            (Expr::Rotation(_), ExprKind::Direction) => true,
            (Expr::Item(_), ExprKind::Item) => true,
            (Expr::String(_), ExprKind::Item) => true,

            (Expr::Expr(_), ExprKind::Expr) => true,
            (Expr::Instruction(_), ExprKind::Instruction) => true,

            _ => false
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvalExpr {
    None, Any,
    Bool(bool),
    Number(i32),
    String(String),
    Expr(Expr),
    Instruction(Instruction),
    Position(Position),
    Direction(Direction),
    JumpDest(JumpDest),
    Drone(DroneId),
    Item(ResolvedItem),
}
impl EvalExpr {
    pub fn to_expr(self) -> Expr {
        match self {
            EvalExpr::None => Expr::None,
            EvalExpr::Any => Expr::Any,
            EvalExpr::Bool(v) => Expr::Bool(v),
            EvalExpr::Number(v) => Expr::Number(v),
            EvalExpr::String(v) => Expr::String(v),
            EvalExpr::Expr(expr) => Expr::Expr(Box::new(expr)),
            EvalExpr::Instruction(inst) => Expr::Instruction(Box::new(inst)),
            EvalExpr::Position(pos) => Expr::Position(PositionExpr::Coord(pos)),
            EvalExpr::Direction(dir) => Expr::Direction(DirectionExpr::World(dir)),
            EvalExpr::JumpDest(dest) => {
                match dest {
                    JumpDest::Line(line, rtn) => todo!(),
                    JumpDest::Label(label, rtn) => todo!(),
                    JumpDest::Routine(rtn, line) => todo!(),
                }
            },
            EvalExpr::Drone(v) => Expr::Drone(Box::new(Expr::Number(v.num()))),
            EvalExpr::Item(v) => {
                match v.id {
                    Some(id) => Expr::Item(Box::new(Expr::String(id))),
                    None => Expr::Any,
                }
            },
        }
    }
}
impl Display for EvalExpr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use EvalExpr::*;
        match self {
            None => write!(f, "none"),
            Any => write!(f, "any"),
            Bool(v) => write!(f, "{v}"),
            Number(v) => write!(f, "{v}"),
            String(v) => write!(f, "\"{v}\""),
            Direction(v) => write!(f, "{v}"),
            Position(v) => write!(f, "{v}"),
            JumpDest(v) => write!(f, "{v}"),
            Item(v) => write!(f, "{v:?}"),
            Drone(v) => write!(f, "drone {v}"),
            Expr(v) => write!(f, "expr {v}"),
            Instruction(v) => write!(f, "inst {v}"),
        }
    }
}

pub trait Expect<T> {
    fn expect(self) -> Result<T, RuntimeError>;
}

macro_rules! impl_expect {
    ($ty:ty, $pat:ident) => {
        impl Expect<$ty> for EvalExpr {
            fn expect(self) -> Result<$ty, RuntimeError> {
                use EvalExpr::*;
                match self {
                    $pat(val) => Ok(val),
                    other => Err(RuntimeError::InvalidType(other, ExprKind::$pat))
                }
            }
        }
    }
}

impl_expect!(bool, Bool);
impl_expect!(i32, Number);
impl_expect!(String, String);
impl_expect!(DroneId, Drone);
impl_expect!(Expr, Expr);
impl_expect!(Instruction, Instruction);
impl_expect!(Position, Position);
impl_expect!(Direction, Direction);

impl Expect<JumpDest> for EvalExpr {
    fn expect(self) -> Result<JumpDest, RuntimeError> {
        match self {
            EvalExpr::JumpDest(val) => Ok(val),
            // EvalExpr::String(label) => Ok(JumpDest::Label(label, ?)),
            // EvalExpr::Number(line) => Ok(JumpDest::Line(line, ?)),
            other => Err(RuntimeError::InvalidType(other, ExprKind::JumpDest))
        }
    }
}
impl Expect<ResolvedItem> for EvalExpr {
    fn expect(self) -> Result<ResolvedItem, RuntimeError> {
        match self {
            EvalExpr::Item(val) => Ok(val),
            EvalExpr::String(name) => Ok(ResolvedItem{ id:Some(name), count:None }),
            EvalExpr::Any => Ok(ResolvedItem{ id:None, count:None }),
            other => Err(RuntimeError::InvalidType(other, ExprKind::Item))
        }
    }
}

#[derive(Clone, Default)]
pub struct EvalContext<'a> {
    pub camera: Option<&'a Camera>,
    pub origin: Option<&'a Position>,
    pub drone: Option<DroneId>,
    pub routine: Option<RoutineId>,
    pub variables: VarMemory,
    pub args: Vec<EvalExpr>,
}
impl<'a> EvalContext<'a> {
    pub fn camera(&self) -> Result<&Camera, RuntimeError> {
        self.camera.ok_or(RuntimeError::Context(ContextError::Camera))
    }
    pub fn origin(&self) -> Result<&Position, RuntimeError> {
        self.origin.ok_or(RuntimeError::Context(ContextError::Origin))
    }
    pub fn drone(&self) -> Result<DroneId, RuntimeError> {
        self.drone.ok_or(RuntimeError::Context(ContextError::Drone))
    }
    pub fn routine(&self) -> Result<RoutineId, RuntimeError> {
        self.routine.ok_or(RuntimeError::Context(ContextError::Routine))
    }
    pub fn arg(&self, idx: usize) -> Result<&EvalExpr, RuntimeError> {
        self.args.get(idx).ok_or(RuntimeError::Context(ContextError::Arg(idx)))
    }
}

pub fn eval_expr_prim(expr: Expr) -> Result<EvalExpr, ParseError> {
    use self::Expr::*;
    let eval = match expr {
        Bool(val) => EvalExpr::Bool(val),
        Number(val) => EvalExpr::Number(val),
        String(val) => EvalExpr::String(val),
        Direction(DirectionExpr::World(dir)) => EvalExpr::Direction(dir),
        Position(PositionExpr::Coord(pos)) => EvalExpr::Position(pos),
        _ => return Err(ParseError::Menu),
    };
    Ok(eval)
}

impl GameState<'_> {
    pub fn eval_expr(&self, expr: Expr, context: &EvalContext) -> Result<EvalExpr, RuntimeError> {
        let raw = self.eval_expr_raw(expr, context)?;
        match raw {
            // Recursively evaluate nested lazy expressions
            EvalExpr::Expr(expr) => self.eval_expr(expr, context),
            other => Ok(other)
        }
    }

    pub fn eval_expr_raw(&self, expr: Expr, context: &EvalContext) -> Result<EvalExpr, RuntimeError> {
        use self::Expr::*;
        let eval = match expr {
            Bool(val) => EvalExpr::Bool(val),
            Number(val) => EvalExpr::Number(val),
            String(val) => EvalExpr::String(val),

            Direction(val) => {
                match val {
                    DirectionExpr::World(dir) => EvalExpr::Direction(dir),
                    DirectionExpr::Relative(dir) => {
                        let drone = self.get_drone(context.drone()?)?;
                        let dir = drone.direction.relative(&dir);
                        EvalExpr::Direction(dir)
                    }
                }
            }
            Rotation(rot) => {
                let drone: &crate::drone::Drone = self.get_drone(context.drone()?)?;
                let dir = drone.direction.turn(&rot);
                EvalExpr::Direction(dir)
            }
            Item(expr) => {
                let item = self.eval_expr(*expr, context)?.expect()?;
                EvalExpr::Item(ResolvedItem{id:Some(item), count:Option::None})
            }
            Count(count, item) => {
                let count: i32 = self.eval_expr(*count, context)?.expect()?;
                let item = self.eval_expr(*item, context)?.expect()?;
                EvalExpr::Item(ResolvedItem{count:Some(count as u32), ..item})
            }
            Position(pos) => {
                match pos {
                    PositionExpr::Coord(pos) => EvalExpr::Position(pos),
                    PositionExpr::Cursor => EvalExpr::Position(context.camera()?.cursor.clone()),
                    PositionExpr::Target(expr) => {
                        let id = self.eval_expr(*expr, context)?.expect()?;
                        let drone = self.get_drone(id)?;
                        EvalExpr::Position(drone.pos.clone())
                    }
                    PositionExpr::Position(x, y) => {
                        let x = self.eval_expr(*x, context)?.expect()?;
                        let y = self.eval_expr(*y, context)?.expect()?;
                        EvalExpr::Position(crate::world::Position{x, y})
                    }
                    PositionExpr::Direction(dir, distance) => {
                        let dir = self.eval_expr(*dir, context)?.expect()?;
                        let distance = self.eval_expr(*distance, context)?.expect()?;
                        let origin = context.origin()?;
                        EvalExpr::Position(origin.direction(dir, distance))
                    }
                }
            }
            Wall => {
                let id = context.drone()?;
                let drone = self.get_drone(id)?;
                let pos = drone.direction.forward(context.origin()?, 1);
                let tile = self.world.get_tile(&pos);
                let is_wall = matches!(tile, Tile::Wall);
                EvalExpr::Bool(is_wall)
            }
            Editing => {
                let Some(rtn) = self.editing_routine else {
                    return Err(RuntimeError::NotEditingRoutine);
                };
                EvalExpr::JumpDest(JumpDest::Routine(rtn, Option::None))
            },

            UnOp(expr, op) => {
                let operand = self.eval_expr(*expr, context)?;

                match (operand, op) {
                    (EvalExpr::Bool(val), Operator::Not) => EvalExpr::Bool(!val),
                    (EvalExpr::Number(val), Operator::Sub) => EvalExpr::Number(-val),
                    (EvalExpr::Number(val), Operator::Sqrt) => EvalExpr::Number((val as f64).sqrt().round() as i32),
                    (EvalExpr::Number(val), Operator::Sin) => EvalExpr::Number((val as f64).sin().round() as i32),
                    (EvalExpr::Number(val), Operator::Cos) => EvalExpr::Number((val as f64).cos().round() as i32),
                    (EvalExpr::Number(val), Operator::Tan) => EvalExpr::Number((val as f64).tan().round() as i32),

                    (operand, op) => return Err(RuntimeError::InvalidUnOp(operand, op))
                }
            },
            BinOp(lhs, op, rhs) => {
                let lhs = self.eval_expr(*lhs, context)?;

                match &lhs {
                    // Bools
                    EvalExpr::Bool(elhs) => {
                        match op {
                            Operator::Or => {
                                if !elhs {
                                    EvalExpr::Bool(false)
                                } else {
                                    let rhs = self.eval_expr(*rhs, context)?.expect()?;
                                    EvalExpr::Bool(rhs)
                                }   
                            }
                            Operator::And => {
                                if *elhs {
                                    EvalExpr::Bool(true)
                                } else {
                                    let rhs = self.eval_expr(*rhs, context)?.expect()?;
                                    EvalExpr::Bool(rhs)
                                }   
                            }
                            Operator::Eq => {
                                let rhs: bool = self.eval_expr(*rhs, context)?.expect()?;
                                EvalExpr::Bool(*elhs == rhs)  
                            }
                            other => {
                                let rhs = self.eval_expr(*rhs, context)?;
                                return Err(RuntimeError::InvalidBinOp(lhs, other, rhs))
                            }
                        }
                    }

                    // Strings
                    EvalExpr::String(elhs) => {
                        let rhs = self.eval_expr(*rhs, context)?;
                        let erhs: std::string::String = rhs.clone().expect()?;
                        
                        match op {
                            Operator::Add => {
                                EvalExpr::String(format!{"{elhs}{erhs}"})
                            }
                            other => return Err(RuntimeError::InvalidBinOp(lhs, other, rhs))
                        }
                    }

                    // Numbers
                    EvalExpr::Number(elhs) => {
                        let rhs = self.eval_expr(*rhs, context)?;
                        let erhs: i32 = rhs.clone().expect()?;

                        match op {
                            Operator::Add => EvalExpr::Number(elhs.wrapping_add(erhs)),
                            Operator::Sub => EvalExpr::Number(elhs.wrapping_sub(erhs)),
                            Operator::Mul => EvalExpr::Number(elhs.wrapping_mul(erhs)),
                            Operator::Div => EvalExpr::Number(elhs.checked_div(erhs).ok_or(RuntimeError::DivideByZero)?),
                            Operator::Mod => EvalExpr::Number(elhs.wrapping_rem(erhs)),
                            
                            Operator::Eq => EvalExpr::Bool(*elhs == erhs),
                            Operator::Neq => EvalExpr::Bool(*elhs != erhs),
                            Operator::Gt => EvalExpr::Bool(*elhs > erhs),
                            Operator::Gte => EvalExpr::Bool(*elhs >= erhs),
                            Operator::Lt => EvalExpr::Bool(*elhs < erhs),
                            Operator::Lte => EvalExpr::Bool(*elhs <= erhs),

                            other => return Err(RuntimeError::InvalidBinOp(lhs, other, rhs))
                        }
                    }

                    EvalExpr::None => {
                        let rhs = self.eval_expr(*rhs, context)?;
                        match op {
                            Operator::Eq => EvalExpr::Bool(matches!(rhs, EvalExpr::None)),
                            Operator::Neq => EvalExpr::Bool(!matches!(rhs, EvalExpr::None)),
                            
                            other => return Err(RuntimeError::InvalidBinOp(lhs, other, rhs))
                        }
                    }

                    _ => {
                        let rhs = self.eval_expr(*rhs, context)?;
                        return Err(RuntimeError::InvalidBinOp(lhs, op, rhs))
                    }
                }
            }

            Any => EvalExpr::Any,
            None => EvalExpr::None,

            Len(var) => {
                let idx = self.eval_expr(*var, context)?.expect()?;
                let var = context.variables.get_stack(&idx);
                let len = var.map_or(0,|s| s.len());
                EvalExpr::Number(len as i32)
            }

            Arg(idx) => {
                let idx: i32 = self.eval_expr(*idx, context)?.expect()?;
                if idx < 0 {
                    return Err(RuntimeError::ExpectedUnsigned(idx));
                }
                let value = context.arg(idx as usize)?;
                value.clone()
            }
            Macro(var, args) => {
                let (is_global, var) = match *var {
                    variable::Variable::Global(expr) => (true, self.eval_expr(expr, context)?.expect()?),
                    variable::Variable::Local(expr) => (false, self.eval_expr(expr, context)?.expect()?),
                };
                let var = if is_global {
                    self.get_global(&var)?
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
                self.eval_expr(var, &context)?
            }

            Variable(var) => {
                let (is_global, var) = match *var {
                    variable::Variable::Global(expr) => (true, self.eval_expr(expr, context)?.expect()?),
                    variable::Variable::Local(expr) => (false, self.eval_expr(expr, context)?.expect()?),
                };

                let value = if is_global {
                    self.get_global(&var)?
                } else {
                    context.variables.get(&var).ok_or(RuntimeError::NoSuchVariable(var))?
                };
                value.clone()
            }

            Line(expr) => EvalExpr::JumpDest(JumpDest::Line(Expect::<i32>::expect(self.eval_expr(*expr, context)?)? as usize, context.routine()?)),
            Label(expr) => EvalExpr::JumpDest(JumpDest::Label(self.eval_expr(*expr, context)?.expect()?, context.routine()?)),
            Routine(expr, line_expr) => {
                let rtn = Expect::<i32>::expect(self.eval_expr(*expr, context)?)? as usize;
                let ln = if let Some(expr) = line_expr {
                    Some(Expect::<i32>::expect(self.eval_expr(*expr, context)?)? as usize)
                } else {
                    Option::None
                };
                EvalExpr::JumpDest(JumpDest::Routine(rtn, ln))
            }
            
            Signal => {
                let origin = context.origin()?;
                let Some(signals) = self.signals.get(origin) else {
                    return Ok(EvalExpr::None);
                };
                let strongest = signals.iter()
                        .max_by(|a,b| a.end.cmp(&b.end))
                        .map(|s| {
                            let SignalId::Signal(num) = s.id else { return EvalExpr::None };
                            EvalExpr::Number(num as i32)
                        });
                strongest.unwrap_or(EvalExpr::None)
            }
            Recv(signal) => {
                let signal = Expect::<i32>::expect(self.eval_expr(*signal, context)?)?;
                let signal = SignalId::Signal(signal as u32);
                let origin = context.origin()?;
                let found = self.signals.get(origin)
                    .map(|p| p.iter().any(|s| s.id == signal))
                    .is_some();
                EvalExpr::Bool(found)
            },

            Drone(expr) => EvalExpr::Drone(DroneId::Drn(Expect::<i32>::expect(self.eval_expr(*expr, context)?)? as u32)),

            Expr(expr) => EvalExpr::Expr(*expr),
            Instruction(inst) => EvalExpr::Instruction(*inst),
        };
        Ok(eval)
    }
}