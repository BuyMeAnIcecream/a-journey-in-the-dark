use serde::{Deserialize, Serialize};

/// Chance that a new dungeon has a shop: 0 or 1 of them, on the first level only. Stairs don't
/// lead to a second level yet, so for now every dungeon is the first level.
pub const SHOP_CHANCE: f64 = 0.5;

/// How many items a shop offers to choose from.
pub const SHOP_SLOTS: usize = 3;

/// One thing on offer: an item (a GameObject with a price) and what it costs.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShopItem {
    pub object_id: String,
    pub price: u32,
}

/// A vending machine. It blocks its square until someone buys from it; after one purchase it
/// is spent, and the item drops onto its square to be picked up, the way a chest's does.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub x: usize,
    pub y: usize,
    pub object_id: String,  // The shop's GameObject (its sprite)
    pub items: Vec<ShopItem>,
    pub sold: bool,
}

impl Shop {
    /// True if (x, y) is right next to the shop (not diagonally): where you can use it from.
    pub fn is_next_to(&self, x: usize, y: usize) -> bool {
        self.x.abs_diff(x) + self.y.abs_diff(y) == 1
    }
}
