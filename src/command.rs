use std::{fmt, fs::File, io::Read, iter::Peekable, ops::Mul, vec::IntoIter};

use serde::{Deserialize, Serialize};

use crate::{
    command::ParseError::NoCommand, drone::{Direction, DroneAction, DroneGroupId, DroneId, DroneOrder, Rotation}, gamestate::{GameState, Registry, RegistryError, Tick}, item::{ItemId, ItemStack}, lang::expression::{Expr, ExprKind}, routine::{self, JumpDest, Order, Routine, RoutineId, RoutineVariable, SignalId, VariableDefinitions}, serialize::{self, SaveError, SerializeKind}, terminal::{Camera, Lines, UiState}, world::{Path, Position, Tile}
};

#[derive(Debug)]
pub enum ParseError {
    NoCommand, NoOrder, NoArg, TooManyArgs(String),
    EOF(&'static str),
    InvalidCommand(String),InvalidOrder(String),InvalidExpression(String),
    InvalidName(String),
    Unexpected(Expression, String),
    Runtime(Box<RuntimeError>),
    InvalidJumpDest(JumpDest),
    InvalidType(Box<Expr>, ExprKind),
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ParseError::*;
        match self {
            NoCommand => write!(f, "INPUT VALID COMMAND"),
            EOF(during) => write!(f, "EXPECTED NEXT DURING {}", during),
            NoOrder => write!(f, "ORDER MISSING"),
            NoArg => write!(f, "ARGUMENT MISSING"),
            InvalidCommand(invalid) => write!(f, "INVALID COMMAND: {}", invalid),
            InvalidOrder(invalid) => write!(f, "INVALID ORDER: {}", invalid),
            InvalidExpression(invalid) => write!(f, "INVALID EXPRESSION: {}", invalid),
            InvalidName(invalid) => write!(f, "INVALID NAME: {}", invalid),
            TooManyArgs(arg) => write!(f, "UNEXPECTED ARGS FROM: {}", arg),
            Unexpected(invalid, expected) => write!(f, "UNEXPECTED ARGUMENT: {}; EXPECTED {}", invalid, expected.to_uppercase()),
            Runtime(err) => write!(f, "{}", *err),
            InvalidJumpDest(dest) => write!(f, "INVALID JUMP DEST: {}", dest),
            InvalidType(expr, expected) => write!(f, "'{}' can not be of type: {}", *expr, expected),
        }
    }
}

#[derive(Debug)]
pub enum RuntimeError {
    BatteryLow,
    NoSuchDrone(DroneId),
    NoSuchRoutine(RoutineId),
    NoSuchGroup(DroneGroupId),
    NoHeldItem(DroneId),
    InvalidPosition(Position),
    ////InvalidPath(Path),
    NameNotFound(String),
    LabelNotFound(String),
    AlreadyExistsLabel(String),
    AlreadyExistsRoutine(RoutineId),
    StackOverflow(RoutineVariable),
    Parse(ParseError),
    Save(SaveError),
    Registry(RegistryError),
    Context(ContextError),
    Runtime(crate::lang::error::RuntimeError),
    RoutineIndexOOB(usize),
    DestinationWall(Position),
    DestinationFull(Position),
    ItemIdMismatch(ItemId, ItemId),
    TileUnknown(Position),
    Throw(String),
    FileNotFound(String),
    OOB(RoutineId, usize),
    NoRoutine(DroneId),
    MissingAttribute(ItemStack, String),
}
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use RuntimeError::*;
        match self {
            BatteryLow => write!(f, "BATTERY HAS DIED"),
            NoSuchDrone(id) => write!(f, "DRONE DOES NOT EXIST: {}", *id),
            NoSuchRoutine(id) => write!(f, "ROUTINE DOES NOT EXIST: {}", *id),
            NoSuchGroup(id) => write!(f, "GROUP DOES NOT EXIST: {}", *id),
            NoHeldItem(id) => write!(f, "DRONE {} IS NOT HOLDING ITEM", *id),
            AlreadyExistsRoutine(id) => write!(f, "ROUTINE ALREADY EXISTS: {}", *id),
            StackOverflow(var) => write!(f, "VARIABLE {} OVERFLOWED ITS STACK OF SIZE 32", var),
            InvalidPosition(position) => write!(f, "INVALID POSITION: ({},{})", position.x, position.y),
            //InvalidPath(path) => write!(f, "INVALID PATH: {}", todo!()),
            NameNotFound(name) => write!(f, "NAME NOT FOUND: {}", name),
            LabelNotFound(name) => write!(f, "LABEL NOT FOUND: {}", name),
            AlreadyExistsLabel(name) => write!(f, "LABEL ALREADY EXISTS: {}", name),
            Parse(err) => write!(f, "{}", err),
            Save(err) => write!(f, "{}", err),
            Runtime(err) => write!(f, "{err}"),
            Registry(err) => write!(f, "{}", err),
            Context(err) => write!(f, "{}", err),
            RoutineIndexOOB(index) => write!(f, "{} OUT OF BOUNDS", index),
            DestinationWall(pos) => write!(f, "{} IS A WALL", pos),
            DestinationFull(pos) => write!(f, "{} IS FULL", pos),
            ItemIdMismatch(expected, invalid) => write!(f, "EXPECTED ITEM {}, GOT ITEM {}", expected, invalid),
            TileUnknown(pos) => write!(f, "{} IS UNKNOWN", pos),
            Throw(message) => write!(f, "{}", message),
            FileNotFound(file) => write!(f, "FILE NOT FOUND: {}", file),
            OOB(routine, line) => write!(f, "LINE {} OUT OF BOUNDS FOR ROUTINE {}", line, routine),
            NoRoutine(drone) => write!(f, "DRONE {} HAS NO ROUTINE SET", drone),
            MissingAttribute(item, expected) => write!(f, "ITEM MISSING ATTRIBUTE: {}", expected),
        }
    }
}
impl std::error::Error for RuntimeError {}

impl From<ParseError> for RuntimeError {
    fn from(value: ParseError) -> Self {
        RuntimeError::Parse(value)
    }
}
impl From<SaveError> for RuntimeError {
    fn from(value: SaveError) -> Self {
        RuntimeError::Save(value)
    }
}
impl From<RegistryError> for RuntimeError {
    fn from(value: RegistryError) -> Self {
        RuntimeError::Registry(value)
    }
}
impl From<ContextError> for RuntimeError {
    fn from(value: ContextError) -> Self {
        RuntimeError::Context(value)
    }
}

#[derive(Debug, Clone)]
pub enum ContextError {
    Drone, 
    Camera,
    Origin,
    Variable(RoutineVariable),
}
impl fmt::Display for ContextError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ContextError::*;
        match self {
            Drone => write!(f, "NOT A CONTEXT WITH DRONE INFO"),
            Camera => write!(f, "NOT A CONTEXT WITH CAMERA INFO"),
            Origin => write!(f, "NOT A CONTEXT WITH ORIGIN POINT"),
            Variable(var) => write!(f, "UNDEFINED VARIABLE: {}", var),
        }
    }
}

pub enum ParsedCommand {
    Jump(DroneProvider, JumpDestProvider),
    Order(DroneProvider, OrderProvider),
    Define(DroneProvider, RoutineVariable, Expression),

    Select(DroneProvider),
    GroupAdd(DroneProvider, DroneGroupId),
    GroupRemove(DroneProvider, DroneGroupId),
    Name(Expression, String),

    Send(SignalProvider, PositionProvider),

    RoutineStartEdit(RoutineId),
    RoutineEdit(RoutineEditCommand),
    RoutineCreate,
    RoutineDelete(RoutineId),

    Cam(CamCommand),
    View(ViewCommand),
    
    Import(String),
    Save(String),
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum CommandVariable {
    Drone(StringProvider),
    Global(StringProvider),
}
impl fmt::Display for CommandVariable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use CommandVariable::*;
        match self {
            Drone(var) => write!(f, "var {}", var),
            Global(var) => write!(f, "global {}", var),
        }
    }
}
impl CommandVariable {
    pub fn as_str(&self) -> &str {
        use CommandVariable::*;
        match self {
            Drone(var) | Global(var) => match var {
                StringProvider::String(string) => string.as_str(),
                StringProvider::Variable(var) => var.as_str(),
            }
        }
    }
}

#[derive(Default)]
pub enum ViewCommand {
    Routine(RoutineId),
    DroneOrder(DroneId),
    #[default] Default,
    Help,
}

