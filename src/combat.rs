//! Blows, item damage, statuses and deaths. Dwarves and monsters fight through the same code,
//! so an item works whichever side carries it. See docs/design/items.md for the rules.
//!
//! Every way to die goes through `on_death`: a blow, a burn or bleed tick, a gunpowder blast,
//! a zap or a porcupine's quills. It drops the monster's loot, sets off the killer's on-kill
//! items and records the kill, which the game then counts (XP, the kill count, the boss).

use rand::Rng;

use crate::consumable::Consumable;
use crate::dungeon::Dungeon;
use crate::entity::{Entity, EntityController};
use crate::game_object::GameObjectRegistry;
use crate::items::{self, Bleed, Burn, Chill, Effect, FireTile, MAX_BLAST_CHAIN, MAX_CHILL_PERCENT};
use crate::message::GameMessage;

/// The chance a monster leaves a potion when it dies, when its object has no
/// `potion_drop_percent`.
pub const DEFAULT_POTION_DROP_PERCENT: u32 = 25;

/// A monster that died in a fight, for the game to count
#[derive(Clone, Debug, PartialEq)]
pub struct Kill {
    pub entity_id: String,
    pub object_id: String,
    /// The square it died on
    pub at: (usize, usize),
}

/// Everything a fight can touch, and what came of it: the messages for the clients, in the
/// order things happened, and the monsters that died.
pub struct Fight<'a> {
    pub entities: &'a mut [Entity],
    pub dungeon: &'a mut Dungeon,
    pub registry: &'a GameObjectRegistry,
    pub consumables: &'a mut Vec<Consumable>,
    pub fires: &'a mut Vec<FireTile>,
    pub messages: Vec<GameMessage>,
    pub kills: Vec<Kill>,
    /// The depth's `gold_percent`: how much of its usual gold a monster drops here
    pub gold_percent: u32,
}

impl<'a> Fight<'a> {
    pub fn new(
        entities: &'a mut [Entity],
        dungeon: &'a mut Dungeon,
        registry: &'a GameObjectRegistry,
        consumables: &'a mut Vec<Consumable>,
        fires: &'a mut Vec<FireTile>,
    ) -> Self {
        Self { entities, dungeon, registry, consumables, fires, messages: Vec::new(), kills: Vec::new(), gold_percent: 100 }
    }

    /// The messages and kills, once the fight is over
    pub fn finish(self) -> (Vec<GameMessage>, Vec<Kill>) {
        (self.messages, self.kills)
    }

    /// Wake the sleeping monster at `idx`, with a "!" over it and a line in the log
    pub fn wake(&mut self, idx: usize) {
        self.entities[idx].asleep = false;
        let name = self.name(idx);
        let mut message = GameMessage::effect("wake", format!("{name} wakes up!"), name, self.entities[idx].id.clone(), self.pos(idx));
        message.float_text = Some("!".into());
        self.messages.push(message);
    }

    fn name(&self, idx: usize) -> String {
        self.entities[idx].display_name(self.registry)
    }

    fn pos(&self, idx: usize) -> [usize; 2] {
        [self.entities[idx].x, self.entities[idx].y]
    }

    fn index_of(&self, id: &Option<String>) -> Option<usize> {
        let id = id.as_ref()?;
        self.entities.iter().position(|e| &e.id == id)
    }

    /// Living characters on the other side from `side`, within one tile (diagonals count) of (x, y)
    fn foes_around(&self, x: usize, y: usize, side: EntityController) -> Vec<usize> {
        self.entities.iter().enumerate()
            .filter(|(_, e)| e.is_alive() && e.controller != side)
            .filter(|(_, e)| (e.x, e.y) != (x, y) && e.x.abs_diff(x) <= 1 && e.y.abs_diff(y) <= 1)
            .map(|(i, _)| i)
            .collect()
    }

    fn effect(&mut self, effect: &str, text: String, idx: usize, amount: Option<u32>, float_text: Option<&str>) {
        let mut msg = GameMessage::effect(effect, text, self.name(idx), self.entities[idx].id.clone(), self.pos(idx));
        msg.damage = amount;
        msg.float_text = float_text.map(str::to_string);
        msg.target_died = (!self.entities[idx].is_alive()).then_some(true);
        self.messages.push(msg);
    }
}

/// What damage did to its target
struct Hurt {
    died: bool,
    /// A canary took the blow instead
    saved: bool,
}

/// `attacker` swings at `target`: one blow, and a second if a rage snack comes up
pub fn melee(f: &mut Fight, attacker: usize, target: usize) {
    if attacker >= f.entities.len() || target >= f.entities.len() || attacker == target {
        return;
    }
    let landed = blow(f, attacker, target, 100);
    if landed
        && f.entities[target].is_alive()
        && f.entities[attacker].is_alive()
        && items::proc(&f.entities[attacker], f.registry, Effect::ExtraSwing)
    {
        blow(f, attacker, target, 100);
    }
}

/// A skill's blow: one blow from `attacker` at `power_percent` of a normal one, with all its
/// items, but never a rage snack's second swing. Returns true if it landed.
pub fn skill_blow(f: &mut Fight, attacker: usize, target: usize, power_percent: u32) -> bool {
    if attacker >= f.entities.len() || target >= f.entities.len() || attacker == target || !f.entities[target].is_alive() {
        return false;
    }
    blow(f, attacker, target, power_percent)
}

/// Add `stacks` of bleeding to `t`, `damage_per_stack` a round each, and set it to last
/// `rounds` more rounds. Stacks add up; the newest bleed's damage and length win.
pub fn bleed(f: &mut Fight, t: usize, stacks: u32, damage_per_stack: u32, rounds: u32, source: Option<String>) {
    if !f.entities[t].is_alive() || stacks == 0 {
        return;
    }
    let bleed = f.entities[t].statuses.bleed.get_or_insert(Bleed { stacks: 0, damage_per_stack, rounds: 0, source: None });
    bleed.stacks += stacks;
    bleed.damage_per_stack = damage_per_stack;
    bleed.rounds = rounds;
    bleed.source = source;
    let stacks = bleed.stacks;
    let label = if stacks > 1 { format!("Bleed x{}", stacks) } else { "Bleed".to_string() };
    let text = if stacks > 1 {
        format!("{} is bleeding ({} stacks)", f.name(t), stacks)
    } else {
        format!("{} is bleeding", f.name(t))
    };
    f.effect("bleeding", text, t, None, Some(&label));
}

