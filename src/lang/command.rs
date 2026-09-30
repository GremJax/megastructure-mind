use serde::{Serialize, Deserialize};

use crate::{error::Error, gamestate::{Registry, RegistryError}, lang::{expression::Expr, instruction::Instruction}, serialize::{self, SaveError, SerializeKind}};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OrderDrone{drone: Expr, inst: Instruction},
    Eval{expr: Expr},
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