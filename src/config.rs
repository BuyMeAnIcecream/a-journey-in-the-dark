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
    #[serde(default)]
    pub progression: Progression,
}

/// How dwarves level up. Killing a monster gives every living dwarf its `xp`
/// (see the monsters in game_config.toml); enough XP and a dwarf gains a level.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Progression {
    /// XP to go from level 1 to level 2
    pub xp_first_level: u32,
    /// Each level after that takes this many times the XP of the one before (rounded up)
    pub xp_growth: f32,
    /// What a level gives: more max health, more attack, and a heal of this share of max health
    pub health_per_level: u32,
    pub attack_per_level: i32,
    pub heal_percent: u32,
}

impl Default for Progression {
    fn default() -> Self {
        Self { xp_first_level: 5, xp_growth: 1.5, health_per_level: 10, attack_per_level: 1, heal_percent: 30 }
    }
}

impl Progression {
    /// XP needed to go from `level` to the next one: 5, 8, 12, 17, 26, ... with the defaults.
    pub fn xp_to_next(&self, level: u32) -> u32 {
        let growth = if self.xp_growth.is_finite() { self.xp_growth.max(1.0) } else { 1.0 };
        let need = self.xp_first_level as f64 * (growth as f64).powi(level.saturating_sub(1) as i32);
        need.ceil().clamp(1.0, u32::MAX as f64) as u32
    }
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
