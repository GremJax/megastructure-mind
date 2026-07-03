use core::fmt;
use std::{cmp::max, collections::{HashMap, HashSet}};

use crate::{building::{Blueprint, Building, BuildingId, BuildingKind, CrafterKind}, command::{Condition, DroneProvider, EvaluateContext, Expression, NumberProvider, OrderProvider, PositionProvider, RuntimeError}, drone::{Drone, DroneAction, DroneGroup, DroneGroupId, DroneId, DroneOrder, FLAG_PAUSED}, event::{Event, EventKind}, item::{Inventory, Item, ItemId, ItemStack}, pos, power::{PowerGrid, PowerGridConnection, PowerGridConnectionId, PowerGridId}, recipe::{Recipe, RecipeId}, routine::{Order, OrderStatus, Routine, RoutineId, SignalId}, terminal::{Camera, UiState}, world::{self, CHUNK_SIZE, ChunkId, ChunkPos, KnownChunk, Position, Tile, World}};


#[derive(Debug, Clone)]
pub enum RegistryError {
    NoSuchItem(ItemId),
    NoSuchRecipe(RecipeId),
}
impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        use RegistryError::*;
        match self {
            NoSuchItem(id) => write!(f, "NO SUCH ITEM ID: {}", id),
            NoSuchRecipe(id) => write!(f, "NO SUCH RECIPE ID: {}", id),
        }
    }
}

pub type Tick = u128;

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct Signal {
    pub id: SignalId,
    pub end: Tick,
}

#[derive(Debug, Clone)]
pub enum ErrorAlert {
    DroneError(DroneId, RuntimeError),
    BuildingError(BuildingId, RuntimeError),
}

#[derive(Default)]
pub struct Registry {
    pub items: HashMap<ItemId, Item>,
    pub recipes: HashMap<RecipeId, Recipe>,
}

impl Registry {
    pub fn new() -> Self {
        Registry {
            items: HashMap::new(),
            recipes: HashMap::new(),
        }
    }

    pub fn init(&mut self) {
        self.init_items();
        self.init_recipes();
    }
}

#[derive(Default)]
pub struct GameState {
    pub world: World,
    pub registry: Registry,
    
    pub tick: Tick,
    pub events: HashMap<Tick, Vec<Event>>,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    pub pos_to_drone: HashMap<Position, HashSet<DroneId>>,
    
    pub cancer_drones: HashMap<DroneId, Drone>,
    pub pos_to_cancer_drone: HashMap<Position, HashSet<DroneId>>,

    pub items: HashMap<Position, Inventory>,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,

    pub known_chunks: HashMap<ChunkPos, KnownChunk>,

    pub signals: HashMap<Position, Vec<Signal>>,

    pub buildings: HashMap<BuildingId, Building>,
    pub next_building_id: BuildingId,
    pub blueprints: HashMap<Position, Blueprint>,

    pub grids: HashMap<PowerGridId, PowerGrid>,
    pub next_grid_id: PowerGridId,
    pub grid_connections: HashMap<PowerGridConnectionId, PowerGridConnection>,
    pub next_grid_connection_id: PowerGridConnectionId,
    
    pub routines: HashMap<RoutineId, Routine>,
    pub editing_routine: Option<RoutineId>,
    pub last_routine_id: RoutineId,

    pub named_inputs: HashMap<String, Expression>,
    pub known_commands: Vec<(String, String)>,

    pub errors: Vec<ErrorAlert>,

    pub paused: bool,
}

pub type Routines = HashMap<RoutineId, Routine>;

impl GameState {

    pub fn new(seed: u64) -> Self {
        let mut registry = Registry::new();
        registry.init();

        let mut items = HashMap::new();

        let mut world = World::new(CHUNK_SIZE, CHUNK_SIZE, seed);
        world.try_generate(ChunkPos{x:0,y:0}, &registry, &mut items);

        GameState{
            world, registry, items,
            ..Default::default()
        }
    }

