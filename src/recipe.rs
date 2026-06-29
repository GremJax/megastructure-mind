use crate::{building::CrafterKind, command::RuntimeError, gamestate::{Registry, RegistryError, Tick}, item::{ItemId, ItemStack}, power::Power};

pub type RecipeId = u32;

#[derive(Debug, Clone)]
pub enum RecipeIngredient {
    Item{id: ItemId, count: u32},
    Power(Power),
}

#[derive(Debug, Clone, Default)]
pub struct Recipe {
    pub name: &'static str,
    pub inputs: Vec<RecipeIngredient>,
    pub duration: Tick,
    pub outputs: Vec<RecipeIngredient>,
    pub kind: CrafterKind,
}

impl Registry {

    pub fn recipe_from_name(&self, name:&str) -> Result<RecipeId, RuntimeError> {
        self.recipes.iter()
            .find(|(_,i)| i.name == name)
            .map(|(id,_)| *id)
            .ok_or(RuntimeError::NameNotFound(name.into()))
    }
    
    pub fn get_recipe(&self, recipe_id: &RecipeId) -> Result<&Recipe, RuntimeError> {
        self.recipes.get(recipe_id).ok_or(RuntimeError::Registry(RegistryError::NoSuchRecipe(*recipe_id)))
    }

    pub fn register_recipe(&mut self, recipe: Recipe) -> RecipeId {
        let id = self.recipes.len() as RecipeId;
        self.recipes.insert(id, recipe);
        id
    }

    pub fn init_recipes(&mut self) {
        use RecipeIngredient::*;

        self.register_recipe(Recipe{
            name: "test_power_gen",
            inputs: vec![Item{
                id: self.item_from_name("test_item").unwrap(),
                count: 1,
            }],
            duration: 1,
            outputs: vec![Power(10)],
            kind: CrafterKind::Generator,
        });
    }
}