//! What stands in the rooms: the features (vending machine, gambling machine, shrine, anvil,
//! training dummy, wardrum) and the mimics hiding among the chests. See docs/design/rooms.md.

use rand::seq::SliceRandom;
use rand::Rng;

use super::{scale, with_article, GameState};
use crate::consumable::Consumable;
use crate::entity::{speed_from_config, Entity, EntityController, Skill, MAX_SPEED};
use crate::feature::{Feature, FeatureKind, OfferItem};
use crate::game_object::GameObject;
use crate::items;
use crate::ai::AGGRO_RANGE;
use crate::map_generator::MapGenerator;
use crate::message::GameMessage;

/// What a shrine can bless you with; you get one at random.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Blessing {
    Defense,
    MaxHealth,
    Speed,
}

impl GameState {
    /// Put a feature in most rooms (`room_features.percent` of them), each a random kind the
    /// config has an object for, picked by the kinds' weights, and turn some of the closed
    /// chests into mimics.
    pub(super) fn furnish_rooms(&mut self) {
        let kinds: Vec<FeatureKind> = FeatureKind::ALL.into_iter()
            .filter(|k| self.room_features.weight(*k) > 0)
            .filter(|k| self.object_registry.random_of_type(k.object_type()).is_some())
            .collect();
        let mut rng = rand::thread_rng();
        for room in 0..self.dungeon.rooms.len() {
            if rng.gen_range(0..100) >= self.room_features.percent {
                continue;
            }
            let Ok(&kind) = kinds.choose_weighted(&mut rng, |k| self.room_features.weight(*k)) else { break };
            if let Some((x, y)) = self.feature_spot(room) {
                self.add_feature(kind, x, y);
            }
        }
        self.hide_mimics(0);
        self.solo_shops = self.features.iter().filter(|f| f.kind == FeatureKind::Shop).count();
        self.add_party_shops(1, self.scaled_for_party);
    }

    /// The vending machines a party of `party` gets on top of what a party of `was` had
    /// (`extra_shops_percent`), each in a room that has no feature yet. A room never gets two,
    /// so a depth with no empty room left gets fewer.
    pub(super) fn add_party_shops(&mut self, was: u32, party: u32) {
        let scaling = &self.party_scaling;
        let more = scaling.shops(self.solo_shops, party).saturating_sub(scaling.shops(self.solo_shops, was));
        let mut empty: Vec<usize> = (0..self.dungeon.rooms.len())
            .filter(|&r| !self.features.iter().any(|f| self.dungeon.rooms[r].contains(f.x, f.y)))
            .collect();
        empty.shuffle(&mut rand::thread_rng());
        let mut placed = 0;
        for room in empty {
            if placed == more {
                break;
            }
            if let Some((x, y)) = self.feature_spot(room) {
                if self.add_feature(FeatureKind::Shop, x, y).is_some() {
                    placed += 1;
                }
            }
        }
    }

    /// Each closed chest from index `from` on is a mimic by the depth's `mimic_percent`, or
    /// `room_features.mimic_percent` when the depth doesn't set one.
    pub(super) fn hide_mimics(&mut self, from: usize) {
        let mut rng = rand::thread_rng();
        let percent = self.level_config(self.level)
            .and_then(|depth| depth.mimic_percent)
            .unwrap_or(self.room_features.mimic_percent);
        for chest in self.chests.iter_mut().skip(from).filter(|c| !c.is_open) {
            chest.mimic = rng.gen_range(0..100) < percent;
        }
    }

