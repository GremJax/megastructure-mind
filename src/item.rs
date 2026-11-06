use core::hash;
use std::{collections::{HashMap, HashSet}, fmt, hash::{DefaultHasher, Hash, Hasher}, sync::{LazyLock, atomic::{AtomicU64, Ordering}}};

use rand::{RngExt, SeedableRng, rngs::SmallRng};
use ratatui::style::{Color, Style};
use serde::{Deserialize, Serialize};

use crate::{drone::DroneId, error::Error, event::{EventKind, MessageLines}, gamestate::{GameState, Registry, RegistryError}, item, lang::help::{self, DataLogId, HelpId}, recipe::RecipeId, serialize::{self, SaveError}, world::Position};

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

pub type ItemId = String;

#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, Serialize, Deserialize)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u32,

    //#[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<ItemAttributeInstance>,
}

#[derive(Debug, Clone, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub struct ResolvedItem {
    pub id: Option<ItemId>,
    pub count: Option<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ItemAttributeInstance {
    DataLog(DataLogId),
    Temperature(u32),
    Crafting{
        recipe: RecipeId,
        step: usize,
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub enum ItemAttribute {
    DataLog,
    Tool{
        charge: u32,
    },
    Weapon{
        damage: u32,
        range: u32,
        charge: u32,
    },
    PowerCell(u32),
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

    pub fn icon(&self, registry: &Registry) -> (char, Style) {
        self.items.iter()
            .map(|i| &i.id)
            .map(|i| registry.item(i).unwrap())
            .max_by(|a,b| a.rarity.cmp(&b.rarity))
            .map(|c| c.icon())
            .unwrap_or((DEFAULT_ICON, Style::default().fg(DEFAULT_COLOR)))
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
            result.push(ItemStack{id:entry.item.clone(), count, ..Default::default()})
        }

        result
    }
}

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
}
impl Item {
    pub fn icon(&self) -> (char, Style) {
        let icon = match self.rarity {
            0 => DEFAULT_ICON,
            1 => '%',
            _ => '$'
        };
        (icon, Style::default().fg(self.color))
    }
}

const DEFAULT_RARITY: u8 = 0;
const DEFAULT_STACK_SIZE: u32 = 128;
const DEFAULT_ICON: char = '჻';
const DEFAULT_COLOR: Color = Color::DarkGray;

pub fn is_default_stack_size(size: &u32) -> bool {
    *size == DEFAULT_STACK_SIZE
}
pub fn is_default_rarity(rarity: &u8) -> bool {
    *rarity == DEFAULT_RARITY
}
pub fn is_default_color(color: &Color) -> bool {
    *color == DEFAULT_COLOR
}

impl Default for Item {
    fn default() -> Self {
        Self { 
            name: Default::default(), 
            max_stack_size: DEFAULT_STACK_SIZE, 
            rarity: DEFAULT_RARITY,
            color: Color::DarkGray,
            default_attributes: Vec::new(),
        }
    }
}

pub struct ItemUseContext {
    pub item_stack: ItemStack,
    pub drone_id: DroneId,
    pub position: Position,
}

impl GameState<'_> {
    pub fn use_item(&mut self, context: ItemUseContext) -> Result<(), Error> {
        let item = self.registry.item(&context.item_stack.id)?;

        for attribute in item.default_attributes.clone() {
            match attribute {
                ItemAttribute::DataLog => {
                    help::use_data_log(self, &context)?;
                },
                ItemAttribute::Tool{ charge } => {
                    let drone = self.get_drone(context.drone_id)?;
                    let pos = context.position.forward(&drone.direction, 1);
                    let inv = self.used_tools.entry(pos).or_default();
                    inv.add(&context.item_stack);
                    let drone = self.get_drone_mut(context.drone_id)?;
                    drone.battery -= charge;
                }
                ItemAttribute::PowerCell(charge) => {
                    let charge = context.item_stack.count * charge;
                    let drone = self.get_drone_mut(context.drone_id)?;
                    drone.battery += charge;
                    drone.held_item = Some(ItemStack{id:"empty_power_cell".into(), ..context.item_stack.clone()});
                }
                ItemAttribute::Weapon{ damage, range, charge } => {
                    let drone = self.get_drone_mut(context.drone_id)?;
                    drone.battery -= charge;
                    let direction = drone.direction;
                    let mut check_pos = context.position.direction(direction, 1);

                    for _ in 0..range {
                        let Some(drones) = self.pos_to_drone.get(&check_pos) else {
                            check_pos = check_pos.direction(direction, 1);
                            continue
                        };

                        let id = drones.iter().find(|_|true).unwrap();
                        self.damage_drone(*id, damage)?;
                        break
                    }
                }
                _ => todo!()
            }
        }

        Ok(())
    }
}

pub struct ItemTickContext {
    item: ItemStack,
    pos: Position,
    holding: Option<DroneId>,
}

impl GameState<'_> {
    pub fn tick_item(&mut self, context: ItemTickContext) -> Result<(), Error> {
        for attr_inst in &context.item.attributes {
            match attr_inst {
                _ => {}
            }
        }

        Ok(())
    }

    pub fn tick_items(&mut self) -> Result<(), Error> {
        let mut items = Vec::new();

        // Individual items
        for (pos, inv) in &self.world.chunks.items {
            let pos = pos.clone();
            for item in &inv.items {
                let context = ItemTickContext{ 
                    item:item.clone(), 
                    pos:pos.clone(), 
                    holding:None 
                };
                items.push(context);
            }
        }
        
        // Drone held items
        for drone in self.drones.values() {
            if let Some(item) = &drone.held_item {
                let context = ItemTickContext{ 
                    item:item.clone(), 
                    pos:drone.pos.clone(), 
                    holding:Some(drone.id.clone()) 
                };
                items.push(context);
            }
        }

        // Tick each item
        for context in items {
            self.tick_item(context)?;
        }

        // Check recipes
        let mut new_drones = Vec::new();
        for (pos, tools) in &self.used_tools {
            for recipe in self.registry.recipes.values() {
                let can_start = match self.world.chunks.items.get(pos) {
                    Some(inv) => recipe.check_start(tools, inv),
                    None => false,
                };
                if !can_start { continue }
                
                let inv = self.world.chunks.items.get_mut(pos).unwrap();
                if let Some(()) = recipe.execute(inv) {
                    new_drones.push(pos.clone())
                }
            }
        }
        self.used_tools.clear();

        for pos in new_drones {
            self.spawn_drone(pos);
        }

        Ok(())
    }
}

impl Registry {

    pub fn item(&self, item_id: &ItemId) -> Result<&Item, Error> {
        self.items.get(item_id).ok_or(Error::Registry(RegistryError::NoSuchItem(item_id.clone())))
    }

    pub fn register_item(&mut self, item: Item) -> ItemId {
        let id = item.name.clone();
        self.items.insert(id.clone(), item);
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
        Ok(())
    }
}