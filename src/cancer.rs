use rand::{RngExt, rngs::SmallRng};

use crate::{drone::{self, Direction, Drone, DroneId, DroneOrder, Rotation, SignalId}, gamestate::GameState, lang::{expression::{DirectionExpr, Expr, PositionExpr}, instruction::Instruction, routine::{JumpDest, Routine, RoutineId}}, pos, world::Position};

impl GameState<'_> {
    pub fn generate_cancer_routine(&mut self, rng: &mut SmallRng) -> RoutineId {
        let mut instructions = Vec::new();
        let order_count = rng.random_range(5..20);
        
        for _ in 0..order_count {
            instructions.push(random_cancer_order(rng));
        }
        instructions.push(Instruction::Jump{dest: Expr::Line(Box::new(Expr::Number(0)))});

        let id = self.cancer_routines.len() as RoutineId;
        let routine = Routine {
            id,
            instructions,
            ..Default::default()
        };
        
        self.cancer_routines.insert(id, routine);
        id
    }

    pub fn spawn_cancer_drone(&mut self, routine: RoutineId, position: Position) -> DroneId {
        let id = self.spawn_drone(position, true);

        let drone = self.get_drone_mut(id).unwrap();
        drone.set_flag(drone::FLAG_CANCER);
        drone.order = DroneOrder::Routine{routine, line:0};
        drone.casting_signal = Some(SignalId::Cancer);

        id
    }
}

pub fn random_cancer_order(rng: &mut SmallRng) -> Instruction {
    const NUM_ORDERS: i32 = 8;
    match rng.random_range(0..NUM_ORDERS) {
        0 => Instruction::Move{
            pos: Expr::Position(PositionExpr::Direction(
                Box::new(Expr::Direction(DirectionExpr::Relative(Direction::North))), 
                Box::new(Expr::Number(1))
            ))
        },
        1 => Instruction::Move{
            pos: Expr::Position(PositionExpr::Direction(
                Box::new(Expr::Direction(DirectionExpr::Relative(Direction::South))), 
                Box::new(Expr::Number(1))
            ))
        },
        2 => Instruction::Turn{ dir: Expr::Rotation(Rotation::Clockwise) },
        3 => Instruction::Turn{ dir: Expr::Rotation(Rotation::Widdershins) },
        4 => Instruction::PickUp{ item: Expr::Any },
        5 => Instruction::Drop{ item: Expr::Any },
        6 => Instruction::Use{ item: Expr::Any },
        
        _ => Instruction::NoOp
    }
}