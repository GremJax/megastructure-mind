use serde::{Serialize, Deserialize};

use crate::{error::Error, event::{EventKind, MessageLines}, gamestate::{GameState, Registry, RegistryError}, item::{ItemAttribute, ItemAttributeInstance, ItemId, ItemUseContext}, lang::{command::Command, lexer::{Keyword, Operator}}, recipe::RecipeId, serialize::{self, SaveError}};

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum HelpId {
    Command(Keyword),
    Instruction(Keyword),
    Expression(Keyword),
    Recipe(RecipeId),
    Item(ItemId),
    Log(DataLogId),
}

#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct HelpEntry {
    pub id: HelpId,
    #[serde(default)]
    pub usage: String,
    pub help: String,
}
impl PartialOrd for HelpEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.usage.cmp(&other.usage))
    }
}
impl Ord for HelpEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.usage.cmp(&other.usage)
    }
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
pub enum DataLogCode {
    Macro{name: String, cmd: Command},  
    Rtn(String),    // Load from rtn.toml
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataLogEntry {
    pub name: DataLogId,
    pub message: MessageLines,
    #[serde(default)]
    pub help: Vec<HelpId>,
    #[serde(default)]
    pub code: Vec<DataLogCode>,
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

fn get_name(id: &HelpId, registry: &Registry) -> String {
    match id {
        HelpId::Log(name) | HelpId::Item(name) | HelpId::Recipe(name) => name.clone(),
        id => {
            registry.get_help(id).unwrap().usage.clone()
        } 
    }
}

pub fn use_data_log(game_state: &mut GameState, context: &ItemUseContext) -> Result<(), Error> {

    for attribute in &context.item_stack.attributes {
        match attribute {
            ItemAttributeInstance::DataLog (id) => {
                let log = game_state.registry.log(id)?;
                game_state.known_help.push(HelpId::Log(id.clone()));

                for help in &log.help {
                    game_state.known_help.push(help.clone())
                }

                // Sort
                game_state.known_help.sort_by(|a,b| {
                    get_name(a, &game_state.registry).cmp(&get_name(b, &game_state.registry))
                });

                for code in &log.code {
                    match code.clone() {
                        DataLogCode::Rtn(_) => todo!(),
                        DataLogCode::Macro{name, cmd} => {
                            game_state.macros.push((name, cmd))
                        },
                    }
                }

                let message = log.message.clone();
                game_state.queue_event(EventKind::ShowMessage(message), 0);

                // Consume
                let drone = game_state.get_drone_mut(context.drone_id)?;
                drone.held_item = None;

                return Ok(());
            }
            _ => {}
        }
    }

    Err(Error::MissingAttribute(context.item_stack.clone(), ItemAttribute::DataLog))
}