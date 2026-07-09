use std::fs;
use std::path::PathBuf;
use std::hash::Hash;
use std::collections::HashMap;
use crate::{GameState, drone::DroneId};

use serde::{Serialize, Deserialize, Serializer, Deserializer};

const SAVES_DIR: &str = "saves";

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    Ser(toml::ser::Error),
    De(toml::de::Error),
}

impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self { SaveError::Io(e) }
}
impl From<toml::ser::Error> for SaveError {
    fn from(e: toml::ser::Error) -> Self { SaveError::Ser(e) }
}
impl From<toml::de::Error> for SaveError {
    fn from(e: toml::de::Error) -> Self { SaveError::De(e) }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "io error: {e}"),
            SaveError::Ser(e) => write!(f, "serialize error: {e}"),
            SaveError::De(e) => write!(f, "deserialize error: {e}"),
        }
    }
}
impl std::error::Error for SaveError {}

impl GameState {
    pub fn save(&self, filename: &str) -> Result<(), SaveError> {
        fs::create_dir_all(SAVES_DIR)?;
        let path = save_path(filename);
        let toml_string = toml::to_string_pretty(self)?;
        fs::write(path, toml_string)?;
        Ok(())
    }

    pub fn load(filename: &str) -> Result<GameState, SaveError> {
        let path = save_path(filename);
        let contents = fs::read_to_string(path)?;
        let state = toml::from_str(&contents)?;

        Ok(state)
    }
}

fn save_path(filename: &str) -> PathBuf {
    PathBuf::from(SAVES_DIR).join(format!("{filename}.toml"))
}

pub mod map_as_vec {
    use super::*;

    pub fn serialize<S, K, V>(map: &HashMap<K, V>, s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        K: Serialize,
        V: Serialize,
    {
        let vec: Vec<(&K, &V)> = map.iter().collect();
        vec.serialize(s)
    }

    pub fn deserialize<'de, D, K, V>(d: D) -> Result<HashMap<K, V>, D::Error>
    where
        D: Deserializer<'de>,
        K: Deserialize<'de> + Eq + Hash,
        V: Deserialize<'de>,
    {
        let vec: Vec<(K, V)> = Vec::deserialize(d)?;
        Ok(vec.into_iter().collect())
    }
}

pub trait HasId {
    type Id: Eq + Hash;
    fn id(&self) -> Self::Id;
}

impl HasId for crate::drone::Drone {
    type Id = DroneId;
    fn id(&self) -> Self::Id {
        self.id
    }
}
impl HasId for crate::drone::DroneGroup {
    type Id = crate::drone::DroneGroupId;
    fn id(&self) -> Self::Id {
        self.id
    }
}
impl HasId for crate::routine::Routine {
    type Id = crate::routine::RoutineId;
    fn id(&self) -> Self::Id {
        self.id
    }
}
impl HasId for crate::power::PowerGrid {
    type Id = crate::power::PowerGridId;
    fn id(&self) -> Self::Id {
        self.id
    }
}
impl HasId for crate::power::PowerGridConnection {
    type Id = crate::power::PowerGridConnectionId;
    fn id(&self) -> Self::Id {
        self.id
    }
}
impl HasId for crate::building::Building {
    type Id = crate::building::BuildingId;
    fn id(&self) -> Self::Id {
        self.id
    }
}

// Turn {id: value} map into [value]
pub mod map_as_values {
    use super::*;

    pub fn serialize<S, K, V>(map: &HashMap<K, V>, s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
        V: Serialize + HasId<Id = K>,
        K: Eq + Hash + Ord,
    {
        let mut values: Vec<&V> = map.values().collect();
        values.sort_by(|a, b| a.id().cmp(&b.id()));
        values.serialize(s)
    }

    pub fn deserialize<'de, D, K, V>(d: D) -> Result<HashMap<K, V>, D::Error>
    where
        D: Deserializer<'de>,
        V: Deserialize<'de> + HasId<Id = K>,
        K: Eq + Hash,
    {
        let values: Vec<V> = Vec::deserialize(d)?;
        Ok(values.into_iter().map(|v| (v.id(), v)).collect())
    }
}