pub enum RoutineEditCommand {
    Finish,
    Remove(Option<usize>),
    Add(Option<usize>, OrderProvider),
    Replace(usize, OrderProvider),

    LabelAdd(Option<usize>, String),
    LabelRemove(String),
}

pub enum CamCommand {
    Move(PositionProvider), 
    Cursor(PositionProvider),
    Mode, 
    Speed(u8),
}

pub type Tokens = Peekable<IntoIter<String>>;

pub static COMMAND_KEYWORDS: &[&str] = &[
    "drone", "routine", "do", "signal", "move", "order",
    "pos", "name", "loop", "if", "battery", "cam", "recieve", "send",
    "add", "insert", "finish", "remove", "edit", "create", "replace",
    "help", "cursor", "getpos", "target", "define", "var",
    "operation", "global", "setroutine", "import", "view", "help",
    "widdershins", "clockwise",
];

pub static OPERATORS: &[&str] = &[
    "+", "-", "*", "/", "%", "^",
    ".&", ".|", ".^", ".<<", ".>>"
];

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum Operator {
    Add, Sub,
    Mul, Div, 
    Mod, Exp, 

    BAnd, BOr, BXor,
    BShl, BShr, 
}
impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Operator::*;
        match self {
            Add => write!(f,"+"),
            Sub => write!(f,"-"),
            Mul => write!(f,"*"),
            Div => write!(f,"/"),
            Mod => write!(f,"%"),
            Exp => write!(f,"^"),
            BAnd => write!(f,".&"),
            BOr => write!(f,".|"),
            BXor => write!(f,".^"),
            BShl => write!(f,".<<"),
            BShr => write!(f,".>>"),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum NumberProvider {
    Num(i64),
    Distance(PositionProvider, PositionProvider),
    Battery,
    Operation(Box<NumberProvider>, Operator, Box<NumberProvider>),
    Variable(CommandVariable),
}
impl fmt::Display for NumberProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use NumberProvider::*;
        match self {
            Num(val) => write!(f, "{}", val),
            Distance(pos1, pos2) => write!(f, "{}->{}", pos1, pos2),
            Battery => write!(f, "Battery"),
            Variable(var) => write!(f, "{}", var),
            Operation(num1, op, num2) => write!(f, "{} {} {}", num1, op, num2),
            _ => todo!()
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum OrderProvider {
    Order(Order),
    OrderOf(DroneProvider),
    Variable(CommandVariable),
}
impl fmt::Display for OrderProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use OrderProvider::*;
        match self {
            Order(ord) => write!(f, "{}", ord),
            OrderOf(drone) => write!(f, "Order of drone {}", drone),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum JumpDestProvider {
    Dest(JumpDest),
    DestOf(DroneProvider),
    Label(StringProvider),
    Variable(CommandVariable),
}
impl fmt::Display for JumpDestProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use JumpDestProvider::*;
        match self {
            Dest(ord) => write!(f, "{}", ord),
            DestOf(drone) => write!(f, "Order of drone {}", drone),
            Label(label) => write!(f, "Label {}", label),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum ItemProvider {
    Name(StringProvider),
    Id(ItemId),
    All,
    Resolved(ResolvedItem),
    HeldItem(DroneProvider),
    MinCount(NumberProvider, Box<ItemProvider>),
    Variable(CommandVariable),
}
impl fmt::Display for ItemProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ItemProvider::*;
        match self {
            Name(name) => write!(f, "{}", name),
            Id(id) => write!(f, "Item {}", id),
            HeldItem(id) => write!(f, "Held item of drone {}", id),
            Resolved(item) => write!(f, "{:?} item {:?}", item.count, item.id),
            All => write!(f, "All items"),
            MinCount(count, item) => write!(f, "up to {} of {}", count, item),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct ResolvedItem {
    pub id: Option<ItemId>,
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    LT(NumberProvider, NumberProvider),
    LTE(NumberProvider, NumberProvider),
    Equal(NumberProvider, NumberProvider),
    Not(Box<Condition>),
    Or(Box<Condition>, Box<Condition>),
    And(Box<Condition>, Box<Condition>),
    Bool(bool),
    Recieve(SignalProvider),
    IsTile(PositionProvider, Tile),
    OrderMatches(Box<OrderProvider>, Box<OrderProvider>),
    Has(ItemProvider),
    Variable(CommandVariable),
}
impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Condition::*;
        match self {
            LT(n1,n2) => write!(f, "({} < {})", n1, n2),
            LTE(n1,n2) => write!(f, "({} <= {})", n1, n2),
            Equal(n1,n2) => write!(f, "({} == {})", n1, n2),
            Not(cond) => write!(f, "!{}", *cond),
            And(cond1, cond2) => write!(f, "({} && {})", cond1, cond2),
            Or(cond1, cond2) => write!(f, "({} or {})", cond1, cond2),
            Bool(val) => write!(f, "{}", val),
            Recieve(signal) => write!(f, "Recieve {}", signal),
            IsTile(pos, tile) => write!(f, "Is {:?} at {}", tile, pos),
            OrderMatches(ord1, ord2) => write!(f, "Orders match: {}, {}", *ord1, *ord2),
            Has(item) => write!(f, "Has {}", item),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize, Default)]
pub enum PositionProvider {
    Coord(Position),
    Vec(Position),
    DirVec(Position),
    Target(DroneProvider),
    #[default] Cursor,

    Variable(CommandVariable),
}
impl fmt::Display for PositionProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use PositionProvider::*;
        match self {
            Coord(pos) => write!(f, "{}", pos),
            Vec(pos) => write!(f, "<{}, {}>", pos.x, pos.y),
            Target(id) => write!(f, "Drone {}", id),
            Cursor => write!(f, "Cursor"),
            Variable(var) => write!(f, "{}", var),
            DirVec(vec) => write!(f, "<{} astarboard, {} ahead>", vec.x, vec.y),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum DroneProvider {
    Id(DroneId),
    Myself,
    At(Box<PositionProvider>),
    AnyFromGroup(DroneGroupId),
    Selected,
    Variable(CommandVariable),
}
impl fmt::Display for DroneProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use DroneProvider::*;
        match self {
            Id(id) => write!(f, "Drone {}", id),
            Selected => write!(f, "Selected"),
            At(pos) => write!(f, "Drone at {}", *pos),
            AnyFromGroup(group) => write!(f, "Any from {}", group),
            Variable(var) => write!(f, "{}", var),
            _ => todo!()
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum SignalProvider {
    Signal(SignalId),
    Drone(DroneProvider),
    Cancer,
    None,
    Variable(CommandVariable)
}
impl fmt::Display for SignalProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use SignalProvider::*;
        match self {
            Signal(id) => write!(f, "Signal {}", id),
            Drone(id) => write!(f, "ID: {} Signal", id),
            Cancer => write!(f, "CANCER SIGNAL"),
            None => write!(f, "None"),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum DirectionProvider {
    Rotation(Rotation),
    Direction(Direction),
    Variable(CommandVariable)
}
impl fmt::Display for DirectionProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use DirectionProvider::*;
        match self {
            Rotation(r) => write!(f, "{}", r),
            Direction(r) => write!(f, "{}", r),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum StringProvider {
    String(String),
    Variable(Box<CommandVariable>)
}
impl fmt::Display for StringProvider {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use StringProvider::*;
        match self {
            String(r) => write!(f, "{}", r),
            Variable(var) => write!(f, "{}", var),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub enum Expression {
    Order(OrderProvider),
    Dest(JumpDestProvider),
    Position(PositionProvider),
    Signal(SignalProvider),
    Direction(DirectionProvider),
    Number(NumberProvider),
    Item(ItemProvider),
    String(StringProvider),
    Bool(bool),
    Drone(DroneProvider),
    DroneGroup(DroneGroupId),
    None, Any,
    Condition(Condition),
    Variable(CommandVariable),
    Array(Vec<Expression>),
}
impl fmt::Display for Expression {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use Expression::*;
        match self {
            Order(val) => write!(f, "{}", val),
            Dest(dest) => write!(f, "{}", dest),
            Position(val) => write!(f, "{}", val),
            Signal(val) => write!(f, "{}", val),
            Direction(val) => write!(f, "{}", val),
            Number(val) => write!(f, "{}", val),
            String(val) => write!(f, "{}", val),
            Bool(val) => write!(f, "{}", val),
            Item(val) => write!(f, "{}", val),
            Drone(val) => write!(f, "Drone {}", val),
            DroneGroup(val) => write!(f, "Drone Group {}", val),
            None => write!(f, "None"),
            Any => write!(f, "Any"),
            Condition(val) => write!(f, "{}", val),
            Variable(val) => write!(f, "{}", val),
            Array(expressions) => todo!(),
        }
    }
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub enum OrderKind {
    NoOp,
    Wait,
    While,
    Move,
    Goto,
    Switch,
    Scan,
}

const WHITESPACE: &[char] = &[
    ' ', ',', '(', ')', '{', '}', '\n', '\t', ';', ':', '\r', '#',
];

pub fn tokenize(command: String) -> Tokens {
    let lower = command.to_lowercase();
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote = false;

    for c in lower.chars() {
        if c == '\"' {
            quote = !quote;
            continue
        }

        if !quote && WHITESPACE.contains(&c) {
            if !token.is_empty() {
                tokens.push(token.clone());
                token.clear();
            }
            continue
        }

        token.push(c);
    }

    if !token.is_empty() {
        tokens.push(token.clone());
    }

    tokens.into_iter().peekable()
}

impl Expression {
    pub fn expect_pos(self, loc: &str) -> Result<PositionProvider, ParseError> {
        match self {
            Expression::Position(val) => Ok(val),
            Expression::Variable(var) => Ok(PositionProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_num(self, loc: &str) -> Result<NumberProvider, ParseError> {
        match self {
            Expression::Number(val) => Ok(val),
            Expression::Variable(var) => Ok(NumberProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_drone(self, loc: &str) -> Result<DroneProvider, ParseError> {
        match self {
            Expression::Drone(val) => Ok(val),
            Expression::Variable(var) => Ok(DroneProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_string(self, loc: &str) -> Result<StringProvider, ParseError> {
        match self {
            Expression::String(val) => Ok(val),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_item(self, loc: &str) -> Result<ItemProvider, ParseError> {
        match self {
            Expression::Item(val) => Ok(val),
            Expression::Variable(var) => Ok(ItemProvider::Variable(var)),
            Expression::Any => Ok(ItemProvider::All),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_order(self, loc: &str) -> Result<OrderProvider, ParseError> {
        match self {
            Expression::Order(val) => Ok(val),
            Expression::Variable(var) => Ok(OrderProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_jump_dest(self, loc: &str) -> Result<JumpDestProvider, ParseError> {
        match self {
            Expression::Dest(val) => Ok(val),
            Expression::Variable(var) => Ok(JumpDestProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }
    
    pub fn expect_direction(self, loc: &str) -> Result<DirectionProvider, ParseError> {
        match self {
            Expression::Direction(val) => Ok(val),
            Expression::Variable(var) => Ok(DirectionProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

    pub fn expect_signal(self, loc: &str) -> Result<SignalProvider, ParseError> {
        match self {
            Expression::Signal(val) => Ok(val),
            Expression::None => Ok(SignalProvider::None),
            Expression::Variable(var) => Ok(SignalProvider::Variable(var)),
            invalid => Err(ParseError::Unexpected(invalid, loc.into()))
        }
    }

}

pub fn parse_expression(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<Expression, ParseError> {
    let expr = match tokens.next() {
        None => return Err(ParseError::NoArg),
        Some(value) => match value.as_str() {
            "true" => Expression::Bool(true),
            "false" => Expression::Bool(false),
            "cursor" => {
                Expression::Position(PositionProvider::Cursor)
            }
            "cursorpos" => {
                Expression::Position(PositionProvider::Coord(camera.cursor.clone()))
            }
            "camerapos" => {
                Expression::Position(PositionProvider::Coord(camera.position.clone()))
            }
            "var" | "variable" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                Expression::Variable(CommandVariable::Drone(var))
            }
            "global" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                Expression::Variable(CommandVariable::Global(var))
            }
            "pos" | "position" => {
                let x = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "X coord".into()))
                };
                let y = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "Y coord".into()))
                };
                Expression::Position(PositionProvider::Coord(Position{x:x,y:y}))
            }
            "getpos" => {
                let pos = match parse_expression(tokens, game_state, camera)? {
                    Expression::Position(PositionProvider::Coord(pos)) => pos,
                    Expression::Position(PositionProvider::Cursor) => camera.cursor.clone(),
                    Expression::Position(PositionProvider::Target(id)) | Expression::Drone(id) => {
                        let context = &EvaluateContext {
                            camera: Some(camera), ..Default::default()
                        };
                        let id = game_state.evaluate_drone(&id, context).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                        let drone = game_state.get_drone(id).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                        drone.pos.clone()
                    },
                    invalid => return Err(ParseError::Unexpected(invalid, "target".into()))
                };
                Expression::Position(PositionProvider::Coord(pos))
            }
            "op" | "operation" => {
                use Operator::*;

                let num1 = parse_expression(tokens, game_state, camera)?.expect_num("Num 1")?;
                let op = match expect_next(tokens, "Operator")?.as_str() {
                    "+" => Add, "-" => Sub, "*" => Mul, "/" => Div, "%" => Mod, "^" => Exp,
                    ".&" => BAnd, ".|" => BOr, ".^" => BXor, ".<<" => BShl, ".>>" => BShr,
                    invalid => return Err(ParseError::Unexpected(Expression::String(StringProvider::String(invalid.into())), "Operator".into()))
                };
                let num2 = parse_expression(tokens, game_state, camera)?.expect_num("Num 2")?;

                Expression::Number(NumberProvider::Operation(Box::new(num1), op, Box::new(num2)))
            }
            "vec" | "vector" => {
                let x = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "delta X".into()))
                };
                let y = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "delta Y".into()))
                };
                Expression::Position(PositionProvider::Vec(Position{x:x,y:y}))
            }
            "ord" | "order" => Expression::Order(parse_order(tokens, game_state, camera)?),
            "up" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::Vec(Position{x:0,y:-dist}))
            }
            "down" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::Vec(Position{x:0,y:dist}))
            }
            "left" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::Vec(Position{x:-dist,y:0}))
            }
            "right" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::Vec(Position{x:dist,y:0}))
            }
            "ahead" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::DirVec(Position{x:0,y:-dist}))
            }
            "astern" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::DirVec(Position{x:0,y:dist}))
            }
            "aport" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::DirVec(Position{x:-dist,y:0}))
            }
            "astarboard" => {
                let dist = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "distance".into()))
                };
                Expression::Position(PositionProvider::DirVec(Position{x:dist,y:0}))
            }
            "clockwise" => Expression::Direction(DirectionProvider::Rotation(Rotation::Clockwise)),
            "widdershins" => Expression::Direction(DirectionProvider::Rotation(Rotation::Widdershins)),
            "north" => Expression::Direction(DirectionProvider::Direction(Direction::North)),
            "east" => Expression::Direction(DirectionProvider::Direction(Direction::East)),
            "south" => Expression::Direction(DirectionProvider::Direction(Direction::South)),
            "west" => Expression::Direction(DirectionProvider::Direction(Direction::West)),
            "tgt" | "target" => {
                let id = parse_expression(tokens, game_state, camera)?.expect_drone("Drone Id")?;
                Expression::Position(PositionProvider::Target(id))
            }
            "any" => Expression::Any,
            "none" => Expression::None,
            "itemname" => {
                let name = parse_expression(tokens, game_state, camera)?.expect_string("Item Name")?;
                Expression::Item(ItemProvider::Name(name))
            }
            "itemcount" => {
                let count = parse_expression(tokens, game_state, camera)?.expect_num("Item Count")?;
                let item = parse_expression(tokens, game_state, camera)?.expect_item("Item")?;
                Expression::Item(ItemProvider::MinCount(count, Box::new(item)))
            }
            "helditem" => {
                let drone = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
                Expression::Item(ItemProvider::HeldItem(drone))
            }
            "drone" => {
                let id = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as DroneId,
                    invalid => return Err(ParseError::Unexpected(invalid, "Drone Id".into()))
                };
                Expression::Drone(DroneProvider::Id(id))
            }
            "selected" => Expression::Drone(DroneProvider::Selected),
            "myself" => Expression::Drone(DroneProvider::Myself),
            "signal" => {
                let id = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => (val as u32).into(),
                    invalid => return Err(ParseError::Unexpected(invalid, "Signal Id".into()))
                };
                Expression::Signal(SignalProvider::Signal(id))
            }
            "idsignal" => {
                let id = parse_expression(tokens, game_state, camera)?.expect_drone("Drone Id")?;
                Expression::Signal(SignalProvider::Drone(id))
            }
            "nosignal" => Expression::Signal(SignalProvider::None),
            "group" => {
                let id = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as DroneGroupId,
                    invalid => return Err(ParseError::Unexpected(invalid, "Drone Group Id".into()))
                };
                Expression::DroneGroup(id)
            }
            "rtn" | "routine" => {
                let routine = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as RoutineId,
                    invalid => return Err(ParseError::Unexpected(invalid, "Routine Id".into()))
                };

                game_state.get_routine(routine).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                
                let line = if let Some(token) = tokens.peek() {
                    match token.as_str() {
                        "line" => {
                            tokens.next();
                            let line = match parse_expression(tokens, game_state, camera)? {
                                Expression::Number(NumberProvider::Num(val)) => val as usize,
                                invalid => return Err(ParseError::Unexpected(invalid, "Routine Line".into()))
                            };
                            game_state.get_order(routine, line, false).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                            Some(line)
                        }
                        _ => None
                    }
                } else { None };

                Expression::Dest(JumpDestProvider::Dest(JumpDest{routine:Some(routine), line}))
            }
            "line" => {
                let line = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as usize,
                    invalid => return Err(ParseError::Unexpected(invalid, "Routine Line".into()))
                };
                Expression::Dest(JumpDestProvider::Dest(JumpDest{routine:None, line:Some(line)}))
            }
            "label" => {
                let name = parse_expression(tokens, game_state, camera)?.expect_string("Label Name")?;
                Expression::Dest(JumpDestProvider::Label(name))
            }
            "battery" => Expression::Number(NumberProvider::Battery),
            "distance" => {
                let pos1 = parse_expression(tokens, game_state, camera)?.expect_pos("First position")?;
                let pos2 = parse_expression(tokens, game_state, camera)?.expect_pos("Second position")?;
                Expression::Number(NumberProvider::Distance(pos1, pos2))
            }
            "droneat" => {
                let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Position")?;
                Expression::Drone(DroneProvider::At(Box::new(pos)))
            }
            "unwrap" => {
                let name = expect_next(tokens, "name")?;
                if let Some(expr) = game_state.named_inputs.get(&name) {
                    expr.clone()
                } else {
                    return Err(ParseError::InvalidName(name))
                }
            }
            string => {
                if let Ok(num) = string.parse::<i64>() {
                    Expression::Number(NumberProvider::Num(num))
                } 
                else if game_state.named_inputs.contains_key(&string.to_string()) {
                    Expression::Variable(CommandVariable::Global(StringProvider::String(string.into())))
                }
                else {
                    Expression::String(StringProvider::String(string.into()))
                }
            }
        }
    };
    Ok(expr)
}

