use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{building::BuildingId, command::RuntimeError, gamestate::GameState};

pub type PowerGridId = u32;
pub type PowerGridConnectionId = u32;
pub type Power = i32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerGrid {
    pub id: PowerGridId,
    pub power: Power,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerGridConnection {
    pub id: PowerGridConnectionId,
    pub grid: PowerGridId,
    pub connections: HashSet<PowerGridConnectionId>,
}

impl GameState {
    pub fn get_power_grid(&self, id:PowerGridId) -> Result<&PowerGrid, RuntimeError> {
        self.grids.get(&id).ok_or(RuntimeError::NoSuchGrid(id))
    }
    
    pub fn get_power_grid_mut(&mut self, id:PowerGridId) -> Result<&mut PowerGrid, RuntimeError> {
        self.grids.get_mut(&id).ok_or(RuntimeError::NoSuchGrid(id))
    }
    
    pub fn get_power_grid_connection(&self, id:PowerGridConnectionId) -> Result<&PowerGridConnection, RuntimeError> {
        self.grid_connections.get(&id).ok_or(RuntimeError::NoSuchGrid(id))
    }
    
    pub fn get_power_grid_connection_mut(&mut self, id:PowerGridConnectionId) -> Result<&mut PowerGridConnection, RuntimeError> {
        self.grid_connections.get_mut(&id).ok_or(RuntimeError::NoSuchGrid(id))
    }

    pub fn get_power_in_grid(&self, id:PowerGridId) -> Result<&Power, RuntimeError> {
        let grid = self.get_power_grid(id)?;
        Ok(&grid.power)
    }

    pub fn add_power_in_grid(&mut self, id:PowerGridId, power:Power) -> Result<(), RuntimeError> {
        let grid = self.get_power_grid_mut(id)?;
        grid.power += power;

        if grid.power < 0 {
            grid.power = 0;
        }

        Ok(())
    }

    pub fn get_power_in_connection(&self, id:PowerGridConnectionId) -> Result<&Power, RuntimeError> {
        let connection = self.get_power_grid_connection(id)?;
        self.get_power_in_grid(connection.grid)
    }

    pub fn add_power_in_connection(&mut self, id:PowerGridConnectionId, power:Power) -> Result<(), RuntimeError> {
        let connection = self.get_power_grid_connection(id)?;
        self.add_power_in_grid(connection.grid, power)
    }

    pub fn get_power_in_building(&self, id:BuildingId) -> Result<&Power, RuntimeError> {
        let Some(conn_id) = self.get_building(id)?.power else { return Ok(&0) };
        self.get_power_in_connection(conn_id)
    }

    pub fn add_power_in_building(&mut self, id:BuildingId, power:Power) -> Result<(), RuntimeError> {
        let Some(conn_id) = self.get_building(id)?.power else { return Ok(()) };
        self.add_power_in_connection(conn_id, power)
    }

    pub fn create_connection(&mut self, building_id1: BuildingId, building_id2: BuildingId) -> Result<(), RuntimeError> {
        let building1 = self.get_building(building_id1)?;
        let building2 = self.get_building(building_id2)?;

        let (conn_id1, conn_id2) = match (building1.power, building2.power) {
            (Some(conn_id1), Some(conn_id2)) => {

                (conn_id1, conn_id2)
            }
            (Some(conn_id1), None) => {
                let connection1 = self.get_power_grid_connection(conn_id1)?;
                let conn_id2 = self.new_connection(connection1.grid);

                (conn_id1, conn_id2)
            }
            (None, Some(conn_id2)) => {
                let connection2 = self.get_power_grid_connection(conn_id2)?;
                let conn_id1 = self.new_connection(connection2.grid);
                
                (conn_id1, conn_id2)
            }
            (None, None) => {
                let grid = self.new_grid();
                let conn_id1 = self.new_connection(grid);
                let conn_id2 = self.new_connection(grid);

                (conn_id1, conn_id2)
            }
        };

        let building1 = self.get_building_mut(building_id1)?;
        building1.power = Some(conn_id1);
        let connection1 = self.get_power_grid_connection_mut(conn_id1)?;
        connection1.connections.insert(building_id2);

        let building2 = self.get_building_mut(building_id2)?;
        building2.power = Some(conn_id2);
        let connection2 = self.get_power_grid_connection_mut(conn_id2)?;
        connection2.connections.insert(building_id1);

        Ok(())
    }

    pub fn remove_connection(&mut self, building1: BuildingId, building2: BuildingId) -> Result<(), RuntimeError> {

        Ok(())
    }

    pub fn new_grid(&mut self) -> PowerGridId {
        let id = self.next_grid_id;
        self.next_grid_id += 1;

        let grid = PowerGrid {
            power: 0,
            id
        };
        self.grids.insert(id, grid);

        id
    }

    pub fn new_connection(&mut self, grid: PowerGridId) -> PowerGridConnectionId {
        let id = self.next_grid_connection_id;
        self.next_grid_connection_id += 1;

        let grid = PowerGridConnection {
            id, grid,
            connections: HashSet::new(),
        };
        self.grid_connections.insert(id, grid);

        id
    }

}