/// `attacker` brings its cleaver down on `target`: one blow, and if it lands, the bleed the
/// attacker's object gives its chop. Returns true if it landed (a glass of milk can spill it).
pub fn chop(f: &mut Fight, attacker: usize, target: usize, stacks: u32, damage_per_stack: u32, rounds: u32) -> bool {
    if !skill_blow(f, attacker, target, 100) {
        return false;
    }
    if f.entities[target].is_alive() {
        let text = format!("{}'s cleaver bites into {}. That'll need more than a plaster.", f.name(attacker), f.name(target));
        f.effect("chop", text, target, None, Some("Chop!"));
        bleed(f, target, stacks, damage_per_stack, rounds, Some(f.entities[attacker].id.clone()));
    }
    true
}

/// The corrupt tree at `idx` lifts its trunk over the squares it's about to hit
pub fn sweep_warning(f: &mut Fight, idx: usize) {
    let text = format!("{} heaves up its trunk. Mind the cracks.", f.name(idx));
    f.effect("sweep_warning", text, idx, None, Some("Creak!"));
}

/// Its trunk came down and nobody was there. Only for the log.
pub fn sweep_missed(f: &mut Fight, idx: usize) {
    let text = format!("{} flattens some perfectly good paving.", f.name(idx));
    f.effect("sweep_missed", text, idx, None, None);
}

/// The werewolf at `idx` works itself into a rage
pub fn howl(f: &mut Fight, idx: usize) {
    let text = format!("{} howls. Nobody has told it there's no moon down here.", f.name(idx));
    f.effect("howl", text, idx, None, Some("Awoo!"));
}

/// The pack leader at `idx` howls, and the wolves near it join in
pub fn howl_for_the_pack(f: &mut Fight, idx: usize) {
    let text = format!("{} howls, and the whole pack takes it personally.", f.name(idx));
    f.effect("howl", text, idx, None, Some("AWOO!"));
}

/// The brass gardener at `idx` opens its shears along the row it's about to cut
pub fn shears_open(f: &mut Fight, idx: usize) {
    let text = format!("{} opens its shears and measures you up. You're not regulation height.", f.name(idx));
    f.effect("shears_open", text, idx, None, Some("Snip..."));
}

/// Its charge is over and the shears are stuck in the paving
pub fn jam(f: &mut Fight, idx: usize) {
    let text = format!("{}'s shears are stuck in the paving. Now would be a good time.", f.name(idx));
    f.effect("jam", text, idx, None, Some("Jammed!"));
}

/// The brass gardener at `idx` takes the bramble at (x, y) along on its charge. It plays like a
/// dwarf hacking one down, with nobody on the receiving end.
pub fn trim_bramble(f: &mut Fight, idx: usize, (x, y): (usize, usize)) {
    f.dungeon.brambles.retain(|b| (b.x, b.y) != (x, y));
    let (name, id) = (f.name(idx), f.entities[idx].id.clone());
    let text = format!("{name} trims the brambles. It can't help itself.");
    let mut message = GameMessage::effect("hack", text, name.clone(), id.clone(), [x, y]);
    (message.attacker, message.attacker_id) = (Some(name), Some(id));
    (message.target, message.target_id) = (None, None);
    message.message_type = crate::message::MessageType::LevelEvent;  // news, not a blow
    f.messages.push(message);
}

/// The flower at `idx` put brambles in the way. Only for the log: they speak for themselves.
pub fn brambles_grew(f: &mut Fight, idx: usize) {
    let text = format!("{} puts up a fence. The thorny kind.", f.name(idx));
    f.effect("brambles", text, idx, None, None);
}

/// The Warchief at `idx` lines up along the row he's about to run down
pub fn charge_warning(f: &mut Fight, idx: usize) {
    let text = format!("{} lowers his head and picks a lane. Best not to be in it.", f.name(idx));
    f.effect("charge_warning", text, idx, None, Some("CHARGE!"));
}

/// His charge is over and he met nobody. Only for the log.
pub fn charge_missed(f: &mut Fight, idx: usize) {
    let text = format!("{} thunders past. Stopping was never part of the plan.", f.name(idx));
    f.effect("charge_missed", text, idx, None, None);
}

/// Knock `t` silly: it loses its next action (see `ai::process_ai_turns`), and forgets anything
/// it had warned of
pub fn stun(f: &mut Fight, t: usize) {
    if !f.entities[t].is_alive() {
        return;
    }
    f.entities[t].statuses.stunned = true;
    // Whatever it was about to do, it can't remember
    f.entities[t].warned = None;
    let text = format!("{} is stunned", f.name(t));
    f.effect("stun", text, t, None, Some("Stunned!"));
}

