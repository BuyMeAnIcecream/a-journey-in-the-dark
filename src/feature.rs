use serde::{Deserialize, Serialize};

/// What a room feature does when you use it. Its GameObject's `object_type` says which.
/// See docs/design/rooms.md.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FeatureKind {
    /// The vending machine: buy one of its items, once, and it goes dark
    Shop,
    /// The gambling machine: pay to pull, maybe win an item. Its price doubles every pull
    Gamble,
    /// The shrine: give up some health for a random blessing. Used once
    Shrine,
    /// The anvil: pick one of its items, and it takes a random item of yours for it. Never runs out
    Anvil,
    /// The training dummy: pay gold to learn its skill, in place of the one you had. Teaches once
    Dummy,
    /// The wardrum: beat it and a group of the depth's monsters comes to fight, carrying what
    /// they always carry. Works once
    Wardrum,
}

impl FeatureKind {
    pub const ALL: [FeatureKind; 6] = [
        FeatureKind::Shop, FeatureKind::Gamble, FeatureKind::Shrine, FeatureKind::Anvil, FeatureKind::Dummy, FeatureKind::Wardrum,
    ];

    /// The `object_type` of this kind's GameObjects in game_config.toml
    pub fn object_type(self) -> &'static str {
        match self {
            FeatureKind::Shop => "shop",
            FeatureKind::Gamble => "gamble",
            FeatureKind::Shrine => "shrine",
            FeatureKind::Anvil => "anvil",
            FeatureKind::Dummy => "dummy",
            FeatureKind::Wardrum => "wardrum",
        }
    }

    /// Whether it offers something to choose from: items, or the dummy's skill
    pub fn has_offer(self) -> bool {
        matches!(self, FeatureKind::Shop | FeatureKind::Anvil | FeatureKind::Dummy)
    }
}

/// One thing on offer: an item or a skill (a GameObject) and what it costs (0 at the anvil,
/// which takes an item instead of gold).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct OfferItem {
    pub object_id: String,
    pub price: u32,
}

/// Something standing in a room that a dwarf uses by bumping into it: a vending machine, a
/// gambling machine, a shrine, an anvil, a training dummy or a wardrum. It blocks its square until it's
/// used up; a vending machine's item then drops onto it the way a chest's does.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Feature {
    pub id: String,
    pub x: usize,
    pub y: usize,
    pub object_id: String,  // Its GameObject (its sprite)
    pub kind: FeatureKind,
    /// What a vending machine or an anvil offers, or the skill a training dummy teaches; empty
    /// for the others
    pub items: Vec<OfferItem>,
    /// What using it costs: gold for a gambling machine's next pull, the share of your max
    /// health (in percent) a shrine takes out of your current health; 0 for the others, whose items have their own price
    pub price: u32,
    /// Items a gambling machine still has to pay out; 0 for the others
    pub prizes_left: u32,
    /// Used up: a vending machine that sold its item, a gambling machine that paid out all its
    /// prizes, a shrine that gave its blessing, a training dummy that taught its skill, a wardrum
    /// that was beaten. It's greyed out and can be walked over.
    pub spent: bool,
}

impl Feature {
    /// True if (x, y) is right next to it (not diagonally): where you can use it from.
    pub fn is_next_to(&self, x: usize, y: usize) -> bool {
        self.x.abs_diff(x) + self.y.abs_diff(y) == 1
    }
}
