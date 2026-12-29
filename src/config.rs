use serde::{Deserialize, Serialize};
use std::fs;
use crate::dungeon::Corridors;
use crate::feature::FeatureKind;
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
    /// The `id` of the location this depth is in: its walls, floor, what grows there and its
    /// light. Left out, the first location.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    /// Shown on the card between levels ("The Deep Mines")
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What a party that falls on this depth didn't get to see, a line each. The death screen
    /// shows one of them, so there's something to come back for. None if left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beyond: Vec<String>,
    /// A monster ID to put in the room farthest from the start instead of the stairs. Killing it
    /// wins the game on the last level; on any other, the stairs open where it falls and everyone
    /// is at full health on the next. Its health is multiplied by the party size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss: Option<String>,
    /// Corridors added once every room can be reached, so there's a way round
    #[serde(default = "default_extra_corridors")]
    pub extra_corridors: u32,
    /// Chance in percent that a corridor is two squares wide
    #[serde(default = "default_wide_corridor_percent")]
    pub wide_corridor_percent: u32,
    /// Pockets off the corridors with something in them (none if left out)
    #[serde(default)]
    pub alcoves: u32,
    /// What an alcove can hold, by object id, one picked at random for each: a monster
    /// (asleep), gold (a pile the size of the gold object's `gold_min`..`gold_max`), or
    /// anything else to pick up, like a potion
    #[serde(default)]
    pub alcove_contents: Vec<String>,
    /// Chance in percent that a room's floor square beside a wall grows the location's
    /// `fungus`. None if left out.
    #[serde(default)]
    pub fungus_percent: u32,
    /// Chance in percent that a big room gets a pair of the location's `pillars` either side of
    /// its middle. None if left out. In a location with `planting = "formal"` this, the giants',
    /// the trees' and the patterns' percents are shares of the rooms instead: what they leave of
    /// 100 is rooms with nothing in the middle, and an avenue's room draws again for its middle.
    #[serde(default)]
    pub pillar_percent: u32,
    /// Chance in percent that a room's floor square grows one of the location's `trees`, all of
    /// it near the walls, half in the open. Trees are solid and need floor all round. None if
    /// left out. In a formal location, the share of rooms that are an avenue: pairs of one kind
    /// of tree by the walls on either side.
    #[serde(default)]
    pub tree_percent: u32,
    /// Chance in percent that a room grows one of the location's `giants`, solid like a
    /// monument. None if left out.
    #[serde(default)]
    pub giant_percent: u32,
    /// Chance in percent that a bare room floor square grows one of the location's `bushes`,
    /// all of it near the walls, half in the open. Bushes are walked through. None if left out.
    /// In a formal location, the chance that a room has beds of them along its walls.
    #[serde(default)]
    pub bush_percent: u32,
    /// Chance in percent that a room has one of the location's `patterns` on its floor. None if
    /// left out.
    #[serde(default)]
    pub pattern_percent: u32,
    /// The object id of the monument this depth is remembered by, like the king's statue: one,
    /// in the middle of its biggest room with the space for it, every run. None if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landmark: Option<String>,
    /// How rich this depth is, in percent: every monster's gold and every pile in an alcove
    /// is this share of its object's `gold_min`..`gold_max`. Lets a depth with many monsters
    /// hold as much gold as one with few. 100 if left out.
    #[serde(default = "default_gold_percent")]
    pub gold_percent: u32,
    /// Share of this depth's chests that are mimics, in place of `[room_features]`'s
    /// `mimic_percent`. 0 lets a new party learn what a chest is before one bites back. The
    /// room features' share if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mimic_percent: Option<u32>,
    /// More monsters here for each dwarf after the first, instead of the party's own
    /// `extra_monsters_percent`: a depth whose rooms are full for one dwarf already needs fewer.
    /// Left out, the party's counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_monsters_percent: Option<u32>,
    /// More health for every monster here for each dwarf after the first, instead of the party's own
    /// `extra_health_percent`. Left out, the party's counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_health_percent: Option<u32>,
}

fn default_gold_percent() -> u32 {
    100
}

