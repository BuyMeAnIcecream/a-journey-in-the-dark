//! A test room for trying the room features by hand. Start the server with `SANDBOX=1` and
//! every new game opens in one room with every kind of feature, a chest and a mimic, and each
//! dwarf arrives with gold and items to spend. The stairs lead on to the real depth 2.

use rand::seq::SliceRandom;

use super::GameState;
use crate::chest::Chest;
use crate::config::GameConfig;
use crate::dungeon::{Dungeon, Room};
use crate::feature::FeatureKind;

/// What each dwarf arrives with in the test room: plenty for many gambling pulls, and items
/// for the anvil to take.
const SANDBOX_GOLD: u32 = 500;
const SANDBOX_ITEMS: [&str; 3] = ["match_box", "loaded_die", "porcupine_vest"];

impl GameState {
    /// A game that starts in the test room instead of depth 1's map.
    pub fn sandbox(config: &GameConfig) -> Self {
        let mut game = Self::from_config(config);
        game.sandbox = true;
        game.build_sandbox_room();
        game
    }

    /// One walled room, no monsters. Along the top: a vending machine, a gambling machine, a
    /// shrine, an anvil and a second shrine (a shrine works once). Below: a chest on the left
    /// and a mimic in the middle. The stairs are in the bottom right corner.
    fn build_sandbox_room(&mut self) {
        let (width, height) = (30, 16);
        let room = Room { x: 2, y: 2, width: 26, height: 12 };
        let wall = self.tile_registry.get_wall_tiles().first().cloned()
            .unwrap_or_else(|| self.tile_registry.get_wall_dirt_top());
        let floors = self.tile_registry.get_walkable_tiles();
        let mut rng = rand::thread_rng();
        let tiles = (0..height)
            .map(|y| (0..width).map(|x| {
                let inside = (room.x..room.x + room.width).contains(&x) && (room.y..room.y + room.height).contains(&y);
                match floors.choose(&mut rng) {
                    Some(floor) if inside => {
                        let mut tile = floor.clone();
                        tile.randomize_sprite();
                        tile
                    }
                    _ => wall.clone(),
                }
            }).collect())
            .collect();
        self.dungeon = Dungeon { width, height, tiles, rooms: vec![room], blocked: Default::default() };
        self.map_version += 1;
        self.entities.clear();
        self.consumables.clear();
        self.chests.clear();
        self.features.clear();
        self.fires.clear();
        self.stairs_position = Some((26, 12));
        // Nothing grows when a friend joins
        self.solo_monsters = 0;
        self.solo_chests = 0;
        self.scaled_for_party = 1;

        use FeatureKind::*;
        for (kind, x) in [(Shop, 6), (Gamble, 10), (Shrine, 14), (Anvil, 18), (Shrine, 22)] {
            self.add_feature(kind, x, 5);
        }
        let chest = self.object_registry.random_of_type("chest").map(|o| o.id.clone());
        for (i, (x, mimic)) in [(8, false), (14, true)].into_iter().enumerate() {
            let Some(object_id) = chest.clone() else { break };
            self.chests.push(Chest { id: format!("sandbox_chest_{i}"), x, y: 10, object_id, is_open: false, mimic });
            self.dungeon.blocked.insert((x, 10));
        }
    }

    /// A dwarf joining the test room gets gold and items to try the features with.
    pub(super) fn equip_for_sandbox(&mut self, idx: usize) {
        self.entities[idx].gold = SANDBOX_GOLD;
        for item in SANDBOX_ITEMS {
            if self.object_registry.get_object(item).is_some() {
                crate::items::give(&mut self.entities[idx], item, 1);
            }
        }
    }
}
