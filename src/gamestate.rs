use std::collections::{HashMap, HashSet};

use crate::{command::{Expression, RuntimeError}, drone::{Drone, DroneGroup, DroneGroupId, DroneId}, event::Event, routine::{Routine, RoutineId}, terminal::{Camera, UiState}, world::{Position, World}};

pub type Tick = u128;

pub struct GameState {
    pub world: World,
    
    pub tick: Tick,
    pub events: HashMap<Tick, Vec<Event>>,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,
    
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

    pub fn tick(&mut self) {
        self.tick += 1;
        for id in 0..self.last_drone_id {
            match self.drones.get_mut(&id) {
                None => {},
                Some(drone) => {
                    drone.tick(&self.routines);
                }
            }
        }
    }

    pub fn does_drone_exist(&self, pos:&Position) -> bool {
        for drone in self.drones.values() {
            if drone.pos == *pos {
                return true;
            }
        }
        false
    }

    pub fn spawn_drone(&mut self, pos:Position) -> DroneId {
        let id = self.last_drone_id;
        self.last_drone_id += 1;

        self.drones.insert(id, Drone::new(id, pos));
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