pub fn parse_order(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<OrderProvider, ParseError> {
    let order = match tokens.next() {
        None => return Err(ParseError::NoOrder),
        Some(keyword) => match keyword.as_str() {
            "orderof" => {
                let drone = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
                return Ok(OrderProvider::OrderOf(drone))
            }
            "move" => {
                let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Position")?;
                Order::Move(pos)
            }
            "turn" => {
                let dir = parse_expression(tokens, game_state, camera)?.expect_direction("Direction")?;
                Order::Turn(dir)
            }
            "wait" => {
                let ticks = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as Tick,
                    invalid => return Err(ParseError::Unexpected(invalid, "Num ticks".into()))
                };
                let end = game_state.tick + ticks;

                Order::Wait(ticks, end) 
            }
            "jump" => {
                let dest = parse_expression(tokens, game_state, camera)?.expect_jump_dest("Routine Destination")?;
                Order::Jump(dest)
            }
            "if" => {
                let cond = parse_condition(tokens, game_state, camera)?;
                let dest = parse_expression(tokens, game_state, camera)?.expect_jump_dest("Jump Destination")?;
                Order::If(cond, dest)
            }

            "define" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                let expr = parse_expression(tokens, game_state, camera)?;
                Order::Define(var, Box::new(expr))
            }
            "set" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                let expr = parse_expression(tokens, game_state, camera)?;
                Order::Set(var, Box::new(expr))
            }
            
            "pushdef" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                let expr = parse_expression(tokens, game_state, camera)?;
                Order::PushDef(var, Box::new(expr))
            }
            "push" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                let expr = parse_expression(tokens, game_state, camera)?;
                Order::PushSet(var, Box::new(expr))
            }
            "pop" => {
                let var = parse_expression(tokens, game_state, camera)?.expect_string("Variable name")?;
                Order::Pop(var)
            }

            "send" => {
                let signal = parse_expression(tokens, game_state, camera)?.expect_signal("Signal")?;
                Order::Send(signal)
            }
            "broadcast" => {
                let signal = parse_expression(tokens, game_state, camera)?.expect_signal("Signal")?;
                Order::Broadcast(signal)
            }

            "halt" => Order::Halt,
            "noop" => Order::NoOp,

            "charge" => Order::Act(DroneAction::Charge),
            "use" => {
                let item = parse_expression(tokens, game_state, camera)?.expect_item("Item")?;
                Order::Act(DroneAction::Use(item))
            }
            "pickup" => {
                let item = parse_expression(tokens, game_state, camera)?.expect_item("Item")?;
                Order::Act(DroneAction::PickUp(item))
            }
            "drop" => {
                let item = parse_expression(tokens, game_state, camera)?.expect_item("Item")?;
                Order::Act(DroneAction::Drop(item))
            }

            "throw" => {
                let error = parse_expression(tokens, game_state, camera)?.expect_string("error")?;
                Order::Throw(error)
            }
            invalid => return Err(ParseError::InvalidOrder(invalid.into()))
        }
    };
    Ok(OrderProvider::Order(order))
}

