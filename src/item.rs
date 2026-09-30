use core::hash;
use std::{collections::{HashMap, HashSet}, fmt, hash::{DefaultHasher, Hash, Hasher}, sync::{LazyLock, atomic::{AtomicU64, Ordering}}};

use rand::{RngExt, SeedableRng, rngs::SmallRng};
use ratatui::style::{Color, Style};
use serde::{Deserialize, Serialize};

use crate::{drone::DroneId, error::Error, event::{EventKind, MessageLines}, gamestate::{GameState, Registry, RegistryError}, item, lang::command::CommandId, serialize::{self, SaveError}, world::Position};

pub enum ItemError {
    NoSuchItem(ItemId),
    NoSuchItemName(String),
    ItemTypeMismatch(&'static str, &'static str),
}
impl fmt::Display for ItemError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ItemError::*;
        match self {
            NoSuchItem(id) => write!(f,"No such item id: {}", id),
            NoSuchItemName(id) => write!(f,"No such item: {}", id),
            ItemTypeMismatch(expected, invalid) => write!(f, "Expected {}, got {}", expected, invalid),
        }
    }
}

pub type ItemId = u64;

#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, Serialize, Deserialize)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u32,

    //#[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<ItemAttribute>,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct ResolvedItem {
    pub id: Option<ItemId>,
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ItemAttribute {
    DataLog{
        commands: Vec<CommandId>,
        message: MessageLines,
    },
    Weapon{
        damage: u32,
        range: u32,
    },
    Temperature(u32),
}
impl PartialOrd for ItemAttribute {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        use ItemAttribute::*;

