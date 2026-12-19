//! Items a dwarf carries for the rest of the run, and the statuses and burning tiles they cause.
//! Copies of an item stack: see docs/design/items.md.
//!
//! An item is a game object with `object_type = "item"` and an `[game_objects.item]` table
//! (ItemStats) that names its effect and its numbers. This file knows how much a stack of an
//! effect adds up to and how to roll its chances; src/combat.rs decides when each effect fires.

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::entity::Entity;
use crate::game_object::{GameObject, GameObjectRegistry};

/// What an item does. Each one is wired up in src/combat.rs (or, for the smoking sleepers,
/// where players move in src/game_state.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Match box: `amount`% chance on hit to set the target burning
    IgniteOnHit,
    /// Count's tooth: a crit heals `amount`% of the damage it did
    CritHeal,
    /// Smoking sleepers: `amount`% chance the tile you step off burns for `rounds`
    FireTrail,
    /// Glass of milk: `amount`% chance a blow does nothing
    Block,
    /// Gunpowder pouch: `amount`% chance a kill deals `damage` to the 8 tiles around it
    ExplodeOnKill,
    /// Porcupine vest: a monster whose blow lands on you takes `amount` back
    Thorns,
    /// Loaded die: +`amount`% crit chance
    Crit,
    /// Canary in a cage: a killing blow leaves you at `heal_percent` instead, and breaks one
    /// copy. Each copy saves you once.
    CheatDeath,
    /// Morning star: +`amount`% damage against a target at 90% health or more
    Opener,
    /// Trophy belt: +`amount` max health per kill, up to `cap` per copy
    MaxHpOnKill,
    /// Serrated dagger: `amount`% chance on hit to add a stack of bleeding
    BleedOnHit,
    /// Prospector's pan: every kill knocks `amount` gold onto a tile next to the monster
    GoldOnKill,
    /// Ace of spades: every item chance is rolled `amount` more times, best result counts
    Luck,
    /// Rage snack: `amount`% chance to swing again right away
    ExtraSwing,
    /// Key in the thunder: `amount`% chance on hit to zap the nearest other monster in `range`
    ChainZap,
    /// Back to the wall: +`amount`% damage while 2 or more monsters are around you
    Surrounded,
    /// Snowflake: `amount`% chance a blow landing on you chills the monsters around you
    /// `slow_percent`% for `rounds`
    FrostOnHurt,
}

/// How copies of an item add up
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stacking {
    /// The first copy gives `amount`, each other copy `per_stack` more
    #[default]
    Linear,
    /// Each copy helps less than the one before, and no number of copies reaches 100%:
    /// 100 × (1 − 1 / (1 + amount% × copies)). Slow stacking for chances that would be
    /// too strong near 100%.
    Curve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
}

impl Rarity {
    /// How often chests and shops pick this rarity, out of 100
    pub fn weight(self) -> u32 {
        match self {
            Rarity::Common => 70,
            Rarity::Uncommon => 25,
            Rarity::Rare => 5,
        }
    }
}

/// An item's effect and numbers, from its `[game_objects.item]` table. What `amount` means
/// depends on the effect (see Effect); fields an effect doesn't use are left out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemStats {
    pub effect: Effect,
    #[serde(default)]
    pub rarity: Rarity,
    /// What the first copy gives
    pub amount: f32,
    /// What each copy after the first adds; `amount` when left out. Ignored by a curve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_stack: Option<f32>,
    #[serde(default, skip_serializing_if = "is_linear")]
    pub stacking: Stacking,
    /// Damage of a burn tick, a bleed stack's tick, a blast or a zap
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage: Option<u32>,
    /// Damage each copy after the first adds to `damage`; none when left out
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_per_stack: Option<u32>,
    /// How much slower a chill makes a monster, in percent. A snowflake without it chills
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slow_percent: Option<u32>,
    /// How many rounds a status or burning tile lasts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u32>,
    /// How long a burning tile's burn lasts on a monster (smoking sleepers)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burn_rounds: Option<u32>,
    /// How far a zap reaches, in tiles
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<u32>,
    /// The most a trophy belt adds per copy
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<u32>,
    /// Health the canary leaves you with, as a share of max health
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal_percent: Option<u32>,
    /// One line for the item bar's tooltip
    #[serde(default)]
    pub description: String,
    /// The tooltip once the item has broken (the canary); `description` when left out
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken_description: Option<String>,
    /// Taken out of the game for now: no chest, monster, machine or anvil hands it out, but
    /// its effect still works, so turning it back on is this one line in the config
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retired: bool,
}