pub fn parse_condition(tokens:&mut Tokens, game_state: &GameState, camera: &Camera) -> Result<Condition, ParseError> {
    match tokens.peek().unwrap().as_str() {
        "!" | "not" => {
            tokens.next();
            return Ok(Condition::Not(Box::new(parse_condition(tokens, game_state, camera)?)))
        }
        "recieve" => {
            tokens.next();
            let signal = parse_expression(tokens, game_state, camera)?.expect_signal("Signal")?;
            return Ok(Condition::Recieve(signal))
        }
        "recieveenemy" => {
            return Ok(Condition::Recieve(SignalProvider::Cancer))
        }
        "has" => {
            tokens.next();
            let item = parse_expression(tokens, game_state, camera)?.expect_item("Item")?;
            return Ok(Condition::Has(item))
        }
        "iswall" => {
            tokens.next();
            let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Destination")?;
            return Ok(Condition::IsTile(pos, Tile::Wall))
        }
        _ => {}
    }

    let mut expr = parse_expression(tokens, game_state, camera)?;
    expr = match expr {
        Expression::Variable(var) => Expression::Number(NumberProvider::Variable(var)),
        other => other
    };

    let condition = match expr {
        Expression::Bool(val) => Condition::Bool(val),
        Expression::Number(left) => {
            let conditional = expect_next(tokens, "Conditional")?;

            let right = parse_expression(tokens, game_state, camera)?.expect_num("Right")?;

            match conditional.as_str() {
                ">" => Condition::LT(right, left),
                ">=" => Condition::LTE(right, left),
                "<" => Condition::LT(left, right),
                "<=" => Condition::LTE(left, right),
                "==" => Condition::Equal(left, right),
                "!=" => Condition::Not(Box::new(Condition::Equal(left, right))),
                invalid => return Err(ParseError::InvalidCommand(invalid.into())),
            }
        }
        invalid => return Err(ParseError::Unexpected(invalid, "Conditional".into())),
    };

    match tokens.peek().unwrap().as_str() {
        "&&" | "and" => {
            tokens.next();
            let right = parse_condition(tokens, game_state, camera)?;
            return Ok(Condition::And(Box::new(condition),Box::new(right)))
        }
        "||" | "or" => {
            tokens.next();
            let right = parse_condition(tokens, game_state, camera)?;
            return Ok(Condition::Or(Box::new(condition),Box::new(right)))
        }
        _ => Ok(condition)
    }
}

pub fn expect_next(tokens:&mut Tokens, expected: &'static str) -> Result<String, ParseError> {
    match tokens.next() {
        Some(token) => Ok(token),
        None => Err(ParseError::EOF(expected))
    }
}

