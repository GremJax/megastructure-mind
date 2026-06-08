use std::collections::{HashMap, HashSet};

use crate::{command::{Condition, DroneProvider, Expression, NumberProvider, Order, PositionProvider, RuntimeError}, drone::{Drone, DroneAction, DroneGroup, DroneGroupId, DroneId, DroneOrderIndex, FLAG_PAUSED}, event::Event, item::{ItemId, ItemStack}, pos, routine::{Routine, RoutineId, SignalId}, terminal::{Camera, UiState}, world::{ChunkId, ChunkPos, KnownChunk, Position, Tile, World}};

pub type Tick = u128;

#[derive(Debug, Clone)]
pub enum OrderStatus {
    Working,
    Completed,
    Break,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct Signal {
    id: SignalId,
    end: Tick,
}

pub struct GameState {
    pub world: World,
    
    pub tick: Tick,
    pub events: HashMap<Tick, Vec<Event>>,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    pub pos_to_drone: HashMap<Position, HashSet<DroneId>>,

    pub items: HashMap<Position, Vec<ItemStack>>,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,

    pub known_chunks: HashMap<ChunkPos, KnownChunk>,

    pub signals: HashMap<Position, Vec<Signal>>,
    
    pub routines: HashMap<RoutineId, Routine>,
    pub editing_routine: Option<RoutineId>,
    pub last_routine_id: RoutineId,

    pub named_inputs: HashMap<String, Expression>,

    pub paused: bool,
}

pub type Routines = HashMap<RoutineId, Routine>;

impl GameState {