fn is_linear(s: &Stacking) -> bool {
    *s == Stacking::Linear
}

/// The copies of one effect an entity carries, and the numbers they use.
#[derive(Clone, Copy, Debug)]
pub struct Held<'a> {
    pub copies: u32,
    pub stats: &'a ItemStats,
}

impl Held<'_> {
    /// What the whole stack adds up to: see Stacking
    pub fn total(&self) -> f32 {
        let copies = self.copies as f32;
        match self.stats.stacking {
            Stacking::Linear => {
                let per = self.stats.per_stack.unwrap_or(self.stats.amount);
                self.stats.amount + per * (copies - 1.0).max(0.0)
            }
            Stacking::Curve => 100.0 * (1.0 - 1.0 / (1.0 + self.stats.amount / 100.0 * copies)),
        }
    }

    /// The stack's total as a chance, at most 100%
    pub fn chance(&self) -> f32 {
        self.total().min(100.0)
    }

    /// The damage of one tick, blast or zap: `damage`, plus `damage_per_stack` for each copy
    /// after the first
    pub fn damage(&self) -> u32 {
        self.stats.damage.unwrap_or(1) + self.stats.damage_per_stack.unwrap_or(0) * self.copies.saturating_sub(1)
    }

    pub fn rounds(&self) -> u32 {
        self.stats.rounds.unwrap_or(3)
    }
}

/// The item stats of a game object, if it is an item
pub fn stats(object: &GameObject) -> Option<&ItemStats> {
    object.item.as_ref().filter(|_| object.object_type == "item")
}

/// Whether `object` is an item that can turn up in a run: not one taken out for now
pub fn in_play(object: &GameObject) -> bool {
    stats(object).is_some_and(|s| !s.retired)
}

/// Whether `object` is an item taken out of the game for now
pub fn retired(object: &GameObject) -> bool {
    stats(object).is_some_and(|s| s.retired)
}

/// The copies of `effect` that `entity` carries, from every item that has it (the first such
/// item's numbers count). None if it carries none.
pub fn held<'a>(entity: &Entity, registry: &'a GameObjectRegistry, effect: Effect) -> Option<Held<'a>> {
    let mut found: Option<Held<'a>> = None;
    for (object_id, &copies) in &entity.items {
        let Some(stats) = registry.get_object(object_id).and_then(stats) else { continue };
        if stats.effect != effect || copies == 0 {
            continue;
        }
        match found.as_mut() {
            Some(h) => h.copies += copies,
            None => found = Some(Held { copies, stats }),
        }
    }
    found
}

/// How many extra times `entity` rolls each item chance (the ace of spades)
pub fn luck(entity: &Entity, registry: &GameObjectRegistry) -> u32 {
    held(entity, registry, Effect::Luck).map_or(0, |h| h.total().max(0.0) as u32)
}

/// Roll a `percent` chance, `1 + luck` times; any success counts
pub fn roll(percent: f32, luck: u32) -> bool {
    if percent <= 0.0 {
        return false;
    }
    let mut rng = rand::thread_rng();
    (0..=luck).any(|_| rng.gen_range(0.0..100.0) < percent)
}

/// `entity` rolls the chance of its `effect` items, with its luck. False if it has none.
pub fn proc(entity: &Entity, registry: &GameObjectRegistry, effect: Effect) -> bool {
    held(entity, registry, effect).is_some_and(|h| roll(h.chance(), luck(entity, registry)))
}