pub fn parse_routine(tokens: &mut Tokens, game_state: &GameState, camera: &Camera, id: RoutineId) -> Result<ParsedCommand, ParseError> {
    match expect_next(tokens, "Routine Command")?.as_str() {
        "finish" => Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::Finish)),
        "name" => {
            let name = match parse_expression(tokens, game_state, camera)? {
                Expression::String(StringProvider::String(name)) => {
                    if COMMAND_KEYWORDS.contains(&name.as_str()) {
                        return Err(ParseError::InvalidName(name));
                    }
                    name
                }
                invalid => return Err(ParseError::Unexpected(invalid, "Name".into()))
            };
            Ok(ParsedCommand::Name(Expression::Dest(JumpDestProvider::Dest(JumpDest{routine:Some(id), line:None})), name))
        }
        "add" => {
            let order = parse_order(tokens, game_state, camera)?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::Add(None, order)))
        }
        "label" => {
            let name = expect_next(tokens, "Label name")?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::LabelAdd(None, name)))
        }
        "insertlabel" => {
            let index = match parse_expression(tokens, game_state, camera)? {
                Expression::Number(NumberProvider::Num(val)) => Some(val as usize),
                invalid => return Err(ParseError::Unexpected(invalid, "Index".into()))
            };
            let name = expect_next(tokens, "Label name")?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::LabelAdd(index, name)))
        }
        "removelabel" => {
            let name = expect_next(tokens, "Label name")?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::LabelRemove(name)))
        }
        "insert" => {
            let index = match parse_expression(tokens, game_state, camera)? {
                Expression::Number(NumberProvider::Num(val)) => Some(val as usize),
                Expression::String(StringProvider::String(str)) if str == "last" => None,
                invalid => return Err(ParseError::Unexpected(invalid, "Index".into()))
            };
            let order = parse_order(tokens, game_state, camera)?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::Add(index, order)))
        }
        "remove" => {
            let index = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => Some(val as usize),
                    Expression::String(StringProvider::String(str)) if str == "last" => None,
                    invalid => return Err(ParseError::Unexpected(invalid, "Index".into()))
                };
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::Remove(index)))
        }
        "replace" => {
            let index = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(NumberProvider::Num(val)) => val as usize,
                    invalid => return Err(ParseError::Unexpected(invalid, "Index".into()))
                };
            let order = parse_order(tokens, game_state, camera)?;
            Ok(ParsedCommand::RoutineEdit(RoutineEditCommand::Replace(index, order)))
        }
        invalid => Err(ParseError::InvalidCommand(invalid.into()))
    }
}

