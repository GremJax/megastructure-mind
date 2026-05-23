use std::collections::{HashMap, HashSet};

use crate::{command::{Expression, RuntimeError}, drone::{Drone, DroneGroup, DroneGroupId, DroneId}, routine::{Routine, RoutineId}, world::{Position, World}};

pub struct GameState {
    pub world: World,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,
    
    pub routines: HashMap<RoutineId, Routine>,
    pub named_inputs: HashMap<String, Expression>,

    pub paused: bool,
}

impl GameState {

    pub fn new(world:World) -> Self {
        GameState{
            world,
            drones: HashMap::new(),
            drone_groups: HashMap::new(),
            selected_drones: HashSet::new(),
            selected_drone_group: None,
            routines: HashMap::new(),
            named_inputs: HashMap::new(),
            paused: false,
            last_drone_id: 0,
        }
    }

    pub fn tick(&mut self) {
        for id in 0..self.last_drone_id {
            match self.drones.get_mut(&id) {
                None => {},
                Some(drone) => {
                    drone.tick();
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

        self.drones.insert(id, Drone{id, pos, flags:0, order:None});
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

}