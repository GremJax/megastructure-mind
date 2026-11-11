use std::{fs::File, io::Read};

use serde::{Serialize, Deserialize};

use crate::{drone::{DroneId, DroneOrder, SignalId}, error::{Error, LookupError}, gamestate::{GameState, Registry, RegistryError}, lang::{error::{ParseError, RuntimeError}, expression::{EvalContext, EvalExpr, Expect, Expr, ExprKind}, help::HelpId, instruction::Instruction, lexer::{self, TokKind, Token}, parser, routine::{JumpDest, Routine}}, screens, serialize::{self, SaveError, SerializeKind}, terminal::{Camera, SelectedSide, UiState}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    OrderDrone{drone: Expr, inst: Instruction},
    AssignDrone{drone: Expr, dest: Expr},
    MemSetDrone{drone: Expr, var: Expr, val: Expr},
    MemFreeDrone{drone: Expr, var: Expr},
    MemClearDrone{drone: Expr},
    Eval{expr: Expr},
    Name{expr: Expr, name: Expr},
    Set{var: Expr, value: Expr},
    Send{signal: Expr},
    Pause{drone: Expr},
    Unpause{drone: Expr},

    MakeMacro{name: Expr, cmd: Box<Command>},
    Macro{var: Expr, args:Vec<Expr>},

    Cursor{pos: Expr},
    Cam{pos: Expr},

    Load{file: Expr},
    Save{file: Expr},

    NewRoutine, Finish,
    Add{line: Expr},
    Help{kw: Option<Token>},
}
impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Command::*;
        match self {
            OrderDrone { drone, inst } => write!(f, "order {drone} {inst}"),
            AssignDrone { drone, dest } => write!(f, "assign {drone} {dest}"),
            MemSetDrone { drone, var, val } => write!(f, "memset {drone} {var} {val}"),
            MemFreeDrone { drone, var } => write!(f, "memfree {drone} {var}"),
            MemClearDrone { drone } => write!(f, "memclear {drone}"),
            Eval { expr } => write!(f, "eval {expr}"),
            Name { expr, name } => write!(f, "name {expr} {name}"),
            Set { var, value } => write!(f, "set {var} {value}"),
            Send { signal } => write!(f, "send {signal}"),
            Pause { drone } => write!(f, "pause {drone}"),
            Unpause { drone } => write!(f, "unpause {drone}"),
            MakeMacro { name, cmd } => write!(f, "makemacro {name} {cmd}"),
            Cursor { pos } => write!(f, "cursor {pos}"),
            Cam { pos } => write!(f, "cam {pos}"),
            Load { file } => write!(f, "load {file}"),
            Save { file } => write!(f, "save {file}"),
            NewRoutine => write!(f, "new routine"),
            Finish => write!(f, "finish"),
            Add { line } => write!(f, "add {line}"),
            Help { kw } => write!(f, "help {kw:?}"),
            Macro{var, args} => {
                let mut str = format!("macro {var}");
                for arg in args {
                    str += &format!(" {arg}");
                }
                write!(f, "{str}")
            }
        }
    }
}

pub fn execute_command(command: String, game_state:&mut GameState, ui_state:&mut UiState, camera:&mut Camera) -> String {
    let tokens = lexer::tokenize(command, lexer::TokenSpace::Command);
    let tokens = tokens.into_iter().peekable();

    let parsed = match parser::parse_full_command(tokens) {
        Ok(parsed) => parsed,
        Err(e) => return format!("Parse error: {e}")
    };

    let origin = camera.cursor.clone();
    let variables = game_state.globals.clone();

    let context = EvalContext {
        camera: Some(camera),
        origin: Some(&origin),
        drone: None,
        routine: None,
        variables,
        args: vec![],
    };

    match execute(parsed, game_state, ui_state, &context) {
        Ok(res) => res,
        Err(e) => format!("Command error: {e}")
    }
}

