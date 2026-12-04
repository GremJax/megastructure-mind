use core::fmt;
use std::{cmp::max, collections::{HashMap, HashSet}, time::SystemTime};

use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

use crate::{
    drone::{Drone, DroneGroup, DroneGroupId, DroneId, DroneOrder, FLAG_PAUSED, SignalId}, error::{Error, LookupError}, event::{Event, EventKind}, item::{Inventory, Item, ItemId, ItemStack}, lang::{command::Command, error::RuntimeError, expression::{EvalExpr, Expr, PositionExpr}, help::{DataLogEntry, DataLogId, HelpEntry, HelpId}, routine::{Routine, RoutineId}, variable::VarMemory}, pos, recipe::{Recipe, RecipeId}, serialize::{Header, map_as_values, map_as_vec}, terminal::{Camera, UiState}, world::{self, ChunkPos, Position, Tile, World},
};

#[derive(Debug, Clone)]
pub enum RegistryError {
    NoSuchItem(ItemId),
    NoSuchRecipe(RecipeId),
    NoSuchHelp(HelpId),
    NoSuchDataLog(DataLogId),
}
impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use RegistryError::*;
        match self {
            NoSuchItem(n) => write!(f, "Item '{n}' does not exist"),
            NoSuchRecipe(n) => write!(f, "Recipe '{n}' does not exist"),
            NoSuchHelp(n) => write!(f, "Help '{n:?}' does not exist"),
            NoSuchDataLog(n) => write!(f, "Log '{n:?}' does not exist"),
        }
    }
}

pub type Tick = u64;

#[derive(Debug, Clone, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Signal {
    pub id: SignalId,
    pub end: Tick,
}

#[derive(Debug)]
pub struct ErrorAlert {
    pub id: DroneId,
    pub error: Error,
}

#[derive(Debug, Default)]
pub struct Registry {
    pub items: HashMap<ItemId, Item>,
    pub recipes: HashMap<RecipeId, Recipe>,
    pub help: HashMap<HelpId, HelpEntry>,
    pub logs: HashMap<DataLogId, DataLogEntry>,
}
impl Registry {
    pub fn init(&mut self) -> Result<(), Error> {
        self.init_items()?;
        self.init_recipes()?;
        self.init_help()?;
        self.init_logs()?;
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameState<'a> {
    #[serde(skip)]
    pub registry: Registry,

    pub start_time: Option<SystemTime>,

    pub world: World,

    pub camera_target: Expr,
    pub cursor_target: Expr,
    
    pub tick: Tick,
    //#[serde(with = "map_as_vec")]
    pub events: HashMap<Tick, Vec<Event>>,

    #[serde(with = "map_as_values")]
    pub drones: HashMap<DroneId, Drone>,
    pub last_drone_id: u32,
    pub last_cancer_id: u32,
    #[serde(with = "map_as_values")]
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    #[serde(skip)]
    pub pos_to_drone: HashMap<Position, HashSet<DroneId>>,

    #[serde(skip)]
    pub selected_drones: HashSet<DroneId>,
    #[serde(skip)]
    pub selected_drone_group: Option<DroneGroupId>,

    //#[serde(with = "map_as_vec")]
    pub signals: HashMap<Position, Vec<Signal>>,
    
    #[serde(with = "map_as_values")]
    pub routines: HashMap<RoutineId, Routine>,
    pub last_routine_id: RoutineId,
    #[serde(with = "map_as_values")]
    pub cancer_routines: HashMap<RoutineId, Routine>,
    
    #[serde(skip)]
    pub editing_routine: Option<RoutineId>,
    #[serde(skip)]
    pub edit_routine_lines: TextArea<'a>,

    pub globals: VarMemory,
    pub macros: Vec<(String, Command)>,
    pub known_help: Vec<HelpId>,
    
    #[serde(skip)]
    pub used_tools: HashMap<Position, Inventory>,
    #[serde(skip)]
    pub graphics: HashMap<Position, crate::terminal::Graphic>,

    #[serde(skip)]
    pub errors: Vec<ErrorAlert>,

    pub paused: bool,
}

pub type Routines = HashMap<RoutineId, Routine>;

impl GameState<'_> {