/// Crit chance `entity` gets from its items: the loaded die's stack
pub fn bonus_crit(entity: &Entity, registry: &GameObjectRegistry) -> u32 {
    held(entity, registry, Effect::Crit).map_or(0.0, |h| h.total().max(0.0)).round() as u32
}

/// One copy of `entity`'s first item with `effect` breaks: it leaves its items for its broken
/// ones, which do nothing and are shown greyed out. False if it has none.
pub fn break_one(entity: &mut Entity, registry: &GameObjectRegistry, effect: Effect) -> bool {
    let found = entity.items.iter()
        .find(|(id, n)| **n > 0 && registry.get_object(id).and_then(stats).is_some_and(|s| s.effect == effect))
        .map(|(id, _)| id.clone());
    let Some(id) = found else { return false };
    if let Some(n) = entity.items.get_mut(&id) {
        *n -= 1;
        if *n == 0 {
            entity.items.remove(&id);
        }
    }
    *entity.broken_items.entry(id).or_insert(0) += 1;
    true
}

/// Pick an item for a chest or a shop: a rarity by its weight, then an item of that rarity.
/// Falls back to any item if none has the rarity rolled. None if the config has no items.
pub fn random_item(registry: &GameObjectRegistry) -> Option<&GameObject> {
    let items: Vec<&GameObject> = registry.get_all_objects().into_iter().filter(|o| in_play(o)).collect();
    pick_by_rarity(&items, |o| stats(o).map_or(Rarity::Common, |s| s.rarity))
}

/// Pick one of `objects`: a rarity by its weight, then one object of that rarity at random.
/// If nothing has the rarity rolled, any object.
pub fn pick_by_rarity<T: Copy>(objects: &[T], rarity: impl Fn(T) -> Rarity) -> Option<T> {
    use rand::seq::SliceRandom;
    let mut rng = rand::thread_rng();
    let roll = rng.gen_range(0..100);
    let rolled = if roll < Rarity::Rare.weight() {
        Rarity::Rare
    } else if roll < Rarity::Rare.weight() + Rarity::Uncommon.weight() {
        Rarity::Uncommon
    } else {
        Rarity::Common
    };
    let of_rarity: Vec<T> = objects.iter().copied().filter(|&o| rarity(o) == rolled).collect();
    of_rarity.choose(&mut rng).or_else(|| objects.choose(&mut rng)).copied()
}

/// Statuses on a character. Burning and bleeding tick at the end of the player phase.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Statuses {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burn: Option<Burn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bleed: Option<Bleed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chill: Option<Chill>,
    /// Knocked silly by a skill (a toss's landing, a slam into something solid): the next
    /// action it would take, it loses instead. See docs/design/skills.md.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stunned: bool,
}

/// Burning: `damage` a round for `rounds` more rounds. A new burn resets it; burns don't add up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Burn {
    pub damage: u32,
    pub rounds: u32,
    /// Whose item lit it: a kill from the burn is theirs
    pub source: Option<String>,
}

/// Bleeding: `damage_per_stack` × `stacks` a round for `rounds` more rounds. Each new stack
/// adds to the others and resets the timer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bleed {
    pub stacks: u32,
    pub damage_per_stack: u32,
    pub rounds: u32,
    pub source: Option<String>,
}

/// Chilled: `percent`% slower for `rounds` more rounds
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chill {
    pub percent: u32,
    pub rounds: u32,
}

/// The most a chill can slow anything
pub const MAX_CHILL_PERCENT: u32 = 80;

/// How many gunpowder blasts can follow each other off one kill
pub const MAX_BLAST_CHAIN: u32 = 3;

/// A tile on fire (from the smoking sleepers). A monster that steps onto it, or stands on it
/// at the end of a round, starts burning.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FireTile {
    pub x: usize,
    pub y: usize,
    /// Rounds it has left to burn
    pub rounds: u32,
    /// The burn it gives
    pub damage: u32,
    pub burn_rounds: u32,
    /// Whose sleepers lit it
    #[serde(skip_serializing)]
    pub source: Option<String>,
}

