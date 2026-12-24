//! A test room for trying the room features by hand and for seeing every sprite in the game
//! in place. Start the server with `SANDBOX=1` (or `SANDBOX=garden`, to build it in that
//! location) and every new game opens in one hall with every
//! kind of feature and chest, every monster, consumable, item and piece of decor in the config,
//! a passage with a sealed alcove off each side of it, and each dwarf arrives with gold and
//! items to spend. The monsters stand still to be looked at.
//! The stairs lead on to the real depth 2.
//!
//! Everything shown comes from `game_config.toml`, in its order, so a new monster, item or
//! decor object shows up here without any change to this file.

use rand::seq::SliceRandom;

use super::GameState;
use crate::chest::Chest;
use crate::config::GameConfig;
use crate::consumable::Consumable;
use crate::dungeon::{Dungeon, Room};
use crate::entity::{Entity, EntityController};
use crate::entity::Skill;
use crate::feature::{FeatureKind, OfferItem};
use crate::game_object::GameObject;
use crate::tile::Tile;

/// What each dwarf arrives with in the test room: plenty for many gambling pulls, and items
/// for the anvil to take.
const SANDBOX_GOLD: u32 = 500;
const SANDBOX_ITEMS: [&str; 3] = ["match_box", "loaded_die", "porcupine_vest"];

/// The hall: walls round a room from (2, 2) to (37, 24), with rock east of it for the passage.
/// The dwarves start in its top left corner (the first floor square, see `Dungeon::start`),
/// clear of everything on show.
const WIDTH: usize = 76;
const HEIGHT: usize = 27;
const ROOM: Room = Room { x: 2, y: 2, width: 36, height: 23 };
/// Where each row of things on show starts; they run left to right with a square between them
const FIRST_X: usize = 4;
const LAST_X: usize = 36;
const FEATURE_ROW: usize = 4;
const MONSTER_ROW: usize = 8;
const CONSUMABLE_ROW: usize = 11;
/// Items take two rows if they need them
const ITEM_ROW: usize = 14;
const MONUMENT_ROW: usize = 19;
/// Walkable decor (the fungus, its sprigs, the bushes) lies in patches two squares wide along
/// the bottom wall, right of the monuments and the trees
const DECOR_ROW: usize = 24;
const DECOR_FIRST_X: usize = 22;
const DECOR_STEP: usize = 3;
const STAIRS: (usize, usize) = (35, 21);
/// A passage out of the hall's east wall along row 12, then up and down column 66, with a
/// sealed alcove off it on every side: from the square and toward the side given. Each holds
/// the next of what depth 1's alcoves can hold.
const PASSAGE_ROW: usize = 12;
const PASSAGE_X: usize = 66;
const ALCOVES: [((usize, usize), (i64, i64)); 4] = [
    ((45, PASSAGE_ROW), (0, -1)),
    ((55, PASSAGE_ROW), (0, 1)),
    ((PASSAGE_X, 5), (-1, 0)),
    ((PASSAGE_X, 20), (1, 0)),
];
/// One of each gold object at these amounts shows its coin, small stack and big stack
const GOLD_AMOUNTS: [u32; 3] = [1, 3, 5];
/// The monster that only ever appears out of a chest: it's on show as the mimic chest
const MIMIC_ID: &str = "mimic";

impl GameState {
    /// A game that starts in the test room instead of depth 1's map. The room is built in
    /// `place`, a location's id, or where depth 1 is when no location is called that.
    pub fn sandbox(config: &GameConfig, place: &str) -> Self {
        let mut game = Self::from_config(config);
        if config.locations.iter().any(|l| l.id == place) {
            if let Some(first) = game.levels.iter_mut().find(|l| l.level_number == 1) {
                first.location = place.to_string();
            }
        }
        game.sandbox = true;
        game.build_sandbox_room(&config.game_objects);
        game
    }