pub fn parse_command(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<ParsedCommand, ParseError> {
    match game_state.editing_routine {
        None => {}
        Some(id) => return parse_routine(tokens, game_state, camera, id)
    }

    let Some(next) = tokens.next() else {
        return Err(NoCommand)
    };

    let command = match next.as_str() {
        "drone" => {
            let drone = match parse_expression(tokens, game_state, camera)? {
                Expression::Number(NumberProvider::Num(val)) => DroneProvider::Id(val as DroneId),
                Expression::Drone(id) => id,
                invalid => return Err(ParseError::Unexpected(invalid, "Drone Id".into()))
            };
            match tokens.peek().unwrap().as_str() {
                "define" => {
                    tokens.next(); // Consume define
                    let var = expect_next(tokens, "Variable name")?;
                    let expr = parse_expression(tokens, game_state, camera)?;
                    ParsedCommand::Define(drone, var, expr)
                }
                _ => {
                    match parse_expression(tokens, game_state, camera)? {
                        Expression::Dest(dest) => ParsedCommand::Jump(drone, dest),
                        Expression::Order(order) => ParsedCommand::Order(drone, order),
                        invalid => return Err(ParseError::Unexpected(invalid, "Order".into()))
                    }
                }
            }
            
        }
        "move" => {
            let drone = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
            let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Destination")?;
            ParsedCommand::Order(drone, OrderProvider::Order(Order::Move(pos)))
        }
        "send" => {
            let signal = parse_expression(tokens, game_state, camera)?.expect_signal("Signal")?;
            let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Position")?;
            ParsedCommand::Send(signal, pos)
        }
        "select" => {
            todo!()
        }
        "group" => {
            todo!()
        }
        "order" => {
            let drone = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
            let order = parse_order(tokens, game_state, camera)?;
            ParsedCommand::Order(drone, order)
        }
        "setroutine" => {
            let drone = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
            let order = parse_expression(tokens, game_state, camera)?.expect_jump_dest("Routine")?;
            ParsedCommand::Jump(drone, order)
        }
        "name" => {
            let input = parse_expression(tokens, game_state, camera)?;
            let name = match parse_expression(tokens, game_state, camera)? {
                Expression::String(StringProvider::String(name)) => {
                    if COMMAND_KEYWORDS.contains(&name.as_str()) {
                        return Err(ParseError::InvalidName(name));
                    }
                    name
                }
                invalid => return Err(ParseError::Unexpected(invalid, "Name".into()))
            };
            ParsedCommand::Name(input, name)
        }
        "cam" => {
            match expect_next(tokens,"")?.as_str() {
                "mode" => {
                    ParsedCommand::Cam(CamCommand::Mode)
                }
                "move" => {
                    let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Destination")?;
                    ParsedCommand::Cam(CamCommand::Move(pos))
                }
                "movecursor" => {
                    let pos = parse_expression(tokens, game_state, camera)?.expect_pos("Destination")?;
                    ParsedCommand::Cam(CamCommand::Cursor(pos))
                }
                invalid => return Err(ParseError::InvalidCommand(invalid.into()))
            }
        }
        "view" => {
            let context = EvaluateContext {
                camera: Some(camera), ..Default::default()  
            };
            match expect_next(tokens,"")?.as_str() {
                "data" => {
                    ParsedCommand::View(ViewCommand::Default)
                }
                "help" => ParsedCommand::View(ViewCommand::Help),
                "drone" => {
                    let provider = parse_expression(tokens, game_state, camera)?.expect_drone("Drone")?;
                    let drone = game_state.evaluate_drone(&provider, &context).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                    ParsedCommand::View(ViewCommand::DroneOrder(drone))
                }
                "routine" => {
                    let provider = parse_expression(tokens, game_state, camera)?.expect_jump_dest("Routine")?;
                    let routine = game_state.evaluate_jump_dest(&provider, &context).map_err(|e|ParseError::Runtime(Box::new(e)))?;
                    ParsedCommand::View(ViewCommand::Routine(routine.routine.unwrap()))
                }
                invalid => return Err(ParseError::InvalidCommand(invalid.into()))
            }
        }
        "help" => ParsedCommand::View(ViewCommand::Help),
        "data" => ParsedCommand::View(ViewCommand::Default),
        "routine" => {
            match expect_next(tokens,"")?.as_str() {
                "create" => {
                    ParsedCommand::RoutineCreate
                }
                "edit" => {
                    let id = match parse_expression(tokens, game_state, camera)? {
                        Expression::Number(NumberProvider::Num(val)) => val as RoutineId,
                        Expression::Dest(JumpDestProvider::Dest(dest)) => dest.routine.ok_or(ParseError::InvalidJumpDest(dest))?,
                        invalid => return Err(ParseError::Unexpected(invalid, "Routine Id".into()))
                    };
                    ParsedCommand::RoutineStartEdit(id)
                }
                "delete" => {
                    let id = match parse_expression(tokens, game_state, camera)? {
                        Expression::Number(NumberProvider::Num(val)) => val as RoutineId,
                        Expression::Dest(JumpDestProvider::Dest(dest)) => dest.routine.ok_or(ParseError::InvalidJumpDest(dest))?,
                        invalid => return Err(ParseError::Unexpected(invalid, "Routine Id".into()))
                    };
                    ParsedCommand::RoutineDelete(id)
                }
                invalid => return Err(ParseError::InvalidCommand(invalid.into()))
            }
        }
        "import" => {
            let file = expect_next(tokens, "filename")?;
            ParsedCommand::Import(file)
        }
        "save" => {
            let file = expect_next(tokens, "filename")?;
            ParsedCommand::Save(file)
        }
        invalid => return Err(ParseError::InvalidCommand(invalid.into()))
    };
    match tokens.next() {
        Some(arg) => return Err(ParseError::TooManyArgs(arg)),
        None => Ok(command)
    }
}

pub fn execute(command: ParsedCommand, game_state: &mut GameState, camera: &mut Camera, ui: &mut UiState) -> Result<String, RuntimeError> {
    use ParsedCommand::*;
    let context = &EvaluateContext {
        camera: Some(camera), ..Default::default()
    };

    let result = match command {
        Jump(id, order) => {
            let id = game_state.evaluate_drone(&id, context)?;
            let order = game_state.evaluate_jump_dest(&order, context)?;
            let drone = game_state.get_drone_mut(id)?;
            let result = format!("Set drone {} order to: {}", id, order);

            drone.jump(order)?;

            result
        },
        Order(id, order) => {
            let id = game_state.evaluate_drone(&id, context)?;
            let order = game_state.evaluate_order(&order, context)?;
            let drone = game_state.get_drone_mut(id)?;
            let result = format!("Set drone {} order to: {}", id, order);

            drone.order = DroneOrder::Order(order);

            result
        }
        Define(drone, variable, expr) => {
            let id = game_state.evaluate_drone(&drone, context)?;
            let drone = game_state.get_drone_mut(id)?;
            let res = format!("Defined {} as {} for drone {}", variable, expr, id);
            drone.variables.set(&variable, expr);
            res
        }
        Select(drone) => {
            let drone = game_state.evaluate_drone(&drone, context)?;
            game_state.selected_drones.insert(drone);
            format!("Selected drone {}", drone)
        },
        GroupAdd(drone, group_id) => {
            let drone = game_state.evaluate_drone(&drone, context)?;
            let group = game_state.get_group_mut(group_id)?;
            group.drone_ids.push(drone);
            format!("Added drone {} to group {}", drone, group_id)
        }
        GroupRemove(drone, group_id) => {
            let drone = game_state.evaluate_drone(&drone, context)?;
            let group = game_state.get_group_mut(group_id)?;
            //group.drone_ids.iter_mut().remove(drone);
            format!("Removed drone {} from group {}", drone, group_id)
        }
        Send(signal, position) => {
            let pos = game_state.evaluate_pos(&position, context)?;
            let Some(signal) = game_state.evaluate_signal(&signal, context)? else {
                return Ok("No signal was sent".into())
            };
            game_state.send_signal(signal, &pos, 10);
            format!("Sent signal {}", signal)
        }
        Name(expression, name) => {
            let result = format!("Named {} to {}", expression, name);
            game_state.named_inputs.insert(name, expression);
            result
        },
        RoutineStartEdit(id) => {
            game_state.editing_routine = Some(id);
            ui.view_panel = ViewCommand::Routine(id);
            format!("Editing routine {}", id)
        },
        RoutineCreate => {
            let id = game_state.create_routine();
            game_state.editing_routine = Some(id);
            ui.view_panel = ViewCommand::Routine(id);
            format!("Editing routine {}", id)
        }
        RoutineEdit(RoutineEditCommand::Finish) => {
            game_state.editing_routine = None;
            ui.view_panel = ViewCommand::Default;
            format!("Finished editing routine")
        }
        RoutineEdit(RoutineEditCommand::Remove(index)) => {
            let id = game_state.editing_routine.unwrap();
            let routine = game_state.get_routine_mut(id)?;
            let res = match index {
                None => {
                    routine.orders.pop();
                    format!("Removed last order from routine {}", id)
                }
                Some(index) => {
                    if index >= routine.orders.len() {
                        return Err(RuntimeError::RoutineIndexOOB(index))
                    }
                    routine.orders.remove(index);

                    // Decrease line of jumps after removed
                    for order in &mut routine.orders {
                        match order {
                            routine::Order::If(_, JumpDestProvider::Dest(dest)) | 
                            routine::Order::Jump(JumpDestProvider::Dest(dest)) => {
                                if dest.routine != Some(id) { continue }
                                let Some(line) = &mut dest.line else { continue };
                                if *line < index { continue }

                                *line -= 1
                            }
                            _ => {}
                        }
                    }

                    // Decrease lines of labels after removed
                    // @TODO - handle collisions
                    for (idx, _) in &mut routine.labels {
                        if *idx >= index {
                            *idx -= 1;
                        }
                    }

                    format!("Removed order {} from routine {}", index, id)
                }
            };
            res
        }
        RoutineEdit(RoutineEditCommand::Add(index, order)) => {
            let id = game_state.editing_routine.unwrap();
            let order = game_state.evaluate_order(&order, context)?;
            let routine = game_state.get_routine_mut(id)?;

            let res = match index {
                None => {
                    let res = format!("Added to routine {}: {}", id, order);
                    routine.orders.push(order);
                    res
                }
                Some(index) => {
                    if index >= routine.orders.len() {
                        return Err(RuntimeError::RoutineIndexOOB(index))
                    }
                    let res = format!("Added to routine {} at line {}: {}", id, index, order);
                    routine.orders.insert(index, order);

                    // Increase line of jumps after added
                    for order in &mut routine.orders {
                        match order {
                            routine::Order::If(_, JumpDestProvider::Dest(dest)) | 
                            routine::Order::Jump(JumpDestProvider::Dest(dest)) => {
                                if dest.routine != Some(id) { continue }
                                let Some(line) = &mut dest.line else { continue };
                                if *line < index { continue }

                                *line += 1
                            }
                            _ => {}
                        }
                    }

                    // Increase lines of labels after added
                    // @TODO - handle collisions
                    for (idx, _) in &mut routine.labels {
                        if *idx >= index {
                            *idx += 1;
                        }
                    }

                    res
                }
            };
            res
        }
        RoutineEdit(RoutineEditCommand::Replace(index, order)) => {
            let id = game_state.editing_routine.unwrap();
            let order = game_state.evaluate_order(&order, context)?;
            let routine = game_state.get_routine_mut(id)?;
            let result = format!("Replaced order {} in routine {} with {}", index, id, order);
            if index >= routine.orders.len() {
                return Err(RuntimeError::RoutineIndexOOB(index))
            }
            routine.orders.remove(index);
            routine.orders.insert(index, order);
            result
        }
        RoutineEdit(RoutineEditCommand::LabelAdd(line, label)) => {
            let id = game_state.editing_routine.unwrap();
            let routine = game_state.get_routine_mut(id)?;

            let result = format!("Labeled line {} as {}", line.unwrap_or_else(||routine.orders.len()), label);
            routine.insert_label(label, line)?;
            result
        }
        RoutineEdit(RoutineEditCommand::LabelRemove(label)) => {
            let id = game_state.editing_routine.unwrap();
            let routine = game_state.get_routine_mut(id)?;

            let result = format!("Removed label {}", label);
            routine.remove_label(label);
            result
        }
        RoutineDelete(id) => {
            todo!()
        }
        Cam(CamCommand::Cursor(pos)) => {
            let result = format!("Set cursor pos to {}", pos);
            game_state.cursor_target = pos;
            result
        }
        Cam(CamCommand::Move(pos)) => {
            let result = format!("Set camera pos to {}", pos);
            game_state.camera_target = pos;
            result
        }
        Cam(CamCommand::Mode) => {
            let result = format!("Set camera to follow cursor");
            game_state.camera_target = PositionProvider::Cursor;
            result
        }
        Cam(CamCommand::Speed(speed)) => todo!(),

        Import(file_name) => {
            let path = format!("src/{}",file_name);
            let mut file = File::open(path).map_err(|_|RuntimeError::FileNotFound(file_name.clone()))?;

            let mut string = String::new();
            file.read_to_string(&mut string).map_err(|_|RuntimeError::FileNotFound(file_name.clone()))?;

            let mut num_errors = 0;
            let mut errors = Vec::new();
            for command in string.as_str().split('\n') {
                if command.starts_with('#') { continue }

                let res = handle_command(command.into(), game_state, camera, ui);

                if res.is_err() && !matches!(res, Err(RuntimeError::Parse(ParseError::NoCommand))) {
                    num_errors += 1;
                    errors.push(res.err().unwrap())
                }
            }

            format!("File {} imported with {} errors: {:?}", file_name, num_errors, errors)
        }

        View(command) => match command {
            ViewCommand::Default => {
                ui.view_panel = ViewCommand::Default;
                format!("Displaying cursor data")
            }
            ViewCommand::DroneOrder(drone) => {
                ui.view_panel = ViewCommand::DroneOrder(drone);
                format!("Displaying drone command")
            }
            ViewCommand::Routine(routine) => {
                ui.view_panel = ViewCommand::Routine(routine);
                format!("Displaying routine")
            }
            ViewCommand::Help => {
                ui.view_panel = ViewCommand::Help;
                format!("Displaying help")
            }
        }
        Save(name) => {
            game_state.save(name.as_str()).map_err(|err|RuntimeError::Save(err))?;
            format!("File saved as {}.dsv", name)
        }
    };
    Ok(result)
}

pub fn check_easter_eggs(command:&str) -> Option<&str> {
    let result = match command {
        "cargo r" => "How else are you reading this?",
        _ => return None
    };
    Some(result)
}

pub fn handle_command(command:String, game_state: &mut GameState, camera: &mut Camera, ui: &mut UiState) -> Result<String, RuntimeError> {
    if let Some(egg) = check_easter_eggs(command.as_str()) {
        return Ok(egg.into());
    }
    
    let mut tokenized = tokenize(command);

    let parsed = parse_command(&mut tokenized, game_state, camera)
        .map_err(|j|RuntimeError::Parse(j))?;

    execute(parsed, game_state, camera, ui)
}

#[derive(Default)]
pub struct EvaluateContext<'a> {
    pub camera: Option<&'a Camera>,
    pub origin: Option<&'a Position>,
    pub drone: Option<DroneId>,
    pub variables: VariableDefinitions,
}