    pub fn init(&mut self) -> Result<(), Error> {
        self.registry.init()?;
        self.pos_to_drone.clear();

        let drones: Vec<(DroneId, Position)> = self.drones.values()
            .map(|drone| (drone.id, drone.pos.clone()))
            .collect();

        for (id, pos) in drones {
            self.update_pos_to_drone(id, &pos)?;
        }

        let chunks: Vec<ChunkPos> = self.world.known_chunks.keys().cloned().collect();
        for chunk in chunks {
            self.try_generate(chunk);
        }

        Ok(())
    }

    pub fn update_pos_to_drones(&mut self) {
        self.pos_to_drone.clear();
        for (id, drone) in &self.drones {
            self.pos_to_drone.entry(drone.pos.clone()).or_default().insert(*id);
        }
    }

    pub fn new(seed: u64) -> Result<Self, Error> {
        let mut registry = Registry::default();
        registry.init()?;

        let mut world = World::new(seed);
        world.try_generate(ChunkPos{x:0,y:0}, &registry);

        let gs = GameState{
            world, registry,
            camera_target: Expr::Position(PositionExpr::Cursor),
            cursor_target: Expr::Position(PositionExpr::Coord(pos!(0,0))),
            ..Default::default()
        };
        Ok(gs)
    }

    pub fn tick_tile(&mut self, pos: Position) {
        let tile = self.world.get_tile(&pos).clone();
        match tile {
            _ => {}
        }
    }

    pub fn process_chunks(&mut self) {
        let mut sorted: Vec<ChunkPos> = self.world.chunks.loaded.keys().cloned().collect();
        sorted.sort();

        for chunk_pos in sorted {
            let chunk = self.world.chunks.loaded.get(&chunk_pos).unwrap();
            for idx in 0..chunk.tiles.len() {
                let relative = world::index_pos(idx);
                let pos = world::relative_to_world(&relative, &chunk_pos);
                self.tick_tile(pos);
            }
        }
    }

    pub fn process_events(&mut self, ui:&mut UiState, camera:&mut Camera) {
        let events = match self.events.get(&self.tick) {
            None => return,
            Some(events) => events.clone(),
        };

        for event in events {
            let res = event.execute(self, ui, camera);
            match res {
                Ok(crate::lang::instruction::ExecStatus::Working) => {
                    self.events.entry(self.tick + 1).or_insert_with(Vec::new).push(event);
                }
                _ => {}
            };
        }

        self.events.remove(&self.tick);
    }

    pub fn queue_event(&mut self, kind:EventKind, tick:Tick) {
        let tick = tick.max(self.tick + 1);
        let event = Event{kind, start:tick};
        self.events.entry(tick).or_insert_with(Vec::new).push(event);
    }

    pub fn tick(&mut self, ui:&mut UiState, camera:&mut Camera) {
        self.tick += 1;
        self.errors.clear();
        self.graphics.clear();
        
        self.process_chunks();

        for id in 0..self.last_drone_id {
            let id = if self.drones.contains_key(&DroneId::Drn(id)) {
                DroneId::Drn(id)
            } else if self.drones.contains_key(&DroneId::Cancer(id)) {
                DroneId::Cancer(id)
            } else { continue };

            if let Err(error) = self.tick_drone(id, camera) {
                self.errors.push(ErrorAlert{id, error})
            }
        }

        let _ = self.tick_items();

        self.clear_signals();
        self.world.chunks.items.retain(|_,inv|!inv.items.is_empty());
    }

    pub fn clear_signals(&mut self) {
        self.signals.retain(|_, tiles| {
            tiles.retain(|signal| signal.end > self.tick);
            !tiles.is_empty()
        });
    }

    pub fn send_signal(&mut self, id: SignalId, pos: &Position, duration: Tick) {
        let end = self.tick + duration;
        let signal = Signal{id, end};

        let Some(signals) = self.signals.get_mut(pos) else {
            self.signals.insert(pos.clone(), vec![signal]);
            return
        };

        if let Some(found) = signals.iter_mut().find(|sig| sig.id == id) {
            if found.end >= end { return }
            found.end = end;
        } else {
            signals.push(signal);
        }
    }

