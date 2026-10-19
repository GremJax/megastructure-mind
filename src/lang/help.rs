use serde::{Serialize, Deserialize};

use crate::{error::Error, event::MessageLines, gamestate::{Registry, RegistryError}, item::ItemId, lang::lexer::{Keyword, Operator}, recipe::RecipeId, serialize::{self, SaveError}};

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum HelpId {
    Command(Keyword),
    Instruction(Keyword),
    Expression(Keyword),
    Operator(Operator),
    Recipe(RecipeId),
    Item(ItemId),
    Log(DataLogId),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HelpEntry {
    pub id: HelpId,
    pub usage: String,
    pub help: String,
}

impl Registry {
    pub fn get_help(&self, id: &HelpId) -> Result<&HelpEntry, Error> {
        self.help.get(id).ok_or(Error::Registry(RegistryError::NoSuchHelp(id.clone())))
    }

    pub fn register_help(&mut self, help: HelpEntry) {
        self.help.insert(help.id.clone(), help);
    }

    pub fn deserialize_help(&mut self) -> Result<(), SaveError> {
        let saved: serialize::SaveVec<HelpEntry> = serialize::deserialize(serialize::DATA_DIR, "help", serialize::SerializeKind::TOML)?;

        for help in saved.data {
            self.register_help(help);
        }
        Ok(())
    }

    pub fn init_help(&mut self) -> Result<(), SaveError> {
        self.deserialize_help()?;
        Ok(())
    }
}

pub type DataLogId = String;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataLogEntry {
    pub name: DataLogId,
    pub message: MessageLines,
    pub help: Vec<HelpId>,
}

impl Registry {
    pub fn log(&self, id: &DataLogId) -> Result<&DataLogEntry, Error> {
        self.logs.get(id).ok_or(Error::Registry(RegistryError::NoSuchDataLog(id.clone())))
    }

    pub fn register_log(&mut self, entry: DataLogEntry) {
        self.logs.insert(entry.name.clone(), entry);
    }

    pub fn deserialize_logs(&mut self) -> Result<(), SaveError> {
        let saved: serialize::SaveVec<DataLogEntry> = serialize::deserialize(serialize::DATA_DIR, "logs", serialize::SerializeKind::TOML)?;

        for log in saved.data {
            self.register_log(log);
        }
        Ok(())
    }

    pub fn init_logs(&mut self) -> Result<(), SaveError> {
        self.deserialize_logs()?;
        Ok(())
    }
}