pub fn execute(command: Command, game_state:&mut GameState, ui_state:&mut UiState, context: &EvalContext<'_>) -> Result<String, Error> {
    let res = match command {
        Command::OrderDrone { drone, inst } => {
            let res = format!("Ordered '{drone}' to '{inst}'");

            let id = game_state.eval_expr(drone, &context)?.expect()?;
            let drone = game_state.get_drone_mut(id)?;
            drone.order = DroneOrder::Order(inst);
            res
        },
        Command::AssignDrone { drone, dest } => {
            let res = format!("Assigned '{drone}' to '{dest}'");

            let dest: JumpDest = game_state.eval_expr(dest, &context)?.expect()?;
            let id = game_state.eval_expr(drone, &context)?.expect()?;
            game_state.jump_drone(id, dest)?;
            res
        },
        Command::MemSetDrone { drone, var, val } => {
            let res = format!("Set '{drone}' var '{var}' to '{val}'");
            let var = game_state.eval_expr(var, &context)?.expect()?;
            let val = game_state.eval_expr_raw(val, &context)?;
            let id = game_state.eval_expr(drone, &context)?.expect()?;
            let drone = game_state.get_drone_mut(id)?;
            drone.variables.set(&var, val);
            res
        }
        Command::MemFreeDrone { drone, var } => {
            let res = format!("Freed '{drone}' var '{var}'");
            let var = game_state.eval_expr(var, &context)?.expect()?;
            let id = game_state.eval_expr(drone, &context)?.expect()?;
            let drone = game_state.get_drone_mut(id)?;
            drone.variables.free(&var); 
            res
        }
        Command::MemClearDrone { drone } => {
            let res = format!("Cleared '{drone}' memory");
            let id = game_state.eval_expr(drone, &context)?.expect()?;
            let drone = game_state.get_drone_mut(id)?;
            drone.variables.clear(); 
            res
        }

        Command::Eval { expr } => {
            let eval = game_state.eval_expr(expr, &context)?;
            format!("Evaluated to: {eval}")
        },
        Command::Set { var, value } => {
            let var = game_state.eval_expr(var, &context)?.expect()?;
            let value = game_state.eval_expr_raw(value, &context)?;
            let res = format!("Set '{var}' to '{value}'");
            game_state.globals.set(&var, value);
            res
        }
        Command::Send { signal } => {
            let signal: i32 = game_state.eval_expr(signal, &context)?.expect()?;
            let signal = SignalId::Signal(signal as u32);
            let origin = context.origin()?;
            game_state.send_signal(signal.clone(), origin, 10);
            format!("Sent '{signal}' to {origin}")
        },
        Command::Pause { drone } => {
            let res = format!("Paused '{drone}'");
            let id: DroneId = game_state.eval_expr(drone, &context)?.expect()?;
            game_state.get_drone_mut(id)?.set_flag(crate::drone::FLAG_PAUSED);
            res
        }
        Command::Unpause { drone } => {
            let res = format!("Unpaused '{drone}'");
            let id: DroneId = game_state.eval_expr(drone, &context)?.expect()?;
            game_state.get_drone_mut(id)?.clr_flag(crate::drone::FLAG_PAUSED);
            res
        }
        Command::Cam { pos } => {
            let res = format!("Set cam target to '{pos}'");
            game_state.camera_target = pos;
            res
        },
        Command::Cursor { pos } => {
            let res = format!("Set cursor target to '{pos}'");
            game_state.cursor_target = pos;
            res
        },
        Command::Name { expr, name } => {
            let res = format!("Named '{expr}' as '{name}'");
            let eval = game_state.eval_expr_raw(expr, &context)?;
            let name: String = game_state.eval_expr(name, &context)?.expect()?;
            game_state.globals.set(&name, eval);
            res
        },
        Command::Load { file } => {
            let file_name: String = game_state.eval_expr(file, &context)?.expect()?;
            let extension = file_name.split('.').last().ok_or(Error::FileNotFound(file_name.clone()))?;
            let ft = FileType::from(extension).ok_or(Error::FileNotFound(file_name.clone()))?;

            let res = match ft {
                FileType::CommandBatch => command_batch(file_name, game_state, ui_state, context)?,
                FileType::Routine => load_routine(file_name, game_state)?,
                FileType::Save => todo!(),
            };
            res
        }
        Command::Save { file } => {
            let file_name: String = game_state.eval_expr(file, &context)?.expect()?;
            game_state.save(file_name.as_str())?;
            format!("File saved as '{file_name}.ams'")
        }
        Command::NewRoutine => {
            let id = game_state.create_routine();
            game_state.start_editing_routine(id)?;
            ui_state.sidebar.set_screen_builder(Box::new(screens::routine_edit(id)));
            ui_state.side = crate::terminal::SelectedSide::Right;
            format!("Created new routine '{id}'")
        }
        Command::Add { line } => {
            let line: String = game_state.eval_expr(line, &context)?.expect()?;
            if !game_state.edit_routine_lines.is_empty() {
                game_state.edit_routine_lines.insert_newline();
            }
            game_state.edit_routine_lines.insert_str(line);
            format!("Added line to routine")
        }
        Command::Finish => {
            game_state.confirm_editing_routine()?;
            ui_state.sidebar.set_screen_builder(Box::new(screens::data()));
            format!("Confirmed routine edits")
        }
        Command::Help{ kw } => {
            ui_state.side = SelectedSide::Right;
            let res = if let Some(kw) = kw {
                for help in &game_state.known_help {
                    match (help, &kw.kind) {
                        (HelpId::Instruction(h), TokKind::Keyword(kw)) if *h == *kw => {
                            ui_state.sidebar.set_screen_builder(Box::new(screens::HelpInstructionsBuilder));
                            return Ok(format!("Displaying help for instruction '{h:?}'"))
                        }
                        (HelpId::Expression(h), TokKind::Keyword(kw)) if *h == *kw => {
                            ui_state.sidebar.set_screen_builder(Box::new(screens::HelpExpressionsBuilder));
                            return Ok(format!("Displaying help for expression '{h:?}'"))
                        }
                        (HelpId::Command(h), TokKind::Keyword(kw)) if *h == *kw => {
                            ui_state.sidebar.set_screen_builder(Box::new(screens::HelpCommandsBuilder));
                            return Ok(format!("Displaying help for command '{h:?}'"))
                        }
                        _ => {}
                    }
                }
                format!("Unknown input {kw:?}; navigate help menu with arrow keys")
            } else { 
                format!("Navigate help menu with arrow keys") 
            };
            ui_state.sidebar.set_screen_builder(Box::new(screens::help()));
            res
        }
        Command::Macro{ var, args } => {
            let name: String = game_state.eval_expr(var, &context)?.expect()?;
            let cmd = game_state.macros.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, cmd)| cmd.clone())
                .ok_or(Error::Lookup(LookupError::NoSuchMacro(name)))?;
            
            let mut eval_args = Vec::new();
            for arg in args {
                let eval = game_state.eval_expr_raw(arg, &context)?;
                eval_args.push(eval);
            }

            let context = EvalContext{ args:eval_args, ..context.clone() };
            execute(cmd, game_state, ui_state, &context)?
        }
        Command::MakeMacro{ name, cmd } => {
            let name: String = game_state.eval_expr(name, &context)?.expect()?;
            let res = format!("Created macro {name}");
            game_state.macros.push((name, *cmd));
            res
        }
    };
    Ok(res)
}