fn default_extra_corridors() -> u32 {
    Corridors::default().extra
}

fn default_wide_corridor_percent() -> u32 {
    Corridors::default().wide_percent
}

impl LevelConfig {
    pub fn corridors(&self) -> Corridors {
        Corridors { extra: self.extra_corridors, wide_percent: self.wide_corridor_percent }
    }
}

/// A place the dungeon passes through, like the halls of depths 1 to 3: what it's built from,
/// what grows in it and the light over it, so a later stretch of depths can look like somewhere
/// else entirely. Every piece is an object id from `game_objects`; a piece left out (or an id
/// nothing has) isn't there. How much of each grows is up to each depth (`fungus_percent`...).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Location {
    pub id: String,
    /// Solid rock (a tile that isn't walkable). A wall beside a room that isn't a face shows it
    /// from above.
    pub wall: String,
    /// The floor tiles, one picked at random for each square
    pub floors: Vec<String>,
    /// The wall pieces the client draws round the rooms: the front of a wall with a room south
    /// of it, the lit rims on each side that meets the floor, the shadow a face casts on the
    /// floor at its foot, and the cracked face and top of a wall with a sealed alcove behind it
    pub wall_face: String,
    pub wall_rim_north: String,
    pub wall_rim_west: String,
    pub wall_rim_east: String,
    pub wall_shadow: String,
    pub crack_face: String,
    pub crack_top: String,
    /// The ragged sides of a wall that doesn't end at its square's border, like a hedge, whose
    /// leaves stick out over the floor: each side of its top, then the two ends of its face.
    /// Each is drawn half on the wall and half on the square beside it (`client/hedges.js`).
    /// A place has these or the rims.
    pub edge_north: String,
    pub edge_south: String,
    pub edge_west: String,
    pub edge_east: String,
    pub face_edge_west: String,
    pub face_edge_east: String,
    /// How the place is planted. "formal" is a garden somebody laid out: each room gets one
    /// idea (a pair of `pillars`, one of the `giants`, one of the `patterns`, or an avenue of
    /// one of the `trees`) and the `bushes` stand in beds along its walls, so the depth's
    /// percents are shares of its rooms (see `LevelConfig`). Left out, it grows wild: every
    /// room and square rolls for everything.
    pub planting: String,
    /// How a cracked wall gives way: "crumble" is stone, punched to bits (what it does when
    /// left out); "snip" is a hollow bush, cut open in a burst of leaves
    pub crack_effect: String,
    /// Grows along the room walls, and the smaller growth scattered round it (as much as its
    /// own `scatter_percent`)
    pub fungus: String,
    pub fungus_sprig: String,
    /// Glow on the wall faces above the fungus (on the share of them its `scatter_percent` says)
    pub wall_glow: String,
    /// The pairs of pillars in big rooms, each one of these at random
    pub pillars: Vec<String>,
    /// What pushes up through the floor: a giant in a room, solid trees, walk-through bushes,
    /// each one of its list at random
    pub giants: Vec<String>,
    pub trees: Vec<String>,
    pub bushes: Vec<String>,
    /// What lies across several squares of a room's floor, walked over like any other, one of
    /// the list at random: roots along the slabs' joints, leaves hanging in a ring
    pub patterns: Vec<String>,
    /// The single leaves that hang over a pattern with a `leaf_motion`
    pub leaf: String,
    /// The way down, if it looks different here from the halls' stairs
    pub stairs: String,
    /// The light where no light falls, as a colour, #RRGGBB: how much red, green and blue is
    /// left of what's drawn. Darker is a darker place; bluer is a colder one.
    pub base_light: String,
    /// The colour of solid rock and of everything off the map
    pub void_color: String,
}

impl Location {
    /// The location called `id` among `locations`, or the first one when nothing is called
    /// that (a depth that names none). With no locations at all, a place with nothing in it.
    pub fn find(locations: &[Location], id: &str) -> Location {
        locations.iter().find(|l| l.id == id).or(locations.first()).cloned().unwrap_or_default()
    }

