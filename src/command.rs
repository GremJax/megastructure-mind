use std::{fmt, iter::Peekable, vec::IntoIter};

use crate::{drone::{DroneGroupId, DroneId}, gamestate::GameState, routine::{RoutineId, RoutineInstance, RoutineVariable}, terminal::Camera, world::{Path, Position}};

pub enum ParseError {
    NoCommand, NoOrder, NoArg,
    InvalidCommand(String),InvalidOrder(String),InvalidExpression(String),
    InvalidName(String),
    Unexpected(Expression, String),
}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ParseError::*;
        match self {
            NoCommand => write!(f, "INPUT VALID COMMAND"),
            NoOrder => write!(f, "ORDER MISSING"),
            NoArg => write!(f, "ARGUMENT MISSING"),
            InvalidCommand(invalid) => write!(f, "INVALID COMMAND: {}", invalid),
            InvalidOrder(invalid) => write!(f, "INVALID ORDER: {}", invalid),
            InvalidExpression(invalid) => write!(f, "INVALID EXPRESSION: {}", invalid),
            InvalidName(invalid) => write!(f, "INVALID NAME: {}", invalid),
            Unexpected(invalid, expected) => write!(f, "UNEXPECTED ARGUMENT: {:?}; EXPECTED {}", invalid, expected.to_uppercase()),
        }
    }
}

pub enum RuntimeError {
    NoSuchDrone(DroneId),
    NoSuchRoutine(RoutineId),
    InvalidPosition(Position),
    InvalidPath(Path),
    NameNotFound(String),
    Parse(ParseError),
}
impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use RuntimeError::*;
        match self {
            NoSuchDrone(id) => write!(f, "DRONE DOES NOT EXIST: {}", *id),
            NoSuchRoutine(id) => write!(f, "NO SUCH ROUTINE: {}", *id),
            InvalidPosition(position) => write!(f, "INVALID POSITION: ({},{})", position.x, position.y),
            InvalidPath(path) => write!(f, "INVALID PATH: {}", todo!()),
            NameNotFound(name) => write!(f, "NAME NOT FOUND: {}", name),
            Parse(err) => write!(f, "{}", err),
        }
    }
}

pub enum ParsedCommand {
    Order(DroneId, Order),
    Select(DroneId),
    Name(Expression, String),
}

type Tokens = Peekable<IntoIter<String>>;

static INVALID_NAMES: &[&str] = &[
    "drone",
];

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct Condition {

}

#[derive(Debug, Clone)]
pub enum Expression {
    Routine(RoutineInstance),
    Position(Position),
    Number(i64),
    String(String),
    Bool(bool),
    Drone(DroneId),
    DroneGroup(DroneGroupId),
    Empty,
    Condition(Condition),
    Variable(RoutineVariable),
}


#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub enum OrderKind {
    NoOp,
    Wait,
    WaitFor,
    Move,
    Goto,
    Switch,
    Scan,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub enum Order {
    NoOp,
    Wait{ticks:i32},
    WaitFor{cond:Condition},
    Move(Position),
    
}

pub fn tokenize(command: String) -> Tokens {
    let lower = command.to_lowercase();
    let parts: Vec<_> = lower.split_whitespace().map(|s|s.into()).collect();
    parts.into_iter().peekable()
}

pub fn parse_expression(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<Expression, ParseError> {
    let expr = match tokens.next() {
        None => return Err(ParseError::NoArg),
        Some(value) => match value.as_str() {
            "true" => Expression::Bool(true),
            "false" => Expression::Bool(false),
            "cursor" => {
                Expression::Position(camera.cursor.clone())
            }
            "pos" => {
                let x = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(val) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "X coord".into()))
                };
                let y = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(val) => val as i32,
                    invalid => return Err(ParseError::Unexpected(invalid, "Y coord".into()))
                };
                Expression::Position(Position{x:x,y:y})
            }
            "drone" => {
                let id = match parse_expression(tokens, game_state, camera)? {
                    Expression::Number(val) => val as DroneId,
                    invalid => return Err(ParseError::Unexpected(invalid, "Drone Id".into()))
                };
                Expression::Drone(id)
            }
            string => {
                if let Ok(num) = string.parse::<i64>() {
                    Expression::Number(num)
                } 
                else if let Ok(found) =
                    game_state.get_named_input(string.into()) {
                    found.clone()
                } 
                else {
                    Expression::String(string.into())
                }
            }
        }
    };
    Ok(expr)
}

pub fn parse_order(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<Order, ParseError> {
    let routine = match tokens.next() {
        None => return Err(ParseError::NoOrder),
        Some(keyword) => match keyword.as_str() {
            "move" => {
                let pos = match parse_expression(tokens, game_state, camera)? {
                    Expression::Position(val) => val,
                    invalid => return Err(ParseError::Unexpected(invalid, "Destination".into()))
                };
                Order::Move(pos)
            }
            invalid => return Err(ParseError::InvalidOrder(invalid.into()))
        }
    };
    Ok(routine)
}

pub fn parse_command(tokens: &mut Tokens, game_state: &GameState, camera: &Camera) -> Result<ParsedCommand, ParseError> {
    let command = match tokens.next() {
        None => return Err(ParseError::NoCommand),
        Some(command) => match command.as_str() {
            "order" => {
                let drone = match parse_expression(tokens, game_state, camera)? {
                    Expression::Drone(id) => id,
                    invalid => return Err(ParseError::Unexpected(invalid, "Drone".into()))
                };
                let order = parse_order(tokens, game_state, camera)?;
                ParsedCommand::Order(drone, order)
            }
            "name" => {
                let input = parse_expression(tokens, game_state, camera)?;
                let name = match parse_expression(tokens, game_state, camera)? {
                    Expression::String(name) => {
                        if INVALID_NAMES.contains(&name.as_str()) {
                            return Err(ParseError::InvalidName(name));
                        }
                        name
                    }
                    invalid => return Err(ParseError::Unexpected(invalid, "Drone".into()))
                };
                ParsedCommand::Name(input, name)
            }
            invalid => return Err(ParseError::InvalidCommand(invalid.into()))
        }
    };
    Ok(command)
}

pub fn execute(command: ParsedCommand, game_state: &mut GameState, camera: &mut Camera) -> Result<String, RuntimeError> {
    use ParsedCommand::*;
    let result = match command {
        Order(id, order) => {
            let drone = game_state.get_drone_mut(id)?;
            let result = format!("Set drone {} order to {:?}", id, order);
            drone.order = Some(order);
            result
        },
        Select(_) => todo!(),
        Name(expression, name) => {
            let result = format!("Named {}", name);
            game_state.named_inputs.insert(name, expression);
            result
        },
    };
    Ok(result)
}

pub fn handle_command(command:String, game_state: &mut GameState, camera: &mut Camera) -> Result<String, RuntimeError> {
    let mut tokenized = tokenize(command);

    let parsed = parse_command(&mut tokenized, game_state, camera)
        .map_err(|j|RuntimeError::Parse(j))?;

    execute(parsed, game_state, camera)
}