    /// A random free floor square in room `room` for a feature, or None if it has none. The
    /// square's 8 neighbours must all be open floor, so a feature never blocks a corridor or
    /// doorway and there's always a side to use it from. It keeps clear of chests, other
    /// features and the stairs, and away from where players start.
    pub fn feature_spot(&self, room: usize) -> Option<(usize, usize)> {
        let room = self.dungeon.rooms.get(room)?;
        let start = self.dungeon.start();
        let near = |a: (usize, usize), b: (usize, usize), d: usize| a.0.abs_diff(b.0) <= d && a.1.abs_diff(b.1) <= d;
        let mut spots = Vec::new();
        for y in room.y..room.y + room.height {
            for x in room.x..room.x + room.width {
                let all_floor = (x >= 1 && y >= 1)
                    && (y - 1..=y + 1).all(|ny| (x - 1..=x + 1).all(|nx| self.dungeon.is_walkable(nx, ny)));
                let taken = self.entities.iter().any(|e| (e.x, e.y) == (x, y))
                    || self.chests.iter().any(|c| near((c.x, c.y), (x, y), 1))
                    || self.features.iter().any(|f| near((f.x, f.y), (x, y), 2))
                    || self.consumables.iter().any(|c| (c.x, c.y) == (x, y))
                    || self.stairs_position.is_some_and(|s| near(s, (x, y), 1))
                    || near(start, (x, y), 3);
                if all_floor && !taken {
                    spots.push((x, y));
                }
            }
        }
        spots.choose(&mut rand::thread_rng()).copied()
    }

    /// Stand a feature of `kind` on (x, y). A vending machine gets `shop_items` items to choose
    /// from, an anvil `anvil_items`, a training dummy one skill. None if the config has no
    /// object for it or nothing to offer.
    pub fn add_feature(&mut self, kind: FeatureKind, x: usize, y: usize) -> Option<&Feature> {
        let object_id = self.object_registry.random_of_type(kind.object_type())?.id.clone();
        let rf = &self.room_features;
        let items = match kind {
            FeatureKind::Shop => self.offer(rf.shop_items, |o| o.price.is_some() && !items::retired(o), |o| o.price.unwrap_or(0)),
            FeatureKind::Anvil => self.offer(rf.anvil_items, items::in_play, |_| 0),
            FeatureKind::Dummy => self.object_registry.random_of_type("skill")
                .filter(|o| Skill::from_id(&o.id).is_some())
                .map(|o| OfferItem { object_id: o.id.clone(), price: rf.dummy_price })
                .into_iter().collect(),
            FeatureKind::Gamble | FeatureKind::Shrine | FeatureKind::Wardrum => Vec::new(),
        };
        if kind.has_offer() && items.is_empty() {
            return None;
        }
        let price = match kind {
            FeatureKind::Gamble => self.room_features.gamble_first_price,
            FeatureKind::Shrine => self.room_features.shrine_sacrifice_percent,
            FeatureKind::Shop | FeatureKind::Anvil | FeatureKind::Dummy | FeatureKind::Wardrum => 0,
        };
        self.dungeon.blocked.insert((x, y));
        self.features.push(Feature {
            id: format!("feature_{}", self.features.len()),
            x,
            y,
            object_id,
            kind,
            items,
            price,
            prizes_left: if kind == FeatureKind::Gamble { self.room_features.gamble_prizes } else { 0 },
            spent: false,
        });
        self.features.last()
    }

    /// `count` things that pass `on_offer`, picked by rarity (a potion counts as common), all
    /// different while there are enough to choose from, each at `price`.
    fn offer(&self, count: usize, on_offer: impl Fn(&GameObject) -> bool, price: impl Fn(&GameObject) -> u32) -> Vec<OfferItem> {
        let all: Vec<&GameObject> = self.object_registry.get_all_objects().into_iter().filter(|o| on_offer(o)).collect();
        let rarity = |o: &GameObject| items::stats(o).map_or(items::Rarity::Common, |s| s.rarity);
        let mut pool = all.clone();
        let mut offer = Vec::new();
        for _ in 0..count {
            if pool.is_empty() {
                pool = all.clone();
            }
            let Some(pick) = items::pick_by_rarity(&pool, rarity) else { break };
            pool.retain(|o| o.id != pick.id);
            offer.push(OfferItem { object_id: pick.id.clone(), price: price(pick) });
        }
        offer
    }

