use ratatui::text::Span;

use crate::{boot::BootCommand, drone::{Direction, Rotation}, lang::{
    command::Command, error::ParseError, expression::{self, DirectionExpr, Expect, Expr, ExprKind, PositionExpr, eval_expr_prim}, instruction::Instruction, lexer::{self, Keyword, Operator, STYLE_COMMAND, STYLE_ERROR, STYLE_WHITESPACE, TokKind, Token, TokenSpace, Tokens}, variable::Variable
}};

fn next(tokens: &mut Tokens, expected: &'static str) -> Result<Token, ParseError> {
    tokens.next().ok_or(ParseError::Eof(expected))
}

pub fn parse_expr(tokens: &mut Tokens, expected: &'static str) -> Result<Expr, ParseError> {
    // Unary op (prefix)
    let token = next(tokens, expected)?;
    if let TokKind::Operator(op) = token.kind {
        let expr = parse_expr(tokens, expected)?;
        return Ok(Expr::UnOp(Box::new(expr), op.clone()))
    }

    // Expression
    let expr = match token.kind {
        TokKind::Number(num) => Expr::Number(num),
        TokKind::String(str) => Expr::String(str),
        TokKind::Keyword(Keyword::True) => Expr::Bool(true),
        TokKind::Keyword(Keyword::False) => Expr::Bool(false),

        TokKind::Keyword(Keyword::Any) => Expr::Any,
        TokKind::Keyword(Keyword::None) => Expr::None,
        
        TokKind::Keyword(Keyword::Item) => Expr::Item(Box::new(
            parse_expr(tokens, "item name")?.expect_kind(ExprKind::String)?
        )),
        TokKind::Keyword(Keyword::Count) => Expr::Count(
            Box::new(parse_expr(tokens, "count")?.expect_kind(ExprKind::Number)?),
            Box::new(if tokens.peek().is_some(){ 
                parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?
            } else { expression::Expr::Any })
        ),

        TokKind::Keyword(Keyword::Var) => Expr::Variable(Box::new(Variable::Local(
            parse_expr(tokens, "local var name")?.expect_kind(ExprKind::String)?
        ))),
        TokKind::Keyword(Keyword::Global) => Expr::Variable(Box::new(Variable::Global(
            parse_expr(tokens, "global var name")?.expect_kind(ExprKind::String)?
        ))),
        
        TokKind::Keyword(Keyword::Arg) => Expr::Arg(Box::new(
            parse_expr(tokens, "arg idx")?.expect_kind(ExprKind::Number)?
        )),
        TokKind::Keyword(Keyword::Macro) => {
            let name = Box::new(Variable::Global(parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?));
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Expr::Macro(name, args)
        },
        TokKind::Keyword(Keyword::Len) => Expr::Len(Box::new(
            parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        )),

        TokKind::Keyword(Keyword::Label) => Expr::Label(Box::new(
            parse_expr(tokens, "label")?.expect_kind(ExprKind::String)?
        )),
        TokKind::Keyword(Keyword::Line) => Expr::Line(Box::new(
            parse_expr(tokens, "line number")?.expect_kind(ExprKind::Number)?
        )),
        TokKind::Keyword(Keyword::Routine) => {
            let rtn = parse_expr(tokens, "routine id")?.expect_kind(ExprKind::Number)?;
            let line = if let Some(next) = tokens.peek() && let TokKind::Keyword(Keyword::Line) = next.kind {
                // Get line
                tokens.next();
                Some(Box::new(parse_expr(tokens, "line number")?.expect_kind(ExprKind::Number)?))
            } else {
                None
            };

            Expr::Routine(Box::new(rtn), line)
        },

        TokKind::Keyword(Keyword::Drone) => Expr::Drone(Box::new(
            parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Number)?
        )),
        TokKind::Keyword(Keyword::Recv) => Expr::Recv(Box::new(
            parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        )),
        TokKind::Keyword(Keyword::Signal) => Expr::Signal,

        TokKind::Keyword(Keyword::Pos) => {
            let x = parse_expr(tokens, "x coordinate")?.expect_kind(ExprKind::Number)?;
            let y = parse_expr(tokens, "y coordinate")?.expect_kind(ExprKind::Number)?;
            Expr::Position(PositionExpr::Position(Box::new(x), Box::new(y)))
        },
        TokKind::Keyword(Keyword::Toward) => {
            let dir = parse_expr(tokens, "direction")?.expect_kind(ExprKind::Direction)?;
            let distance = parse_expr(tokens, "distance")?.expect_kind(ExprKind::Number)?;
            Expr::Position(PositionExpr::Direction(Box::new(dir), Box::new(distance)))
        },
        TokKind::Keyword(Keyword::Target) => {
            let drone = parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?;
            Expr::Position(PositionExpr::Target(Box::new(drone)))
        },
        TokKind::Keyword(Keyword::Wall) => Expr::Wall,
        TokKind::Keyword(Keyword::Cursor) => Expr::Position(PositionExpr::Cursor),

        TokKind::Keyword(Keyword::North)       => Expr::Direction(DirectionExpr::World(Direction::North)),
        TokKind::Keyword(Keyword::South)       => Expr::Direction(DirectionExpr::World(Direction::South)),
        TokKind::Keyword(Keyword::East)        => Expr::Direction(DirectionExpr::World(Direction::East)),
        TokKind::Keyword(Keyword::West)        => Expr::Direction(DirectionExpr::World(Direction::West)),
        TokKind::Keyword(Keyword::Forward)     => Expr::Direction(DirectionExpr::Relative(Direction::North)),
        TokKind::Keyword(Keyword::Backward)    => Expr::Direction(DirectionExpr::Relative(Direction::South)),
        TokKind::Keyword(Keyword::Right)       => Expr::Direction(DirectionExpr::Relative(Direction::East)),
        TokKind::Keyword(Keyword::Left)        => Expr::Direction(DirectionExpr::Relative(Direction::West)),
        TokKind::Keyword(Keyword::Clockwise)   => Expr::Rotation(Rotation::Clockwise),
        TokKind::Keyword(Keyword::Widdershins) => Expr::Rotation(Rotation::Widdershins),

        TokKind::Keyword(Keyword::Expr) => Expr::Expr(Box::new(parse_expr(tokens, expected)?)),
        TokKind::Keyword(Keyword::Inst) => Expr::Instruction(Box::new(parse_instruction(tokens)?)),
        
        TokKind::Keyword(Keyword::Editing) => Expr::Editing,

        // Operators
        TokKind::Keyword(Keyword::Add) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Add, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Sub) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sub, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Mul) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Mul, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Div) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Div, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Mod) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Mod, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Neg) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sub,
        ),
        TokKind::Keyword(Keyword::Lt) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Lt, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Lte) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Lte, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Gt) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Gt, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Gte) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Gte, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Eq) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Eq, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Neq) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Neq, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::And) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::And, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Or) => Expr::BinOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Or, 
            Box::new(parse_expr(tokens, expected)?)
        ),
        TokKind::Keyword(Keyword::Not) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Not,
        ),
        
        TokKind::Keyword(Keyword::Sqrt) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sqrt,
        ),
        TokKind::Keyword(Keyword::Sin) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Sin,
        ),
        TokKind::Keyword(Keyword::Cos) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Cos,
        ),
        TokKind::Keyword(Keyword::Tan) => Expr::UnOp(
            Box::new(parse_expr(tokens, expected)?), 
            Operator::Tan,
        ),

        _ => return Err(ParseError::UnexpectedExpression(token)),
    };

    // Binary op (infix)
    if let Some(token) = tokens.peek() && let TokKind::Operator(op) = token.kind {
        tokens.next();  // Consume operator
        let rhs = parse_expr(tokens, expected)?;
        return Ok(Expr::BinOp(Box::new(expr), op.clone(), Box::new(rhs)))
    }

    Ok(expr)
}