        match (self, other) {
            (Temperature(t1), Temperature(t2)) => Some(t1.cmp(t2)),
            _ => None
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub items: Vec<ItemStack>,
}

impl Inventory {
    pub fn new() -> Self {
        Inventory {
            items: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    
    pub fn contains(&self, item: &ItemStack) -> bool {
        for stack in &self.items {
            if stack.id == item.id && stack.count >= item.count {
                return true
            }
        }
        false
    }

    pub fn contains_all(&self, items: &Vec<ItemStack>) -> bool {
        for item in items {
            if !self.contains(item) {
                return false;
            }
        }
        true
    }

    pub fn add(&mut self, item: &ItemStack) {
        for stack in &mut self.items {
            if stack.id == item.id {
                stack.count += item.count;
                return
            }
        }
        self.items.push(item.clone())
    }

    pub fn add_all(&mut self, items: Vec<ItemStack>) {
        for stack in items {
            self.add(&stack)
        }
    }

    pub fn remove(&mut self, item: &ItemStack) {
        for idx in 0..self.items.len() {
            let stack = self.items.get_mut(idx).unwrap();
            if stack.id == item.id {
                stack.count -= item.count;
                if stack.count <= 0 {
                    self.items.remove(idx);
                }
                return
            }
        }
    }

    pub fn remove_all(&mut self, items: Vec<ItemStack>) {
        for stack in items {
            self.remove(&stack);
        }
    }

    pub fn highest_rarity(&self, registry: &Registry) -> u8 {
        self.items.iter()
            .map(|i|i.id)
            .map(|i| registry.get_item(&i).unwrap().rarity)
            .max()
            .unwrap_or(0)
    }

    pub fn highest_color(&self, registry: &Registry) -> Color {
        self.items.iter()
            .map(|i| i.id)
            .map(|i| {
                let item = registry.get_item(&i).unwrap();
                (&item.name, item.color)
            }).max_by(|(n1, _), (n2, _)| n1.cmp(n2))
            .map(|(_,c)|c)
            .unwrap_or(Color::Gray)
    }

    pub fn ground_icon(&self, registry: &Registry) -> (char, Style) {
        let rarity = self.highest_rarity(registry);
        let color = self.highest_color(registry);

        let icon = if rarity >= 2 {
            '$'
        } else if rarity >= 1 {
            '%'
        } else {
            '჻'
        };

        (icon, Style::default().fg(color))
    }
}

#[derive(Debug, Clone)]
pub struct ItemPoolEntry {
    pub item: ItemId,
    pub chance: f64,    // chance to appear
    pub count: u32,     // 1..=count random count
}

#[derive(Debug, Clone)]
pub struct ItemPool {
    pub items: Vec<ItemPoolEntry>,
}

impl ItemPool {
    pub fn query(&self, rng: &mut SmallRng) -> Vec<ItemStack> {
        let mut result = Vec::new();

        for entry in &self.items {
            if !rng.random_bool(entry.chance) { continue }
            let count = rng.random_range(1..=entry.count);
            result.push(ItemStack{id:entry.item, count, ..Default::default()})
        }

        result
    }
}

pub struct ItemUseContext {
    pub item_stack: ItemStack,
    pub drone_id: DroneId,
    pub position: Position,
}

pub type ItemEvent = fn(&mut GameState, &ItemUseContext) -> Result<(), Error>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,

    #[serde(default, skip_serializing_if = "is_default_stack_size")]
    pub max_stack_size: u32,
    #[serde(default, skip_serializing_if = "is_default_rarity")]
    pub rarity: u8,
    #[serde(default, skip_serializing_if = "is_default_color")]
    pub color: Color,

    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_attributes: Vec<ItemAttribute>,

    #[serde(skip)]
    pub event_pickup: Option<ItemEvent>,
    #[serde(skip)]
    pub event_use: Option<ItemEvent>,
    #[serde(skip)]
    pub event_drop: Option<ItemEvent>,
}

const DEFAULT_RARITY: u8 = 0;
const DEFAULT_STACK_SIZE: u32 = 128;

pub fn is_default_stack_size(size: &u32) -> bool {
    *size == DEFAULT_STACK_SIZE
}
pub fn is_default_rarity(rarity: &u8) -> bool {
    *rarity == DEFAULT_RARITY
}
pub fn is_default_color(color: &Color) -> bool {
    *color == Color::DarkGray
}

impl Default for Item {
    fn default() -> Self {
        Self { 
            name: Default::default(), 
            max_stack_size: DEFAULT_STACK_SIZE, 
            rarity: DEFAULT_RARITY,
            color: Color::DarkGray,
            default_attributes: Vec::new(),
            event_pickup: None, 
            event_use: None, 
            event_drop: None 
        }
    }
}

pub fn use_data_log(game_state: &mut GameState, context: &ItemUseContext) -> Result<(), Error> {

    for attribute in &context.item_stack.attributes {
        match attribute {
            ItemAttribute::DataLog { commands, message } => {

                for command in commands {
                    game_state.known_commands.push(command.clone())
                }

                game_state.queue_event(EventKind::ShowMessage(message.clone()), 0);

                // Consume
                let drone = game_state.get_drone_mut(context.drone_id)?;
                drone.held_item = None;

                return Ok(());
            }
            _ => {}
        }
    }

    Err(Error::MissingAttribute(context.item_stack.clone(), "DATA LOG".into()))
}

impl Registry {

    pub fn item_from_name(&self, name:&str) -> Result<ItemId, Error> {
        self.items.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(Error::Registry(RegistryError::NoSuchItemName(name.into())))
    }

    pub fn get_item(&self, item_id: &ItemId) -> Result<&Item, Error> {
        self.items.get(item_id).ok_or(Error::Registry(RegistryError::NoSuchItemId(*item_id)))
    }

    pub fn register_item(&mut self, item: Item) -> ItemId {
        let id = self.items.len() as ItemId;
        self.items.insert(id, item);
        id
    }

    pub fn deserialize_items(&mut self) -> Result<(), SaveError> {
        let saved: serialize::SaveVec<Item> = serialize::deserialize(serialize::DATA_DIR, "item", serialize::SerializeKind::TOML)?;

        for item in saved.data {
            self.register_item(item);
        }
        Ok(())
    }

    pub fn init_items(&mut self) -> Result<(), SaveError> {
        self.deserialize_items()?;

        let _data_log = self.register_item(Item {
            name: "data_log".into(),
            rarity: 2,
            event_use: Some(use_data_log),
            ..Default::default()
        });

        Ok(())
    }
}