    /// `player_id`, standing next to feature number `feature`, uses it. None of this uses up
    /// the turn. Does nothing and returns None if they can't: not next to it, it's spent, or
    /// they can't pay.
    pub fn use_feature(&mut self, player_id: &str, feature: usize, slot: usize) -> Option<GameMessage> {
        let p = self.living_player(player_id)?;
        let f = self.features.get(feature)?;
        if f.spent || !f.is_next_to(self.entities[p].x, self.entities[p].y) {
            return None;
        }
        match f.kind {
            FeatureKind::Shop => self.buy(p, feature, slot),
            FeatureKind::Gamble => self.gamble(p, feature),
            FeatureKind::Shrine => self.pray(p, feature),
            FeatureKind::Anvil => self.trade(p, feature, slot),
            FeatureKind::Dummy => self.learn(p, feature, slot),
            FeatureKind::Wardrum => self.beat_drum(p, feature),
        }
    }

    /// Player `p` buys item `slot` from vending machine `f`. The gold is paid, the machine is
    /// spent and the item drops onto its square (which can now be walked onto), the way a
    /// chest's does.
    fn buy(&mut self, p: usize, f: usize, slot: usize) -> Option<GameMessage> {
        let item = self.features[f].items.get(slot)?.clone();
        if self.entities[p].gold < item.price {
            return None;
        }
        self.entities[p].gold -= item.price;
        let (x, y) = self.spend(f);
        let dropped_from = self.consumables.len();
        self.consumables.push(Consumable::new(x, y, item.object_id.clone()));
        self.spread_drops(dropped_from);
        Some(GameMessage::level_event(format!(
            "{} bought {} for {} gold",
            self.entities[p].display_name(&self.object_registry),
            with_article(&self.object_name(&item.object_id)),
            item.price,
        )))
    }

    /// Feature `f` is used up for everyone. It's drawn greyed out like an opened chest and,
    /// like one, can be walked over from now on. Returns its square.
    fn spend(&mut self, f: usize) -> (usize, usize) {
        let feature = &mut self.features[f];
        feature.spent = true;
        let square = (feature.x, feature.y);
        self.dungeon.blocked.remove(&square);
        square
    }

    /// Player `p` pulls gambling machine `f`: they pay its price, the price doubles for whoever
    /// pulls next, and they may win an item, which goes straight into their pack. Once it has
    /// paid out all its prizes it's used up.
    fn gamble(&mut self, p: usize, f: usize) -> Option<GameMessage> {
        let price = self.features[f].price;
        if self.entities[p].gold < price {
            return None;
        }
        self.entities[p].gold -= price;
        self.features[f].price = price.saturating_mul(2).max(1);
        let won = rand::thread_rng().gen_range(0..100) < self.room_features.gamble_win_percent;
        let prize = if won { items::random_item(&self.object_registry).map(|o| o.id.clone()) } else { None };
        let name = self.entities[p].display_name(&self.object_registry);
        let (text, float) = match prize {
            Some(item) => {
                items::give(&mut self.entities[p], &item, 1);
                let machine = &mut self.features[f];
                machine.prizes_left = machine.prizes_left.saturating_sub(1);
                if machine.prizes_left == 0 {
                    self.spend(f);
                }
                let item_name = self.object_name(&item);
                (format!("{} put {} gold in the gambling machine and won {}!", name, price, with_article(&item_name)), item_name)
            }
            None => (format!("{} put {} gold in the gambling machine. Nothing.", name, price), "Nothing".to_string()),
        };
        Some(self.feature_message(p, text, float))
    }

    /// Player `p` gives shrine `f` its share of their max health, out of their current health
    /// (never their last point), and gets one blessing at random. The shrine is spent for everyone, and can be walked over.
    fn pray(&mut self, p: usize, f: usize) -> Option<GameMessage> {
        let rf = self.room_features.clone();
        let percent = self.features[f].price;
        let dwarf = &mut self.entities[p];
        if dwarf.current_health <= 1 {
            return None;
        }
        let cost = (dwarf.max_health * percent / 100).clamp(1, dwarf.current_health - 1);
        dwarf.current_health -= cost;
        let mut blessings = vec![Blessing::Defense, Blessing::MaxHealth];
        if dwarf.speed < MAX_SPEED {
            blessings.push(Blessing::Speed);
        }
        let blessing = *blessings.choose(&mut rand::thread_rng()).unwrap();
        let gift = bless(dwarf, blessing, &rf);
        self.spend(f);
        let name = self.entities[p].display_name(&self.object_registry);
        let text = format!("{} gave the shrine {} health and was blessed with {}", name, cost, gift);
        Some(self.feature_message(p, text, gift))
    }