impl EvaluateContext<'_> {
    pub fn camera(&self) -> Result<&Camera, RuntimeError> {
        self.camera.ok_or(RuntimeError::Context(ContextError::Camera))
    }
    pub fn origin(&self) -> Result<&Position, RuntimeError> {
        self.origin.ok_or(RuntimeError::Context(ContextError::Origin))
    }
    pub fn drone(&self) -> Result<DroneId, RuntimeError> {
        self.drone.ok_or(RuntimeError::Context(ContextError::Drone))
    }
    pub fn variable(&self, var: &RoutineVariable) -> Result<&Vec<Expression>, RuntimeError> {
        self.variables.get(var).map_err(|e| RuntimeError::Context(e))
    }
}

impl GameState {
    pub fn get_variable_expr(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<Expression, RuntimeError> {
        match var {
            CommandVariable::Drone(var) => {
                let var = self.evaluate_string(var, context)?;
                Ok(context.variable(&var)?.last().unwrap().clone())
            }
            CommandVariable::Global(var) => {
                let var = self.evaluate_string(var, context)?;
                Ok(self.get_named_input(&var)?.clone())
            }
        }
    }

    pub fn evaluate_variable_pos(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<Position, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_pos(var.as_str())?;
        self.evaluate_pos(&val, context)
    }
    
    pub fn evaluate_variable_drone(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<DroneId, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_drone(var.as_str())?;
        self.evaluate_drone(&val, context)
    }
    
    pub fn evaluate_variable_num(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<i64, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_num(var.as_str())?;
        self.evaluate_num(&val, context)
    }
    
    pub fn evaluate_variable_order(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<Order, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_order(var.as_str())?;
        self.evaluate_order(&val, context)
    }
    
    pub fn evaluate_variable_jump_dest(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<JumpDest, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_jump_dest(var.as_str())?;
        self.evaluate_jump_dest(&val, context)
    }
    
    pub fn evaluate_variable_item(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<ResolvedItem, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_item(var.as_str())?;
        self.evaluate_item(&val, context)
    }
    
    pub fn evaluate_variable_direction(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<Direction, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_direction(var.as_str())?;
        self.evaluate_direction(&val, context)
    }
    
    pub fn evaluate_variable_string(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<String, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_string(var.as_str())?;
        self.evaluate_string(&val, context)
    }
    
    pub fn evaluate_variable_signal(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<Option<SignalId>, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        let val = expr.expect_signal(var.as_str())?;
        self.evaluate_signal(&val, context)
    }
    
    pub fn evaluate_variable_cond(&self, var: &CommandVariable, context: &EvaluateContext) -> Result<bool, RuntimeError> {
        let expr = self.get_variable_expr(var, context)?.clone();
        match expr {
            Expression::Condition(cond) => self.evaluate_condition(&cond, context),
            invalid => Err(RuntimeError::Parse(ParseError::Unexpected(invalid, var.as_str().into()))),
        }
    }

    pub fn evaluate_signal(&self, signal: &SignalProvider, context: &EvaluateContext) -> Result<Option<SignalId>, RuntimeError> {
        match signal {
            SignalProvider::Signal(signal) => Ok(Some(signal.clone())),
            SignalProvider::Drone(drone) => {
                let id = self.evaluate_drone(drone, context)?;
                let drone = self.get_drone(id)?;
                Ok(Some(SignalId::Drone(drone.id)))
            }
            SignalProvider::Cancer => Ok(Some(SignalId::Cancer)),
            SignalProvider::None => Ok(None),
            SignalProvider::Variable(var) => Ok(self.evaluate_variable_signal(var, context)?),
        }
    }

    pub fn evaluate_pos(&self, pos: &PositionProvider, context: &EvaluateContext) -> Result<Position, RuntimeError> {
        use PositionProvider::*;
        match pos {
            Coord(pos) => Ok(pos.clone()),
            Vec(vec) => {
                let origin = context.origin()?;
                Ok(Position{x:vec.x + origin.x, y:vec.y + origin.y})
            }
            DirVec(vec) => {
                let drone = self.get_drone(context.drone()?)?;
                let direction = &drone.direction;
                
                let ahead = direction.forward(&drone.pos, vec.y);
                let astarboard = direction.sideways(&ahead, vec.x);
                Ok(astarboard)
            }
            Target(id) => Ok(self.get_drone(self.evaluate_drone(id, context)?)?.pos.clone()),
            Cursor => {
                let camera = context.camera()?;
                Ok(camera.cursor.clone())
            },
            Variable(var) => Ok(self.evaluate_variable_pos(var, context)?),
        }
    }
    
    pub fn evaluate_num(&self, num: &NumberProvider, context: &EvaluateContext) -> Result<i64, RuntimeError> {
        use NumberProvider::*;
        match num {
            Num(val) => Ok(*val),
            Distance(pos1, pos2) => Ok(
                self.evaluate_pos(pos1, context)?
                .distance_to(&self.evaluate_pos(pos2, context)?)
            ),
            Battery => {
                let drone = context.drone()?;
                Ok(self.get_drone(drone)?.battery as i64)
            },
            Variable(var) => Ok(self.evaluate_variable_num(var, context)?),
            Operation(num1, op, num2) => {
                let num1 = self.evaluate_num(&num1, context)?;
                let num2 = self.evaluate_num(&num2, context)?;

                use Operator::*;
                let res = match op {
                    Add => num1 + num2,
                    Sub => num1 - num2,
                    Mul => num1 * num2,
                    Div => num1 / num2,
                    Mod => num1 % num2,
                    Exp => num1.pow(num2 as u32),
                    BAnd => ((num1 as u32) & (num2 as u32)) as i64,
                    BOr => ((num1 as u32) | (num2 as u32)) as i64,
                    BXor => ((num1 as u32) ^ (num2 as u32)) as i64,
                    BShl => ((num1 as u32) << (num2 as u32)) as i64,
                    BShr => ((num1 as u32) >> (num2 as u32)) as i64,
                };
                Ok(res)
            }
        }
    }

    pub fn evaluate_order(&self, order: &OrderProvider, context: &EvaluateContext) -> Result<Order, RuntimeError> {
        match order {
            OrderProvider::Order(order) => Ok(order.clone()),
            OrderProvider::OrderOf(drone) => {
                let drone = self.evaluate_drone(drone, context)?;
                let drone = self.get_drone(drone)?;
                let order = &drone.order;
                match order {
                    DroneOrder::None => Ok(Order::NoOp),
                    DroneOrder::Routine{routine, line} => self.get_order(*routine, *line, drone.is_cancer()),
                    DroneOrder::Order(order) => Ok(order.clone()),
                }
            },
            OrderProvider::Variable(var) => Ok(self.evaluate_variable_order(var, context)?),
        }
    }

    pub fn evaluate_jump_dest(&self, dest: &JumpDestProvider, context: &EvaluateContext) -> Result<JumpDest, RuntimeError> {
        match dest {
            JumpDestProvider::Dest(dest) => Ok(dest.clone()),
            JumpDestProvider::DestOf(drone) => {
                let drone = self.evaluate_drone(drone, context)?;
                let order = &self.get_drone(drone)?.order;
                match order {
                    DroneOrder::Routine{routine, line} => Ok(JumpDest{routine: Some(*routine), line: Some(*line)}),
                    _ => Err(RuntimeError::NoRoutine(drone))
                }
            },
            JumpDestProvider::Label(label) => {
                let label = self.evaluate_string(label, context)?;
                let drone = self.get_drone(context.drone()?)?;
                let DroneOrder::Routine{routine, ..} = drone.order else {
                    return Err(RuntimeError::NoRoutine(drone.id))
                };

                let routine = self.get_routine(routine)?;
                let dest = routine.get_label_dest(&label)?;
                Ok(dest)
            },
            JumpDestProvider::Variable(var) => Ok(self.evaluate_variable_jump_dest(var, context)?),
        }
    }
    
    pub fn evaluate_condition(&self, cond: &Condition, context: &EvaluateContext) -> Result<bool, RuntimeError> {
        use Condition::*;
        match cond {
            LT(num1, num2) => {
                Ok(self.evaluate_num(num1, context)? < self.evaluate_num(num2, context)?)
            },
            LTE(num1, num2) => {
                Ok(self.evaluate_num(num1, context)? <= self.evaluate_num(num2, context)?)
            },
            Equal(num1, num2) => {
                Ok(self.evaluate_num(num1, context)? == self.evaluate_num(num2, context)?)
            },
            Not(cond) => {
                Ok(!self.evaluate_condition(cond, context)?)
            },
            Or(cond1, cond2) => {
                Ok(self.evaluate_condition(cond1, context)? || self.evaluate_condition(cond2, context)?)
            },
            And(cond1, cond2) => {
                Ok(self.evaluate_condition(cond1, context)? && self.evaluate_condition(cond2, context)?)
            },
            Bool(val) => Ok(*val),
            Recieve(signal) => {
                let origin = context.origin()?;
                match self.evaluate_signal(signal, context)? {
                    Some(signal) => Ok(self.get_signals(origin).contains(&signal)),
                    None => Ok(!self.signals.contains_key(origin))
                }
            },
            IsTile(pos, tile) => {
                let pos = self.evaluate_pos(pos, context)?;
                if !self.world.is_tile_known(&pos) {
                    return Err(RuntimeError::TileUnknown(pos))
                }
                Ok(self.world.get_tile(&pos) == tile)
            }
            OrderMatches(ord1, ord2) => {
                let ord1 = self.evaluate_order(&ord1, context)?;
                let ord2 = self.evaluate_order(&ord2, context)?;
                Ok(ord1 == ord2)
            }
            Has(item) => {
                let item = self.evaluate_item(item, context)?;
                let drone = self.get_drone(context.drone()?)?;
                
                Ok(drone.has_item(&item))
            },
            Variable(var) => Ok(self.evaluate_variable_cond(var, context)?),
        }
    }

    pub fn evaluate_drone(&self, drone: &DroneProvider, context: &EvaluateContext) -> Result<DroneId, RuntimeError> {
        use DroneProvider::*;
        match drone {
            Id(id) => Ok(*id),
            At(pos) => {
                let pos = self.evaluate_pos(pos.as_ref(), context)?;
                let Some(drones) = self.pos_to_drone.get(&pos) else {
                    return Err(RuntimeError::NoSuchDrone(0))
                };
                drones.iter().find(|_|true).map(|i|*i).ok_or(RuntimeError::NoSuchDrone(0))
            },
            Myself => context.drone(),
            Variable(var) => Ok(self.evaluate_variable_drone(var, context)?),
            AnyFromGroup(_) => todo!(),
            Selected => todo!(),
        }
    }

    pub fn evaluate_direction(&self, direction: &DirectionProvider, context: &EvaluateContext) -> Result<Direction, RuntimeError> {
        use DirectionProvider::*;
        match direction {
            Direction(d) => Ok(d.clone()),
            Rotation(r) => {
                let drone = self.get_drone(context.drone()?)?;
                Ok(drone.direction.turn(r))
            }
            Variable(var) => Ok(self.evaluate_variable_direction(var, context)?),
        }
    }

    pub fn evaluate_string(&self, str: &StringProvider, context: &EvaluateContext) -> Result<String, RuntimeError> {
        use StringProvider::*;
        match str {
            String(d) => Ok(d.clone()),
            Variable(var) => Ok(self.evaluate_variable_string(var, context)?),
        }
    }

    pub fn evaluate_item(&self, item: &ItemProvider, context: &EvaluateContext) -> Result<ResolvedItem, RuntimeError> {
        use ItemProvider::*;
        match item {
            Name(name) => {
                let name = self.evaluate_string(name, context)?;
                let id = self.registry.item_from_name(name.as_str())?;
                Ok(ResolvedItem{id:Some(id), count:None})
            },
            Id(id) => {
                Ok(ResolvedItem{id:Some(*id), count:None})
            }
            HeldItem(id) => {
                let id = self.evaluate_drone(id, context)?;
                let drone = self.get_drone(id)?;
                match &drone.held_item {
                    None => Err(RuntimeError::NoHeldItem(id)),
                    Some(item) => Ok(ResolvedItem{id:Some(item.id), count:Some(item.count)})
                }
            }
            Resolved(resolved) => Ok(resolved.clone()),
            All => Ok(ResolvedItem{id:None, count:None}),
            MinCount(num, item) => {
                let item = self.evaluate_item(item, context)?;
                let num = self.evaluate_num(num, context)?;
                Ok(ResolvedItem{id:item.id, count:Some(num as u32)})
            },
            Variable(var) => Ok(self.evaluate_variable_item(var, context)?),
        }
    }

    pub fn evaluate_expr(&self, expr: &Expression, context: &EvaluateContext) -> Result<Expression, RuntimeError> {
        let expr = match expr {
            Expression::Order(order) => Expression::Order(OrderProvider::Order(self.evaluate_order(order, context)?)),
            Expression::Dest(dest) => Expression::Dest(JumpDestProvider::Dest(self.evaluate_jump_dest(dest, context)?)),
            Expression::Position(pos) => Expression::Position(PositionProvider::Coord(self.evaluate_pos(pos, context)?)),
            Expression::Number(num) => Expression::Number(NumberProvider::Num(self.evaluate_num(num, context)?)),
            Expression::Item(item) => Expression::Item(ItemProvider::Resolved(self.evaluate_item(item, context)?)),
            Expression::Drone(drone) => Expression::Drone(DroneProvider::Id(self.evaluate_drone(drone, context)?)),
            Expression::DroneGroup(group) => todo!(),
            Expression::Condition(cond) => Expression::Condition(Condition::Bool(self.evaluate_condition(cond, context)?)),
            Expression::Array(expressions) => todo!(),
            expr => expr.clone()
        };
        Ok(expr)
    }

    pub fn get_help(&self) -> Result<Lines, RuntimeError> {
        let mut string = Lines::new();

        for command in &self.known_commands {
            let command = self.registry.get_command(command)?;
            string.add_raw(format!("-{}: ({})- {}", command.name, command.kind.msg(), command.description));
            string.next_line();
        }
        
        string.next_line();
        string.add_raw("MEMORY CORRUPTED; FIND LOGS TO LEARN MORE COMMANDS");
        string.next_line();
        
        string.next_line();
        string.add_raw("Legend:");
        string.next_line();
        
        string.add_raw("ORD: Drone orders\nEXPR: Expression for args\nCMD: Terminal command\nRTN: Routine command");

        Ok(string)
    }
}

pub type CommandId = u32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CommandDefKind {
    Command,
    Order,
    Expression,
    Routine,
}
impl CommandDefKind {
    pub fn msg(&self) -> String {
        use CommandDefKind::*;
        match self {
            Command => "CMD",
            Order => "ORD",
            Expression => "EXPR",
            Routine => "RTN",
        }.into()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandDef {
    pub name: String,
    pub description: String,
    pub kind: CommandDefKind,
}

impl Registry {
    pub fn command_from_name(&self, name:&str) -> Result<CommandId, RuntimeError> {
        self.commands.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(RuntimeError::NameNotFound(name.into()))
    }

    pub fn get_command(&self, id: &CommandId) -> Result<&CommandDef, RuntimeError> {
        self.commands.get(id).ok_or(RuntimeError::Registry(RegistryError::NoSuchCommand(*id)))
    }

    pub fn register_command(&mut self, command: CommandDef) -> CommandId {
        let id = self.commands.len() as CommandId;
        self.commands.insert(id, command);
        id
    }

    pub fn deserialize_commands(&mut self) -> Result<(), SaveError> {
        let saved: serialize::SaveVec<CommandDef> = serialize::deserialize(serialize::DATA_DIR, "command", SerializeKind::TOML)?;

        for command in saved.data {
            self.register_command(command);
        }
        Ok(())
    }

    pub fn init_commands(&mut self) -> Result<(), SaveError> {
        self.deserialize_commands()?;
        
        //use CommandDefKind::*;

        //let _help = self.register_command(CommandDef{
        //    name: "help".into(),
        //    description: "display this message".into(),
        //    kind: Command,
        //});

        Ok(())
    }
}