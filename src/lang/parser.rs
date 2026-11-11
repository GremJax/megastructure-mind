use crate::{boot::BootCommand, drone::{Direction, Rotation}, lang::{
    command::Command, error::ParseError, expression::{DirectionExpr, Expect, Expr, ExprKind, PositionExpr, eval_expr_prim}, instruction::Instruction, lexer::{self, Keyword, Operator, Token, TokenSpace, Tokens}, variable::Variable
}};

fn next(tokens: &mut Tokens, expected: &'static str) -> Result<Token, ParseError> {
    tokens.next().ok_or(ParseError::Eof(expected))
}

pub fn parse_expr(tokens: &mut Tokens, expected: &'static str) -> Result<Expr, ParseError> {
    // Unary op (prefix)
    if let Some(Token::Operator(op)) = tokens.peek() {
        let op = *op;
        tokens.next();  // Consume operator
        let expr = parse_expr(tokens, expected)?;
        return Ok(Expr::UnOp(Box::new(expr), op.clone()))
    }

    // Expression
    let expr = match next(tokens, expected)? {
        Token::Number(num) => Expr::Number(num),
        Token::String(str) => Expr::String(str),
        Token::Keyword(Keyword::True) => Expr::Bool(true),
        Token::Keyword(Keyword::False) => Expr::Bool(false),

        Token::Keyword(Keyword::Any) => Expr::Any,
        Token::Keyword(Keyword::None) => Expr::None,
        
        Token::Keyword(Keyword::Item) => Expr::Item(Box::new(
            parse_expr(tokens, "item name")?.expect_kind(ExprKind::String)?
        )),

        Token::Keyword(Keyword::Var) => Expr::Variable(Box::new(Variable::Local(
            parse_expr(tokens, "local var name")?.expect_kind(ExprKind::String)?
        ))),
        Token::Keyword(Keyword::Global) => Expr::Variable(Box::new(Variable::Global(
            parse_expr(tokens, "global var name")?.expect_kind(ExprKind::String)?
        ))),
        
        Token::Keyword(Keyword::Arg) => Expr::Arg(Box::new(
            parse_expr(tokens, "arg idx")?.expect_kind(ExprKind::Number)?
        )),
        Token::Keyword(Keyword::Macro) => {
            let name = Box::new(Variable::Global(parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?));
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Expr::Macro(name, args)
        },
        Token::Keyword(Keyword::Len) => Expr::Len(Box::new(
            parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        )),

        Token::Keyword(Keyword::Label) => Expr::Label(Box::new(
            parse_expr(tokens, "label")?.expect_kind(ExprKind::String)?
        )),
        Token::Keyword(Keyword::Line) => Expr::Line(Box::new(
            parse_expr(tokens, "line number")?.expect_kind(ExprKind::Number)?
        )),
        Token::Keyword(Keyword::Routine) => {
            let rtn = parse_expr(tokens, "routine id")?.expect_kind(ExprKind::Number)?;
            let line = if let Some(Token::Keyword(Keyword::Line)) = tokens.peek() {
                // Get line
                tokens.next();
                Some(Box::new(parse_expr(tokens, "line number")?.expect_kind(ExprKind::Number)?))
            } else {
                None
            };

            Expr::Routine(Box::new(rtn), line)
        },

        Token::Keyword(Keyword::Drone) => Expr::Drone(Box::new(
            parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Number)?
        )),
        Token::Keyword(Keyword::Recv) => Expr::Recv(Box::new(
            parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        )),
        Token::Keyword(Keyword::Signal) => Expr::Signal,

        Token::Keyword(Keyword::Pos) => {
            let x = parse_expr(tokens, "x coordinate")?.expect_kind(ExprKind::Number)?;
            let y = parse_expr(tokens, "y coordinate")?.expect_kind(ExprKind::Number)?;
            Expr::Position(PositionExpr::Position(Box::new(x), Box::new(y)))
        },
        Token::Keyword(Keyword::Toward) => {
            let dir = parse_expr(tokens, "direction")?.expect_kind(ExprKind::Direction)?;
            let distance = parse_expr(tokens, "distance")?.expect_kind(ExprKind::Number)?;
            Expr::Position(PositionExpr::Direction(Box::new(dir), Box::new(distance)))
        },
        Token::Keyword(Keyword::Target) => {
            let drone = parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?;
            Expr::Position(PositionExpr::Target(Box::new(drone)))
        },
        Token::Keyword(Keyword::Wall) => Expr::Wall,
        Token::Keyword(Keyword::Cursor) => Expr::Position(PositionExpr::Cursor),

        Token::Keyword(Keyword::North)       => Expr::Direction(DirectionExpr::World(Direction::North)),
        Token::Keyword(Keyword::South)       => Expr::Direction(DirectionExpr::World(Direction::South)),
        Token::Keyword(Keyword::East)        => Expr::Direction(DirectionExpr::World(Direction::East)),
        Token::Keyword(Keyword::West)        => Expr::Direction(DirectionExpr::World(Direction::West)),
        Token::Keyword(Keyword::Forward)     => Expr::Direction(DirectionExpr::Relative(Direction::North)),
        Token::Keyword(Keyword::Backward)    => Expr::Direction(DirectionExpr::Relative(Direction::South)),
        Token::Keyword(Keyword::Right)       => Expr::Direction(DirectionExpr::Relative(Direction::East)),
        Token::Keyword(Keyword::Left)        => Expr::Direction(DirectionExpr::Relative(Direction::West)),
        Token::Keyword(Keyword::Clockwise)   => Expr::Rotation(Rotation::Clockwise),
        Token::Keyword(Keyword::Widdershins) => Expr::Rotation(Rotation::Widdershins),

        Token::Keyword(Keyword::Expr) => Expr::Expr(Box::new(parse_expr(tokens, expected)?)),
        Token::Keyword(Keyword::Inst) => Expr::Instruction(Box::new(parse_instruction(tokens)?)),

        // Operators
        Token::Keyword(Keyword::Add) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Add, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Sub) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sub, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Mul) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Mul, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Div) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Div, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Mod) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Mod, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Neg) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sub,
        ),
        Token::Keyword(Keyword::Lt) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Lt, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Lte) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Lte, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Gt) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Gt, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Gte) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Gte, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Eq) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Eq, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Neq) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Neq, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::And) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::And, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Or) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Or, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        Token::Keyword(Keyword::Not) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Not,
        ),
        
        Token::Keyword(Keyword::Sqrt) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sqrt,
        ),
        Token::Keyword(Keyword::Sin) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sin,
        ),
        Token::Keyword(Keyword::Cos) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Cos,
        ),
        Token::Keyword(Keyword::Tan) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Tan,
        ),

        other => return Err(ParseError::UnexpectedExpression(other)),
    };

    // Binary op (infix)
    if let Some(Token::Operator(op)) = tokens.peek() {
        let op = *op;
        tokens.next();  // Consume operator
        let rhs = parse_expr(tokens, expected)?;
        return Ok(Expr::BinOp(Box::new(expr), op.clone(), Box::new(rhs)))
    }

    Ok(expr)
}