    /// The hall, then everything on show in rows down it: the features and chests, the
    /// monsters, the potions and gold, the items, and the monuments and trees with
    /// fungus and bushes by the bottom wall. `objects` is the config's list, which gives the order.
    fn build_sandbox_room(&mut self, objects: &[GameObject]) {
        self.dungeon = self.empty_hall();
        self.map_version += 1;
        self.monsters_on_show = true;
        self.entities.clear();
        self.consumables.clear();
        self.chests.clear();
        self.features.clear();
        self.fires.clear();
        self.stairs_position = Some(STAIRS);
        // Nothing grows when a friend joins
        self.solo_monsters = 0;
        self.solo_chests = 0;
        self.scaled_for_party = 1;

        self.show_features_and_chests();
        self.seal_passage_alcoves();
        let of_type = |t: &'static str| objects.iter().filter(move |o| o.object_type == t);

        let monsters = objects.iter().filter(|o| o.object_type == "character" && o.monster == Some(true) && o.id != MIMIC_ID);
        for (i, (o, (x, y))) in monsters.zip(row(MONSTER_ROW, 3)).enumerate() {
            let mut monster = Entity::from_object(o, format!("on_show_{i}"), x, y, EntityController::AI);
            monster.facing_right = false;
            self.entities.push(monster);
        }

        let gold = of_type("gold").flat_map(|o| GOLD_AMOUNTS.map(|amount| (o, amount)));
        let piles = of_type("consumable").map(|o| (o, 0)).chain(gold);
        for ((o, amount), (x, y)) in piles.zip(row(CONSUMABLE_ROW, 2)) {
            self.consumables.push(Consumable::gold(x, y, o.id.clone(), amount));
        }
        for (o, (x, y)) in of_type("item").zip(row(ITEM_ROW, 2)) {
            self.consumables.push(Consumable::new(x, y, o.id.clone()));
        }

        let decor: Vec<&GameObject> = of_type("decor").collect();
        let mut x = FIRST_X;
        for monument in decor.iter().filter(|o| !o.walkable && o.width.is_some()) {
            if self.dungeon.raise(monument, x, MONUMENT_ROW) {
                x += monument.width.unwrap_or(1) as usize + 2;
            }
        }
        for (i, patch) in decor.iter().filter(|o| o.walkable).enumerate() {
            let x = DECOR_FIRST_X + i * DECOR_STEP;
            for x in x..(x + DECOR_STEP - 1).min(LAST_X + 1) {
                self.dungeon.tiles[DECOR_ROW][x] = Tile::from(*patch);
            }
        }
    }

    /// Walls all round, floor inside, each floor square one of the floor tiles at random.
    fn empty_hall(&self) -> Dungeon {
        let (wall, floors) = self.tile_registry.location_tiles(&self.location());
        let mut rng = rand::thread_rng();
        let inside = |x: usize, y: usize| ROOM.contains(x, y)
            || (y == PASSAGE_ROW && (ROOM.x..=PASSAGE_X).contains(&x))
            || (x == PASSAGE_X && (ROOM.y..ROOM.y + ROOM.height).contains(&y));
        let tiles = (0..HEIGHT)
            .map(|y| (0..WIDTH).map(|x| match floors.choose(&mut rng) {
                Some(floor) if inside(x, y) => {
                    let mut tile = floor.clone();
                    tile.randomize_sprite();
                    tile
                }
                _ => wall.clone(),
            }).collect())
            .collect();
        Dungeon { width: WIDTH, height: HEIGHT, tiles, rooms: vec![ROOM], blocked: Default::default(), secrets: Vec::new() }
    }

    /// Along the top: a vending machine, a gambling machine, a shrine, an anvil, a second
    /// shrine (a shrine works once) and a training dummy for each skill, then a chest, a mimic,
    /// an open chest and a wardrum.
    fn show_features_and_chests(&mut self) {
        use FeatureKind::*;
        for (kind, x) in [(Shop, 5), (Gamble, 8), (Shrine, 11), (Anvil, 14), (Shrine, 17), (Wardrum, 36)] {
            self.add_feature(kind, x, FEATURE_ROW);
        }
        for (skill, x) in [(Skill::Toss, 20), (Skill::Slam, 23)] {
            let price = self.room_features.dummy_price;
            if self.object_registry.get_object(skill.id()).is_none() || self.add_feature(Dummy, x, FEATURE_ROW).is_none() {
                continue;
            }
            if let Some(dummy) = self.features.last_mut() {
                dummy.items = vec![OfferItem { object_id: skill.id().to_string(), price }];
            }
        }
        let Some(object_id) = self.object_registry.random_of_type("chest").map(|o| o.id.clone()) else { return };
        for (i, (x, mimic, is_open)) in [(27, false, false), (30, true, false), (33, false, true)].into_iter().enumerate() {
            self.chests.push(Chest { id: format!("sandbox_chest_{i}"), x, y: FEATURE_ROW, object_id: object_id.clone(), is_open, mimic });
            if !is_open {
                self.dungeon.blocked.insert((x, FEATURE_ROW));
            }
        }
    }

    /// The passage's alcoves, sealed behind their cracked walls
    fn seal_passage_alcoves(&mut self) {
        let contents = self.level_config(1).map(|l| l.alcove_contents.clone()).unwrap_or_default();
        for (i, (from, dir)) in ALCOVES.into_iter().enumerate() {
            if self.dungeon.seal_alcove(from, dir) {
                let room = self.dungeon.secrets.last_mut().expect("just sealed");
                room.contents = contents.get(i % contents.len().max(1)).cloned();
            }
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

/// The squares of a row of things on show starting at `y`, `step` apart, running on into the
/// row two below when one is full.
fn row(y: usize, step: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..).map(move |i| {
        let per_row = (LAST_X - FIRST_X) / step + 1;
        (FIRST_X + (i % per_row) * step, y + (i / per_row) * 2)
    })
}
