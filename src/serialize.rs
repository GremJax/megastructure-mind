use std::fs;
use std::path::PathBuf;
use std::hash::Hash;
use std::collections::HashMap;
use crate::{gamestate::{GameState}, drone::DroneId};

use serde::{Serialize, Deserialize, Serializer, Deserializer};

pub const SAVES_DIR: &str = "saves";
pub const DATA_DIR: &str = "data";

pub enum SerializeKind {
    TOML,
    Binary,
}
impl SerializeKind {
    pub fn extension(&self) -> &str {
        match self {
            SerializeKind::TOML => "toml",
            SerializeKind::Binary => "dsv",
        }
    }
}

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    Ser(toml::ser::Error),
    De(toml::de::Error),
    Postcard(postcard::Error),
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
impl From<postcard::Error> for SaveError {
    fn from(e: postcard::Error) -> Self { SaveError::Postcard(e) }
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "io error: {e}"),
            SaveError::Ser(e) => write!(f, "serialize error: {e}"),
            SaveError::De(e) => write!(f, "deserialize error: {e}"),
            SaveError::Postcard(e) => write!(f, "save error: {e}"),
        }
    }
}
impl std::error::Error for SaveError {}

impl GameState {
    pub fn save(&self, filename: &str) -> Result<(), SaveError> {
        serialize(SAVES_DIR, filename, SerializeKind::Binary, self)?;
        Ok(())
    }

    pub fn load(filename: &str) -> Result<Self, SaveError> {
        deserialize(SAVES_DIR, filename, SerializeKind::Binary)
    }
}

#[derive(Serialize, Deserialize)]
pub struct SaveVec<T> {
    pub data: Vec<T>,
}
impl<T> From<Vec<T>> for SaveVec<T> {
    fn from(value: Vec<T>) -> Self {
        SaveVec{data:value}
    }
}
impl<T> Into<Vec<T>> for SaveVec<T> {
    fn into(self) -> Vec<T> {
        self.data
    }
}

pub fn serialize<T>(dir: &str, filename: &str, serializer: SerializeKind, to_save: &T) -> Result<(), SaveError> 
where T: Serialize 
{
    fs::create_dir_all(dir)?;
    let path = PathBuf::from(dir).join(format!("{}.{}", filename, serializer.extension()));
    match serializer {
        SerializeKind::Binary => {
            let bytes = postcard::to_allocvec(to_save)?;
            fs::write(path, bytes)?;
        }
        SerializeKind::TOML => {
            let string = toml::to_string_pretty(to_save)?;
            fs::write(path, string)?;
        }
    }

    Ok(())
}

pub fn deserialize<T>(dir: &str, filename: &str, serializer: SerializeKind) -> Result<T, SaveError> 
where T: for<'de> Deserialize<'de>
{
    let path = PathBuf::from(dir).join(format!("{}.{}", filename, serializer.extension()));
    let saved = match serializer {
        SerializeKind::Binary => {
            let bytes = fs::read(path)?;
            let saved = postcard::from_bytes(&bytes)?;
            saved
        }
        SerializeKind::TOML => {
            let string = fs::read_to_string(path)?;
            let saved = toml::from_str(string.as_str())?;
            saved
        }
    };

    Ok(saved)
}

pub fn save_path(filename: &str, extension: &str) -> PathBuf {
    PathBuf::from(SAVES_DIR).join(format!("{}.{}", filename, extension))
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
    type Id: Eq + Hash + Ord;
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
        K: Eq + Hash + Ord,
    {
        let values: Vec<V> = Vec::deserialize(d)?;
        Ok(values.into_iter().map(|v| (v.id(), v)).collect())
    }
}