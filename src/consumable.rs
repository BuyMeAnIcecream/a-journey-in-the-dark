use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Consumable {
    pub id: String,  // Unique consumable ID
    pub x: usize,
    pub y: usize,
    pub object_id: String,  // Reference to GameObject
    /// How much gold this pile is worth; 0 for anything that isn't gold.
    #[serde(default)]
    pub amount: u32,
}

impl Consumable {
    /// A new consumable with an id no other consumable has, wherever it dropped from
    pub fn new(x: usize, y: usize, object_id: String) -> Self {
        Self::with_amount(x, y, object_id, 0)
    }

    /// A pile of `amount` gold, drawn with the gold object `object_id`
    pub fn gold(x: usize, y: usize, object_id: String, amount: u32) -> Self {
        Self::with_amount(x, y, object_id, amount)
    }

    fn with_amount(x: usize, y: usize, object_id: String, amount: u32) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        Self {
            id: format!("consumable_{}", COUNTER.fetch_add(1, Ordering::Relaxed)),
            x,
            y,
            object_id,
            amount,
        }
    }

    /// Which of the gold object's sprites shows this pile: a coin, a small stack or a big stack.
    pub fn gold_sprite(amount: u32, sprite_count: usize) -> usize {
        let index = match amount {
            0 | 1 => 0,
            2 | 3 => 1,
            _ => 2,
        };
        index.min(sprite_count.saturating_sub(1))
    }
}