    /// Player `p` picks item `slot` at anvil `f`. The anvil takes one of the items they carry,
    /// at random (never a copy of the one they asked for), and gives them the one they picked.
    /// The anvil never runs out.
    fn trade(&mut self, p: usize, f: usize, slot: usize) -> Option<GameMessage> {
        let want = self.features[f].items.get(slot)?.object_id.clone();
        let dwarf = &mut self.entities[p];
        let held: Vec<String> = dwarf.items.keys().filter(|id| **id != want).cloned().collect();
        let taken = held.choose(&mut rand::thread_rng())?.clone();
        if let Some(copies) = dwarf.items.get_mut(&taken) {
            *copies -= 1;
            if *copies == 0 {
                dwarf.items.remove(&taken);
            }
        }
        items::give(dwarf, &want, 1);
        let name = self.entities[p].display_name(&self.object_registry);
        let (taken_name, want_name) = (self.object_name(&taken), self.object_name(&want));
        let text = format!("The anvil took {}'s {} and forged {}", name, taken_name.to_lowercase(), with_article(&want_name));
        Some(self.feature_message(p, text, want_name))
    }

    /// Player `p` pays training dummy `f` to learn its skill, which takes the place of the
    /// skill they had. Nothing happens if they can't pay or already know it. It teaches once:
    /// after that it's spent for everyone, like a shrine, and can be walked over.
    fn learn(&mut self, p: usize, f: usize, slot: usize) -> Option<GameMessage> {
        let offer = self.features[f].items.get(slot)?.clone();
        let skill = Skill::from_id(&offer.object_id)?;
        let dwarf = &mut self.entities[p];
        if dwarf.skill == Some(skill) || dwarf.gold < offer.price {
            return None;
        }
        dwarf.gold -= offer.price;
        dwarf.skill = Some(skill);
        self.spend(f);
        let name = self.entities[p].display_name(&self.object_registry);
        let skill_name = self.object_name(&offer.object_id);
        let text = format!("{} paid the training dummy {} gold and learned {}", name, offer.price, skill_name);
        Some(self.feature_message(p, text, skill_name))
    }

    /// Player `p` beats wardrum `f`: a group of this depth's monsters turns up around them, wide
    /// awake and as tough as the others on the depth for the party. They carry what they always
    /// do; the drum itself pays nothing. It's used up for everyone. Nothing happens if there's
    /// no room for anyone to come.
    fn beat_drum(&mut self, p: usize, f: usize) -> Option<GameMessage> {
        let count = self.depth_scaling().monsters(self.room_features.wardrum_monsters, self.scaled_for_party);
        let health = self.depth_scaling().health_percent(self.scaled_for_party);
        let mut squares = self.squares_to_answer_from(self.entities[p].x, self.entities[p].y);
        squares.truncate(count);
        let level_config = self.level_config(self.level);
        let mut group = MapGenerator::monsters_at(&self.object_registry, level_config, &squares, &format!("drum{f}_"));
        if group.is_empty() {
            return None;
        }
        for m in &mut group {
            m.max_health = scale(m.max_health, health, 100);
            m.current_health = m.max_health;
        }
        self.entities.extend(group);
        let (x, y) = self.spend(f);
        let dwarf = &self.entities[p];
        let name = dwarf.display_name(&self.object_registry);
        let text = format!("{name} beats the wardrum. Something was waiting for the invitation.");
        let mut msg = GameMessage::effect("drum", text, name, dwarf.id.clone(), [x, y]);
        msg.float_text = Some("BOOM".into());
        Some(msg)
    }