    /// Whether object `id` is one of the things that stand, lie or grow here
    pub fn grows(&self, id: &str) -> bool {
        [&self.fungus, &self.fungus_sprig, &self.wall_glow].into_iter()
            .chain([&self.pillars, &self.giants, &self.trees, &self.bushes, &self.patterns].into_iter().flatten())
            .any(|grown| grown == id)
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct GameConfig {
    pub game_objects: Vec<GameObject>,
    #[serde(default)]
    pub levels: Vec<LevelConfig>,
    /// The places the depths are in (see `LevelConfig::location`)
    #[serde(default)]
    pub locations: Vec<Location>,
    #[serde(default)]
    pub progression: Progression,
    #[serde(default)]
    pub party: PartyScaling,
    #[serde(default)]
    pub room_features: RoomFeatures,
    #[serde(default)]
    pub lighting: Lighting,
    #[serde(default)]
    pub skills: Skills,
}

/// The numbers behind the dwarves' skills, Toss and Shoulder slam. The rules are in
/// docs/design/skills.md. Cooldowns count fight rounds only, so they carry over from one fight
/// to the next.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Skills {
    /// How far a toss can throw, in squares (diagonals counting as one)
    pub toss_reach: u32,
    /// How hard the landing hits each monster around it, as a percent of a normal blow: the
    /// thrown dwarf's, or the thrower's when a monster is thrown
    pub toss_damage_percent: u32,
    /// Rounds before a dwarf can toss again
    pub toss_cooldown: u32,
    /// How far a slam charges, in squares, in a straight line
    pub slam_reach: u32,
    /// How hard a slam hits, as a percent of a normal blow
    pub slam_damage_percent: u32,
    /// Rounds before a dwarf can slam again
    pub slam_cooldown: u32,
}

impl Default for Skills {
    fn default() -> Self {
        Self {
            toss_reach: 4,
            toss_damage_percent: 100,
            toss_cooldown: 6,
            slam_reach: 4,
            slam_damage_percent: 120,
            slam_cooldown: 8,
        }
    }
}

/// How light looks everywhere: the way it falls off and the darker edges of the view. How dim
/// each place is, is its location's (`base_light`, `void_color`), and the lights themselves
/// are on the objects that carry them (`light_color` and friends). See docs/art/style-guide.md.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Lighting {
    /// Light falls off in this many visible steps, like pixel art, rather than smoothly
    pub light_steps: u32,
    /// How much darker the edges of the view are than its middle, from 0 (not at all) to 1
    /// (black), so the eye goes to the middle of the room
    pub edge_dark: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self { light_steps: 16, edge_dark: 0.15 }
    }
}

/// What stands in the rooms besides chests, and the numbers each feature uses.
/// See docs/design/rooms.md.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct RoomFeatures {
    /// Share of rooms with a feature in them: a vending machine, a gambling machine, a shrine,
    /// an anvil, a training dummy or a wardrum, picked at random. Chests are placed apart from this.
    pub percent: u32,
    /// How likely each kind is when a room gets a feature, against the others: a kind with
    /// weight 2 turns up twice as often as one with weight 1, and 0 leaves it out.
    pub shop_weight: u32,
    pub gamble_weight: u32,
    pub shrine_weight: u32,
    pub anvil_weight: u32,
    pub dummy_weight: u32,
    pub wardrum_weight: u32,
    /// How many monsters answer a wardrum for one dwarf. A bigger party gets more, by the
    /// same share as the rest of the depth (`extra_monsters_percent`).
    pub wardrum_monsters: usize,
    /// What learning a training dummy's skill costs, in gold
    pub dummy_price: u32,
    /// How many items a vending machine offers to choose from
    pub shop_items: usize,
    /// How many items an anvil offers to choose from
    pub anvil_items: usize,
    /// Share of chests that are mimics: a monster that wakes when you try to open it
    pub mimic_percent: u32,
    /// What a gambling machine's first pull costs. Every pull doubles it, whoever pulls.
    pub gamble_first_price: u32,
    /// Chance a pull wins an item (picked by rarity, like a chest's)
    pub gamble_win_percent: u32,
    /// How many items a gambling machine pays out before it's used up
    pub gamble_prizes: u32,
    /// Share of your max health a shrine takes, out of your current health (max health stays).
    /// It never takes your last point.
    pub shrine_sacrifice_percent: u32,
    /// The shrine's blessings; you get one of the three at random
    pub shrine_defense: i32,
    pub shrine_max_health: u32,
    /// Added to the dwarf's speed (1.0 = one action a round, at most 2)
    pub shrine_speed: f32,
}