/// One blow, at `power_percent` of the attacker's attack, with everything the attacker's and
/// the target's items do about it. Returns true if it landed (a glass of milk didn't spill it).
fn blow(f: &mut Fight, a: usize, t: usize, power_percent: u32) -> bool {
    let reg = f.registry;
    let mut rng = rand::thread_rng();

    // Face the target
    let (ax, tx) = (f.entities[a].x, f.entities[t].x);
    if ax < tx {
        f.entities[a].facing_right = true;
    } else if ax > tx {
        f.entities[a].facing_right = false;
    }

    // Base damage: attack, plus or minus its spread
    let attacker = &f.entities[a];
    let target = &f.entities[t];
    let spread_range = (attacker.attack as f32 * attacker.attack_spread_percent as f32 / 100.0) as i32;
    let spread = if spread_range > 0 { rng.gen_range(-spread_range..=spread_range) } else { 0 };
    let mut base = (attacker.attack + spread) as f32;

    // Morning star (a target at 90% health or more) and back to the wall (2 or more around)
    let mut bonus = 0.0;
    if let Some(h) = items::held(attacker, reg, Effect::Opener) {
        if target.current_health * 10 >= target.max_health * 9 {
            bonus += h.total();
        }
    }
    if let Some(h) = items::held(attacker, reg, Effect::Surrounded) {
        if f.foes_around(attacker.x, attacker.y, attacker.controller).len() >= 2 {
            bonus += h.total();
        }
    }
    base *= (1.0 + bonus / 100.0) * power_percent as f32 / 100.0;

    // Crit: the attacker's own chance plus its items'
    let crit_chance = (attacker.crit_chance_percent + items::bonus_crit(attacker, reg)).min(100);
    let is_crit = crit_chance > 0 && rng.gen_range(0..100) < crit_chance;
    let hit = if is_crit { base * attacker.crit_damage_percent as f32 / 100.0 } else { base };
    let damage = ((hit as i32) - target.defense).max(1) as u32;

    let attacker_name = f.name(a);
    let target_name = f.name(t);
    let ids = (Some(f.entities[a].id.clone()), Some(f.entities[t].id.clone()), Some(f.pos(t)));

    // The target's glass of milk can spill the whole blow
    if let Some(h) = items::held(&f.entities[t], reg, Effect::Block) {
        if items::roll(h.chance(), items::luck(&f.entities[t], reg)) {
            let mut msg = GameMessage::combat(attacker_name.clone(), target_name.clone(), 0, f.entities[t].current_health, false);
            msg.text = format!("{}'s glass of milk spilled {}'s blow", target_name, attacker_name);
            msg.damage = None;
            (msg.attacker_id, msg.target_id, msg.target_pos) = ids;
            msg.effect = Some("spilled".into());
            msg.float_text = Some("Spilled!".into());
            f.messages.push(msg);
            return false;
        }
    }

    let hurt = hurt(f, t, damage);
    let health_after = f.entities[t].current_health;
    let mut msg = if is_crit {
        GameMessage::combat_crit(attacker_name, target_name, damage, health_after, hurt.died)
    } else {
        GameMessage::combat(attacker_name, target_name, damage, health_after, hurt.died)
    };
    (msg.attacker_id, msg.target_id, msg.target_pos) = ids;
    f.messages.push(msg);
    if hurt.saved {
        canary_message(f, t);
    }
    if hurt.died {
        on_death(f, Some(a), t, 0);
    }

    on_hit(f, a, t, damage, is_crit);
    answer(f, a, t);
    true
}

/// The attacker's items that go off when its blow lands
fn on_hit(f: &mut Fight, a: usize, t: usize, damage: u32, is_crit: bool) {
    let reg = f.registry;
    let source = Some(f.entities[a].id.clone());

    if f.entities[t].is_alive() {
        // Match box
        if let Some(h) = items::held(&f.entities[a], reg, Effect::IgniteOnHit) {
            if items::roll(h.chance(), items::luck(&f.entities[a], reg)) {
                ignite(f, t, h.damage(), h.rounds(), source.clone());
            }
        }
        // Serrated dagger
        if let Some(h) = items::held(&f.entities[a], reg, Effect::BleedOnHit) {
            if items::roll(h.chance(), items::luck(&f.entities[a], reg)) {
                bleed(f, t, 1, h.damage(), h.rounds(), source.clone());
            }
        }
    }

    // Key in the thunder: a zap jumps from the target to the nearest other monster in range
    if let Some(h) = items::held(&f.entities[a], reg, Effect::ChainZap) {
        if items::roll(h.chance(), items::luck(&f.entities[a], reg)) {
            let range = h.stats.range.unwrap_or(3) as usize;
            let [tx, ty] = f.pos(t);
            let side = f.entities[a].controller;
            let nearest = f.entities.iter().enumerate()
                .filter(|&(i, e)| i != t && e.is_alive() && e.controller != side)
                .map(|(i, e)| (i, e.x.abs_diff(tx).max(e.y.abs_diff(ty))))
                .filter(|&(_, d)| d <= range)
                .min_by_key(|&(_, d)| d)
                .map(|(i, _)| i);
            if let Some(z) = nearest {
                item_damage(f, Some(a), z, h.damage(), "zap", 0);
            }
        }
    }

    // Count's tooth: a crit heals the attacker a share of the damage it did
    if is_crit && f.entities[a].is_alive() {
        if let Some(h) = items::held(&f.entities[a], reg, Effect::CritHeal) {
            let amount = (damage as f32 * h.total() / 100.0).ceil() as u32;
            let before = f.entities[a].current_health;
            f.entities[a].heal(amount);
            let healed = f.entities[a].current_health - before;
            if healed > 0 {
                let text = format!("{}'s count's tooth drank {} health", f.name(a), healed);
                f.effect("heal", text, a, Some(healed), None);
            }
        }
    }
}

/// The target's items that answer a blow that landed on it
fn answer(f: &mut Fight, a: usize, t: usize) {
    let reg = f.registry;

    // Porcupine vest
    if let Some(h) = items::held(&f.entities[t], reg, Effect::Thorns) {
        if f.entities[a].is_alive() {
            item_damage(f, Some(t), a, h.total().max(0.0) as u32, "thorns", 0);
        }
    }

    // Snowflake: a chance to chill everything around the target
    if f.entities[t].is_alive() {
        if let Some((h, percent)) = items::held(&f.entities[t], reg, Effect::FrostOnHurt)
            .and_then(|h| Some((h, h.stats.slow_percent?.min(MAX_CHILL_PERCENT))))
            .filter(|(h, _)| items::roll(h.chance(), items::luck(&f.entities[t], reg)))
        {
            let rounds = h.rounds();
            let [x, y] = f.pos(t);
            let around = f.foes_around(x, y, f.entities[t].controller);
            if !around.is_empty() {
                for i in around {
                    let chill = &mut f.entities[i].statuses.chill;
                    let percent = chill.as_ref().map_or(percent, |c| c.percent.max(percent));
                    *chill = Some(Chill { percent, rounds });
                }
                let text = format!("{}'s snowflake chills the air", f.name(t));
                f.effect("frost", text, t, None, Some("Frost!"));
            }
        }
    }
}

