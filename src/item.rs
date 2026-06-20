use core::hash;
use std::{collections::{HashMap, HashSet}, fmt, hash::{DefaultHasher, Hash, Hasher}, sync::{LazyLock, atomic::{AtomicU64, Ordering}}};

use rand::{RngExt, SeedableRng, rngs::SmallRng};

use crate::{command::RuntimeError, drone::DroneId, gamestate::{GameState, Registry, RegistryError}, world::Position};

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

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u32,
}

#[derive(Debug, Clone)]
pub struct Inventory {
    pub items: Vec<ItemStack>,
}

impl Inventory {
    pub fn new() -> Self {
        Inventory {
            items: Vec::new(),
        }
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

    pub fn add(&mut self, item: ItemStack) {
        for stack in &mut self.items {
            if stack.id == item.id {
                stack.count += item.count;
                return
            }
        }
        self.items.push(item)
    }

    pub fn add_all(&mut self, items: Vec<ItemStack>) {
        for stack in items {
            self.add(stack)
        }
    }

    pub fn remove(&mut self, item: ItemStack) {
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
            self.remove(stack);
        }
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
            result.push(ItemStack{id:entry.item, count})
        }

        result
    }
}

pub struct ItemUseContext {
    pub item_stack: ItemStack,
    pub drone_id: DroneId,
    pub position: Position,
}

pub type ItemEvent = fn(&mut GameState, ItemUseContext) -> Result<(), RuntimeError>;

pub const fn do_nothing(_:&mut GameState, _: ItemUseContext) -> Result<(), RuntimeError> { Ok(()) }

#[derive(Debug)]
pub struct Item {
    pub name: &'static str,

    pub max_stack_size: u32,

    pub event_pickup: ItemEvent,
    pub event_use: ItemEvent,
    pub event_drop: ItemEvent,
}

impl Default for Item {
    fn default() -> Self {
        Self { 
            name: Default::default(), 
            max_stack_size: 128, 
            event_pickup: do_nothing, 
            event_use: do_nothing, 
            event_drop: do_nothing 
        }
    }
}

impl Registry {

    pub fn item_from_name(&self, name:&str) -> Result<ItemId, RuntimeError> {
        self.items.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(RuntimeError::NameNotFound(name.into()))
    }

    pub fn get_item(&self, item_id: &ItemId) -> Result<&Item, RuntimeError> {
        self.items.get(item_id).ok_or(RuntimeError::Registry(RegistryError::NoSuchItem(*item_id)))
    }

    pub fn register_item(&mut self, item: Item) -> ItemId {
        let id = self.items.len() as ItemId;
        self.items.insert(id, item);
        id
    }

    pub fn init_items(&mut self) {
        
        let _test_item = self.register_item(Item {
            name: "test_item",
            ..Default::default()
        });
        
        let _metal_plate = self.register_item(Item {
            name: "metal_plate",
            ..Default::default()
        });

        let _spring = self.register_item(Item {
            name: "spring",
            ..Default::default()
        });

        let _junk = self.register_item(Item {
            name: "junk",
            ..Default::default()
        });
    }
}