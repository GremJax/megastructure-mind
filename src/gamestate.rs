use core::fmt;
use std::{cmp::max, collections::{HashMap, HashSet}};

use crate::{building::{Building, BuildingId, BuildingKind, CrafterKind}, command::{Condition, DroneProvider, EvaluateContext, Expression, NumberProvider, Order, OrderProvider, PositionProvider, RuntimeError}, drone::{Drone, DroneAction, DroneGroup, DroneGroupId, DroneId, DroneOrderIndex, FLAG_PAUSED}, event::Event, item::{Inventory, Item, ItemId, ItemStack}, pos, power::{PowerGrid, PowerGridConnection, PowerGridConnectionId, PowerGridId}, recipe::{Recipe, RecipeId}, routine::{Routine, RoutineId, SignalId}, terminal::{Camera, UiState}, world::{self, CHUNK_SIZE, ChunkId, ChunkPos, KnownChunk, Position, Tile, World}};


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

#[derive(Debug, Clone)]
pub enum OrderStatus {
    Working,
    Completed,
    Break,
    Return,
}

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

    pub items: HashMap<Position, Inventory>,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,

    pub known_chunks: HashMap<ChunkPos, KnownChunk>,

    pub signals: HashMap<Position, Vec<Signal>>,

    pub buildings: HashMap<BuildingId, Building>,
    pub next_building_id: BuildingId,
    pub grids: HashMap<PowerGridId, PowerGrid>,
    pub next_grid_id: PowerGridId,
    pub grid_connections: HashMap<PowerGridConnectionId, PowerGridConnection>,
    pub next_grid_connection_id: PowerGridConnectionId,
    
    pub routines: HashMap<RoutineId, Routine>,
    pub editing_routine: Option<RoutineId>,
    pub last_routine_id: RoutineId,

    pub named_inputs: HashMap<String, Expression>,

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
            event.execute(self, ui, camera);
        }

        self.events.remove(&self.tick);
    }

    pub fn queue_event(&mut self, event:Event, tick:Tick) {
        let queue = match self.events.get_mut(&tick) {
            Some(queue) => queue,
            None => {
                self.events.insert(tick, Vec::new());
                self.events.get_mut(&tick).unwrap()
            }
        };
        queue.push(event);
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

    pub fn put_item_on_ground(&mut self, pos: &Position, stack: ItemStack) {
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

    pub fn tick_drone(&mut self, id: DroneId, camera:&mut Camera) -> Result<(), RuntimeError>{
        let drone = self.drones.get(&id).unwrap();
        if drone.check_flag(FLAG_PAUSED) { return Ok(()) }

        let Some(order) = drone.order.clone() else {
            return Ok(())
        };

        let context = EvaluateContext {
            camera: Some(camera),
            origin: Some(&drone.pos.clone()),
            drone: Some(id),
            ..Default::default()
        };

        let result = self.execute_order(order, 1, &context);
        let drone = self.get_drone_mut(id)?;
        match result {
            Ok(OrderStatus::Completed) => {
                drone.routine_depth.clear();
                drone.order = None
            },
            Err(err) => return Err(err),
            _ => {}
        }

        Ok(())
    }

    pub fn execute_order(&mut self, order: Order, depth: usize, context: &EvaluateContext) -> Result<OrderStatus, RuntimeError> {
        let id = context.drone()?;
        let camera = context.camera()?;
        let drone = self.get_drone(id)?.clone();

        if drone.battery <= 0 {
            return Err(RuntimeError::BatteryLow)
        }
        
        use Order::*;
        let res = match order {
            Break => OrderStatus::Break,
            Return => OrderStatus::Return,
            NoOp => OrderStatus::Completed,
            Move(pos) => {
                if depth > drone.get_routine_depth() {
                    let drone = self.get_drone_mut(id)?;
                    drone.add_depth();
                }

                // Move x
                let pos = self.evaluate_pos(&pos, context)?;
                let res_x = if pos.x > drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x + 1, drone.pos.y)))
                } else if pos.x < drone.pos.x {
                    Some(self.try_move(id, pos!(drone.pos.x - 1, drone.pos.y)))
                } else { None };

                // Move y
                let drone_pos = self.get_drone(id)?.pos.clone();
                let res_y = if pos.y > drone_pos.y {
                    Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y + 1)))
                } else if pos.y < drone.pos.y {
                    Some(self.try_move(id, pos!(drone_pos.x, drone_pos.y - 1)))
                } else { None };

                // If both obstructed, cry out in pain
                match (res_x, res_y) {
                    (None, Some(Err(err))) | (Some(Err(err)), None) |
                    (Some(Err(err)), Some(Err(_))) => {
                        return Err(err)
                    }
                    _ => {}
                }

                let drone_pos = self.get_drone(id)?.pos.clone();
                if pos == drone_pos {

                    let drone = self.get_drone_mut(id)?;
                    drone.decrease_depth();

                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Loop(order) => {
                if depth > drone.get_routine_depth() {
                    let drone = self.get_drone_mut(id)?;
                    drone.add_depth();
                }
                
                let order = self.evaluate_order(&order, context)?;

                match self.execute_order(order, depth + 1, context)? {
                    OrderStatus::Break => {

                        let drone = self.get_drone_mut(id)?;
                        drone.decrease_depth();

                        OrderStatus::Completed
                    }
                    _ => OrderStatus::Working,
                }
            }
            Do(inst) => {
                if depth > drone.get_routine_depth() {
                    let drone = self.get_drone_mut(id)?;
                    drone.routine_depth.push(DroneOrderIndex::RoutineIdx(0));
                }
                
                // Execute order at routine index
                let drone = self.get_drone(id)?;
                let mut routine_index = *drone.get_routine_idx(depth);

                let routine = self.routines.get(&inst.id).cloned().unwrap();
                let order = routine.orders.get(routine_index).unwrap();

                // Make new context with variables
                let mut variables = HashMap::new();
                for (variable, expr) in &inst.inputs {
                    variables.insert(variable.clone(), expr.clone());
                }
                let routine_context = EvaluateContext {
                    camera: context.camera,
                    origin: context.origin,
                    drone: context.drone,
                    variables
                };

                // Execute
                let status = self.execute_order(order.clone(), depth + 1, &routine_context)?;

                match status {
                    OrderStatus::Completed => {
                        // Update routine index
                        let drone = self.get_drone_mut(id)?;
                        drone.inc_routine_idx();
                        routine_index += 1;
                    }
                    OrderStatus::Break => {
                        let drone = self.get_drone_mut(id)?;
                        drone.decrease_depth();
                        return Ok(OrderStatus::Break)
                    }
                    OrderStatus::Return => {
                        let drone = self.get_drone_mut(id)?;
                        drone.decrease_depth();
                        return Ok(OrderStatus::Completed)
                    }
                    _ => {}
                }

                // Determine if routine is finished
                let drone = self.get_drone_mut(id)?;
                if routine.orders.len() <= routine_index {
                    drone.decrease_depth();
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Wait(_, end) => {
                if end < self.tick {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            },
            While(cond, order) => {
                if depth > drone.get_routine_depth() {
                    let cond = self.evaluate_condition(&cond, context)?;
                    let drone = self.get_drone_mut(id)?;

                    if cond {
                        drone.add_depth();
                    } else {
                        drone.decrease_depth();
                        return Ok(OrderStatus::Completed)
                    }
                }
                
                let order = self.evaluate_order(&order, context)?;

                self.execute_order(order, depth + 1, context)?;
                OrderStatus::Working
            },
            If(cond, order) => {
                if depth > drone.get_routine_depth() {
                    let cond = self.evaluate_condition(&cond, context)?;
                    let drone = self.get_drone_mut(id)?;

                    if cond {
                        drone.add_depth();
                    } else {
                        //drone.decrease_depth();
                        return Ok(OrderStatus::Completed)
                    }
                }
                
                let order = self.evaluate_order(&order, context)?;

                let result = self.execute_order(order, depth + 1, context)?;
                match result {
                    OrderStatus::Working => {},
                    _ => {
                        // Complete
                        let drone = self.get_drone_mut(id)?;
                        drone.decrease_depth();
                    }
                }
                result
            },
            Send(signal) => {
                for tile in self.get_tiles_in_radius(&drone.pos, 3) {
                    self.send_signal(signal, &tile, 10);
                }
                OrderStatus::Completed
            },
            Act(DroneAction::Charge) => {
                let adjacent = vec![
                    drone.pos.clone(),
                    drone.pos.up(1),
                    drone.pos.down(1),
                    drone.pos.left(1),
                    drone.pos.right(1),
                ];
                let mut found = Vec::new();
                let mut count = 1;

                for pos in adjacent {
                    match self.pos_to_drone.get(&pos) {
                        None => continue,
                        Some(set) => {
                            for id in set {
                                if *id == drone.id { continue }
                                found.push(*id);
                                count += 1;
                            }
                        }
                    }
                }

                if count == 1 { 
                    return Ok(OrderStatus::Completed) 
                }

                let battery = drone.battery / count;
                let remainder = drone.battery % count;

                for id in found {
                    let drone = self.get_drone_mut(id)?;
                    drone.battery += battery
                }

                let self_drone = self.get_drone_mut(drone.id)?;
                self_drone.battery = battery + remainder;

                OrderStatus::Completed
            }
            Act(DroneAction::Drop(item)) => {
                let Some(held_item) = drone.held_item else {
                    return Ok(OrderStatus::Completed)
                };
                
                let item = self.evaluate_item(&item, context)?;
                
                let to_drop = match (item.id, item.count) {
                    (None, None) => held_item,
                    (Some(id), None) => 
                        if held_item.id == id {
                            held_item
                        } else { return Ok(OrderStatus::Completed) }
                    (None, Some(count)) => ItemStack{id:held_item.id, count:max(held_item.count, count)},
                    (Some(id), Some(count)) => 
                        if held_item.id == id {
                            ItemStack{id:held_item.id, count:max(held_item.count, count)}
                        } else { return Ok(OrderStatus::Completed) }
                };

                // Add to world
                let tile = self.world.get_tile(&drone.pos).clone();
                match tile {
                    Tile::Building(id) => {
                        let building = self.get_building_mut(id)?;
                        match &mut building.kind {
                            // Add to building inventory
                            BuildingKind::Crafter{inventory, ..} => {
                                inventory.add(to_drop);
                            }
                            _ => return Err(RuntimeError::DestinationFull(drone.pos))
                        }
                    }
                    Tile::Ground => {
                        // Drop item on ground
                        self.put_item_on_ground(&drone.pos, to_drop);
                    }
                    _ => return Err(RuntimeError::DestinationFull(drone.pos))
                }

                // Remove from drone
                let drone = self.get_drone_mut(id)?;
                if to_drop.count >= held_item.count {
                    drone.held_item = None
                } else {
                    drone.held_item.unwrap().count -= to_drop.count
                }

                OrderStatus::Completed
            }
            Act(DroneAction::PickUp(item)) => {
                
                // Validate hand
                let item = self.evaluate_item(&item, context)?;
                if let (Some(held_item), Some(id)) = (drone.held_item, item.id) {
                    if held_item.id != id {
                        return Err(RuntimeError::ItemIdMismatch(id, held_item.id))
                    }
                };

                // Get world inventory
                let tile = self.world.get_tile(&drone.pos).clone();
                let inventory = match tile {
                    Tile::Building(id) => {
                        let building = self.get_building_mut(id)?;
                        match &mut building.kind {
                            BuildingKind::Crafter{inventory, ..} => {
                                inventory
                            }
                            _ => return Ok(OrderStatus::Completed)
                        }
                    }
                    Tile::Ground => {
                        let Some(inv) = self.items.get_mut(&drone.pos) else {
                            return Ok(OrderStatus::Completed)
                        };
                        inv
                    }
                    _ => return Ok(OrderStatus::Completed)
                };
                if inventory.items.is_empty() {
                    return Ok(OrderStatus::Completed)
                }

                let to_pickup = match (item.id, item.count) {
                    (None, None) => inventory.items.first().unwrap().clone(),
                    (Some(id), None) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            item.clone()
                        } else { return Ok(OrderStatus::Completed) }
                    }
                    (None, Some(count)) => {
                        let item = inventory.items.first().unwrap();
                        ItemStack{id:item.id, count:max(item.count, count)}
                    }
                    (Some(id), Some(count)) => {
                        if let Some(item) = inventory.items.iter().find(|i|i.id == id) {
                            ItemStack{id:item.id, count:max(item.count, count)}
                        } else { return Ok(OrderStatus::Completed) }
                    }
                };

                // Remove from inventory
                inventory.remove(to_pickup);

                // Add to drone
                let drone = self.get_drone_mut(id)?;
                match &mut drone.held_item {
                    None => drone.held_item = Some(to_pickup),
                    Some(inv) => inv.count += to_pickup.count,
                }

                OrderStatus::Completed
            }
            Switch(order) => {
                let order = self.evaluate_order(&order, context)?;
                let drone = self.get_drone_mut(id)?;
                drone.order = Some(order);
                drone.routine_depth.clear();
                OrderStatus::Working
            }
            Throw(error) => return Err(RuntimeError::Throw(error)),
            _ => todo!()
        };
        Ok(res)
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

    pub fn get_named_input(&self, name:String) -> Result<&Expression, RuntimeError> {
        self.named_inputs.get(&name).ok_or(RuntimeError::NameNotFound(name))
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