pub fn parse_instruction(tokens: &mut Tokens) -> Result<Instruction, ParseError> {
    use Keyword::*;

    let token = next(tokens, "instruction")?;
    let inst = match token.kind {
        TokKind::Keyword(NoOp) => Instruction::NoOp,
        TokKind::Keyword(Halt) => Instruction::Halt,

        TokKind::Keyword(Set) => Instruction::Set {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        TokKind::Keyword(Push) => Instruction::Push {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        TokKind::Keyword(Pop) => Instruction::Pop {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        },
        TokKind::Keyword(Free) => Instruction::Free {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?
        },
        
        TokKind::Keyword(Broadcast) => Instruction::Broadcast {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        TokKind::Keyword(Send) => Instruction::Send {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        
        TokKind::Keyword(Do) => Instruction::Do {
            inst: parse_expr(tokens, "instruction")?.expect_kind(ExprKind::Instruction)?
        },
        TokKind::Keyword(Keyword::Macro) => {
            let var = Variable::Global(parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?);
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Instruction::Macro{var, args}
        },

        TokKind::Keyword(Jump) => Instruction::Jump {
            dest: parse_expr(tokens, "jump destination")?.expect_kind(ExprKind::JumpDest)?
        },
        TokKind::Keyword(If) => Instruction::If {
            cond: parse_expr(tokens, "condition")?.expect_kind(ExprKind::Bool)?
        },
        TokKind::Keyword(Wait) => Instruction::Wait {
            ticks: parse_expr(tokens, "ticks")?.expect_kind(ExprKind::Number)?
        },

        TokKind::Keyword(Charge) => Instruction::Charge,
        TokKind::Keyword(PickUp) => Instruction::PickUp { 
            item: if tokens.peek().is_some() {
                parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?
            } else { expression::Expr::Any }
        },
        TokKind::Keyword(Drop) => Instruction::Drop { 
            item: if tokens.peek().is_some() {
                parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?
            } else { expression::Expr::Any }
        },
        TokKind::Keyword(Use) => Instruction::Use { 
            item: if tokens.peek().is_some() {
                parse_expr(tokens, "item")?.expect_kind(ExprKind::Item)?
            } else { expression::Expr::Any }
        },

        TokKind::Keyword(Move) => Instruction::Move {
            pos: parse_expr(tokens, "position")?.expect_kind(ExprKind::Position)?
        },
        TokKind::Keyword(Step) => Instruction::Step {
            pos: parse_expr(tokens, "position")?.expect_kind(ExprKind::Position)?
        },
        TokKind::Keyword(Turn) => Instruction::Turn {
            dir: parse_expr(tokens, "direction")?.expect_kind(ExprKind::Direction)?
        },

        TokKind::Keyword(Throw) => Instruction::Throw {
            err: parse_expr(tokens, "error")?.expect_kind(ExprKind::String)?
        },
        TokKind::Keyword(Alert) => Instruction::Alert {
            msg: parse_expr(tokens, "error")?.expect_kind(ExprKind::String)?,
            snd: if tokens.peek().is_some() {
                parse_expr(tokens, "sound")?.expect_kind(ExprKind::String)?
            } else { expression::Expr::String("alert.wav".into()) }
        },

        _ => return Err(ParseError::UnexpectedInstruction(token)),
    };
    Ok(inst)
}

pub fn parse_command(tokens: &mut Tokens) -> Result<Command, ParseError> {
    use Keyword::*;

    let token = next(tokens, "command")?;
    let cmd = match token.kind {
        TokKind::Keyword(Order) => Command::OrderDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            inst: parse_instruction(tokens)?
        },
        TokKind::Keyword(Assign) => Command::AssignDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            dest: parse_expr(tokens, "dest")?.expect_kind(ExprKind::JumpDest)?,
        },
        TokKind::Keyword(Move) => Command::OrderDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            inst: Instruction::Move{pos:parse_expr(tokens, "pos")?.expect_kind(ExprKind::Position)?},
        },
        TokKind::Keyword(Drone) => Command::OrderDrone { 
            drone: expression::Expr::Drone(Box::new(parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Number)?)), 
            inst: parse_instruction(tokens)?
        },
        TokKind::Keyword(Memset) => Command::MemSetDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?,
            val: parse_expr(tokens, "expr")?,
        },
        TokKind::Keyword(Memfree) => Command::MemFreeDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?, 
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?,
        },
        TokKind::Keyword(Memclear) => Command::MemClearDrone { 
            drone: parse_expr(tokens, "drone id")?.expect_kind(ExprKind::Drone)?,
        },
        TokKind::Keyword(Eval) => Command::Eval {
            expr: parse_expr(tokens, "expression")?
        },
        TokKind::Keyword(Cursor) => Command::Cursor {
            pos: parse_expr(tokens, "position expression")?
        },
        TokKind::Keyword(Cam) => Command::Cam {
            pos: parse_expr(tokens, "position expression")?
        },
        TokKind::Keyword(Pause) => Command::Pause {
            drone: parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?,
        },
        TokKind::Keyword(Unpause) => Command::Unpause {
            drone: parse_expr(tokens, "drone")?.expect_kind(ExprKind::Drone)?,
        },
        TokKind::Keyword(Send) => Command::Send {
            signal: parse_expr(tokens, "signal")?.expect_kind(ExprKind::Number)?
        },
        TokKind::Keyword(Set) => Command::Set {
            var: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
            value: parse_expr(tokens, "value")?
        },
        TokKind::Keyword(Name) => Command::Name {
            expr: parse_expr(tokens, "value")?,
            name: parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?, 
        },
        TokKind::Keyword(Load) => Command::Load {
            file: parse_expr(tokens, "file path")?.expect_kind(ExprKind::String)?
        },
        TokKind::Keyword(Save) => Command::Save {
            file: parse_expr(tokens, "file path")?.expect_kind(ExprKind::String)?
        },
        TokKind::Keyword(New) => {
            let token = next(tokens, "new item")?;
            match token.kind {
                TokKind::Keyword(Routine) => Command::NewRoutine,
                _ => return Err(ParseError::UnexpectedCommand(token))
            }
        }
        TokKind::Keyword(Help) => Command::Help {
            kw: tokens.next(),
        },
        TokKind::Keyword(Finish) => Command::Finish,
        TokKind::Keyword(Add) => Command::Add {
            line: parse_expr(tokens, "line")?.expect_kind(ExprKind::String)?
        },
        TokKind::Keyword(Keyword::Macro) => {
            let var = parse_expr(tokens, "var name")?.expect_kind(ExprKind::String)?;
            
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Command::Macro{var, args}
        },
        TokKind::Keyword(Keyword::MakeMacro) => Command::MakeMacro {
            name: parse_expr(tokens, "name")?.expect_kind(ExprKind::String)?,
            cmd: Box::new(parse_command(tokens)?)
        },

        // Try making a macro out of a string
        TokKind::String(str) => {
            let mut args = Vec::new();
            while tokens.peek().is_some() {
                args.push(parse_expr(tokens, "arg")?)
            }

            Command::Macro{var:expression::Expr::String(str), args}
        }

        _ => return Err(ParseError::UnexpectedCommand(token)),
    };
    Ok(cmd)
}

