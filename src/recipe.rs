use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::{error::Error, gamestate::{Registry, RegistryError, Tick}, item::{Inventory, ItemAttribute, ItemAttributeInstance, ItemId, ItemStack}, lang::error::RuntimeError, serialize::{self, SaveError, SerializeKind}};

pub type RecipeId = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeStepResult {
    NextStep,
    Outputs(Vec<RecipeOutput>),
    Drone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecipeStep {
    Inputs {
        inputs: Vec<RecipeInput>,
        result: RecipeStepResult,
    },
    WithinTime {
        inputs: Vec<RecipeInput>,
        ticks: Tick,
        result: RecipeStepResult,
    },
    Choice {
        steps: Vec<RecipeStep>,
    },
}

pub fn fits_item_requirements(inv: &Inventory, inputs: &Vec<RecipeInput>) -> bool {
    for input in inputs {
        match input {
            RecipeInput::Item{id, count, min_attributes} => {
                let stack = ItemStack{ id:id.clone(), count:*count, attributes:min_attributes.clone() };
                if !inv.contains(&stack) {
                    return false
                }
            }
            _ => {}
        }
    }
    true
}

pub fn fits_tool_requirements(tools: &Inventory, inputs: &Vec<RecipeInput>) -> bool {
    for input in inputs {
        match input {
            RecipeInput::Tool{id} => {
                let stack = ItemStack{ id:id.clone(), count:1, ..Default::default() };
                if !tools.contains(&stack) {
                    return false
                }
            }
            _ => {}
        }
    }
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecipeInput {
    Item {
        id: ItemId,
        count: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        min_attributes: Vec<ItemAttributeInstance>,
    },
    Tool {
        id: ItemId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeOutput {
    pub id: ItemId,
    pub count: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<ItemAttributeInstance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub steps: Vec<RecipeStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_result: Option<RecipeOutput>,
}
impl Recipe {
    pub fn uses(&self, item: &ItemId) -> bool {
        for step in &self.steps {
            match step {
                RecipeStep::Inputs { inputs, .. } | 
                RecipeStep::WithinTime { inputs, .. } => {
                    for input in inputs {
                        let found = match input {
                            RecipeInput::Item { id, .. } => id == item,
                            RecipeInput::Tool { id } => id == item,
                        };
                        if found { 
                            return true 
                        }
                    }
                }
                _ => {}
            }
        }
        false
    }
    pub fn outputs(&self, item: &ItemId) -> bool {
        for step in &self.steps {
            match step {
                RecipeStep::Inputs { result, .. } | 
                RecipeStep::WithinTime { result, .. } => {
                    match result {
                        RecipeStepResult::Outputs(outputs) => {
                            if outputs.iter().any(|i| i.id == *item) {
                                return true
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        false
    }

    pub fn check_start(&self, tools: &Inventory, items: &Inventory) -> bool {
        let Some(first) = self.steps.first() else { 
            return false 
        };
        let inputs = match first {
            RecipeStep::Inputs{inputs,..} | 
            RecipeStep::WithinTime{inputs,..} => inputs,
            _ => return false,
        };

        fits_item_requirements(items, inputs) && fits_tool_requirements(tools, inputs)
    }

    pub fn execute(&self, items: &mut Inventory) -> Option<()> {
        let (inputs, result) = match self.steps.first().unwrap() {
            RecipeStep::Inputs{inputs, result} | 
            RecipeStep::WithinTime{inputs, result, ..} => (inputs,result),
            _ => return None,
        };
        
        // Remove inputs
        for input in inputs {
            let RecipeInput::Item{id, count, min_attributes} = input else { continue };
            let itemstack = ItemStack{id:id.clone(), count:count.clone(), attributes:min_attributes.clone()};
            items.remove(&itemstack);
        }

        // Handle result
        match result {
            RecipeStepResult::NextStep => {
                items.add(&ItemStack{id: "crafting".into(), count:1, attributes:Vec::new()});
            }
            RecipeStepResult::Outputs(outputs) => {
                for RecipeOutput{id, count, attributes} in outputs {
                    let itemstack = ItemStack{id:id.clone(), count:count.clone(), attributes:attributes.clone()};
                    items.add(&itemstack);
                }
            }
            RecipeStepResult::Drone => {
                return Some(())
            }
        }

        None
    }
}

impl Registry {
    pub fn recipe(&self, recipe_id: &RecipeId) -> Result<&Recipe, Error> {
        self.recipes.get(recipe_id).ok_or(Error::Registry(RegistryError::NoSuchRecipe(recipe_id.clone())))
    }

    pub fn register_recipe(&mut self, recipe: Recipe) -> RecipeId {
        let id = recipe.name.clone();
        self.recipes.insert(id.clone(), recipe);
        id
    }

    pub fn deserialize_recipes(&mut self) -> Result<(), SaveError> {
        let saved: serialize::SaveVec<Recipe> = serialize::deserialize(serialize::DATA_DIR, "recipe", SerializeKind::TOML)?;

        for recipe in saved.data {
            self.register_recipe(recipe);
        }
        Ok(())
    }

    pub fn init_recipes(&mut self) -> Result<(), SaveError> {
        self.deserialize_recipes()?;

        Ok(())
    }
}