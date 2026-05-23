use std::collections::{HashMap, HashSet};

use crate::{drone::{Drone, DroneGroup, DroneGroupId, DroneId}, routine::{Routine, RoutineError, RoutineId, RoutineInput}, world::{Position, World}};

pub struct GameState {
    pub world: World,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    
    pub selected_drones: HashSet<DroneId>,
    pub selected_drone_group: Option<DroneGroupId>,
    
    pub routines: HashMap<RoutineId, Routine>,
    pub named_inputs: HashMap<String, RoutineInput>,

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

        self.drones.insert(id, Drone{id, pos, flags:0});
        id
    }

    pub fn get_routine(&self, id:RoutineId) -> Result<&Routine, RoutineError> {
        self.routines.get(&id).ok_or(RoutineError::NoSuchRoutine(id))
    }
    pub fn get_routine_mut(&mut self, id:RoutineId) -> Result<&mut Routine, RoutineError> {
        self.routines.get_mut(&id).ok_or(RoutineError::NoSuchRoutine(id))
    }
    pub fn get_named_input(&self, name:String) -> Result<&RoutineInput, RoutineError> {
        self.named_inputs.get(&name).ok_or(RoutineError::NameNotFound(name))
    }

}