use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Consumable {
    pub id: String,  // Unique consumable ID
    pub x: usize,
    pub y: usize,
    pub object_id: String,  // Reference to GameObject
}

impl Consumable {
    /// A new consumable with an id no other consumable has, wherever it dropped from
    pub fn new(x: usize, y: usize, object_id: String) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        Self {
            id: format!("consumable_{}", COUNTER.fetch_add(1, Ordering::Relaxed)),
            x,
            y,
            object_id,
        }
    }
}