/// Set `t` burning: `damage` a round for `rounds`. A new burn resets the timer; it doesn't add up.
pub fn ignite(f: &mut Fight, t: usize, damage: u32, rounds: u32, source: Option<String>) {
    let entity = &mut f.entities[t];
    if !entity.is_alive() {
        return;
    }
    let was_burning = entity.statuses.burn.is_some();
    let damage = entity.statuses.burn.as_ref().map_or(damage, |b| b.damage.max(damage));
    entity.statuses.burn = Some(Burn { damage, rounds, source });
    if !was_burning {
        let text = format!("{} catches fire", f.name(t));
        f.effect("ignite", text, t, None, Some("Burning!"));
    }
}

/// Damage from an item (a burn, a bleed, a blast, a zap, quills): it ignores defense and never
/// sets off on-hit items, but a kill from it is `source`'s, with their on-kill items.
/// `chain` counts the gunpowder blasts that led here.
pub fn item_damage(f: &mut Fight, source: Option<usize>, t: usize, amount: u32, kind: &str, chain: u32) {
    if amount == 0 || !f.entities[t].is_alive() {
        return;
    }
    let hurt = hurt(f, t, amount);
    let verb = match kind {
        "burn" => "burns",
        "bleed" => "bleeds",
        "blast" => "is caught in the blast",
        "zap" => "is zapped",
        "thorns" => "is pricked by quills",
        _ => "takes damage",
    };
    let text = if hurt.died {
        format!("{} {} and dies!", f.name(t), verb)
    } else {
        format!("{} {} for {}", f.name(t), verb, amount)
    };
    f.effect(kind, text, t, Some(amount), None);
    if hurt.saved {
        canary_message(f, t);
    }
    if hurt.died {
        on_death(f, source, t, chain);
    }
}

/// Take `amount` health from `t`. A blow that would kill a character with a canary leaves it
/// at the canary's share of max health instead, and the canary breaks.
fn hurt(f: &mut Fight, t: usize, amount: u32) -> Hurt {
    let reg = f.registry;
    let entity = &mut f.entities[t];
    if amount < entity.current_health {
        entity.current_health -= amount;
        return Hurt { died: false, saved: false };
    }
    if let Some(percent) = items::held(entity, reg, Effect::CheatDeath).map(|h| h.stats.heal_percent.unwrap_or(20)) {
        items::break_one(entity, reg, Effect::CheatDeath);
        entity.current_health = ((entity.max_health * percent).div_ceil(100)).max(1);
        return Hurt { died: false, saved: true };
    }
    entity.current_health = 0;
    Hurt { died: true, saved: false }
}

fn canary_message(f: &mut Fight, t: usize) {
    let text = format!("{}'s canary gave its life. {} lives!", f.name(t), f.name(t));
    f.effect("canary", text, t, None, Some("SAVED"));
}

/// `t` just died. A monster drops its loot and is recorded as a kill. Then the killer's on-kill
/// items go off: the trophy belt, the prospector's pan and the gunpowder pouch.
fn on_death(f: &mut Fight, killer: Option<usize>, t: usize, chain: u32) {
    let reg = f.registry;
    f.entities[t].statuses = Default::default();
    let [x, y] = f.pos(t);

    if f.entities[t].controller == EntityController::AI {
        let object_id = f.entities[t].object_id.clone();
        let chance = reg.get_object(&object_id)
            .and_then(|o| o.potion_drop_percent)
            .unwrap_or(DEFAULT_POTION_DROP_PERCENT);
        if rand::thread_rng().gen_range(0..100) < chance {
            if let Some(potion) = reg.random_of_type("consumable") {
                f.consumables.push(Consumable::new(x, y, potion.id.clone()));
            }
        }
        let item_chance = reg.get_object(&object_id).and_then(|o| o.item_drop_percent).unwrap_or(0);
        let lucky = rand::thread_rng().gen_range(0..100) < item_chance;
        let always = reg.get_object(&object_id).and_then(|o| o.item_drops).unwrap_or(0);
        for _ in 0..always + lucky as u32 {
            if let Some(item) = crate::items::random_item(reg) {
                f.consumables.push(Consumable::new(x, y, item.id.clone()));
            }
        }
        if let Some(pile) = drop_gold(reg, &object_id, x, y, f.gold_percent) {
            f.consumables.push(pile);
        }
        f.kills.push(Kill { entity_id: f.entities[t].id.clone(), object_id, at: (x, y) });
    }

    // A killer who has fallen since (a burn they lit outlived them) sets off nothing
    let Some(k) = killer else { return };
    if !f.entities[k].is_alive() {
        return;
    }

    // Trophy belt: max health for the kill, up to its cap
    if let Some(h) = items::held(&f.entities[k], reg, Effect::MaxHpOnKill) {
        let cap = h.stats.cap.unwrap_or(20) * h.copies;
        let killer = &mut f.entities[k];
        let add = (h.total().max(0.0) as u32).min(cap.saturating_sub(killer.trophy_health));
        killer.trophy_health += add;
        killer.max_health += add;
        killer.current_health += add;
    }

    // Prospector's pan: a nugget on a free tile next to the monster. A pan worth less than a
    // gold piece a kill drops one that often instead.
    if let Some(h) = items::held(&f.entities[k], reg, Effect::GoldOnKill) {
        let amount = round_at_random(h.total());
        let gold = reg.get_all_objects().into_iter().find(|o| o.object_type == "gold").map(|o| o.id.clone());
        if let (Some(gold), true) = (gold, amount > 0) {
            let (nx, ny) = free_tile_next_to(f, x, y);
            f.consumables.push(Consumable::gold(nx, ny, gold, amount));
        }
    }

    // Gunpowder pouch: the kill blows up, and a kill from the blast can too
    if chain < MAX_BLAST_CHAIN {
        if let Some(h) = items::held(&f.entities[k], reg, Effect::ExplodeOnKill) {
            if items::roll(h.chance(), items::luck(&f.entities[k], reg)) {
                let damage = h.damage();
                let side = f.entities[k].controller;
                let text = format!("{}'s gunpowder goes off!", f.name(k));
                let mut msg = GameMessage::effect("explosion", text, f.name(t), f.entities[t].id.clone(), [x, y]);
                msg.float_text = Some("BOOM".into());
                f.messages.push(msg);
                for i in f.foes_around(x, y, side) {
                    item_damage(f, Some(k), i, damage, "blast", chain + 1);
                }
            }
        }
    }
}