    /// Where the monsters a drum calls can turn up, in random order: free floor within a chase's
    /// distance of the drummer at (x, y), so the fight is on at once, and joined to them by floor
    /// that close, never behind a wall. Squares at least three from every dwarf come first, so
    /// there's a moment to get ready; never right next to one.
    fn squares_to_answer_from(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        let away = |a: (usize, usize), b: (usize, usize)| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
        let mut reached = vec![(x, y)];
        let mut next = 0;
        while let Some(&(cx, cy)) = reached.get(next) {
            next += 1;
            for square in [(cx + 1, cy), (cx.wrapping_sub(1), cy), (cx, cy + 1), (cx, cy.wrapping_sub(1))] {
                if away(square, (x, y)) <= AGGRO_RANGE && self.dungeon.is_walkable(square.0, square.1) && !reached.contains(&square) {
                    reached.push(square);
                }
            }
        }
        let living = |side| self.entities.iter().filter(move |e| e.controller == side && e.is_alive()).map(|e| (e.x, e.y));
        let nearest_dwarf = |s: (usize, usize)| living(EntityController::Player).map(|d| away(d, s)).min().unwrap_or(usize::MAX);
        let monsters: Vec<(usize, usize)> = living(EntityController::AI).collect();
        reached.retain(|&s| nearest_dwarf(s) >= 2 && !monsters.contains(&s) && self.stairs_position != Some(s));
        reached.shuffle(&mut rand::thread_rng());
        reached.sort_by_key(|&s| nearest_dwarf(s) < 3);
        reached
    }

    /// Chest `i` was a mimic: it's gone, and a mimic monster stands on its square, as tough as
    /// the other monsters on this depth for the party. None (and the chest opens as usual) if
    /// the config has no "mimic" object.
    pub(super) fn wake_mimic(&mut self, i: usize) -> Option<GameMessage> {
        let template = self.object_registry.get_object("mimic")?;
        let chest = self.chests.remove(i);
        self.dungeon.blocked.remove(&(chest.x, chest.y));
        let mut mimic = Entity::from_object(template, format!("mimic_{}", chest.id), chest.x, chest.y, EntityController::AI);
        let percent = self.depth_scaling().health_percent(self.scaled_for_party);
        mimic.max_health = scale(mimic.max_health, percent, 100);
        mimic.current_health = mimic.max_health;
        let name = template.name.clone();
        self.entities.push(mimic);
        Some(GameMessage::level_event(format!("The chest was a {}!", name.to_lowercase())))
    }

    fn object_name(&self, object_id: &str) -> String {
        self.object_registry.get_object(object_id).map_or(object_id.to_string(), |o| o.name.clone())
    }

    /// A message for everyone's log that also floats `float` over player `p`
    fn feature_message(&self, p: usize, text: String, float: String) -> GameMessage {
        let dwarf = &self.entities[p];
        let mut msg = GameMessage::effect("item", text, dwarf.display_name(&self.object_registry), dwarf.id.clone(), [dwarf.x, dwarf.y]);
        msg.float_text = Some(float);
        msg
    }
}

/// Give `dwarf` the shrine's `blessing` and say what it was ("+2 defense")
fn bless(dwarf: &mut Entity, blessing: Blessing, rf: &crate::config::RoomFeatures) -> String {
    match blessing {
        Blessing::Defense => {
            dwarf.defense += rf.shrine_defense;
            format!("+{} defense", rf.shrine_defense)
        }
        Blessing::MaxHealth => {
            dwarf.max_health += rf.shrine_max_health;
            dwarf.current_health += rf.shrine_max_health;
            format!("+{} max health", rf.shrine_max_health)
        }
        Blessing::Speed => {
            let before = dwarf.speed;
            dwarf.speed = (dwarf.speed + speed_from_config(Some(rf.shrine_speed))).min(MAX_SPEED);
            format!("+{:.1} speed", (dwarf.speed - before) as f32 / 100.0)
        }
    }
}
