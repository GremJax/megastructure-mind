use std::collections::{HashMap, HashSet};

use crate::{command::{Condition, Expression, NumberProvider, Order, PositionProvider, RuntimeError}, drone::{Drone, DroneGroup, DroneGroupId, DroneId, FLAG_PAUSED, OrderStatus}, event::Event, pos, routine::{Routine, RoutineId}, terminal::{Camera, UiState}, world::{Position, World}};

pub type Tick = u128;

pub struct GameState {
    pub world: World,
    
    pub tick: Tick,
    pub events: HashMap<Tick, Vec<Event>>,

    pub drones: HashMap<DroneId, Drone>,
    pub drone_groups: HashMap<DroneGroupId, DroneGroup>,
    pub last_drone_id: DroneId,
    pub pos_to_drone: HashMap<Position, HashSet<DroneId>>,
    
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
            pos_to_drone: HashMap::new(),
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
        drone.pos = pos;
        drone.chance_decrease_battery(0.5);
    }

    pub fn tick_drone(&mut self, id: DroneId, camera:&mut Camera) {
        let drone = self.drones.get(&id).unwrap();
        if drone.check_flag(FLAG_PAUSED) { return }
        let order = match &drone.order {
            None => return,
            Some(order) => order.clone()
        };

        let result = self.execute_order(order, id, camera);
        let drone = self.drones.get_mut(&id).unwrap();
        match result {
            OrderStatus::Completed => drone.order = None,
            OrderStatus::Error => drone.set_flag(FLAG_PAUSED),
            _ => {}
        }
    }

    pub fn evaluate_pos(&self, pos: &PositionProvider, origin: &Position, camera: &Camera) -> Option<Position> {
        use PositionProvider::*;
        match pos {
            Coord(pos) => Some(pos.clone()),
            Vec(vec) => Some(Position{x:vec.x + origin.x, y:vec.y + origin.y}),
            Target(id) => {
                match self.drones.get(&id) {
                    None => None,
                    Some(drone) => Some(drone.pos.clone())
                }
            },
            Cursor => Some(camera.cursor.clone()),
        }
    }
    
    pub fn evaluate_num(&self, num: &NumberProvider, drone: DroneId, origin: &Position, camera: &Camera) -> Option<i64> {
        use NumberProvider::*;
        match num {
            Num(val) => Some(*val),
            Distance(pos1, pos2) => Some(
                self.evaluate_pos(pos1, origin, camera)
                .unwrap_or_default()
                .distance_to(&self.evaluate_pos(pos2, origin, camera).unwrap_or_default())
            ),
            Battery => {
                match self.drones.get(&drone) {
                    None => None,
                    Some(drone) => Some(drone.battery.clone() as i64)
                }
            }
        }
    }
    
    pub fn evaluate_condition(&self, cond: &Condition, drone: DroneId, origin: &Position, camera: &Camera) -> Option<bool> {
        use Condition::*;
        match cond {
            LT(num1, num2) => {
                let (val1, val2) = match (
                    self.evaluate_num(num1, drone, origin, camera), 
                    self.evaluate_num(num2, drone, origin, camera)
                ) {
                    (Some(num1), Some(num2)) => (num1,num2),
                    _ => return None,
                };
                Some(val1 < val2)
            },
            LTE(num1, num2) => {
                let (val1, val2) = match (
                    self.evaluate_num(num1, drone, origin, camera), 
                    self.evaluate_num(num2, drone, origin, camera)
                ) {
                    (Some(num1), Some(num2)) => (num1,num2),
                    _ => return None,
                };
                Some(val1 <= val2)
            },
            Equal(num1, num2) => {
                let (val1, val2) = match (
                    self.evaluate_num(num1, drone, origin, camera), 
                    self.evaluate_num(num2, drone, origin, camera)
                ) {
                    (Some(num1), Some(num2)) => (num1,num2),
                    _ => return None,
                };
                Some(val1 < val2)
            },
            Not(cond) => {
                match self.evaluate_condition(cond, drone, origin, camera) {
                    None => None,
                    Some(val) => Some(!val)
                }
            },
            Or(cond1, cond2) => {
                let (val1, val2) = match (
                    self.evaluate_condition(cond1, drone, origin, camera), 
                    self.evaluate_condition(cond2, drone, origin, camera)
                ) {
                    (Some(num1), Some(num2)) => (num1,num2),
                    _ => return None,
                };
                Some(val1 || val2)
            },
            And(cond1, cond2) => {
                let (val1, val2) = match (
                    self.evaluate_condition(cond1, drone, origin, camera), 
                    self.evaluate_condition(cond2, drone, origin, camera)
                ) {
                    (Some(num1), Some(num2)) => (num1,num2),
                    _ => return None,
                };
                Some(val1 && val2)
            },
            Bool(val) => Some(*val),
            Recieve(_) => todo!(),
        }
    }

    pub fn execute_order(&mut self, order: Order, id: DroneId, camera: &Camera) -> OrderStatus {
        let drone = self.drones.get(&id).cloned().unwrap();
        if drone.battery <= 0 {
            return OrderStatus::Error
        }
        
        use Order::*;
        match order {
            Break => OrderStatus::Break,
            NoOp => OrderStatus::Completed,
            Move(pos) => {
                let pos = self.evaluate_pos(&pos, &drone.pos, camera).unwrap();
                if pos.x > drone.pos.x {
                    self.try_move(id, pos!(drone.pos.x + 1, drone.pos.y));
                } else if pos.x < drone.pos.x {
                    self.try_move(id, pos!(drone.pos.x - 1, drone.pos.y));
                }
                let drone = self.drones.get(&id).cloned().unwrap();
                if pos.y > drone.pos.y {
                    self.try_move(id, pos!(drone.pos.x, drone.pos.y + 1));
                } else if pos.y < drone.pos.y {
                    self.try_move(id, pos!(drone.pos.x, drone.pos.y - 1));
                }
                let drone = self.drones.get(&id).cloned().unwrap();
                if pos == drone.pos {
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Loop(order) => {
                match self.execute_order(*order, id, camera) {
                    OrderStatus::Error => OrderStatus::Error,
                    OrderStatus::Break => OrderStatus::Completed,
                    _ => OrderStatus::Working,
                }
            }
            Do(routine) => {
                let routine = self.routines.get(&routine.id).cloned().unwrap();
                let order = routine.orders.get(drone.routine_index).unwrap();
                let status = self.execute_order(order.clone(), id, camera);

                match status {
                    OrderStatus::Completed => {
                        let drone = self.drones.get_mut(&id).unwrap();
                        drone.routine_index += 1;
                    }
                    OrderStatus::Error => {
                        return OrderStatus::Error
                    }
                    _ => {}
                }

                let drone = self.drones.get_mut(&id).unwrap();
                if routine.orders.len() <= drone.routine_index {
                    drone.routine_index = 0;
                    OrderStatus::Completed
                } else {
                    OrderStatus::Working
                }
            }
            Wait(ticks) => todo!(),
            While(cond, order) => {
                let cond = match self.evaluate_condition(&cond, id, &drone.pos, camera) {
                    None => return OrderStatus::Error,
                    Some(cond) => cond,
                };

                if cond {
                    self.execute_order(*order, id, camera);
                    OrderStatus::Working
                } else {
                    OrderStatus::Completed
                }
            },
            If(cond, order) => {
                let cond = match self.evaluate_condition(&cond, id, &drone.pos, camera) {
                    None => return OrderStatus::Error,
                    Some(cond) => cond,
                };

                if cond {
                    self.execute_order(*order, id, camera)
                } else {
                    OrderStatus::Completed
                }
            },
            Send(signal) => {
                todo!()
            },
        }
    }

    pub fn does_drone_exist(&self, pos:&Position) -> bool {
        match self.pos_to_drone.get(pos) {
            None => false,
            Some(set) => !set.is_empty()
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
        self.routines.get(&id).ok_or (RuntimeError::NoSuchRoutine(id))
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