use serde::{Deserialize, Serialize};
use std::fs;
use crate::game_object::GameObject;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LevelConfig {
    pub level_number: u32,
    pub min_rooms: u32,
    pub max_rooms: u32,
    pub min_monsters_per_room: u32,
    pub max_monsters_per_room: u32,
    pub chest_count: u32,
    pub allowed_monsters: Vec<String>,  // IDs of monster characters that can spawn
    /// Shown on the card between levels ("The Deep Mines")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A monster ID to put in the room farthest from the start instead of the stairs. Killing it
    /// wins the game, so it belongs on the last level. Its health is multiplied by the party size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GameConfig {
    pub game_objects: Vec<GameObject>,
    #[serde(default)]
    pub levels: Vec<LevelConfig>,
}

impl GameConfig {
    pub fn load(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path)?;
        let config: GameConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self, path: &str) -> Result<(), Box<dyn std::error::Error>> {
        let content = toml::to_string(self)?;
        fs::write(path, content)?;
        Ok(())
    }

}
