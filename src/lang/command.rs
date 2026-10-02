use serde::{Serialize, Deserialize};

use crate::{drone::DroneOrder, error::Error, gamestate::{GameState, Registry, RegistryError}, lang::{expression::{EvalContext, Expect, Expr}, instruction::Instruction, lexer, parser}, serialize::{self, SaveError, SerializeKind}, terminal::{Camera, UiState}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OrderDrone{drone: Expr, inst: Instruction},
    Eval{expr: Expr},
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
        variables,
    };
    
    let res = match command {
        Command::OrderDrone { drone, inst } => {
            let res = format!("Ordered drone '{drone:?}' to '{inst:?}'");

            let id = game_state.eval_expr(drone, &context)?.expect()?;
            let drone = game_state.get_drone_mut(id)?;
            drone.order = DroneOrder::Order(inst);
            res
        },
        Command::Eval { expr } => {
            let eval = game_state.eval_expr(expr, &context)?;
            format!("Evaluated to: {eval:?}")
        },
    };
    Ok(res)
}

pub type CommandId = u32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CommandDefKind {
    Command,
    Instruction,
    Expression,
    Routine,
}
impl CommandDefKind {
    pub fn msg(&self) -> String {
        use CommandDefKind::*;
        match self {
            Command => "CMD",
            Instruction => "INST",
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
    pub fn command_from_name(&self, name:&str) -> Result<CommandId, Error> {
        self.commands.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(Error::Registry(RegistryError::NoSuchCommandName(name.into())))
    }

    pub fn get_command(&self, id: &CommandId) -> Result<&CommandDef, Error> {
        self.commands.get(id).ok_or(Error::Registry(RegistryError::NoSuchCommandId(*id)))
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