/// Add `copies` of item `object_id` to what `entity` carries
pub fn give(entity: &mut Entity, object_id: &str, copies: u32) {
    *entity.items.entry(object_id.to_string()).or_insert(0) += copies;
}

/// What an entity carries: item object id -> copies
pub type Inventory = BTreeMap<String, u32>;

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(effect: Effect, amount: f32, per_stack: Option<f32>) -> ItemStats {
        ItemStats {
            effect,
            rarity: Rarity::Common,
            amount,
            per_stack,
            stacking: Stacking::Linear,
            damage: None,
            damage_per_stack: None,
            slow_percent: None,
            rounds: None,
            burn_rounds: None,
            range: None,
            cap: None,
            heal_percent: None,
            description: String::new(),
            broken_description: None,
            retired: false,
        }
    }

    #[test]
    fn a_stack_adds_per_stack_for_every_copy_after_the_first() {
        let s = stats(Effect::IgniteOnHit, 20.0, Some(10.0));
        assert_eq!(Held { copies: 1, stats: &s }.total(), 20.0);
        assert_eq!(Held { copies: 3, stats: &s }.total(), 40.0);
        let same = stats(Effect::Thorns, 2.0, None);
        assert_eq!(Held { copies: 4, stats: &same }.total(), 8.0, "per_stack defaults to amount");
    }

    #[test]
    fn chances_stop_at_100() {
        let s = stats(Effect::IgniteOnHit, 10.0, None);
        assert_eq!(Held { copies: 15, stats: &s }.chance(), 100.0);
    }

    #[test]
    fn a_curve_helps_less_with_every_copy_and_never_reaches_100() {
        let s = ItemStats { stacking: Stacking::Curve, ..stats(Effect::Block, 5.0, Some(50.0)) };
        let at = |copies| Held { copies, stats: &s }.chance();
        assert!((at(1) - 4.76).abs() < 0.01, "{}", at(1));
        assert!((at(5) - 20.0).abs() < 0.01, "{}", at(5));
        assert!((at(10) - 33.33).abs() < 0.01, "{}", at(10));
        assert!(at(1000) < 100.0);
    }

    #[test]
    fn damage_per_stack_adds_to_the_damage_for_every_copy_after_the_first() {
        let s = ItemStats { damage: Some(2), damage_per_stack: Some(1), ..stats(Effect::BleedOnHit, 15.0, Some(0.0)) };
        assert_eq!(Held { copies: 1, stats: &s }.damage(), 2);
        assert_eq!(Held { copies: 4, stats: &s }.damage(), 5);
        assert_eq!(Held { copies: 4, stats: &s }.chance(), 15.0, "the chance stays put");
    }

    #[test]
    fn rolls_never_hit_at_0_and_always_at_100() {
        assert!((0..200).all(|_| !roll(0.0, 5)));
        assert!((0..200).all(|_| roll(100.0, 0)));
    }

    #[test]
    fn luck_makes_a_chance_come_up_more_often() {
        let hits = |luck| (0..4000).filter(|_| roll(25.0, luck)).count();
        // 25% alone, about 44% with one reroll
        let (plain, lucky) = (hits(0), hits(1));
        assert!((800..1200).contains(&plain), "{plain}");
        assert!((1550..1950).contains(&lucky), "{lucky}");
    }

    #[test]
    fn rarity_weights_add_up_to_100() {
        assert_eq!(Rarity::Common.weight() + Rarity::Uncommon.weight() + Rarity::Rare.weight(), 100);
    }

    #[test]
    fn picking_by_rarity_falls_back_when_a_rarity_is_missing() {
        let only_common = [1, 2, 3];
        for _ in 0..50 {
            assert!(pick_by_rarity(&only_common, |_| Rarity::Common).is_some());
        }
        assert_eq!(pick_by_rarity::<u8>(&[], |_| Rarity::Common), None);
    }
}