/// A floor tile next to (x, y) with no one on it and nothing lying on it, or (x, y) if none is
fn free_tile_next_to(f: &Fight, x: usize, y: usize) -> (usize, usize) {
    use rand::seq::SliceRandom;
    let mut spots: Vec<(usize, usize)> = Vec::new();
    for ny in y.saturating_sub(1)..=y + 1 {
        for nx in x.saturating_sub(1)..=x + 1 {
            let free = (nx, ny) != (x, y)
                && f.dungeon.is_walkable(nx, ny)
                && !f.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (nx, ny))
                && !f.consumables.iter().any(|c| (c.x, c.y) == (nx, ny));
            if free {
                spots.push((nx, ny));
            }
        }
    }
    spots.choose(&mut rand::thread_rng()).copied().unwrap_or((x, y))
}

/// Burning and bleeding tick once a round, at the end of the player phase
pub fn tick_statuses(f: &mut Fight) {
    for i in 0..f.entities.len() {
        if !f.entities[i].is_alive() {
            continue;
        }
        if let Some(burn) = f.entities[i].statuses.burn.clone() {
            let source = f.index_of(&burn.source);
            item_damage(f, source, i, burn.damage, "burn", 0);
            if let Some(b) = f.entities[i].statuses.burn.as_mut() {
                b.rounds = b.rounds.saturating_sub(1);
                if b.rounds == 0 {
                    f.entities[i].statuses.burn = None;
                }
            }
        }
        if !f.entities[i].is_alive() {
            continue;
        }
        if let Some(bleed) = f.entities[i].statuses.bleed.clone() {
            let source = f.index_of(&bleed.source);
            item_damage(f, source, i, bleed.damage_per_stack * bleed.stacks, "bleed", 0);
            if let Some(b) = f.entities[i].statuses.bleed.as_mut() {
                b.rounds = b.rounds.saturating_sub(1);
                if b.rounds == 0 {
                    f.entities[i].statuses.bleed = None;
                }
            }
        }
    }
}

/// A monster that steps onto a burning tile catches fire
pub fn stepped_onto(f: &mut Fight, i: usize) {
    if f.entities[i].controller != EntityController::AI {
        return;
    }
    let (x, y) = (f.entities[i].x, f.entities[i].y);
    if let Some(fire) = f.fires.iter().find(|fire| (fire.x, fire.y) == (x, y)).cloned() {
        ignite(f, i, fire.damage, fire.burn_rounds, fire.source);
    }
}

/// The end of a round, after the monsters: monsters standing in fire catch it, burning tiles
/// burn down, brambles wilt, and chills wear off a round.
pub fn end_round(f: &mut Fight) {
    for i in 0..f.entities.len() {
        if f.entities[i].is_alive() {
            stepped_onto(f, i);
        }
    }
    f.fires.iter_mut().for_each(|fire| fire.rounds = fire.rounds.saturating_sub(1));
    f.fires.retain(|fire| fire.rounds > 0);
    f.dungeon.brambles.iter_mut().for_each(|b| b.rounds = b.rounds.saturating_sub(1));
    f.dungeon.brambles.retain(|b| b.rounds > 0);
    for e in f.entities.iter_mut() {
        if let Some(c) = e.statuses.chill.as_mut() {
            c.rounds = c.rounds.saturating_sub(1);
            if c.rounds == 0 {
                e.statuses.chill = None;
            }
        }
    }
}

/// The gold a dead monster leaves behind (or a pile of gold holds): a random amount within its
/// object's gold_min..=gold_max, times the depth's `percent`, as a pile on the tile where it
/// fell. None if it carries no gold or there is no gold object.
pub fn drop_gold(
    object_registry: &GameObjectRegistry,
    monster_object_id: &str,
    x: usize,
    y: usize,
    percent: u32,
) -> Option<Consumable> {
    let monster = object_registry.get_object(monster_object_id)?;
    let min = monster.gold_min.unwrap_or(0);
    let max = monster.gold_max.unwrap_or(min).max(min);
    let rolled = rand::thread_rng().gen_range(min..=max);
    let amount = round_at_random(rolled as f32 * percent as f32 / 100.0);
    if amount == 0 {
        return None;
    }
    let gold = object_registry.random_of_type("gold")?;
    Some(Consumable::gold(x, y, gold.id.clone(), amount))
}

