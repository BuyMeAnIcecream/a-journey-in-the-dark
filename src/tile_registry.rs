use std::collections::HashMap;
use crate::config::Location;
use crate::game_object::GameObject;
use crate::tile::Tile;

pub struct TileRegistry {
    objects: HashMap<String, GameObject>,
}

impl TileRegistry {
    pub fn new() -> Self {
        Self {
            objects: HashMap::new(),
        }
    }

    pub fn load_from_config(config: &crate::config::GameConfig) -> Self {
        let mut registry = Self::new();
        for obj in &config.game_objects {
            if obj.object_type == "tile" {
                registry.objects.insert(obj.id.clone(), obj.clone());
            }
        }
        registry
    }

    pub fn get_tile(&self, id: &str) -> Option<Tile> {
        self.objects.get(id).map(Tile::from)
    }

    #[allow(dead_code)]
    pub fn get_object(&self, id: &str) -> Option<&GameObject> {
        self.objects.get(id)
    }
    
    /// What `location` is built from: its wall, and its floors (at least one). A piece the
    /// config has no tile for is a cell of the default sheet, dungeon.png: the wall the first,
    /// the floor the second.
    pub fn location_tiles(&self, location: &Location) -> (Tile, Vec<Tile>) {
        let wall = self.get_tile(&location.wall).unwrap_or_else(|| Tile::new(false, 0, 0));
        let mut floors: Vec<Tile> = location.floors.iter().filter_map(|id| self.get_tile(id)).collect();
        if floors.is_empty() {
            floors.push(Tile::new(true, 1, 0));
        }
        (wall, floors)
    }
}


