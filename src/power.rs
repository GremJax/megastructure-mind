use crate::{command::RuntimeError, gamestate::GameState};

pub type PowerGridId = u32;
pub type PowerGridConnectionId = u32;
pub type Power = i32;

pub struct PowerGrid {
    pub id: PowerGridId,
    pub power: Power,
}

pub struct PowerGridConnection {
    pub id: PowerGridConnectionId,
    pub grid: PowerGridId,
    pub connections: Vec<PowerGridConnectionId>,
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
}