    pub fn new(world:World) -> Self {
        GameState{
            world,
            tick:0,
            events:HashMap::new(),
            drones: HashMap::new(),
            drone_groups: HashMap::new(),
            selected_drones: HashSet::new(),
            selected_drone_group: None,
            pos_to_drone: HashMap::new(),
            known_chunks: HashMap::new(),
            items: HashMap::new(),
            signals: HashMap::new(),
            routines: HashMap::new(),
            last_routine_id: 0,
            named_inputs: HashMap::new(),
            editing_routine:None,
            paused: false,
            last_drone_id: 0,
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
        for id in 0..self.last_drone_id {
            if self.drones.contains_key(&id) {
                self.tick_drone(id, camera);
            }
        }
        self.clear_signals();
    }

    pub fn clear_signals(&mut self) {
        self.signals.retain(|_, tiles| {
            tiles.retain(|signal| signal.end > self.tick);
            !tiles.is_empty()
        });
    }

    pub fn send_signal(&mut self, id: SignalId, pos: &Position) {
        let end = self.tick + 10;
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

    pub fn create_item(&mut self, pos: &Position, id: ItemId, count: u32) {
        let stack = ItemStack{ id, count };

        self.items
            .entry(pos.clone())
            .or_insert_with(Vec::new)
            .push(stack);
    }

    pub fn is_tile_known(&self, pos: &Position) -> bool {
        match self.known_chunks.get(&self.world.world_to_chunk(pos)) {
            None => false,
            Some(KnownChunk::Full) => true,
            Some(KnownChunk::Partial(known)) => known.contains(&self.world.world_to_relative(pos)),
        }
    }

    pub fn get_tile_type(&self, pos:&Position) -> &str {
        if !self.is_tile_known(pos) {
            return "Unknown"
        }
        let tile = self.world.get_tile(pos);
        match tile {
            Tile::Wall => "Wall",
            Tile::Ground => "Ground",
            Tile::Empty => "Empty",
            //_ => todo!()
        }
    }

    pub fn tile_blocks_scanner(tile: &Tile) -> bool {
        matches!(tile, Tile::Wall | Tile::Empty)
    }

    pub fn get_tiles_in_radius(&self, center:&Position, radius:u8) -> HashSet<Position> {
        let mut seen = HashSet::new();
        let mut next = vec![center.clone()];
        let mut index = 0;

        for _ in 0..radius {
            let len = next.len();
            while index < len {
                let pos = next[index].clone();
                index += 1;

                if seen.contains(&pos) {
                    continue;
                }

                seen.insert(pos.clone());

                if Self::tile_blocks_scanner(self.world.get_tile(&pos)) {
                    continue;
                }

                next.push(pos!(pos.x, pos.y - 1));
                next.push(pos!(pos.x, pos.y + 1));
                next.push(pos!(pos.x + 1, pos.y));
                next.push(pos!(pos.x - 1, pos.y));
            }
        }

        seen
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

    pub fn try_move(&mut self, id: DroneId, pos:Position) {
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
        self.world.try_generate(ChunkPos{x:chunk.x, y:chunk.y + 1});
        self.world.try_generate(ChunkPos{x:chunk.x, y:chunk.y - 1});
        self.world.try_generate(ChunkPos{x:chunk.x + 1, y:chunk.y});
        self.world.try_generate(ChunkPos{x:chunk.x - 1, y:chunk.y});

        let vis = self.get_tiles_in_radius(&pos, 4);
        for tile in vis {
            self.know_tile(tile);
        }
    }

    pub fn tick_drone(&mut self, id: DroneId, camera:&mut Camera) -> Result<(), RuntimeError>{
        let drone = self.drones.get(&id).unwrap();
        if drone.check_flag(FLAG_PAUSED) { return Ok(()) }

        let Some(order) = drone.order.clone() else {
            return Ok(())
        };

        let result = self.execute_order(order, id, 1, camera);
        let drone = self.get_drone_mut(id)?;
        match result {
            Ok(OrderStatus::Completed) => {
                drone.routine_depth.clear();
                drone.order = None
            },
            //Err(_) => drone.set_flag(FLAG_PAUSED),
            _ => {}
        }

        Ok(())
    }

    pub fn evaluate_pos(&self, pos: &PositionProvider, origin: &Position, camera: &Camera) -> Result<Position, RuntimeError> {
        use PositionProvider::*;
        match pos {
            Coord(pos) => Ok(pos.clone()),
            Vec(vec) => Ok(Position{x:vec.x + origin.x, y:vec.y + origin.y}),
            Target(id) => Ok(self.get_drone(self.evaluate_drone(id)?)?.pos.clone()),
            Cursor => Ok(camera.cursor.clone()),
        }
    }
    
    pub fn evaluate_num(&self, num: &NumberProvider, drone: DroneId, origin: &Position, camera: &Camera) -> Result<i64, RuntimeError> {
        use NumberProvider::*;
        match num {
            Num(val) => Ok(*val),
            Distance(pos1, pos2) => Ok(
                self.evaluate_pos(pos1, origin, camera)?
                .distance_to(&self.evaluate_pos(pos2, origin, camera)?)
            ),
            Battery => Ok(self.get_drone(drone)?.battery as i64)
        }
    }
    
    pub fn evaluate_condition(&self, cond: &Condition, drone: DroneId, origin: &Position, camera: &Camera) -> Result<bool, RuntimeError> {
        use Condition::*;
        match cond {
            LT(num1, num2) => {
                Ok(self.evaluate_num(num1, drone, origin, camera)? < self.evaluate_num(num2, drone, origin, camera)?)
            },
            LTE(num1, num2) => {
                Ok(self.evaluate_num(num1, drone, origin, camera)? <= self.evaluate_num(num2, drone, origin, camera)?)
            },
            Equal(num1, num2) => {
                Ok(self.evaluate_num(num1, drone, origin, camera)? == self.evaluate_num(num2, drone, origin, camera)?)
            },
            Not(cond) => {
                Ok(!self.evaluate_condition(cond, drone, origin, camera)?)
            },
            Or(cond1, cond2) => {
                Ok(self.evaluate_condition(cond1, drone, origin, camera)? || self.evaluate_condition(cond2, drone, origin, camera)?)
            },
            And(cond1, cond2) => {
                Ok(self.evaluate_condition(cond1, drone, origin, camera)? && self.evaluate_condition(cond2, drone, origin, camera)?)
            },
            Bool(val) => Ok(*val),
            Recieve(signal) => {
                Ok(self.get_signals(origin).contains(signal))
            },
        }
    }

    pub fn evaluate_drone(&self, drone: &DroneProvider) -> Result<DroneId, RuntimeError> {
        use DroneProvider::*;
        match drone {
            Id(id) => Ok(*id),
            _ => todo!(),
        }
    }

    pub fn execute_order(&mut self, order: Order, id: DroneId, depth: usize, camera: &Camera) -> Result<OrderStatus, RuntimeError> {
        let drone = self.get_drone(id)?.clone();
        if drone.battery <= 0 {
            return Err(RuntimeError::BatteryLow)
        }
        
        use Order::*;
        let res = match order {
            Break => OrderStatus::Break,
            NoOp => OrderStatus::Completed,
            Move(pos) => {
                if depth > drone.get_routine_depth() {
                    let drone = self.get_drone_mut(id)?;
                    drone.add_depth();
                }

                let pos = self.evaluate_pos(&pos, &drone.pos, camera)?;
                if pos.x > drone.pos.x {
                    self.try_move(id, pos!(drone.pos.x + 1, drone.pos.y));
                } else if pos.x < drone.pos.x {
                    self.try_move(id, pos!(drone.pos.x - 1, drone.pos.y));
                }

                let drone_pos = self.get_drone(id)?.pos.clone();
                if pos.y > drone_pos.y {
                    self.try_move(id, pos!(drone_pos.x, drone_pos.y + 1));
                } else if pos.y < drone.pos.y {
                    self.try_move(id, pos!(drone_pos.x, drone_pos.y - 1));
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

                match self.execute_order(*order, id, depth + 1, camera)? {
                    OrderStatus::Break => {

                        let drone = self.get_drone_mut(id)?;
                        drone.decrease_depth();

                        OrderStatus::Completed
                    }
                    _ => OrderStatus::Working,
                }
            }
            Do(routine) => {
                if depth > drone.get_routine_depth() {
                    let drone = self.get_drone_mut(id)?;
                    drone.routine_depth.push(DroneOrderIndex::RoutineIdx(0));
                }
                
                // Execute order at routine index
                let mut routine_index = *drone.get_routine_idx(depth);
                let routine = self.routines.get(&routine.id).cloned().unwrap();
                let order = routine.orders.get(routine_index).unwrap();
                let status = self.execute_order(order.clone(), id, depth + 1, camera)?;

                match status {
                    OrderStatus::Completed => {
                        // Update routine index
                        let drone = self.get_drone_mut(id)?;
                        drone.inc_routine_idx();
                        routine_index += 1;

                    }
                    _ => {}
                }

                // Determine if routine is finished
                let drone = self.drones.get_mut(&id).unwrap();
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
                    let cond = self.evaluate_condition(&cond, id, &drone.pos, camera)?;
                    let drone = self.get_drone_mut(id)?;

                    if cond {
                        drone.add_depth();
                    } else {
                        drone.decrease_depth();
                        return Ok(OrderStatus::Completed)
                    }
                }

                self.execute_order(*order, id, depth + 1, camera)?;
                OrderStatus::Working
            },
            If(cond, order) => {
                if depth > drone.get_routine_depth() {
                    let cond = self.evaluate_condition(&cond, id, &drone.pos, camera)?;
                    let drone = self.get_drone_mut(id)?;

                    if cond {
                        drone.add_depth();
                    } else {
                        drone.decrease_depth();
                        return Ok(OrderStatus::Completed)
                    }
                }

                self.execute_order(*order, id, depth + 1, camera)?
            },
            Send(signal) => {
                for tile in self.get_tiles_in_radius(&drone.pos, 3) {
                    self.send_signal(signal, &tile);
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
            Switch(order) => {
                let drone = self.get_drone_mut(id)?;
                drone.order = Some(*order);
                drone.routine_depth.clear();
                OrderStatus::Working
            }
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
        self.routines.insert(id, Routine{id, orders:Vec::new()});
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