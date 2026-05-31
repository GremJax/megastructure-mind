use core::hash;
use std::{collections::HashMap, fmt, hash::{DefaultHasher, Hash, Hasher}, sync::atomic::{AtomicU64, Ordering}};

use crate::{command::RuntimeError, drone::DroneId, gamestate::GameState, world::Position};

pub enum ItemError {
    NoSuchItem(ItemId),
    ItemTypeMismatch(&'static str, &'static str),
}
impl fmt::Display for ItemError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use ItemError::*;
        match self {
            NoSuchItem(id) => write!(f,"No such item id: {}", id),
            ItemTypeMismatch(expected, invalid) => write!(f, "Expected {}, got {}", expected, invalid),
        }
    }
}

pub type ItemId = u64;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct ItemStack {
    id: ItemId,
    count: u32,
}

pub type ItemEvent = fn(&mut GameState, ItemUseContext) -> Result<(), RuntimeError>;

pub fn do_nothing(_:&mut GameState, _: ItemUseContext) -> Result<(), RuntimeError> { Ok(()) }

#[derive(Debug)]
pub struct Item {
    id: AtomicU64,
    name: &'static str,

    max_stack_size: u32,

    event_pickup: ItemEvent,
    event_use: ItemEvent,
    event_drop: ItemEvent,
}

impl Item {
    pub fn init(&'static self) -> &'static Self {
        self.id.store(hash_name(self.name), Ordering::Relaxed);
        self
    }
}

impl Default for Item {
    fn default() -> Self {
        Self { 
            id: AtomicU64::new(0),
            name: "",
            max_stack_size: 128,
            event_pickup: do_nothing,
            event_use: do_nothing,
            event_drop: do_nothing, 
        }
    }
}

inventory::collect!(Item);

pub fn hash_name(name: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish()
}

pub fn get_item(id: ItemId) -> Result<&'static Item, ItemError> {
    for item in inventory::iter::<Item> {
        if item.id.load(Ordering::Relaxed) == id {
            return Ok(item)
        }
    }
    Err(ItemError::NoSuchItem(id))
}

pub fn merge_into(recieving: &mut ItemStack, giving: &mut ItemStack) -> Result<(), ItemError> {
    if recieving.id != giving.id {
        let expected = get_item(recieving.id)?.name;
        let invalid = get_item(giving.id)?.name;
        return Err(ItemError::ItemTypeMismatch(expected, invalid));
    }
    Ok(())
}

pub struct ItemUseContext {
    item_stack: ItemStack,
    drone_id: DroneId,
    position: Position,
}
