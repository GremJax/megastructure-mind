use rand::{RngExt, rngs::SmallRng};

use crate::{command::{DirectionProvider, ItemProvider, JumpDestProvider, PositionProvider, RuntimeError}, drone::{self, Drone, DroneAction, DroneId, DroneOrder, Rotation}, gamestate::GameState, pos, routine::{JumpDest, Order, Routine, RoutineId, SignalId}, world::Position};

impl GameState {
    pub fn generate_cancer_routine(&mut self, rng: &mut SmallRng) -> RoutineId {
        let mut orders = Vec::new();
        let order_count = rng.random_range(5..20);
        
        for _ in 0..order_count {
            orders.push(random_cancer_order(rng));
        }
        orders.push(Order::Jump(JumpDestProvider::Dest(JumpDest{routine:None, line:Some(0)})));

        let id = self.cancer_routines.len() as RoutineId;
        let routine = Routine {
            id,
            name: "Cancer".into(),
            orders,
            labels: vec![]
        };
        
        self.cancer_routines.insert(id, routine);
        id
    }

    pub fn spawn_cancer_drone(&mut self, routine: RoutineId, position: Position) -> DroneId {
        let id = self.spawn_drone(position);

        let drone = self.get_drone_mut(id).unwrap();
        drone.set_flag(drone::FLAG_CANCER);
        drone.order = DroneOrder::Routine{routine, line:0};
        drone.casting_signal = Some(SignalId::Cancer);

        id
    }
}

pub fn random_cancer_order(rng: &mut SmallRng) -> Order {
    const NUM_ORDERS: i32 = 8;
    match rng.random_range(0..NUM_ORDERS) {
        0 => Order::Move(PositionProvider::DirVec(pos!(0, 1))),
        1 => Order::Move(PositionProvider::DirVec(pos!(0, -1))),
        2 => Order::Turn(DirectionProvider::Rotation(Rotation::Clockwise)),
        3 => Order::Turn(DirectionProvider::Rotation(Rotation::Widdershins)),
        4 => Order::Act(DroneAction::PickUp(ItemProvider::All)),
        5 => Order::Act(DroneAction::Drop(ItemProvider::All)),
        6 => Order::Act(DroneAction::Use(ItemProvider::All)),
        
        _ => Order::NoOp
    }
}