pub fn parse_instruction(tokens: &mut Tokens) -> Result<Instruction, ParseError> {
    use Keyword::*;

    let inst = match next(tokens, "instruction")? {
        Token::Keyword(NoOp) => Instruction::NoOp,
        Token::Keyword(Halt) => Instruction::Halt,

        Token::Keyword(Set) => Instruction::Set {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        Token::Keyword(Push) => Instruction::Push {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        Token::Keyword(Pop) => Instruction::Pop {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        },
        Token::Keyword(Free) => Instruction::Free {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        },
        
        Token::Keyword(Broadcast) => Instruction::Broadcast {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        Token::Keyword(Send) => Instruction::Send {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        
        Token::Keyword(Do) => Instruction::Do {
            inst: parse_expr(tokens, "instruction")?.expect_kind(ExprKind::Instruction)?
        },
        Token::Keyword(Keyword::Macro) => {
            let var = Variable::Global(parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?);
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Instruction::Macro{var, args}
        },

        Token::Keyword(Jump) => Instruction::Jump {
            dest: parse_expr(tokens, "jump destination")?.expect_kind(ExprKind::JumpDest)?
        },
        Token::Keyword(If) => Instruction::If {
            cond: parse_expr(tokens, "condition")?.expect_kind(ExprKind::Bool)?
        },

        Token::Keyword(Charge) => Instruction::Charge,
        Token::Keyword(PickUp) => Instruction::PickUp { 
            item: parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?,
        },
        Token::Keyword(Drop) => Instruction::Drop { 
            item: parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?,
        },
        Token::Keyword(Use) => Instruction::Use { 
            item: parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?,
        },

        Token::Keyword(Move) => Instruction::Move {
            pos: parse_expr(tokens, "position")?.expect_kind(ExprKind::Position)?
        },
        Token::Keyword(Step) => Instruction::Step {
            pos: parse_expr(tokens, "position")?.expect_kind(ExprKind::Position)?
        },
        Token::Keyword(Turn) => Instruction::Turn {
            dir: parse_expr(tokens, "direction")?.expect_kind(ExprKind::Direction)?
        },

        Token::Keyword(Throw) => Instruction::Throw {
            err: parse_expr(tokens, "error")?.expect_kind(ExprKind::String)?
        },

        other => return Err(ParseError::UnexpectedInstruction(other)),
    };
    Ok(inst)
}

pub fn parse_command(tokens: &mut Tokens) -> Result<Command, ParseError> {
    use Keyword::*;

    let cmd = match next(tokens, "command")? {
        Token::Keyword(Order) => Command::OrderDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            inst: parse_instruction(tokens)?
        },
        Token::Keyword(Assign) => Command::AssignDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            dest: parse_expr(tokens, "dest")?.expect_kind(ExprKind::JumpDest)?,
        },
        Token::Keyword(Memset) => Command::MemSetDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?,
            val: parse_expr(tokens, "expr")?,
        },
        Token::Keyword(Memfree) => Command::MemFreeDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?,
        },
        Token::Keyword(Memclear) => Command::MemClearDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?,
        },
        Token::Keyword(Eval) => Command::Eval {
            expr: parse_expr(tokens, "expression")?
        },
        Token::Keyword(Cursor) => Command::Cursor {
            pos: parse_expr(tokens, "position expression")?
        },
        Token::Keyword(Cam) => Command::Cam {
            pos: parse_expr(tokens, "position expression")?
        },
        Token::Keyword(Pause) => Command::Pause {
            drone: parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?,
        },
        Token::Keyword(Unpause) => Command::Unpause {
            drone: parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?,
        },
        Token::Keyword(Send) => Command::Send {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        Token::Keyword(Set) => Command::Set {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        Token::Keyword(Name) => Command::Name {
            expr: parse_expr(tokens, "value")?,
            name: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
        },
        Token::Keyword(Load) => Command::Load {
            file: parse_expr(tokens, "file path")?.expect_kind(ExprKind::String)?
        },
        Token::Keyword(Save) => Command::Save {
            file: parse_expr(tokens, "file path")?.expect_kind(ExprKind::String)?
        },
        Token::Keyword(New) => {
            match next(tokens, "new item")? {
                Token::Keyword(Routine) => Command::NewRoutine,
                other => return Err(ParseError::UnexpectedCommand(other))
            }
        }
        Token::Keyword(Help) => Command::Help {
            kw: tokens.next().unwrap_or(Token::Keyword(Help)),
        },
        Token::Keyword(Finish) => Command::Finish,
        Token::Keyword(Add) => Command::Add {
            line: parse_expr(tokens, "line")?.expect_kind(ExprKind::String)?
        },
        Token::Keyword(Keyword::Macro) => {
            let var = parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?;
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Command::Macro{var, args}
        },
        Token::Keyword(Keyword::MakeMacro) => Command::MakeMacro {
            name: parse_expr(tokens, "name")?.expect_kind(ExprKind::String)?,
            cmd: Box::new(parse_command(tokens)?)
        },
        other => return Err(ParseError::UnexpectedCommand(other)),
    };
    Ok(cmd)
}

pub fn parse_boot_command(tokens: &mut Tokens) -> Result<BootCommand, ParseError> {
    use Keyword::*;

    let cmd = match next(tokens, "command")? {
        Token::Keyword(Start) => BootCommand::StartNew,
        Token::Keyword(Load) => {
            let path = parse_expr(tokens, "path")?;
            let path = eval_expr_prim(path.clone())?
                .expect()
                .map_err(|_| ParseError::InvalidType(path, ExprKind::String))?;
            BootCommand::Load(path)
        }
        Token::Keyword(Config) => {
            let config = parse_expr(tokens, "config")?;
            let config = eval_expr_prim(config.clone())?
                .expect()
                .map_err(|_| ParseError::InvalidType(config, ExprKind::String))?;
            let val = parse_expr(tokens, "value")?;
            BootCommand::Config(config, val)
        }
        other => return Err(ParseError::UnexpectedCommand(other)),
    };
    Ok(cmd)
}

pub fn parse_label(mut tokens: Tokens) -> Result<String, ParseError> {
    tokens.next();  // Consume label keyword

    let token = next(&mut tokens, "label")?;
    let Token::String(label) = token else {
        return Err(ParseError::UnexpectedLabel(token))
    };
    
    // Extra tokens
    if tokens.peek().is_some() {
        return Err(ParseError::ExtraTokens(tokens.collect()))
    }

    Ok(label)
}

pub fn parse_full_command(mut tokens: Tokens) -> Result<Command, ParseError> {
    // Empty
    if tokens.peek().is_none() {
        return Err(ParseError::Empty)
    }

    let cmd = parse_command(&mut tokens)?;

    // Extra tokens
    if tokens.peek().is_some() {
        return Err(ParseError::ExtraTokens(tokens.collect()))
    }

    Ok(cmd)
}

pub fn parse_full_instruction(mut tokens: Tokens) -> Result<Instruction, ParseError> {
    // Empty
    if tokens.peek().is_none() {
        return Err(ParseError::Empty)
    }

    let inst = parse_instruction(&mut tokens)?;

    // Extra tokens
    if tokens.peek().is_some() {
        return Err(ParseError::ExtraTokens(tokens.collect()))
    }

    Ok(inst)
}

pub fn parse_full_boot_command(mut tokens: Tokens) -> Result<BootCommand, ParseError> {
    // Empty
    if tokens.peek().is_none() {
        return Err(ParseError::Empty)
    }

    let cmd = parse_boot_command(&mut tokens)?;

    // Extra tokens
    if tokens.peek().is_some() {
        return Err(ParseError::ExtraTokens(tokens.collect()))
    }

    Ok(cmd)
}

#[derive(Debug, Clone)]
pub enum ParsedRoutineLine {
    Inst(Instruction),
    Label(String),
    Empty
}

pub fn parse_routine_line(str: String) -> Result<ParsedRoutineLine, ParseError> {
    let tokens = lexer::tokenize(str, TokenSpace::Routine);
    let mut tokens = tokens.into_iter().peekable();

    match tokens.peek() {
        Some(Token::Keyword(Keyword::Label)) => {
            let label = parse_label(tokens)?;
            Ok(ParsedRoutineLine::Label(label))
        }
        Some(_) => {
            let inst: Instruction = parse_full_instruction(tokens)?;
            Ok(ParsedRoutineLine::Inst(inst))
        }
        None => Ok(ParsedRoutineLine::Empty)
    }
}