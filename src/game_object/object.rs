use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SpriteCoord {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GameObject {
    pub id: String,
    pub name: String,
    pub object_type: String,  // "tile", "character", "consumable", "chest", "goal", etc.
    pub walkable: bool,
    pub health: Option<u32>,  // None for tiles, Some(value) for entities
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,  // Attack value for entities
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defense: Option<i32>,  // Defense value for entities
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_spread_percent: Option<u32>,  // Attack damage variance as percentage (e.g., 20 = ±20%)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crit_chance_percent: Option<u32>,  // Critical hit chance as percentage (e.g., 15 = 15% chance)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crit_damage_percent: Option<u32>,  // Critical hit damage multiplier as percentage (e.g., 150 = 150% damage = 1.5x)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monster: Option<bool>,  // Whether this character is a monster
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub healing_power: Option<u32>,  // Healing power for consumables
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,  // Actions per round for characters, 0 to 2 (1.0 when missing). See docs/design/speed.md
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gold_min: Option<u32>,  // Least gold a monster drops when killed, or in a pile of this gold found in an alcove (0 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gold_max: Option<u32>,  // Most gold a monster drops when killed, or in an alcove's pile (gold_min when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xp: Option<u32>,  // XP every living dwarf gets when this monster is killed (0 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub potion_drop_percent: Option<u32>,  // Chance this monster leaves a potion when killed (25 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_drop_percent: Option<u32>,  // Chance this monster leaves an item when killed (0 when missing)
    /// Items this monster always leaves when killed, whatever its `item_drop_percent` (the
    /// Warchief's reward; none when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_drops: Option<u32>,
    /// Too big to throw or shove: Toss won't grab it and Shoulder slam stuns it without moving
    /// it (trolls, the Warchief). See docs/design/skills.md. False when missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heavy: Option<bool>,
    /// A monster that throws: it hits a dwarf up to this many squares away along a clear straight
    /// line (diagonals too), and steps back from a dwarf who gets next to it (the goblin slinger)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ranged_reach: Option<u32>,
    /// A monster that charges (the Warchief): with a dwarf this many squares away or nearer, in a
    /// straight line across open floor, it marks a row of this many squares their way. Next round
    /// it runs down the row and hits the first dwarf still on it at `charge_power_percent` of a
    /// normal blow (100 when missing).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge_reach: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge_power_percent: Option<u32>,
    /// How likely a monster is to use its skill each time it could, in percent, so nobody can set
    /// their watch by it. A charge, a sweep, a howl, brambles and a cut are rolled for on each action
    /// with a dwarf to use them on; a chop on each round once its cooldown is over. Always when
    /// missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill_chance_percent: Option<u32>,
    /// A monster with a chop (the Orc butcher): when it's ready, its next blow on a dwarf also
    /// leaves them bleeding, `chop_bleed_stacks` stacks of `chop_bleed_damage` a round for
    /// `chop_bleed_rounds` rounds, and it can't chop again for at least this many of its rounds. Its
    /// cleaver glints while the chop is ready, so the dwarves see it coming.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chop_cooldown: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chop_bleed_stacks: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chop_bleed_damage: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chop_bleed_rounds: Option<u32>,
    /// A monster that throws but doesn't back away from a dwarf next to it: it hits them instead
    /// (the spiky flower)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stands_ground: Option<bool>,
    /// What it throws is this colour, as #RRGGBB (the flower's seeds). A grey stone when missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shot_color: Option<String>,
    /// A monster with a sweep (the corrupt tree): with a dwarf next to it, it marks their square
    /// and the one on each side, and next round hits every dwarf still standing on them at
    /// `sweep_power_percent` of a normal blow. Then it's this many of its own turns, the warning
    /// and the sweep among them, before the next warning.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sweep_cooldown: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sweep_power_percent: Option<u32>,
    /// A monster that rages (the werewolf): with a dwarf next to it, it howls, and next round hits
    /// them `rage_blows` times if they're still there. Counted like `sweep_cooldown`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rage_cooldown: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rage_blows: Option<u32>,
    /// A raging monster that leads a pack (the pack leader): its howl sends every other monster that
    /// can rage within this many squares into a rage of its own, and it howls as soon as a dwarf is
    /// next to it or to one of them.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub howl_reach: Option<u32>,
    /// A monster that grows brambles (the spiky flower): up to three squares of them between it
    /// and a dwarf within its `ranged_reach`, for `bramble_rounds` rounds or until a dwarf cuts
    /// them. Counted like `sweep_cooldown`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bramble_cooldown: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bramble_rounds: Option<u32>,
    /// A monster that charges with shears (the brass gardener): with a dwarf in a straight line from
    /// it, it marks a row of up to `cut_reach` squares their way, as far as the first solid thing.
    /// Next round it runs down the row, hitting everyone on it, monsters too, at
    /// `cut_power_percent` of a normal blow, and then it's jammed for a round. Counted like
    /// `sweep_cooldown`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_cooldown: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_reach: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_power_percent: Option<u32>,
    /// A monster that, having bitten, uses an action it has left to get out of reach (the hound)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bites_and_runs: Option<bool>,
    /// What a skill does, shown at the training dummy that teaches it: plain words, then a
    /// short joke, like an item's description
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<u32>,  // What a shop charges for this item, in gold. Shops only sell items that have one
    /// The light this thing carries, as #RRGGBB (a dwarf's torch, an orc's red-hot armour, a
    /// fire). Without one it gives no light and is seen only by the base light and others' lights.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_color: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_radius: Option<f32>,  // How far its light reaches, in squares (2.0 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_intensity: Option<f32>,  // How strong its light is at the centre, 1.0 is full (1.0 when missing)
    /// For a monument or a tree: how many squares above the middle of its front its light sits,
    /// so a tree's light comes from its glowing crown, not its roots (0.0 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_rise: Option<f32>,
    /// For scattered decor, the chance in percent that a square it can grow on gets one: for the
    /// `fungus_sprig`, a room floor square touching fungus (the server places them); for the
    /// `wall_glow`, a wall's face with fungus at its foot (the client picks them). None when missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scatter_percent: Option<u32>,
    /// For decor: the colour of the spores that drift up out of it, as #RRGGBB. None when missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spore_color: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,  // Squares across a monument (a statue, a pillar) stands, and its picture is; for a monster only its picture, as it always stands on one square (1 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,  // Rows of floor a monument stands on, all solid (1 when missing)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,  // Squares tall a monument's or a monster's picture is: what's above the squares it stands on rises over those behind (1 when missing)
    /// For decor whose picture is wider than what it stands on, squares across the picture: a
    /// tree's crown over its trunk, a plant that leans over the squares beside it. It stands in
    /// the middle of it. The width when missing.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture_width: Option<u32>,
    /// For decor that moves (floats, spins): its sprites are the frames of one loop, and each
    /// shows for this many milliseconds. When missing, they're looks and each square keeps one.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_ms: Option<u32>,
    /// For decor that lies on the floor with leaves hanging in the air over it: how they move
    /// ("circle" above the middle, "float" in a flat ring, "ripple" outward now and then), and
    /// how many there are. client/hanging_leaves.js draws them, from the location's `leaf`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf_motion: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf_count: Option<u32>,
    /// For a tree that has come up through the floor: the object id of the broken slabs and roots
    /// drawn round its foot, one of its looks at random. They're walked over like any floor.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breaks_ground: Option<String>,
    /// For a monument: whether the client draws a shadow at its foot. The plants and the
    /// garden's decor leave it out: theirs is painted into their picture, or they come up through
    /// broken paving. False when missing. (Chests, room features
    /// and characters always have one.)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub casts_shadow: Option<bool>,
    #[serde(default)]
    pub sprites: Vec<SpriteCoord>,  // Array of sprite coordinates for randomization (default state, or "before" for interactables)
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interactable: Option<crate::game_object::InteractableData>,  // For interactable objects (chests, doors, etc.) with before/after states
    /// For object_type "item": what it does and its numbers, from an [game_objects.item] table.
    /// See docs/design/items.md.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<crate::items::ItemStats>,
    // Legacy fields for backward compatibility
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprite_x: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprite_y: Option<u32>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sprite_sheet: Option<String>,  // Which sheet in assets/ to draw from (e.g., "dungeon.png", "orcs.png")
    /// A character's portrait in the side panels: a finer drawing of its sprites (32 art pixels a
    /// square), on this sheet in assets/ at the same squares as on `sprite_sheet`. Without one
    /// the portrait is the game's own sprite.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub menu_sprite_sheet: Option<String>,
    #[serde(default)]
    pub properties: std::collections::HashMap<String, String>,  // Additional custom properties
}

impl GameObject {
    pub fn get_sprites_vec(&self) -> Vec<SpriteCoord> {
        if !self.sprites.is_empty() {
            self.sprites.clone()
        } else if let (Some(x), Some(y)) = (self.sprite_x, self.sprite_y) {
            // Legacy support: convert old format
            vec![SpriteCoord { x, y }]
        } else {
            vec![]
        }
    }
}
