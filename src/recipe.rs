use serde::{Deserialize, Serialize};

use crate::{error::Error, gamestate::{Registry, RegistryError, Tick}, item::{ItemAttribute, ItemId, ItemStack}, lang::error::RuntimeError, serialize::{self, SaveError, SerializeKind}};

pub type RecipeId = u32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RecipeInput {
    ItemStack {
        id: ItemId,
        count: u32,
        min_attributes: Vec<ItemAttribute>
    },
    Tool {
        id: ItemId
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RecipeOutput {
    ItemStack(ItemStack),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Recipe {
    pub name: String,
    pub inputs: Vec<RecipeInput>,
    pub outputs: Vec<RecipeOutput>,
}

impl Registry {

    pub fn recipe_from_name(&self, name:&str) -> Result<RecipeId, Error> {
        self.recipes.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(Error::Registry(RegistryError::NoSuchRecipeName(name.into())))
    }
    
    pub fn get_recipe(&self, recipe_id: &RecipeId) -> Result<&Recipe, Error> {
        self.recipes.get(recipe_id).ok_or(Error::Registry(RegistryError::NoSuchRecipeId(*recipe_id)))
    }

    pub fn register_recipe(&mut self, recipe: Recipe) -> RecipeId {
        let id = self.recipes.len() as RecipeId;
        self.recipes.insert(id, recipe);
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