pub fn parse_boot_command(tokens: &mut Tokens) -> Result<BootCommand, ParseError> {
    use Keyword::*;

    let token = next(tokens, "command")?;
    let cmd = match token.kind {
        TokKind::Keyword(Start) => BootCommand::StartNew,
        TokKind::Keyword(Load) => {
            let path = parse_expr(tokens, "path")?;
            let path = eval_expr_prim(path.clone())?
                .expect()
                .map_err(|_| ParseError::InvalidType(path, ExprKind::String))?;
            BootCommand::Load(path)
        }
        TokKind::Keyword(Config) => {
            let config = parse_expr(tokens, "config")?;
            let config = eval_expr_prim(config.clone())?
                .expect()
                .map_err(|_| ParseError::InvalidType(config, ExprKind::String))?;
            let val = parse_expr(tokens, "value")?;
            BootCommand::Config(config, val)
        }
        _ => return Err(ParseError::UnexpectedCommand(token)),
    };
    Ok(cmd)
}

pub fn parse_label(mut tokens: Tokens) -> Result<String, ParseError> {
    tokens.next();  // Consume label keyword

    let token = next(&mut tokens, "label")?;
    let TokKind::String(label) = token.kind else {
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
    Empty,
    Err(ParseError)
}
impl ParsedRoutineLine {
    fn err(&self) -> Option<ParseError> {
        match self {
            ParsedRoutineLine::Err(err) => Some(err.clone()),
            _ => None
        }
    }

    fn err_span(&self) -> Option<lexer::Span> {
        match self {
            ParsedRoutineLine::Err(err) => err.span(),
            _ => None
        }
    }
}

pub fn parse_routine_line(str: String) -> ParsedRoutineLine {
    let tokens = lexer::tokenize(str, TokenSpace::Routine);
    let mut tokens = tokens.into_iter().peekable();

    match tokens.peek() {
        Some(tok) if let TokKind::Keyword(Keyword::Label) = tok.kind => {
            match parse_label(tokens) {
                Ok(label) => ParsedRoutineLine::Label(label),
                Err(err) => ParsedRoutineLine::Err(err),
            }
        }
        Some(_) => {
            match parse_full_instruction(tokens) {
                Ok(inst) => ParsedRoutineLine::Inst(inst),
                Err(err) => ParsedRoutineLine::Err(err),
            }
        }
        None => ParsedRoutineLine::Empty
    }
}

pub fn parse_for_screens<'a>(str: String, space: TokenSpace, cursor: Option<usize>) -> (Vec<Span<'a>>, Option<ParseError>) {
    let tokens = lexer::tokenize(str.clone(), space);
    let mut tokens = tokens.into_iter().peekable();

    let err = match space {
        TokenSpace::Routine => parse_routine_line(str.clone()).err(),
        TokenSpace::Command => parse_command(&mut tokens.clone()).err(),
        TokenSpace::Menu => parse_boot_command(&mut tokens.clone()).err(),
        TokenSpace::Var => parse_expr(&mut tokens.clone(), "").err(),
    };
    let err_span = err.as_ref().and_then(|e| e.span());

    let mut spans = Vec::new();
    let mut building = String::new();
    let mut current = STYLE_WHITESPACE;

    let mut c = 0;
    for ch in str.chars() {
        // Insert cursor
        if cursor == Some(c) {
            flush(&mut spans, &mut building, current);
            spans.push(Span::styled("|", STYLE_COMMAND));
        }

        // Discard tokens that ended before this char
        while tokens.next_if(|t| t.span.to <= c).is_some() {}
        
        // Error span, then token, then whitespace
        let style = if err_span.as_ref().is_some_and(|s| s.contains(c)) {
            STYLE_ERROR
        } else if let Some(t) = tokens.peek().filter(|t| t.span.contains(c)) {
            t.kind.color()
        } else {
            STYLE_WHITESPACE
        };

        // Style changed: start new span
        if style != current {
            flush(&mut spans, &mut building, current);
            current = style;
        }

        building.push(ch);
        c += 1;
    }

    flush(&mut spans, &mut building, current);

    // Cursor at the very end of the line
    if cursor == Some(c) {
        spans.push(Span::styled("|", STYLE_COMMAND));
    }

    (spans, err)
}

fn flush<'a>(spans: &mut Vec<Span<'a>>, building: &mut String, style: ratatui::style::Style) {
    if !building.is_empty() {
        spans.push(Span::styled(std::mem::take(building), style));
    }
}