    pub fn tick_tile(&mut self, pos: Position) {
        let tile = self.world.get_tile(&pos).clone();
        match tile {
            Tile::Building(id) => {
                if let Err(error) = self.tick_building(id, pos) {
                    self.errors.push(ErrorAlert::BuildingError(id, error))
                }
            }
            _ => {}
        }
    }

    pub fn process_chunks(&mut self) {
        let mut sorted: Vec<ChunkPos> = self.world.chunks.keys().cloned().collect();
        sorted.sort();

        for chunk_pos in sorted {
            let chunk = self.world.chunks.get(&chunk_pos).unwrap();
            for idx in 0..chunk.tiles.len() {
                let relative = world::index_pos(idx, self.world.chunk_width);
                let pos = self.world.relative_to_world(&relative, &chunk_pos);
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
                Ok(OrderStatus::Working) => {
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
        
        self.process_chunks();

        for id in 0..self.last_drone_id {
            if self.drones.contains_key(&id) {
                if let Err(error) = self.tick_drone(id, camera) {
                    self.errors.push(ErrorAlert::DroneError(id, error))
                }
            }
        }

        self.clear_signals();
        self.items.retain(|_,inv|!inv.items.is_empty());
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

        self.signals
            .entry(pos.clone())
            .or_insert_with(Vec::new)
            .push(signal);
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
        self.items
            .entry(pos.clone())
            .or_insert_with(Inventory::new)
            .add(stack);
    }

    pub fn is_tile_known(&self, pos: &Position) -> bool {
        match self.known_chunks.get(&self.world.world_to_chunk(pos)) {
            None => false,
            Some(KnownChunk::Full) => true,
            Some(KnownChunk::Partial(known)) => known.contains(&self.world.world_to_relative(pos)),
        }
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

    pub fn know_tile(&mut self, pos:Position) {
        let chunk = self.world.world_to_chunk(&pos);
        match self.known_chunks.get_mut(&chunk) {
            None => {
                let mut set = HashSet::new();
                set.insert(self.world.world_to_relative(&pos));
                self.known_chunks.insert(chunk, KnownChunk::Partial(set));
            },
            Some(KnownChunk::Full) => return,
            Some(KnownChunk::Partial(known)) => {
                known.insert(self.world.world_to_relative(&pos));
                if known.len() >= 256 {
                    self.known_chunks.insert(chunk, KnownChunk::Full);
                }
            }
        }
    } 

    pub fn check_destination(&self, pos:&Position) -> Result<(), RuntimeError> {
        match self.world.get_tile(pos) {
            Tile::Wall => Err(RuntimeError::DestinationWall(pos.clone())),
            _ => Ok(())
        }
    }

    pub fn try_move(&mut self, id: DroneId, pos:Position) -> Result<(), RuntimeError> {
        self.check_destination(&pos)?;

        let old_pos = &self.drones.get(&id).unwrap().pos;
        
        match self.pos_to_drone.get_mut(old_pos) {
            None => {}
            Some(set) => {
                set.remove(&id);
            }
        }

        let set = match self.pos_to_drone.get_mut(&pos) {
            Some(set) => set,
            None => {
                self.pos_to_drone.insert(pos.clone(), HashSet::new());
                self.pos_to_drone.get_mut(&pos).unwrap()
            }
        };
        set.insert(id);

        let drone = self.drones.get_mut(&id).unwrap();
        drone.pos = pos.clone();
        drone.chance_decrease_battery(0.5);
        
        // Know new tiles
        let chunk = self.world.world_to_chunk(&pos);
        self.try_generate(ChunkPos{x:chunk.x, y:chunk.y + 1});
        self.try_generate(ChunkPos{x:chunk.x, y:chunk.y - 1});
        self.try_generate(ChunkPos{x:chunk.x + 1, y:chunk.y});
        self.try_generate(ChunkPos{x:chunk.x - 1, y:chunk.y});

        let vis = self.get_tiles_in_radius(&pos, 4);
        for tile in vis {
            self.know_tile(tile);
        }

        Ok(())
    }

    pub fn get_order(&self, routine_id: RoutineId, line:usize) -> Result<Order, RuntimeError> {
        let routine = self.get_routine(routine_id)?;
        let line = routine.orders.get(line).ok_or(RuntimeError::OOB(routine_id, line))?.clone();
        Ok(line)
    }

    pub fn tick_drone(&mut self, id: DroneId, camera:&mut Camera) -> Result<(), RuntimeError>{
        let drone = self.drones.get(&id).unwrap();
        if drone.check_flag(FLAG_PAUSED) { return Ok(()) }

        let order = match drone.order.clone() {
            DroneOrder::None => return Ok(()),
            DroneOrder::Routine{routine, line} => self.get_order(routine, line)?,
            DroneOrder::Order(order) => order
        };

        let context = EvaluateContext {
            camera: Some(camera),
            origin: Some(&drone.pos.clone()),
            drone: Some(id),
            variables: drone.variables.clone(),
        };

        let result = self.execute_order(&order, &context);
        match result {
            Ok(OrderStatus::Break) => {
                let drone = self.get_drone_mut(id)?;
                drone.order = DroneOrder::None
            }, 
            Ok(OrderStatus::Completed) => {
                let drone = self.get_drone(id)?;
                if let DroneOrder::Routine{routine, line} = &drone.order {

                    let routine = self.get_routine(*routine)?;
                    if line + 1 >= routine.orders.len() {
                        let drone = self.get_drone_mut(id)?;
                        drone.order = DroneOrder::None

                    } else {
                        // Inc line
                        let drone = self.get_drone_mut(id)?;
                        match &mut drone.order {
                            DroneOrder::Routine{line, ..} => *line += 1,
                            _ => unreachable!()
                        }
                    }
                } else {
                    let drone = self.get_drone_mut(id)?;
                    drone.order = DroneOrder::None
                }
            }
            Err(err) => return Err(err),
            _ => {}
        }

        Ok(())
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

    pub fn spawn_drone(&mut self, pos:Position) -> DroneId {
        let id = self.last_drone_id;
        self.last_drone_id += 1;

        self.drones.insert(id, Drone::new(id, pos.clone()));

        let mut set = HashSet::new();
        set.insert(id);
        self.pos_to_drone.insert(pos, set);

        id
    }

    pub fn get_drone(&self, id:DroneId) -> Result<&Drone, RuntimeError> {
        self.drones.get(&id).ok_or(RuntimeError::NoSuchDrone(id))
    }
    pub fn get_drone_mut(&mut self, id:DroneId) -> Result<&mut Drone, RuntimeError> {
        self.drones.get_mut(&id).ok_or(RuntimeError::NoSuchDrone(id))
    }

    pub fn get_routine(&self, id:RoutineId) -> Result<&Routine, RuntimeError> {
        self.routines.get(&id).ok_or(RuntimeError::NoSuchRoutine(id))
    }
    pub fn get_routine_mut(&mut self, id:RoutineId) -> Result<&mut Routine, RuntimeError> {
        self.routines.get_mut(&id).ok_or(RuntimeError::NoSuchRoutine(id))
    }

    pub fn get_group(&self, id:DroneGroupId) -> Result<&DroneGroup, RuntimeError> {
        self.drone_groups.get(&id).ok_or(RuntimeError::NoSuchGroup(id))
    }
    pub fn get_group_mut(&mut self, id:DroneGroupId) -> Result<&mut DroneGroup, RuntimeError> {
        self.drone_groups.get_mut(&id).ok_or(RuntimeError::NoSuchGroup(id))
    }

    pub fn get_named_input(&self, name:&String) -> Result<&Expression, RuntimeError> {
        self.named_inputs.get(name).ok_or(RuntimeError::NameNotFound(name.clone()))
    }

    pub fn create_routine(&mut self) -> RoutineId {
        let id = self.last_routine_id;
        self.last_routine_id += 1;
        self.routines.insert(id, Routine{id, ..Default::default()});
        id
    }

    pub fn delete_routine(&mut self, id:RoutineId) -> Result<(), RuntimeError> {
        if !self.routines.contains_key(&id) {
            return Err(RuntimeError::NoSuchRoutine(id));
        }
        self.routines.remove(&id);
        Ok(())
    }

}