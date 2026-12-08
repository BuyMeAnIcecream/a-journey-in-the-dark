use std::collections::HashMap;
use crate::game_object::object::GameObject;

pub struct GameObjectRegistry {
    objects: HashMap<String, GameObject>,
}

impl GameObjectRegistry {
    pub fn new() -> Self {
        Self {
            objects: HashMap::new(),
        }
    }

    pub fn load_from_config(config: &crate::config::GameConfig) -> Self {
        let mut registry = Self::new();
        for obj in &config.game_objects {
            registry.objects.insert(obj.id.clone(), obj.clone());
        }
        registry
    }

    pub fn get_object(&self, id: &str) -> Option<&GameObject> {
        self.objects.get(id)
    }

    pub fn get_all_objects(&self) -> Vec<&GameObject> {
        self.objects.values().collect()
    }
    
    /// A random object of `object_type` ("consumable", "chest", "shop"), or None if the
    /// config has none.
    pub fn random_of_type(&self, object_type: &str) -> Option<&GameObject> {
        use rand::seq::SliceRandom;
        let matching: Vec<&GameObject> = self.objects.values().filter(|o| o.object_type == object_type).collect();
        matching.choose(&mut rand::thread_rng()).copied()
    }

    /// Every character with `monster = true`.
    pub fn get_monster_characters(&self) -> Vec<&GameObject> {
        self.objects
            .values()
            .filter(|obj| obj.object_type == "character" && obj.monster.unwrap_or(false))
            .collect()
    }
}