#[derive(Copy, Clone, Debug)]
pub enum FileType {
    CommandBatch,
    Routine,
    Save,
}
impl FileType {
    pub fn from(extension: &str) -> Option<Self> {
        let ft = match extension {
            "amc" => Self::CommandBatch,
            "amr" => Self::Routine,
            "ams" => Self::Save,
            _ => return None,
        };
        Some(ft)
    }

    pub fn extension(&self) -> &str {
        match self {
            FileType::CommandBatch => "amc",
            FileType::Routine => "amr",
            FileType::Save => "ams",
        }
    }
}

pub fn command_batch(file_name: String, game_state:&mut GameState, ui_state:&mut UiState, context: &EvalContext<'_>) -> Result<String, Error> {
    let path = format!("src/{file_name}",);
    let mut file = File::open(path).map_err(|_| Error::FileNotFound(file_name.clone()))?;

    let mut commands = String::new();
    file.read_to_string(&mut commands).map_err(|_| Error::FileNotFound(file_name.clone()))?;

    let mut num_errors = 0;
    let mut errors = Vec::new();
    
    for command in commands.as_str().split('\n') {
        let tokens = lexer::tokenize(format!("{command}"), lexer::TokenSpace::Command);
        let tokens = tokens.into_iter().peekable();

        let parsed = match parser::parse_full_command(tokens) {
            Ok(parsed) => parsed,
            Err(ParseError::Empty) => continue,
            Err(e) => {
                num_errors += 1;
                errors.push(e.into());
                continue
            }
        };

        match execute(parsed, game_state, ui_state, &context) {
            Ok(_) => {},
            Err(e) => {
                num_errors += 1;
                errors.push(e);
            }
        }
    }

    let res = format!("Loaded file '{file_name}' with {num_errors} errors: {:?}", errors);
    Ok(res)
}

pub fn load_routine(file_name: String, game_state:&mut GameState) -> Result<String, Error> {
    let path = format!("rtn/{file_name}",);
    let mut file = File::open(path).map_err(|_| Error::FileNotFound(file_name.clone()))?;

    let mut plaintext = String::new();
    file.read_to_string(&mut plaintext).map_err(|_| Error::FileNotFound(file_name.clone()))?;

    let lines: Vec<String> = plaintext.lines().map(|s| s.into()).collect();

    let id = game_state.create_routine();
    let rtn = game_state.get_routine_mut(id).unwrap();
    rtn.plaintext = lines;
    rtn.update_from_plaintext();

    let res = format!("Loaded file '{file_name}' as a routine");
    Ok(res)
}