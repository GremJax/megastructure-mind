use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;

use crate::{command::RuntimeError, drone::MAX_BATTERY, gamestate::{GameState, Tick}, item::{Inventory, ItemStack}, power::{PowerGridConnectionId, PowerGridId}, recipe::{Recipe, RecipeId, RecipeIngredient}, routine::SignalId, world::{self, Position, Tile}};

pub type BuildingId = u32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BuildingStatus {
    LowPower,
    Working,
    Idle,
    AwaitingInput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Building {
    pub id: BuildingId,
    pub kind: BuildingKind,
    //#[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerGridConnectionId>,
    pub status: BuildingStatus,
}

impl Building {
    pub fn get_icon(&self) -> &str {
        self.kind.get_icon()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BuildingKind {
    Pylon(SignalId),
    Crafter{
        //#[serde(default, skip_serializing_if = "Option::is_none")]
        recipe: Option<RecipeId>, 
        end: Tick, 
        //#[serde(default, skip_serializing_if = "Inventory::is_empty")]
        inventory: Inventory,
        kind: CrafterKind,
    },
    Charger,
}

impl BuildingKind {
    pub fn get_icon(&self) -> &str {
        use BuildingKind::*;
        use CrafterKind::*;
        match &self {
            Charger => "↯",
            Pylon(_) => "P",//"◈",
            Crafter { kind, .. } => match kind {
                Generator => "G",//"❋",
                Assembler => "A",//"⚙",
            },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum CrafterKind {
    #[default] Assembler,
    Generator,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blueprint {
    pub kind: BuildingKind,
    //#[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerGridConnectionId>,
    pub materials: Inventory,
}

impl GameState {

    pub fn create_building(&mut self, pos:Position, building: Building) -> BuildingId {
        self.world.chunks.items.remove(&pos);

        let id = self.next_building_id;
        self.next_building_id += 1;

        let mut building = building;
        building.id = id;

        self.buildings.insert(id, building);

        // Add tile
        let chunk_pos = world::world_to_chunk(&pos);
        let idx = world::pos_to_index(&pos);

        let tiles = &mut self.world.chunks.loaded.get_mut(&chunk_pos).unwrap().tiles;
        tiles.remove(idx);
        tiles.insert(idx, Tile::Building(id));

        self.world.set_changed(&pos);

        id
    }

    pub fn get_building(&self, id: BuildingId) -> Result<&Building, RuntimeError> {
        self.buildings.get(&id).ok_or(RuntimeError::NoSuchBuilding(id))
    }

    pub fn get_building_mut(&mut self, id: BuildingId) -> Result<&mut Building, RuntimeError> {
        self.buildings.get_mut(&id).ok_or(RuntimeError::NoSuchBuilding(id))
    }

    pub fn tick_building(&mut self, id: BuildingId, pos:Position) -> Result<(), RuntimeError> {
        let building = self.get_building(id)?.clone();
        match building.kind {
            BuildingKind::Pylon(signal) => {
                let SignalId::Signal(signal) = signal else {
                    return Ok(())
                };
                for pos in self.get_tiles_in_radius(&pos, 3) {
                    self.send_signal(SignalId::Signal(signal), &pos, 1);
                }
            },
            BuildingKind::Charger => {
                let Some(drones) = self.pos_to_drone.get(&pos).cloned() else {
                    return Ok(())
                };

                for drone_id in drones {
                    let drone = self.get_drone(drone_id)?;

                    let difference = MAX_BATTERY - drone.battery;
                    if difference <= 0 { continue }
                    let to_charge = if difference < 5 { difference } else { 5 };

                    let Some(connection) = building.power else { continue };
                    let power = *self.get_power_in_connection(connection)?;
                    if power >= to_charge {
                        self.add_power_in_connection(connection, -to_charge)?;
                        self.get_drone_mut(drone_id)?.battery += to_charge;
                    }
                }
            }
            BuildingKind::Crafter { recipe, end, .. } => {
                if end > self.tick {
                    let building = self.get_building_mut(id)?;
                    building.status = BuildingStatus::Working;

                    return Ok(())
                }

                let Some(recipe_id) = recipe else {
                    let building = self.get_building_mut(id)?;
                    building.status = BuildingStatus::Idle;

                    return Ok(())
                };
                let recipe = self.registry.get_recipe(&recipe_id)?.clone();

                let tick = self.tick;
                let power = match building.power {
                    None => None,
                    Some(id) => Some(*self.get_power_in_connection(id)?)
                };

                // Add outputs for completed recipe
                if end == tick {
                    let mut item_outputs = Vec::new();
                    let mut power_output = 0;

                    for output in recipe.outputs {
                        use RecipeIngredient::*;
                        match output {
                            Item{id, count} => item_outputs.push(ItemStack{id, count, ..Default::default()}),
                            Power(power) => power_output += power,
                        }
                    }

                    let inventory = match &mut self.get_building_mut(id)?.kind {
                        BuildingKind::Crafter{inventory, ..} => inventory,
                        _ => unreachable!(),
                    };

                    inventory.add_all(item_outputs);
                    if let Some(power) = building.power {
                        self.add_power_in_connection(power, power_output)?;
                    }
                }

                // Check for inputs for next round of recipe
                let mut item_inputs = Vec::new();
                let mut power_input = 0;

                for input in recipe.inputs {
                    use RecipeIngredient::*;
                    match input {
                        Item{id, count} => {
                            item_inputs.push(ItemStack{id, count, ..Default::default()})
                        }
                        Power(power) => power_input += power,
                    }
                }

                let has_enough_power = match power {
                    None => power_input <= 0,
                    Some(power) => power >= power_input,
                };

                let (end, inventory) = match &mut self.get_building_mut(id)?.kind {
                    BuildingKind::Crafter{inventory, end, ..} => (end, inventory),
                    _ => unreachable!(),
                };

                if has_enough_power && inventory.contains_all(&item_inputs) {
                    *end = tick + 1.max(recipe.duration);

                    // Remove input items
                    inventory.remove_all(item_inputs);
                    
                    // Remove power
                    if let Some(power) = building.power {
                        self.add_power_in_connection(power, -power_input)?;
                    }
                }

                let building = self.get_building_mut(id)?;
                building.status = BuildingStatus::AwaitingInput;
                
            },
        }
        Ok(())
    }

}