    pub fn get_signals(&self, pos: &Position) -> HashSet<SignalId> {
        let mut set = HashSet::new();

        let Some(vec) = self.signals.get(pos) else {
            return HashSet::new()
        };
        for signal in vec {
            set.insert(signal.id);
        }
        set
    }

    pub fn put_item_on_ground(&mut self, pos: &Position, stack: &ItemStack) {
        *self.world.tile_mut(pos).unwrap() = Tile::Ground;
        self.world.chunks.items
            .entry(pos.clone())
            .or_insert_with(Inventory::new)
            .add(stack);
    }

    pub fn does_tile_block_scanner(tile: &Tile) -> bool {
        matches!(tile, Tile::Wall | Tile::Empty)
    }

    pub fn get_tiles_in_radius(&self, center: &Position, radius: u8) -> Vec<Position> {
        let r = radius as i32;
        let size = (r * 2 + 1) as usize;
        let mut seen = vec![false; size * size]; // flat grid, no hashing
        let mut result = Vec::new();
        let mut queue = Vec::new();

        let idx = |dx: i32, dy: i32| (dy + r) as usize * size + (dx + r) as usize;

        seen[idx(0, 0)] = true;
        queue.push((0i32, 0i32));
        let mut head = 0;

        while head < queue.len() {
            let (dx, dy) = queue[head];
            head += 1;

            result.push(pos!(center.x + dx, center.y + dy));

            if Self::does_tile_block_scanner(self.world.get_tile(&pos!(center.x + dx, center.y + dy))) {
                continue;
            }

            // Add adjacent if unseen
            for (ndx, ndy) in [(dx, dy-1), (dx, dy+1), (dx+1, dy), (dx-1, dy)] {
                if ndx*ndx + ndy*ndy <= r*r && !seen[idx(ndx, ndy)] {
                    seen[idx(ndx, ndy)] = true;
                    queue.push((ndx, ndy));
                }
            }
        }

        result
    }

    pub fn check_destination(&self, pos:&Position) -> Result<(), Error> {
        match self.world.get_tile(pos) {
            Tile::Wall => Err(Error::DestinationWall(pos.clone())),
            _ => Ok(())
        }
    }

    pub fn update_pos_to_drone(&mut self, id:DroneId, pos:&Position) -> Result<(), Error> {
        let old_pos = self.get_drone(id)?.pos.clone();
        
        if let Some(set) = self.pos_to_drone.get_mut(&old_pos) {
            set.remove(&id);
        }

        let set = self.pos_to_drone.entry(pos.clone())
            .or_insert(HashSet::new());

        set.insert(id);
        Ok(())
    }

    pub fn try_move(&mut self, id: DroneId, pos:Position) -> Result<(), Error> {
        self.check_destination(&pos)?;

        self.update_pos_to_drone(id, &pos)?;

        let drone = self.drones.get_mut(&id).unwrap();
        drone.pos = pos.clone();
        drone.chance_decrease_battery(0.5);
        
        // Know new tiles
        let chunk = world::world_to_chunk(&pos);
        self.try_generate(ChunkPos{x:chunk.x, y:chunk.y + 1});
        self.try_generate(ChunkPos{x:chunk.x, y:chunk.y - 1});
        self.try_generate(ChunkPos{x:chunk.x + 1, y:chunk.y});
        self.try_generate(ChunkPos{x:chunk.x - 1, y:chunk.y});

        let vis = self.get_tiles_in_radius(&pos, 4);
        for tile in vis {
            self.world.know_tile(tile);
        }

        Ok(())
    }

    pub fn tick_drone(&mut self, id: DroneId, camera:&mut Camera) -> Result<(), Error>{
        let drone = self.drones.get(&id).unwrap();
        if drone.check_flag(FLAG_PAUSED) { return Ok(()) }

        // Broadcast
        if let Some(signal) = drone.casting_signal {
            for pos in self.get_tiles_in_radius(&drone.pos, 3) {
                self.send_signal(signal, &pos, 5);
            }
        }

        self.execute_drone(id, camera)
    }