/// `x` as a whole number, rounded up as often as its fraction says (2.3 is 3 three times in
/// ten), so on average it comes to `x`
pub fn round_at_random(x: f32) -> u32 {
    let x = x.max(0.0);
    let whole = x.floor();
    whole as u32 + u32::from(rand::thread_rng().gen_range(0.0..1.0) < x - whole)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::GameConfig;
    use crate::game_object::GameObject;
    use crate::items::{ItemStats, Rarity};
    use crate::tile::Tile;

    /// An open room `w` by `h`, walls all round
    fn room(w: usize, h: usize) -> Dungeon {
        let tiles = (0..h)
            .map(|y| (0..w).map(|x| Tile::new(x > 0 && y > 0 && x < w - 1 && y < h - 1, 0, 0)).collect())
            .collect();
        Dungeon { width: w, height: h, tiles, rooms: Vec::new(), blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() }
    }

    /// An item object with `effect` and `amount`, and any other numbers set by `more`
    fn item(id: &str, effect: Effect, amount: f32, more: impl FnOnce(&mut ItemStats)) -> GameObject {
        let mut o = GameObject { id: id.into(), name: id.into(), object_type: "item".into(), ..Default::default() };
        let mut stats = ItemStats {
            effect,
            rarity: Rarity::Common,
            amount,
            per_stack: None,
            stacking: Default::default(),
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
        };
        more(&mut stats);
        o.item = Some(stats);
        o
    }

    fn registry(objects: Vec<GameObject>) -> GameObjectRegistry {
        let mut objects = objects;
        objects.push(GameObject { id: "gold".into(), name: "Gold".into(), object_type: "gold".into(), walkable: true, ..Default::default() });
        GameObjectRegistry::load_from_config(&GameConfig { game_objects: objects, levels: Vec::new(), locations: Vec::new(), progression: Default::default(), party: Default::default(), room_features: Default::default(), lighting: Default::default(), skills: Default::default() })
    }

    /// A dwarf: attack 10, no spread, no crits, 100 health, no defense
    fn dwarf(x: usize, y: usize) -> Entity {
        let mut e = Entity::new("dwarf".into(), x, y, "player".into(), 100, EntityController::Player);
        e.attack = 10;
        e.crit_damage_percent = 200;
        e

    }

    /// A monster with `health`, attack 5, no defense
    fn orc(id: &str, x: usize, y: usize, health: u32) -> Entity {
        let mut e = Entity::new(id.into(), x, y, "orc".into(), health, EntityController::AI);
        e.attack = 5;
        e.crit_damage_percent = 200;
        e

    }

    struct World {
        entities: Vec<Entity>,
        dungeon: Dungeon,
        registry: GameObjectRegistry,
        consumables: Vec<Consumable>,
        fires: Vec<FireTile>,
    }

    impl World {
        fn new(objects: Vec<GameObject>, entities: Vec<Entity>) -> Self {
            Self { entities, dungeon: room(9, 9), registry: registry(objects), consumables: Vec::new(), fires: Vec::new() }
        }

        /// Run `act` in a fight; returns its messages and kills
        fn fight(&mut self, act: impl FnOnce(&mut Fight)) -> (Vec<GameMessage>, Vec<Kill>) {
            let mut f = Fight::new(&mut self.entities, &mut self.dungeon, &self.registry, &mut self.consumables, &mut self.fires);
            act(&mut f);
            f.finish()
        }

        fn get(&self, id: &str) -> &Entity {
            self.entities.iter().find(|e| e.id == id).unwrap()
        }

        fn give(&mut self, id: &str, item: &str, copies: u32) {
            let e = self.entities.iter_mut().find(|e| e.id == id).unwrap();
            items::give(e, item, copies);
        }
    }

    fn effects<'m>(messages: &'m [GameMessage], kind: &str) -> Vec<&'m GameMessage> {
        messages.iter().filter(|m| m.effect.as_deref() == Some(kind)).collect()
    }

    #[test]
    fn a_plain_blow_does_attack_minus_defense() {
        let mut w = World::new(vec![], vec![dwarf(2, 2), orc("o", 3, 2, 50)]);
        w.entities[1].defense = 4;
        let (messages, _) = w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 44);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].target_id.as_deref(), Some("o"));
    }

    #[test]
    fn a_match_box_sets_a_monster_burning_and_the_burn_ignores_defense() {
        let mut w = World::new(vec![item("match", Effect::IgniteOnHit, 100.0, |s| { s.damage = Some(3); s.rounds = Some(3); })], vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.entities[1].defense = 9;
        w.give("dwarf", "match", 1);
        let (messages, _) = w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 99, "the blow itself: 10 - 9 defense");
        assert_eq!(effects(&messages, "ignite").len(), 1);

        for _ in 0..3 {
            w.fight(tick_statuses);
        }
        assert_eq!(w.get("o").current_health, 90, "3 a round for 3 rounds, through 9 defense");
        assert!(w.get("o").statuses.burn.is_none(), "burnt out");
        w.fight(tick_statuses);
        assert_eq!(w.get("o").current_health, 90);
    }

    #[test]
    fn a_kill_from_a_burn_belongs_to_whoever_lit_it() {
        let objects = vec![
            item("match", Effect::IgniteOnHit, 100.0, |s| { s.damage = Some(5); s.rounds = Some(3); }),
            item("belt", Effect::MaxHpOnKill, 1.0, |s| s.cap = Some(20)),
        ];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 15)]);
        w.give("dwarf", "match", 1);
        w.give("dwarf", "belt", 1);
        w.fight(|f| melee(f, 0, 1));  // 15 -> 5
        let (_, kills) = w.fight(tick_statuses);
        assert_eq!(kills, vec![Kill { entity_id: "o".into(), object_id: "orc".into(), at: (3, 2) }]);
        assert_eq!(w.get("dwarf").max_health, 101, "the trophy belt counts a burn kill");
    }

    #[test]
    fn a_burn_that_outlives_the_dwarf_who_lit_it_sets_off_none_of_their_items() {
        let objects = vec![
            item("match", Effect::IgniteOnHit, 100.0, |s| { s.damage = Some(5); s.rounds = Some(3); }),
            item("belt", Effect::MaxHpOnKill, 1.0, |s| s.cap = Some(20)),
            item("powder", Effect::ExplodeOnKill, 100.0, |s| s.damage = Some(8)),
        ];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 15), orc("p", 4, 2, 30)]);
        w.give("dwarf", "match", 1);
        w.give("dwarf", "belt", 1);
        w.give("dwarf", "powder", 1);
        w.fight(|f| melee(f, 0, 1));  // 15 -> 5, burning
        w.entities[0].current_health = 0;  // the dwarf falls
        let (messages, kills) = w.fight(tick_statuses);
        assert_eq!(kills.len(), 1, "the kill still counts for the party");
        assert_eq!(w.get("dwarf").max_health, 100, "no trophy for the fallen");
        assert!(effects(&messages, "explosion").is_empty());
        assert_eq!(w.get("p").current_health, 30);
    }

    #[test]
    fn bleed_stacks_add_up() {
        let objects = vec![item("dagger", Effect::BleedOnHit, 100.0, |s| { s.damage = Some(2); s.rounds = Some(3); })];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "dagger", 1);
        w.fight(|f| melee(f, 0, 1));
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").statuses.bleed.as_ref().unwrap().stacks, 2);
        assert_eq!(w.get("o").current_health, 80);
        w.fight(tick_statuses);
        assert_eq!(w.get("o").current_health, 76, "2 stacks of 2");
    }

    #[test]
    fn milk_can_spill_a_blow_and_then_nothing_else_happens() {
        // Nearly certain: 1000 copies and five rerolls
        let objects = vec![
            item("milk", Effect::Block, 10.0, |_| {}),
            item("ace", Effect::Luck, 1.0, |_| {}),
            item("vest", Effect::Thorns, 5.0, |_| {}),
        ];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "milk", 1000);
        w.give("dwarf", "ace", 5);
        w.give("dwarf", "vest", 1);
        let (messages, _) = w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("dwarf").current_health, 100);
        assert_eq!(w.get("o").current_health, 100, "a spilled blow sets off no quills");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].float_text.as_deref(), Some("Spilled!"));
        assert_eq!(messages[0].attacker_id.as_deref(), Some("o"), "still plays as a blow");
    }

    #[test]
    fn a_canary_saves_you_once_and_then_it_is_broken() {
        let objects = vec![item("canary", Effect::CheatDeath, 1.0, |s| s.heal_percent = Some(20))];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.entities[1].attack = 500;
        w.give("dwarf", "canary", 2);
        let (messages, _) = w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("dwarf").current_health, 20);
        assert_eq!(effects(&messages, "canary").len(), 1);
        assert_eq!(w.get("dwarf").items.get("canary"), Some(&1));
        assert_eq!(w.get("dwarf").broken_items.get("canary"), Some(&1));
        w.fight(|f| melee(f, 1, 0));
        assert!(w.get("dwarf").is_alive(), "the second copy saves you too");
        assert_eq!(w.get("dwarf").items.get("canary"), None);
        assert_eq!(w.get("dwarf").broken_items.get("canary"), Some(&2));
        w.fight(|f| melee(f, 1, 0));
        assert!(!w.get("dwarf").is_alive(), "no copies left");
    }

    #[test]
    fn quills_hurt_the_attacker_and_can_kill_it_for_the_wearer() {
        let objects = vec![
            item("vest", Effect::Thorns, 2.0, |_| {}),
            item("belt", Effect::MaxHpOnKill, 1.0, |s| s.cap = Some(20)),
        ];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 5)]);
        w.give("dwarf", "vest", 2);
        w.give("dwarf", "belt", 1);
        w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("o").current_health, 1, "2 a copy");
        let (_, kills) = w.fight(|f| melee(f, 1, 0));
        assert_eq!(kills.len(), 1);
        assert_eq!(w.get("dwarf").max_health, 101);
    }

    #[test]
    fn gunpowder_hits_everything_around_and_can_chain() {
        let objects = vec![item("powder", Effect::ExplodeOnKill, 100.0, |s| s.damage = Some(8))];
        // The dwarf kills a, whose blast kills b, whose blast reaches c (out of a's reach)
        let mut w = World::new(objects, vec![dwarf(1, 4), orc("a", 2, 4, 5), orc("b", 3, 4, 8), orc("c", 4, 4, 30), orc("far", 7, 7, 30)]);
        w.give("dwarf", "powder", 1);
        let (messages, kills) = w.fight(|f| melee(f, 0, 1));
        assert_eq!(kills.len(), 2, "{kills:?}");
        assert_eq!(w.get("c").current_health, 22);
        assert_eq!(w.get("far").current_health, 30);
        assert_eq!(w.get("dwarf").current_health, 100, "blasts never hurt dwarves");
        assert_eq!(effects(&messages, "explosion").len(), 2);
    }

    #[test]
    fn blasts_stop_chaining_after_three() {
        let objects = vec![item("powder", Effect::ExplodeOnKill, 100.0, |s| s.damage = Some(8))];
        let mut entities = vec![dwarf(1, 4)];
        for x in 2..8 {
            entities.push(orc(&format!("o{x}"), x, 4, 1));
        }
        let mut w = World::new(objects, entities);
        w.give("dwarf", "powder", 1);
        let (_, kills) = w.fight(|f| melee(f, 0, 1));
        // The blow kills o2; blasts 1, 2 and 3 kill o3, o4 and o5; nothing reaches o6
        assert_eq!(kills.len(), 4, "{kills:?}");
        assert!(w.get("o6").is_alive());
    }

    #[test]
    fn a_rage_snack_swings_twice() {
        let objects = vec![item("snack", Effect::ExtraSwing, 100.0, |_| {})];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "snack", 1);
        let (messages, _) = w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 80);
        assert_eq!(messages.iter().filter(|m| m.attacker_id.as_deref() == Some("dwarf")).count(), 2, "and no more");
    }

    #[test]
    fn a_morning_star_hits_harder_while_the_target_is_near_full_health() {
        let objects = vec![item("star", Effect::Opener, 50.0, |_| {})];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "star", 1);
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 85, "15 on the opening blow");
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 75, "10 once it's hurt");
    }

    #[test]
    fn back_to_the_wall_needs_two_around_you() {
        let objects = vec![item("wall", Effect::Surrounded, 30.0, |_| {})];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100), orc("p", 1, 1, 100)]);
        w.give("dwarf", "wall", 1);
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 87);
        w.entities[2].x = 7;
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 77);
    }

    #[test]
    fn a_key_in_the_thunder_zaps_the_nearest_other_monster_in_range() {
        let objects = vec![item("key", Effect::ChainZap, 100.0, |s| { s.damage = Some(6); s.range = Some(3); })];
        let mut w = World::new(objects, vec![dwarf(1, 1), orc("o", 2, 1, 100), orc("near", 4, 2, 100), orc("nearer", 3, 2, 100), orc("far", 7, 7, 100)]);
        w.give("dwarf", "key", 1);
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("nearer").current_health, 94);
        assert_eq!(w.get("near").current_health, 100);
        assert_eq!(w.get("far").current_health, 100);
    }

    #[test]
    fn crits_from_items_and_the_count_s_tooth_heals() {
        let objects = vec![
            item("die", Effect::Crit, 100.0, |_| {}),
            item("tooth", Effect::CritHeal, 50.0, |_| {}),
        ];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.entities[0].current_health = 50;
        w.give("dwarf", "die", 1);
        w.give("dwarf", "tooth", 1);
        assert_eq!(items::bonus_crit(w.get("dwarf"), &w.registry), 100, "the tooth adds no crit chance");
        w.fight(|f| melee(f, 0, 1));
        assert_eq!(w.get("o").current_health, 80, "a 20 crit");
        assert_eq!(w.get("dwarf").current_health, 60, "half of it back");
    }

    #[test]
    fn a_snowflake_chills_the_monsters_around_you() {
        let objects = vec![item("flake", Effect::FrostOnHurt, 100.0, |s| { s.rounds = Some(2); s.slow_percent = Some(30); })];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100), orc("p", 2, 3, 100), orc("far", 6, 6, 100)]);
        w.give("dwarf", "flake", 1);
        w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("o").effective_speed(), 70);
        assert_eq!(w.get("p").effective_speed(), 70);
        assert_eq!(w.get("far").effective_speed(), 100);
        w.fight(end_round);
        w.fight(end_round);
        assert_eq!(w.get("o").effective_speed(), 100, "worn off");
    }

    #[test]
    fn chills_never_slow_past_the_cap() {
        let objects = vec![item("flake", Effect::FrostOnHurt, 100.0, |s| s.slow_percent = Some(95))];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "flake", 1);
        w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("o").effective_speed(), 20);
    }

    #[test]
    fn a_snowflake_without_a_slow_chills_nothing() {
        let objects = vec![item("flake", Effect::FrostOnHurt, 100.0, |_| {})];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "flake", 1);
        w.fight(|f| melee(f, 1, 0));
        assert!(w.get("o").statuses.chill.is_none());
    }

    #[test]
    fn more_snowflakes_chill_more_often_but_no_harder() {
        let objects = vec![item("flake", Effect::FrostOnHurt, 50.0, |s| { s.per_stack = Some(50.0); s.slow_percent = Some(25); })];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 100)]);
        w.give("dwarf", "flake", 3);
        w.fight(|f| melee(f, 1, 0));
        assert_eq!(w.get("o").effective_speed(), 75);
    }

    #[test]
    fn a_pan_worth_a_quarter_of_a_gold_piece_drops_a_one_gold_nugget_every_fourth_kill() {
        let objects = vec![item("pan", Effect::GoldOnKill, 0.25, |_| {})];
        let nuggets: Vec<u32> = (0..2000)
            .filter_map(|_| {
                let mut w = World::new(objects.clone(), vec![dwarf(2, 2), orc("o", 3, 2, 5)]);
                w.give("dwarf", "pan", 1);
                w.fight(|f| melee(f, 0, 1));
                w.consumables.iter().find(|c| c.amount > 0).map(|c| c.amount)
            })
            .collect();
        assert!(nuggets.iter().all(|&n| n == 1), "one gold each");
        assert!((400..600).contains(&nuggets.len()), "about 500 of 2000 kills, got {}", nuggets.len());
    }

    #[test]
    fn the_prospector_s_pan_drops_a_nugget_next_to_the_kill() {
        let objects = vec![item("pan", Effect::GoldOnKill, 2.0, |_| {})];
        let mut w = World::new(objects, vec![dwarf(2, 2), orc("o", 3, 2, 5)]);
        w.give("dwarf", "pan", 2);
        w.fight(|f| melee(f, 0, 1));
        let nugget = w.consumables.iter().find(|c| c.amount > 0).expect("a nugget");
        assert_eq!(nugget.amount, 4);
        assert_ne!((nugget.x, nugget.y), (3, 2), "next to it, not under it");
        assert!(nugget.x.abs_diff(3) <= 1 && nugget.y.abs_diff(2) <= 1);
        assert_ne!((nugget.x, nugget.y), (2, 2), "not under the dwarf");
    }

    #[test]
    fn the_trophy_belt_stops_at_its_cap() {
        let objects = vec![item("belt", Effect::MaxHpOnKill, 1.0, |s| { s.cap = Some(2); s.per_stack = Some(0.0); })];
        let mut w = World::new(objects, vec![dwarf(2, 2)]);
        w.give("dwarf", "belt", 1);
        for i in 0..4 {
            w.entities.push(orc(&format!("o{i}"), 3, 2, 1));
            let target = w.entities.len() - 1;
            w.fight(|f| melee(f, 0, target));
            w.entities[target].x = 0;  // out of the way
        }
        assert_eq!(w.get("dwarf").max_health, 102);
    }

    #[test]
    fn monsters_catch_fire_walking_into_a_burning_tile_and_the_fire_burns_down() {
        let mut w = World::new(vec![], vec![orc("o", 3, 3, 100)]);
        w.fires.push(FireTile { x: 3, y: 3, rounds: 2, damage: 3, burn_rounds: 3, source: None });
        w.fight(|f| stepped_onto(f, 0));
        assert!(w.get("o").statuses.burn.is_some());
        w.fight(end_round);
        assert_eq!(w.fires.len(), 1);
        w.fight(end_round);
        assert!(w.fires.is_empty());
    }

    #[test]
    fn dwarves_don_t_burn_in_fire() {
        let mut w = World::new(vec![], vec![dwarf(3, 3)]);
        w.fires.push(FireTile { x: 3, y: 3, rounds: 2, damage: 3, burn_rounds: 3, source: None });
        w.fight(end_round);
        assert!(w.get("dwarf").statuses.burn.is_none());
    }
}
