use std::{fs::File, io::Read};

use serde::{Serialize, Deserialize};

use crate::{drone::{DroneId, DroneOrder, SignalId}, error::Error, gamestate::{GameState, Registry, RegistryError}, lang::{error::{ParseError, RuntimeError}, expression::{EvalContext, EvalExpr, Expect, Expr, ExprKind}, help::HelpId, instruction::Instruction, lexer::{self, Token}, parser, routine::JumpDest}, screens, serialize::{self, SaveError, SerializeKind}, terminal::{Camera, SelectedSide, UiState}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OrderDrone{drone: Expr, inst: Instruction},
    AssignDrone{drone: Expr, dest: Expr},
    Eval{expr: Expr},
    Name{expr: Expr, name: Expr},
    Set{var: Expr, value: Expr},
    Send{signal: Expr},
    Pause{drone: Expr},
    Unpause{drone: Expr},

    Cursor{pos: Expr},
    Cam{pos: Expr},

    Load{file: Expr},
    Save{file: Expr},

    NewRoutine, Finish,
    Add{line: Expr},
    Help{kw: Token},
}

pub fn execute_command(command: String, game_state:&mut GameState, ui_state:&mut UiState, camera:&mut Camera) -> String {
    let tokens = lexer::tokenize(command, lexer::TokenSpace::Command);
    let tokens = tokens.into_iter().peekable();

    let parsed = match parser::parse_full_command(tokens) {
        Ok(parsed) => parsed,
        Err(e) => return format!("Parse error: {e}")
    };

    match execute(parsed, game_state, ui_state, camera) {
        Ok(res) => res,
        Err(e) => format!("Command error: {e}")
    }
}

pub fn execute(command: Command, game_state:&mut GameState, ui_state:&mut UiState, camera:&mut Camera) -> Result<String, Error> {
    let origin = camera.cursor.clone();
    let variables = game_state.globals.clone();

    let context = EvalContext {
        camera: Some(camera),
        origin: Some(&origin),
        drone: None,
        routine: None,
        variables,
    };
    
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

                match execute(parsed, game_state, ui_state, camera) {
                    Ok(_) => {},
                    Err(e) => {
                        num_errors += 1;
                        errors.push(e);
                    }
                }
            }

            format!("Loaded file '{file_name}' with {num_errors} errors: {:?}", errors)
        }
        Command::Save { file } => {
            let file_name: String = game_state.eval_expr(file, &context)?.expect()?;
            game_state.save(file_name.as_str())?;
            format!("File saved as '{file_name}.dsv'")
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
            game_state.edit_routine_lines.insert_newline();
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
            for help in &game_state.known_help {
                match (help, &kw) {
                    (HelpId::Instruction(h), Token::Keyword(kw)) if *h == *kw => {
                        ui_state.sidebar.set_screen_builder(Box::new(screens::help_instructions()));
                        return Ok(format!("Displaying help for instruction '{h:?}'"))
                    }
                    (HelpId::Expression(h), Token::Keyword(kw)) if *h == *kw => {
                        ui_state.sidebar.set_screen_builder(Box::new(screens::help_expressions()));
                        return Ok(format!("Displaying help for expression '{h:?}'"))
                    }
                    (HelpId::Command(h), Token::Keyword(kw)) if *h == *kw => {
                        ui_state.sidebar.set_screen_builder(Box::new(screens::help_commands()));
                        return Ok(format!("Displaying help for command '{h:?}'"))
                    }
                    (HelpId::Operator(h), Token::Operator(kw)) if *h == *kw => {
                        ui_state.sidebar.set_screen_builder(Box::new(screens::help_operators()));
                        return Ok(format!("Displaying help for operator '{h:?}'"))
                    }
                    _ => {}
                }
            }
            ui_state.sidebar.set_screen_builder(Box::new(screens::help()));
            format!("Unknown input; navigate help menu with arrow keys")
        }
    };
    Ok(res)
}