    pub fn does_drone_exist(&self, pos:&Position) -> bool {
        match self.pos_to_drone.get(pos) {
            None => false,
            Some(set) => !set.is_empty()
        }
    }

    pub fn get_drone_count_at_pos(&self, pos:&Position) -> usize {
        match self.pos_to_drone.get(pos) {
            None => 0,
            Some(set) => set.len()
        }
    }

    pub fn drones(&self, pos: &Position) -> HashSet<DroneId> {
        self.pos_to_drone.get(pos).cloned().unwrap_or(HashSet::new())
    }

    pub fn spawn_drone(&mut self, pos:Position, cancer: bool) -> DroneId {
        let id = if cancer { 
            self.last_cancer_id += 1;
            DroneId::Cancer(self.last_cancer_id - 1) 
        } else { 
            self.last_drone_id += 1;
            DroneId::Drn(self.last_drone_id - 1) 
        };

        self.drones.insert(id, Drone::new(id, pos.clone()));

        self.pos_to_drone.entry(pos.clone())
            .or_insert(HashSet::new())
            .insert(id);

        id
    }

    pub fn get_drone(&self, id:DroneId) -> Result<&Drone, LookupError> {
        self.drones.get(&id).ok_or(LookupError::NoSuchDrone(id))
    }
    pub fn get_drone_mut(&mut self, id:DroneId) -> Result<&mut Drone, LookupError> {
        self.drones.get_mut(&id).ok_or(LookupError::NoSuchDrone(id))
    }

    pub fn get_routine(&self, id:RoutineId) -> Result<&Routine, LookupError> {
        self.routines.get(&id).ok_or(LookupError::NoSuchRoutine(id))
    }
    pub fn get_routine_mut(&mut self, id:RoutineId) -> Result<&mut Routine, LookupError> {
        self.routines.get_mut(&id).ok_or(LookupError::NoSuchRoutine(id))
    }

    pub fn get_group(&self, id:DroneGroupId) -> Result<&DroneGroup, LookupError> {
        self.drone_groups.get(&id).ok_or(LookupError::NoSuchGroup(id))
    }
    pub fn get_group_mut(&mut self, id:DroneGroupId) -> Result<&mut DroneGroup, LookupError> {
        self.drone_groups.get_mut(&id).ok_or(LookupError::NoSuchGroup(id))
    }

    pub fn get_global(&self, var:&String) -> Result<&EvalExpr, LookupError> {
        self.globals.get(var).ok_or(LookupError::NoSuchGlobal(var.clone()))
    }

    pub fn create_routine(&mut self) -> RoutineId {
        let id = self.last_routine_id;
        self.last_routine_id += 1;
        self.routines.insert(id, Routine{id, ..Default::default()});
        id
    }

    pub fn delete_routine(&mut self, id:RoutineId) -> Result<(), LookupError> {
        if !self.routines.contains_key(&id) {
            return Err(LookupError::NoSuchRoutine(id));
        }
        self.routines.remove(&id);
        Ok(())
    }

    pub fn start_editing_routine(&mut self, id: RoutineId) -> Result<(), LookupError> {
        let routine = self.get_routine(id)?;
        let plaintext = routine.plaintext.clone();
        self.editing_routine = Some(id);
        self.edit_routine_lines.clear();
        self.edit_routine_lines = TextArea::new(plaintext);
        Ok(())
    }

    pub fn finish_editing_routine(&mut self) {
        self.editing_routine = None;
    }

    pub fn confirm_editing_routine(&mut self) -> Result<(), Error> {
        let Some(id) = self.editing_routine else {
            return Err(RuntimeError::NotEditingRoutine)?
        };

        let plaintext = self.edit_routine_lines.lines().to_vec();
        let routine = self.get_routine_mut(id)?;

        routine.plaintext = plaintext;
        routine.update_from_plaintext();

        self.finish_editing_routine();
        Ok(())
    }

}