impl RoomFeatures {
    /// How likely `kind` is when a room gets a feature, against the other kinds
    pub fn weight(&self, kind: FeatureKind) -> u32 {
        match kind {
            FeatureKind::Shop => self.shop_weight,
            FeatureKind::Gamble => self.gamble_weight,
            FeatureKind::Shrine => self.shrine_weight,
            FeatureKind::Anvil => self.anvil_weight,
            FeatureKind::Dummy => self.dummy_weight,
            FeatureKind::Wardrum => self.wardrum_weight,
        }
    }
}

impl Default for RoomFeatures {
    fn default() -> Self {
        Self {
            percent: 85,
            shop_weight: 2,
            gamble_weight: 2,
            shrine_weight: 1,
            anvil_weight: 1,
            dummy_weight: 1,
            wardrum_weight: 1,
            wardrum_monsters: 3,
            dummy_price: 20,
            mimic_percent: 20,
            shop_items: 3,
            anvil_items: 1,
            gamble_first_price: 5,
            gamble_win_percent: 30,
            gamble_prizes: 2,
            shrine_sacrifice_percent: 40,
            shrine_defense: 2,
            shrine_max_health: 15,
            shrine_speed: 0.1,
        }
    }
}

/// How a depth grows with the party, so two or more dwarves get a fight too. Each dwarf after
/// the first adds these shares. The boss is apart: its health is multiplied by the party size.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PartyScaling {
    /// More monsters on each depth, as a share of what one dwarf would meet
    pub extra_monsters_percent: u32,
    /// More health for every monster
    pub extra_health_percent: u32,
    /// More chests on each depth, so the loot isn't spread thinner
    pub extra_chests_percent: u32,
    /// More vending machines on each depth, in rooms that have no feature, so a bigger party's
    /// gold has a little more to buy
    pub extra_shops_percent: u32,
    /// Seconds a dwarf may hold up a fight before the others may go on without them
    pub skip_idle_after_secs: u64,
}

impl Default for PartyScaling {
    fn default() -> Self {
        Self { extra_monsters_percent: 60, extra_health_percent: 20, extra_chests_percent: 75, extra_shops_percent: 50, skip_idle_after_secs: 20 }
    }
}

impl PartyScaling {
    /// How many monsters a depth with `solo` for one dwarf has for `party` dwarves
    pub fn monsters(&self, solo: usize, party: u32) -> usize {
        grow(solo, self.extra_monsters_percent, party)
    }

    /// How many chests a depth with `solo` for one dwarf has for `party` dwarves
    pub fn chests(&self, solo: usize, party: u32) -> usize {
        grow(solo, self.extra_chests_percent, party)
    }

    /// How many vending machines a depth with `solo` for one dwarf has for `party` dwarves
    pub fn shops(&self, solo: usize, party: u32) -> usize {
        grow(solo, self.extra_shops_percent, party)
    }

    /// A monster's health for `party` dwarves, as a percent of its own
    pub fn health_percent(&self, party: u32) -> u32 {
        100 + self.extra_health_percent * party.saturating_sub(1)
    }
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
        Self { xp_first_level: 5, xp_growth: 1.5, health_per_level: 10, attack_per_level: 1, heal_percent: 25 }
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

/// `solo`, plus `percent`% of it for every dwarf after the first, rounded
fn grow(solo: usize, percent: u32, party: u32) -> usize {
    let extra = percent as usize * party.saturating_sub(1) as usize;
    (solo * (100 + extra) + 50) / 100
}

impl GameConfig {
    pub fn load(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path)?;
        let config: GameConfig = toml::from_str(&content)?;
        Ok(config)
    }

}
