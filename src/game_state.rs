use std::collections::{HashMap, HashSet};

use crate::dungeon::Dungeon;
use crate::tile_registry::TileRegistry;
use crate::game_object::GameObjectRegistry;
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::shop::{Shop, ShopItem, SHOP_CHANCE, SHOP_SLOTS};
use crate::message::{GameMessage, PlayerCommand};
use crate::map_generator::{GeneratedMap, MapGenerator, BOSS_ID};
use crate::combat::attack_entity;
use crate::ai::{process_ai_turns, MonsterStep};
use crate::config::{LevelConfig, Progression};

/// Player names: dwarves from the list in the Old Norse Völuspá. Each player gets a random
/// one that nobody else in the game has.
pub const DWARF_NAMES: &[&str] = &[
    "Austri", "Vestri", "Nordri", "Sudri", "Nori", "Oin", "Thrain", "Thorin", "Thror",
    "Regin", "Fili", "Kili", "Fundin", "Nali", "Vili", "Frar", "Loni", "Jari", "Draupnir",
    "Gloin", "Dori", "Ori", "Andvari", "Alf", "Yngvi", "Fjalar", "Frosti", "Durin", "Dvalin",
    "Bombor", "Bivor", "Bavor", "Anar", "Vindalf", "Hannar", "Ginnar", "Skirfir", "Har",
];

/// A random dwarf name not in `taken`. If every name is used, adds a number ("Thorin 2").
fn pick_dwarf_name(taken: &HashSet<String>) -> String {
    use rand::seq::SliceRandom;
    let free: Vec<&&str> = DWARF_NAMES.iter().filter(|n| !taken.contains(**n)).collect();
    if let Some(name) = free.choose(&mut rand::thread_rng()) {
        return name.to_string();
    }
    let base = DWARF_NAMES.choose(&mut rand::thread_rng()).unwrap();
    (2..).map(|n| format!("{} {}", base, n)).find(|n| !taken.contains(n)).unwrap()
}

/// A random sprite variant out of `count`, preferring one nobody in `taken` has,
/// so each player in a game looks different while there are enough sprites.
fn pick_variant(count: usize, taken: &[usize]) -> usize {
    use rand::seq::SliceRandom;
    if count <= 1 {
        return 0;
    }
    let free: Vec<usize> = (0..count).filter(|v| !taken.contains(v)).collect();
    let pool: Vec<usize> = if free.is_empty() { (0..count).collect() } else { free };
    *pool.choose(&mut rand::thread_rng()).unwrap()
}

/// Whose turn it is: every player gets one action, then every monster acts.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub enum TurnPhase {
    #[serde(rename = "player")]
    PlayerPhase,
    #[serde(rename = "ai")]
    AIPhase,
}

pub struct GameState {
    pub dungeon: Dungeon,
    /// Every player and monster, the dead ones included (fallen players stay until the next map)
    pub entities: Vec<Entity>,
    pub consumables: Vec<Consumable>,
    pub chests: Vec<Chest>,
    /// Vending machines on the map (0 or 1)
    pub shops: Vec<Shop>,
    pub tile_registry: TileRegistry,
    pub object_registry: GameObjectRegistry,
    /// None on the boss's depth, where the boss stands in for them
    pub stairs_position: Option<(usize, usize)>,
    pub turn_phase: TurnPhase,
    /// Players who have taken their action this round
    pub players_acted_this_turn: HashSet<String>,
    pub current_turn: u32,
    /// A party wipe was seen and a restart is scheduled
    pub restart_pending: bool,
    /// Bumped whenever a new map is generated; clients only get the map when it changes
    pub map_version: u32,
    /// The last map version broadcast to all clients
    pub map_version_broadcast: u32,
    /// Most players this game takes (1 = solo)
    pub capacity: usize,
    /// Rejoin token -> player ID
    pub sessions: HashMap<String, String>,
    /// Players whose connection dropped; kept for a while so they can rejoin
    pub away: HashSet<String>,
    /// Bumped on every (re)connection of a player, so an old connection closing changes nothing
    pub connection_epoch: HashMap<String, u64>,
    /// Closes a player's current connection when a newer one takes over
    pub kickers: HashMap<String, tokio::sync::oneshot::Sender<()>>,
    /// Monster actions from the last monster phase, in order, waiting to go out with the next
    /// broadcast so clients can play them step by step. The broadcast takes them.
    pub monster_steps: Vec<MonsterStep>,
    /// Which depth of the dungeon the party is on, from 1
    pub level: u32,
    /// Every depth's config, from the game config. Empty means one depth with default settings.
    pub levels: Vec<LevelConfig>,
    /// The party won: the boss is dead (or, with no boss, they took the last depth's stairs).
    /// The game waits for someone to play again.
    pub victory: bool,
    /// The name of whoever took the party down to this depth; None on depth 1
    pub descended_by: Option<String>,
    /// Totals for this run, from depth 1, for the victory screen
    pub run: RunStats,
    /// How dwarves earn XP and level up, from the game config
    pub progression: Progression,
}

/// What a run added up to, across its depths.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunStats {
    /// Rounds played
    pub turns: u32,
    /// Monsters the party killed
    pub kills: u32,
    /// Times a dwarf fell
    pub falls: u32,
}

/// How a connection got its player.
#[derive(Debug, PartialEq)]
pub enum JoinOutcome {
    /// A new character, with this player ID
    New { player_id: String, epoch: u64 },
    /// The token's existing character, picked up again
    Rejoined { player_id: String, epoch: u64 },
}

#[derive(Debug, PartialEq)]
pub enum JoinError {
    Full,
}

impl GameState {
    /// A game on depth 1 of `levels` (see `level_config`).
    pub fn new_with_levels(tile_registry: TileRegistry, object_registry: GameObjectRegistry, levels: Vec<LevelConfig>) -> Self {
        let level_config = levels.iter().find(|l| l.level_number == 1).cloned();
        let GeneratedMap { dungeon, monsters, consumables, chests, stairs } =
            MapGenerator::generate_map(&tile_registry, &object_registry, level_config.as_ref());

        let mut game = Self {
            dungeon,
            entities: monsters,
            consumables,
            chests,
            shops: Vec::new(),
            tile_registry,
            object_registry,
            stairs_position: stairs,
            turn_phase: TurnPhase::PlayerPhase,
            players_acted_this_turn: HashSet::new(),
            current_turn: 1,
            restart_pending: false,
            map_version: 1,
            map_version_broadcast: 1,
            capacity: usize::MAX,
            sessions: HashMap::new(),
            away: HashSet::new(),
            connection_epoch: HashMap::new(),
            kickers: HashMap::new(),
            monster_steps: Vec::new(),
            level: 1,
            levels,
            victory: false,
            descended_by: None,
            run: RunStats::default(),
            progression: Progression::default(),
        };
        game.maybe_place_shop();
        game
    }

    /// The config for depth `n`, if the game config has one.
    pub fn level_config(&self, n: u32) -> Option<&LevelConfig> {
        self.levels.iter().find(|l| l.level_number == n)
    }

    /// The last depth: the highest one in the config, or 1 if there are none.
    pub fn final_level(&self) -> u32 {
        self.levels.iter().map(|l| l.level_number).max().unwrap_or(1)
    }

    /// The name of the current depth's boss, if it has one ("Orc Warchief").
    pub fn boss_name(&self) -> Option<String> {
        let id = self.level_config(self.level)?.boss.as_deref()?;
        Some(self.object_registry.get_object(id)?.name.clone())
    }

    /// The current depth's name, for the card shown between depths.
    pub fn level_name(&self) -> Option<String> {
        self.level_config(self.level).and_then(|l| l.name.clone())
    }

    /// Apply one command from `player_id` and return what happened, for everyone's log.
    pub fn handle_command(&mut self, cmd: &PlayerCommand, player_id: &str) -> Vec<GameMessage> {
        use PlayerCommand::*;
        // After a win the game waits for someone to play again; nothing else does anything
        if self.victory {
            if *cmd == PlayAgain {
                self.new_run();
                return vec![GameMessage::level_event("A new journey into the dark begins.".to_string())];
            }
            return Vec::new();
        }
        // While everyone is dead the server has a restart scheduled; ignore commands until then
        if self.are_all_players_dead() {
            return Vec::new();
        }
        let (dx, dy) = match *cmd {
            MoveUp => (0, -1),
            MoveDown => (0, 1),
            MoveLeft => (-1, 0),
            MoveRight => (1, 0),
            // Neither of these uses up the turn, so they work whenever you're alive
            ConfirmStairs => return self.confirm_stairs(player_id).into_iter().collect(),
            Buy { slot } => return self.buy(player_id, slot).into_iter().collect(),
            PlayAgain | Resync => return Vec::new(),
        };
        self.player_step(player_id, dx, dy)
    }

    /// `player_id` steps one square, or uses what is there: a closed chest opens, a monster
    /// gets hit. Only in the players' phase and once a round. Bumping a wall, a teammate, a
    /// shop or the map edge does nothing and doesn't use up the turn.
    fn player_step(&mut self, player_id: &str, dx: i32, dy: i32) -> Vec<GameMessage> {
        if self.turn_phase != TurnPhase::PlayerPhase || self.players_acted_this_turn.contains(player_id) {
            return Vec::new();
        }
        let Some(idx) = self.living_player(player_id) else { return Vec::new() };
        let from = (self.entities[idx].x, self.entities[idx].y);
        let (Some(x), Some(y)) = (from.0.checked_add_signed(dx as isize), from.1.checked_add_signed(dy as isize)) else {
            return Vec::new();
        };

        let mut messages = Vec::new();
        let acted = if let Some(chest) = self.chests.iter().position(|c| (c.x, c.y) == (x, y) && !c.is_open) {
            messages.extend(self.open_chest(chest));
            true
        } else if let Some(target) = self.entities.iter().position(|e| {
            (e.x, e.y) == (x, y) && e.is_alive() && e.controller == EntityController::AI
        }) {
            messages.extend(self.player_attacks(idx, target));
            true
        } else {
            self.move_entity(idx, dx, dy);
            let moved = (self.entities[idx].x, self.entities[idx].y) != from;
            if moved {
                messages.extend(self.pick_up(idx));
            }
            moved
        };

        if acted {
            // Run the monsters if everyone has had their action
            self.players_acted_this_turn.insert(player_id.to_string());
            messages.extend(self.advance_turn_if_ready());
        }
        messages
    }

    /// Open chest `i`. Its square can be walked onto from now on, and a random potion drops on it.
    fn open_chest(&mut self, i: usize) -> Option<GameMessage> {
        let chest = &mut self.chests[i];
        chest.is_open = true;
        let (x, y) = (chest.x, chest.y);
        self.dungeon.blocked.remove(&(x, y));
        let potion = self.object_registry.random_of_type("consumable")?;
        self.consumables.push(Consumable::new(x, y, potion.id.clone()));
        Some(GameMessage::level_event("Chest opened!".to_string()))
    }

    /// Player `idx` hits monster `target`. A kill counts toward the run, gives every living
    /// dwarf its XP, and wins the game if it was the boss.
    fn player_attacks(&mut self, idx: usize, target: usize) -> Vec<GameMessage> {
        let mut messages: Vec<GameMessage> =
            attack_entity(&mut self.entities, idx, target, &self.object_registry, &mut self.consumables)
                .into_iter()
                .collect();
        let monster = &self.entities[target];
        if monster.is_alive() {
            return messages;
        }
        self.run.kills += 1;
        let xp = self.object_registry.get_object(&monster.object_id).and_then(|o| o.xp).unwrap_or(0);
        if monster.id == BOSS_ID {
            self.victory = true;
            let boss = monster.display_name(&self.object_registry);
            messages.extend(self.award_xp(xp));
            messages.push(GameMessage::level_event(format!("The {} has fallen. You have beaten the dark!", boss)));
        } else {
            messages.extend(self.award_xp(xp));
        }
        messages
    }

    /// Player `idx` takes everything on their square: every pile of gold (a monster can leave
    /// gold and a potion on one square), then a potion, which heals them.
    fn pick_up(&mut self, idx: usize) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        let (x, y) = (self.entities[idx].x, self.entities[idx].y);
        while let Some(i) = self.consumables.iter().position(|c| (c.x, c.y) == (x, y) && c.amount > 0) {
            let pile = self.consumables.remove(i);
            let player = &mut self.entities[idx];
            player.gold += pile.amount;
            messages.push(GameMessage::gold(
                player.display_name(&self.object_registry),
                player.id.clone(),
                pile.amount,
                [x, y],
            ));
        }
        let Some(i) = self.consumables.iter().position(|c| (c.x, c.y) == (x, y)) else { return messages };
        let Some(item) = self.object_registry.get_object(&self.consumables[i].object_id) else { return messages };
        if let Some(healing_power) = item.healing_power {
            let player = &mut self.entities[idx];
            let before = player.current_health;
            player.heal(healing_power);
            messages.push(GameMessage::healing(
                item.name.clone(),
                player.display_name(&self.object_registry),
                player.current_health - before,
                player.current_health,
            ));
            self.consumables.remove(i);
        }
        messages
    }

    /// If every living player has acted this turn, let the monsters act and start the next turn.
    /// Called after a player acts and after a player leaves, so a departure can't strand the others.
    pub fn advance_turn_if_ready(&mut self) -> Vec<GameMessage> {
        // Players who are away (connection dropped) don't hold up the turn
        let mut waiting_on = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive() && !self.away.contains(&e.id))
            .peekable();
        let everyone_acted = waiting_on.peek().is_some()
            && waiting_on.all(|e| self.players_acted_this_turn.contains(&e.id));
        if !everyone_acted {
            return Vec::new();
        }
        self.turn_phase = TurnPhase::AIPhase;
        let standing = self.living_players();
        let (messages, steps) = process_ai_turns(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables);
        self.run.falls += (standing - self.living_players()) as u32;
        self.monster_steps.extend(steps);
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.current_turn += 1;
        self.run.turns += 1;
        messages
    }

    /// Give every living dwarf `xp` (the whole party shares a kill, so nobody steals one)
    /// and level up anyone who now has enough. A level up raises max health and attack and
    /// heals a share of the new max health, all by `self.progression`. Returns a message per
    /// level gained.
    pub fn award_xp(&mut self, xp: u32) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        if xp == 0 {
            return messages;
        }
        let p = &self.progression;
        let registry = &self.object_registry;
        for e in self.entities.iter_mut() {
            if e.controller != EntityController::Player || !e.is_alive() {
                continue;
            }
            e.xp += xp;
            while e.xp >= p.xp_to_next(e.level) {
                e.xp -= p.xp_to_next(e.level);
                e.level += 1;
                e.max_health += p.health_per_level;
                e.attack += p.attack_per_level;
                e.heal(e.max_health * p.heal_percent / 100);
                messages.push(GameMessage::level_up(e.display_name(registry), e.id.clone(), e.level, [e.x, e.y]));
            }
        }
        messages
    }

    /// The index of `player_id`'s dwarf, if they are in the game and alive.
    fn living_player(&self, player_id: &str) -> Option<usize> {
        self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive())
    }

    fn living_players(&self) -> usize {
        self.entities.iter().filter(|e| e.controller == EntityController::Player && e.is_alive()).count()
    }

    pub fn are_all_players_dead(&self) -> bool {
        self.player_count() > 0 && self.living_players() == 0
    }

    /// Start the run over: depth 1, a new dungeon, every player back at full health with no
    /// gold and at level 1. Names and sprites stay. Used after a party wipe and to play again
    /// after a win.
    pub fn new_run(&mut self) {
        let fresh: Vec<Entity> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .filter_map(|old| {
                let mut player = self.new_player_entity(old.id.clone())?;
                player.name = old.name.clone();
                player.variant = old.variant;
                Some(player)
            })
            .collect();
        self.level = 1;
        self.victory = false;
        self.descended_by = None;
        self.run = RunStats::default();
        self.build_level(fresh);
    }

    /// Take the whole party down to the next depth. Players keep their health, gold and
    /// dwarf level; anyone who fell comes back with half their health and loses the XP they
    /// had toward their next level.
    pub fn descend(&mut self, leader: Option<String>) {
        let carried: Vec<Entity> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .map(|p| {
                let mut p = p.clone();
                if !p.is_alive() {
                    p.current_health = (p.max_health / 2).max(1);
                    p.xp = 0;
                }
                p
            })
            .collect();
        self.level += 1;
        self.descended_by = leader;
        self.build_level(carried);
    }

    /// Replace the map with a new one for `self.level` and put `players` on it, side by side
    /// at the start. Clears everything from the old map and starts the turn count over.
    fn build_level(&mut self, players: Vec<Entity>) {
        self.restart_pending = false;
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.current_turn = 1;
        self.monster_steps.clear();  // they happened on the old map

        let level_config = self.level_config(self.level).cloned();
        let GeneratedMap { dungeon, mut monsters, consumables, chests, stairs } =
            MapGenerator::generate_map(&self.tile_registry, &self.object_registry, level_config.as_ref());
        self.dungeon = dungeon;
        self.map_version += 1;
        self.consumables = consumables;
        self.chests = chests;
        self.shops.clear();
        self.stairs_position = stairs;
        self.entities.clear();

        let start = self.dungeon.start();
        for mut player in players {
            let (x, y) = self.spawn_spot_near(start);
            player.x = x;
            player.y = y;
            player.facing_right = true;
            player.energy = crate::entity::starting_energy();
            self.entities.push(player);
        }

        // Monsters, except any on or next to a player's spawn
        let spawns: Vec<(usize, usize)> = self.entities.iter().map(|e| (e.x, e.y)).collect();
        monsters.retain(|m| m.id == BOSS_ID || !spawns.iter().any(|&(px, py)| px.abs_diff(m.x) <= 1 && py.abs_diff(m.y) <= 1));
        // The boss gets tougher with every dwarf in the party
        let party = spawns.len().max(1) as u32;
        if let Some(boss) = monsters.iter_mut().find(|m| m.id == BOSS_ID) {
            boss.max_health *= party;
            boss.current_health = boss.max_health;
        }
        self.entities.extend(monsters);
        self.maybe_place_shop();
    }

    /// `near` if nobody stands there, else the nearest free floor square around it
    /// (or `near` anyway if there is none within 5 squares).
    fn spawn_spot_near(&self, near: (usize, usize)) -> (usize, usize) {
        let free = |x: usize, y: usize| {
            self.dungeon.is_walkable(x, y) && !self.entities.iter().any(|e| (e.x, e.y) == (x, y) && e.is_alive())
        };
        for r in 0..6usize {
            for y in near.1.saturating_sub(r)..=near.1 + r {
                for x in near.0.saturating_sub(r)..=near.0 + r {
                    if x.abs_diff(near.0).max(y.abs_diff(near.1)) == r && free(x, y) {
                        return (x, y);
                    }
                }
            }
        }
        near
    }

    /// A new dwarf from the "player" GameObject, at (0, 0), with full health.
    fn new_player_entity(&self, id: String) -> Option<Entity> {
        let template = self.object_registry.get_object("player")?;
        Some(Entity::from_object(template, id, 0, 0, EntityController::Player))
    }

    /// Put a shop in this dungeon, or not, by SHOP_CHANCE.
    fn maybe_place_shop(&mut self) {
        use rand::Rng;
        if rand::thread_rng().gen_bool(SHOP_CHANCE) {
            self.place_shop();
        }
    }

    /// Put a shop on a random free floor square in a room. Returns false if there's no room for one.
    /// The square's 8 neighbours must all be floor, so the shop never blocks a corridor or doorway
    /// and there's always a side to use it from. It stays away from where players start and from
    /// the stairs.
    pub fn place_shop(&mut self) -> bool {
        use rand::seq::SliceRandom;
        let start = self.dungeon.start();
        let near = |a: (usize, usize), b: (usize, usize), d: usize| a.0.abs_diff(b.0) <= d && a.1.abs_diff(b.1) <= d;
        let mut spots = Vec::new();
        for room in &self.dungeon.rooms {
            for y in room.y..room.y + room.height {
                for x in room.x..room.x + room.width {
                    let all_floor = (x >= 1 && y >= 1)
                        && (y - 1..=y + 1).all(|ny| (x - 1..=x + 1).all(|nx| self.dungeon.is_walkable(nx, ny)));
                    let taken = self.entities.iter().any(|e| (e.x, e.y) == (x, y))
                        || self.chests.iter().any(|c| near((c.x, c.y), (x, y), 1))
                        || self.consumables.iter().any(|c| (c.x, c.y) == (x, y))
                        || self.stairs_position.is_some_and(|s| near(s, (x, y), 1))
                        || near(start, (x, y), 3);
                    if all_floor && !taken {
                        spots.push((x, y));
                    }
                }
            }
        }
        match spots.choose(&mut rand::thread_rng()) {
            Some(&(x, y)) => self.add_shop(x, y).is_some(),
            None => false,
        }
    }

    /// Stand a shop on (x, y), stocked with SHOP_SLOTS random items from those that have a price.
    /// None if the config has no shop object or nothing to sell.
    pub fn add_shop(&mut self, x: usize, y: usize) -> Option<&Shop> {
        use rand::seq::SliceRandom;
        let machine = self.object_registry.random_of_type("shop")?;
        let for_sale: Vec<ShopItem> = self.object_registry.get_all_objects().iter()
            .filter_map(|o| o.price.map(|price| ShopItem { object_id: o.id.clone(), price }))
            .collect();
        let mut rng = rand::thread_rng();
        let items: Vec<ShopItem> = (0..SHOP_SLOTS).filter_map(|_| for_sale.choose(&mut rng).cloned()).collect();
        if items.is_empty() {
            return None;
        }
        self.dungeon.blocked.insert((x, y));
        self.shops.push(Shop {
            id: format!("shop_{}", self.shops.len()),
            x,
            y,
            object_id: machine.id.clone(),
            items,
            sold: false,
        });
        self.shops.last()
    }

    /// `player_id` buys item `slot` from the unsold shop next to them, if they can afford it.
    /// The gold is paid, the shop is spent and the item drops onto its square (which can now be
    /// walked onto), the way a chest's does. Does nothing and returns None if any of that fails.
    pub fn buy(&mut self, player_id: &str, slot: usize) -> Option<GameMessage> {
        let p = self.living_player(player_id)?;
        let (px, py) = (self.entities[p].x, self.entities[p].y);
        let s = self.shops.iter().position(|shop| !shop.sold && shop.is_next_to(px, py))?;
        let item = self.shops[s].items.get(slot)?.clone();
        if self.entities[p].gold < item.price {
            return None;
        }
        self.entities[p].gold -= item.price;
        let shop = &mut self.shops[s];
        shop.sold = true;
        let (x, y) = (shop.x, shop.y);
        self.dungeon.blocked.remove(&(x, y));
        self.consumables.push(Consumable::new(x, y, item.object_id.clone()));
        let item_name = self.object_registry.get_object(&item.object_id).map(|o| o.name.clone()).unwrap_or(item.object_id);
        Some(GameMessage::level_event(format!(
            "{} bought a {} for {} gold",
            self.entities[p].display_name(&self.object_registry),
            item_name,
            item.price,
        )))
    }

    /// A player standing on the stairs chose to go down: the whole party goes with them.
    /// On the last depth the stairs lead out, and that wins the game.
    pub fn confirm_stairs(&mut self, player_id: &str) -> Option<GameMessage> {
        let player = &self.entities[self.living_player(player_id)?];
        if self.stairs_position != Some((player.x, player.y)) {
            return None;
        }
        let name = player.display_name(&self.object_registry);
        if self.level >= self.final_level() {
            self.victory = true;
            return Some(GameMessage::level_event(format!("{} led the party out of the dark!", name)));
        }
        self.descend(Some(name.clone()));
        Some(GameMessage::level_event(format!("{} led the party down to depth {}.", name, self.level)))
    }

    /// A new dwarf for `player_id`, next to the first living player (or at the start), with a
    /// name and a sprite nobody else in the game has. Returns its index, or None if the config
    /// has no "player" object.
    pub fn add_player(&mut self, player_id: String) -> Option<usize> {
        let mut player = self.new_player_entity(player_id)?;
        let players: Vec<&Entity> = self.entities.iter().filter(|e| e.controller == EntityController::Player).collect();
        let near = players.iter()
            .find(|e| e.is_alive())
            .map_or_else(|| self.dungeon.start(), |e| (e.x, e.y));
        let taken_names: HashSet<String> = players.iter().filter_map(|e| e.name.clone()).collect();
        let taken_variants: Vec<usize> = players.iter().map(|e| e.variant).collect();
        let sprites = self.object_registry.get_object("player").map_or(0, |o| o.get_sprites_vec().len());

        (player.x, player.y) = self.spawn_spot_near(near);
        player.name = Some(pick_dwarf_name(&taken_names));
        player.variant = pick_variant(sprites, &taken_variants);
        self.entities.push(player);
        Some(self.entities.len() - 1)
    }

    /// Remove a player who disconnected. Returns their display name and any messages from the
    /// monsters' turn, or None if they were already gone. If everyone left was waiting on them,
    /// the turn advances and the monsters act.
    pub fn remove_player(&mut self, player_id: &str) -> Option<(String, Vec<GameMessage>)> {
        let idx = self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player)?;
        let name = self.entities[idx].display_name(&self.object_registry);
        self.entities.remove(idx);
        self.players_acted_this_turn.remove(player_id);
        self.away.remove(player_id);
        self.sessions.retain(|_, pid| pid != player_id);
        self.connection_epoch.remove(player_id);
        self.kickers.remove(player_id);
        Some((name, self.advance_turn_if_ready()))
    }

    pub fn player_count(&self) -> usize {
        self.entities.iter().filter(|e| e.controller == EntityController::Player).count()
    }

    /// Attach a connection to a player. A token this game already knows gets its character
    /// back (even if another connection holds it: the newest connection wins). Otherwise a
    /// new character is created, if the game has room.
    pub fn join(&mut self, token: &str) -> Result<JoinOutcome, JoinError> {
        if let Some(player_id) = self.sessions.get(token).cloned() {
            if self.entities.iter().any(|e| e.id == player_id) {
                self.away.remove(&player_id);
                let epoch = self.connection_epoch.entry(player_id.clone()).or_insert(0);
                *epoch += 1;
                return Ok(JoinOutcome::Rejoined { player_id, epoch: *epoch });
            }
            self.sessions.remove(token);
        }
        if self.player_count() >= self.capacity {
            return Err(JoinError::Full);
        }
        use std::sync::atomic::{AtomicU64, Ordering};
        static PLAYER_COUNTER: AtomicU64 = AtomicU64::new(0);
        let player_id = format!("player_{}", PLAYER_COUNTER.fetch_add(1, Ordering::Relaxed));
        self.add_player(player_id.clone());
        self.sessions.insert(token.to_string(), player_id.clone());
        self.connection_epoch.insert(player_id.clone(), 1);
        Ok(JoinOutcome::New { player_id, epoch: 1 })
    }

    /// A connection ended. If it was the player's current one, mark them away (they keep their
    /// character and slot for a while) and let the turn continue without them.
    /// Returns None if a newer connection has already taken the player over.
    pub fn connection_lost(&mut self, player_id: &str, epoch: u64) -> Option<(String, Vec<GameMessage>)> {
        if self.connection_epoch.get(player_id) != Some(&epoch) {
            return None;
        }
        let name = self.entities.iter().find(|e| e.id == player_id)?.display_name(&self.object_registry);
        self.away.insert(player_id.to_string());
        self.kickers.remove(player_id);
        Some((name, self.advance_turn_if_ready()))
    }

    /// The rejoin window ran out: remove the player if they are still away on that connection.
    pub fn expire_if_away(&mut self, player_id: &str, epoch: u64) -> Option<(String, Vec<GameMessage>)> {
        if !self.away.contains(player_id) || self.connection_epoch.get(player_id) != Some(&epoch) {
            return None;
        }
        self.remove_player(player_id)
    }

    /// Move entity `idx` one square by (dx, dy) if the square is floor and nobody living stands
    /// there. A sideways move turns it to face that way, even if it couldn't move.
    fn move_entity(&mut self, idx: usize, dx: i32, dy: i32) {
        let entity = &mut self.entities[idx];
        if dx != 0 {
            entity.facing_right = dx > 0;
        }
        let (Some(x), Some(y)) = (entity.x.checked_add_signed(dx as isize), entity.y.checked_add_signed(dy as isize)) else {
            return;
        };
        let occupied = self.entities.iter().any(|e| (e.x, e.y) == (x, y) && e.is_alive());
        if self.dungeon.is_walkable(x, y) && !occupied {
            self.entities[idx].x = x;
            self.entities[idx].y = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::PlayerCommand;

    fn game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
            Vec::new(),
        )
    }

    fn cmd(action: &str) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"{}"}}"#, action)).unwrap()
    }

    /// Put a player on a floor tile with a wall directly above it and nothing else around.
    fn park_below_wall(g: &mut GameState, id: &str) -> (usize, usize) {
        g.entities.retain(|e| e.controller == EntityController::Player);  // no monsters
        g.chests.clear();
        g.consumables.clear();
        g.shops.clear();
        g.dungeon.blocked.clear();
        for y in 1..g.dungeon.height - 1 {
            for x in 1..g.dungeon.width - 1 {
                let free = g.dungeon.is_walkable(x, y) && !g.dungeon.is_walkable(x, y - 1) && g.dungeon.is_walkable(x, y + 1)
                    && !g.entities.iter().any(|e| (e.x, e.y) == (x, y) || (e.x, e.y) == (x, y + 1));
                if free {
                    let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
                    p.x = x;
                    p.y = y;
                    return (x, y);
                }
            }
        }
        panic!("no floor tile below a wall");
    }

    #[test]
    fn a_blow_says_who_hit_whom_and_where() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1000, EntityController::AI);
        orc.attack = 1;
        g.entities.push(orc);
        let messages = g.handle_command(&cmd("move_down"), "a");
        let blow = messages.iter().find(|m| m.attacker_id.as_deref() == Some("a")).expect("a hit something");
        assert_eq!(blow.target_id.as_deref(), Some("orc_1"));
        assert_eq!(blow.target_pos, Some([x, y + 1]));
        assert!(blow.damage.unwrap() > 0);
    }

    #[test]
    fn players_get_distinct_names() {
        let mut g = game();
        g.add_player("player_0".into());
        g.add_player("player_1".into());
        let names: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.display_name(&g.object_registry)).collect();
        assert_eq!(names.len(), 2);
        assert_ne!(names[0], names[1]);
        assert!(names.iter().all(|n| DWARF_NAMES.contains(&n.as_str())), "{names:?}");
    }

    #[test]
    fn players_get_different_sprites_while_there_are_enough() {
        let mut taken = Vec::new();
        for _ in 0..4 {
            let v = pick_variant(4, &taken);
            assert!(!taken.contains(&v), "variant {v} given twice");
            taken.push(v);
        }
        assert!(pick_variant(4, &taken) < 4, "a fifth player still gets a real sprite");
        assert_eq!(pick_variant(1, &[0]), 0);
        assert_eq!(pick_variant(0, &[]), 0);
    }

    #[test]
    fn names_stay_distinct_when_every_dwarf_is_taken() {
        let mut taken = std::collections::HashSet::new();
        for _ in 0..DWARF_NAMES.len() + 5 {
            let name = pick_dwarf_name(&taken);
            assert!(taken.insert(name.clone()), "{name} given twice");
        }
    }

    #[test]
    fn walking_into_a_wall_does_not_use_the_turn() {
        let mut g = game();
        g.add_player("a".into());
        park_below_wall(&mut g, "a");
        let turn = g.current_turn;
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(g.current_turn, turn, "bumping a wall must not end the turn");
        assert!(!g.players_acted_this_turn.contains("a"));
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.current_turn, turn + 1, "a real move ends the turn");
    }

    #[test]
    fn an_unknown_action_is_not_a_command() {
        // The server ignores whatever doesn't parse, so it can't use up anyone's turn
        assert!(serde_json::from_str::<PlayerCommand>(r#"{"action":"dance"}"#).is_err());
        assert!(serde_json::from_str::<PlayerCommand>(r#"{"action":"buy"}"#).is_err(), "buy needs a slot");
    }

    #[test]
    fn closed_chests_block_their_square_until_opened() {
        let mut g = game();
        for c in g.chests.iter().filter(|c| !c.is_open) {
            assert!(!g.dungeon.is_walkable(c.x, c.y), "monsters must walk around the chest at ({}, {})", c.x, c.y);
        }
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.chests.push(Chest { id: "chest_t".into(), x, y: y + 1, object_id: "chest_wood".into(), is_open: false });
        g.dungeon.blocked.insert((x, y + 1));

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(messages.iter().any(|m| m.text == "Chest opened!"));
        assert_eq!((player(&g, "a").x, player(&g, "a").y), (x, y), "opening uses the turn but doesn't move you");
        assert!(g.dungeon.is_walkable(x, y + 1), "an open chest can be walked onto");
        assert!(g.consumables.iter().any(|c| (c.x, c.y) == (x, y + 1)), "a potion drops on it");
    }

    #[test]
    fn leaving_player_does_not_strand_the_others() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!((g.entities.iter().find(|e| e.id == "a").unwrap().y), y + 1, "a moved from ({x},{y})");
        assert_eq!(g.current_turn, turn, "still waiting on b");
        let b_name = g.entities.iter().find(|e| e.id == "b").unwrap().name.clone().unwrap();
        let (name, _) = g.remove_player("b").expect("b was in the game");
        assert_eq!(name, b_name);
        assert_eq!(g.current_turn, turn + 1, "b leaving should end the turn");
        assert!(g.players_acted_this_turn.is_empty(), "a can move again");
        assert!(g.remove_player("b").is_none(), "second removal is a no-op");
    }

    #[test]
    fn token_rejoins_the_same_character() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch } = g.join("token-aaaaaaaaaaaaaaaa").unwrap() else { panic!() };
        let name = g.entities.iter().find(|e| e.id == player_id).unwrap().name.clone();
        g.connection_lost(&player_id, epoch).expect("was connected");
        assert!(g.away.contains(&player_id));
        let again = g.join("token-aaaaaaaaaaaaaaaa").unwrap();
        assert_eq!(again, JoinOutcome::Rejoined { player_id: player_id.clone(), epoch: 2 });
        assert!(!g.away.contains(&player_id));
        assert_eq!(g.player_count(), 1);
        assert_eq!(g.entities.iter().find(|e| e.id == player_id).unwrap().name, name, "same dwarf after rejoining");
    }

    #[test]
    fn full_game_turns_new_players_away_but_not_returning_ones() {
        let mut g = game();
        g.capacity = 1;
        let JoinOutcome::New { player_id, epoch } = g.join("solo-token-aaaaaaaaaa").unwrap() else { panic!() };
        assert_eq!(g.join("someone-else-aaaaaaaa"), Err(JoinError::Full));
        g.connection_lost(&player_id, epoch);
        assert_eq!(g.join("someone-else-aaaaaaaa"), Err(JoinError::Full), "an away player keeps their slot");
        assert!(matches!(g.join("solo-token-aaaaaaaaaa"), Ok(JoinOutcome::Rejoined { .. })));
    }

    #[test]
    fn away_player_does_not_hold_up_the_turn_and_expires() {
        let mut g = game();
        let JoinOutcome::New { player_id: a, .. } = g.join("aaaaaaaaaaaaaaaaaaaa").unwrap() else { panic!() };
        let JoinOutcome::New { player_id: b, epoch: eb } = g.join("bbbbbbbbbbbbbbbbbbbb").unwrap() else { panic!() };
        park_below_wall(&mut g, &a);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), &a);
        assert_eq!(g.current_turn, turn, "waiting on b");
        g.connection_lost(&b, eb);
        assert_eq!(g.current_turn, turn + 1, "b dropping out ends the turn");
        // While b is away, a's moves alone end each turn
        g.handle_command(&cmd("move_up"), &a);
        assert_eq!(g.current_turn, turn + 2);
        // b's slot and character are kept until the grace period ends
        assert_eq!(g.player_count(), 2);
        let b_name = g.entities.iter().find(|e| e.id == b).unwrap().name.clone().unwrap();
        let (name, _) = g.expire_if_away(&b, eb).expect("still away");
        assert_eq!(name, b_name);
        assert_eq!(g.player_count(), 1);
        assert!(g.sessions.values().all(|pid| pid != &b));
    }

    #[test]
    fn a_newer_connection_wins() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch: old } = g.join("cccccccccccccccccccc").unwrap() else { panic!() };
        // Same token connects again (e.g. after a laptop wakes, before the old socket is noticed)
        let JoinOutcome::Rejoined { epoch: new, .. } = g.join("cccccccccccccccccccc").unwrap() else { panic!() };
        assert!(g.connection_lost(&player_id, old).is_none(), "the old connection closing changes nothing");
        assert!(!g.away.contains(&player_id));
        assert!(g.expire_if_away(&player_id, old).is_none());
        assert!(g.connection_lost(&player_id, new).is_some());
    }

    #[test]
    fn restart_keeps_names_and_keeps_monsters_off_the_spawn() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        let names: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.name.clone().unwrap()).collect();
        let variants: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.variant).collect();
        for e in g.entities.iter_mut().filter(|e| e.controller == EntityController::Player) {
            e.current_health = 0;
        }
        assert!(g.are_all_players_dead());
        g.restart_pending = true;
        for _ in 0..20 {
            g.new_run();
            assert!(!g.restart_pending);
            assert!(!g.are_all_players_dead());
            let players: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player).collect();
            assert_eq!(players.iter().map(|p| p.name.clone().unwrap()).collect::<Vec<_>>(), names);
            assert_eq!(players.iter().map(|p| p.variant).collect::<Vec<_>>(), variants, "same dwarves after a restart");
            for m in g.entities.iter().filter(|e| e.controller == EntityController::AI) {
                for p in &players {
                    assert!(p.x.abs_diff(m.x) > 1 || p.y.abs_diff(m.y) > 1, "monster at ({},{}) next to spawn ({},{})", m.x, m.y, p.x, p.y);
                }
            }
        }
    }

    #[test]
    fn monsters_drop_gold_within_their_range() {
        let g = game();
        for _ in 0..200 {
            let orc = crate::combat::drop_gold(&g.object_registry, "orc", 0, 0).expect("orcs always drop gold");
            assert!((2..=5).contains(&orc.amount), "orc dropped {}", orc.amount);
            assert_eq!(orc.object_id, "gold");
            let goblin = crate::combat::drop_gold(&g.object_registry, "week_ork", 0, 0).expect("squires always drop gold");
            assert!((1..=2).contains(&goblin.amount), "squire dropped {}", goblin.amount);
        }
        // Anything without a gold range drops nothing
        assert!(crate::combat::drop_gold(&g.object_registry, "player", 0, 0).is_none());
    }

    #[test]
    fn stepping_on_gold_picks_up_every_pile_there() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.consumables.push(Consumable::gold(x, y + 1, "gold".into(), 3));
        g.consumables.push(Consumable::gold(x, y + 1, "gold".into(), 2));
        g.consumables.push(Consumable::new(x, y + 1, "lesser_potion".into()));
        let messages = g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!(player.gold, 5);
        assert!(g.consumables.iter().all(|c| (c.x, c.y) != (x, y + 1)), "everything on the tile was taken");
        let loot: Vec<_> = messages.iter().filter(|m| m.message_type == crate::message::MessageType::Loot).collect();
        assert_eq!(loot.len(), 2);
        assert!(loot.iter().all(|m| m.target_id.as_deref() == Some("a") && m.target_pos == Some([x, y + 1])));
    }

    #[test]
    fn a_new_dungeon_starts_with_no_gold() {
        let mut g = game();
        g.add_player("a".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 10;
        g.new_run();
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 0);
    }

    #[test]
    fn bigger_piles_show_more_coins() {
        assert_eq!(Consumable::gold_sprite(1, 3), 0);
        assert_eq!(Consumable::gold_sprite(2, 3), 1);
        assert_eq!(Consumable::gold_sprite(3, 3), 1);
        assert_eq!(Consumable::gold_sprite(5, 3), 2);
        assert_eq!(Consumable::gold_sprite(5, 1), 0, "never past the sprites the object has");
    }

    fn buy(slot: usize) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"buy","slot":{}}}"#, slot)).unwrap()
    }

    /// A player standing right above a fresh shop, carrying `gold`.
    fn at_a_shop(gold: u32) -> (GameState, (usize, usize)) {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = gold;
        g.add_shop(x, y + 1).expect("the config has a shop and something to sell");
        (g, (x, y + 1))
    }

    #[test]
    fn a_shop_sells_three_items_that_have_a_price() {
        let (g, _) = at_a_shop(0);
        let items = &g.shops[0].items;
        assert_eq!(items.len(), crate::shop::SHOP_SLOTS);
        assert!(items.iter().all(|i| i.object_id == "lesser_potion" && i.price == 5), "{:?}", items);
    }

    #[test]
    fn bumping_a_shop_neither_moves_you_nor_uses_your_turn() {
        let (mut g, shop) = at_a_shop(0);
        let before = g.entities.iter().find(|e| e.id == "a").map(|e| (e.x, e.y)).unwrap();
        g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!((player.x, player.y), before);
        assert!(!g.players_acted_this_turn.contains("a"));
        assert!(!g.dungeon.is_walkable(shop.0, shop.1), "monsters can't walk through it either");
    }

    #[test]
    fn you_cant_buy_what_you_cant_afford() {
        let (mut g, shop) = at_a_shop(4);
        let messages = g.handle_command(&buy(0), "a");
        assert!(messages.is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 4);
        assert!(!g.shops[0].sold);
        assert!(!g.dungeon.is_walkable(shop.0, shop.1));
    }

    #[test]
    fn buying_pays_spends_the_shop_and_drops_the_item_on_it() {
        let (mut g, shop) = at_a_shop(7);
        let messages = g.handle_command(&buy(1), "a");
        assert_eq!(messages.len(), 1);
        assert!(messages[0].text.contains("bought a Lesser Potion for 5 gold"), "{}", messages[0].text);
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 2);
        assert!(g.shops[0].sold);
        assert!(g.consumables.iter().any(|c| (c.x, c.y) == shop && c.object_id == "lesser_potion"));
        assert!(!g.players_acted_this_turn.contains("a"), "buying doesn't use up the turn");

        // One purchase per shop
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 50;
        assert!(g.handle_command(&buy(0), "a").is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 50);

        // And the spent shop's square can be walked onto, to pick the item up
        g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!((player.x, player.y), shop);
        assert!(!g.consumables.iter().any(|c| (c.x, c.y) == shop));
    }

    #[test]
    fn you_have_to_stand_next_to_a_shop_to_buy() {
        let (mut g, shop) = at_a_shop(10);
        let far = (0..g.dungeon.height)
            .flat_map(|y| (0..g.dungeon.width).map(move |x| (x, y)))
            .find(|&(x, y)| g.dungeon.is_walkable(x, y) && x.abs_diff(shop.0) + y.abs_diff(shop.1) > 3)
            .unwrap();
        let p = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
        p.x = far.0;
        p.y = far.1;
        assert!(g.handle_command(&buy(0), "a").is_empty());
        assert!(!g.shops[0].sold);
    }

    #[test]
    fn a_placed_shop_stands_in_open_floor_away_from_the_start() {
        for _ in 0..30 {
            let mut g = game();
            g.shops.clear();
            g.dungeon.blocked.clear();
            assert!(g.place_shop(), "every dungeon has room for a shop");
            let shop = &g.shops[0];
            let (x, y) = (shop.x, shop.y);
            for ny in y - 1..=y + 1 {
                for nx in x - 1..=x + 1 {
                    assert!(g.dungeon.tiles[ny][nx].walkable, "({}, {}) next to the shop is a wall", nx, ny);
                }
            }
            assert_eq!(g.dungeon.blocked.iter().collect::<Vec<_>>(), vec![&(x, y)]);
            assert!(!g.entities.iter().any(|e| (e.x, e.y) == (x, y)));
            assert_ne!(Some((x, y)), g.stairs_position);
        }
    }

    #[test]
    fn a_new_dungeon_has_at_most_one_shop() {
        let mut g = game();
        g.add_player("a".into());
        let mut seen = [0; 2];
        for _ in 0..60 {
            g.new_run();
            assert!(g.shops.len() <= 1);
            let closed_chests = g.chests.iter().filter(|c| !c.is_open).count();
            assert_eq!(g.dungeon.blocked.len(), g.shops.len() + closed_chests);
            seen[g.shops.len()] += 1;
        }
        assert!(seen[0] > 0 && seen[1] > 0, "sometimes a shop, sometimes not: {:?}", seen);
    }

    /// A game with the levels from game_config.toml (1 to 3, with the boss on 3)
    fn levelled_game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
            config.levels.clone(),
        )
    }

    fn confirm_stairs() -> PlayerCommand {
        serde_json::from_str(r#"{"action":"confirm_stairs"}"#).unwrap()
    }

    fn player<'a>(g: &'a GameState, id: &str) -> &'a Entity {
        g.entities.iter().find(|e| e.id == id).unwrap()
    }

    fn stand_on_stairs(g: &mut GameState, id: &str) {
        let (x, y) = g.stairs_position.expect("this level has stairs");
        let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
        p.x = x;
        p.y = y;
    }

    #[test]
    fn the_config_has_three_levels_and_a_boss_on_the_last() {
        let g = levelled_game();
        assert_eq!(g.level, 1);
        assert_eq!(g.final_level(), 3);
        assert_eq!(g.level_config(3).and_then(|l| l.boss.as_deref()), Some("orc_warchief"));
        assert!(g.level_name().is_some());
    }

    #[test]
    fn one_dwarf_on_the_stairs_takes_the_whole_party_down() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 7;
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 33;
        g.run.kills = 4;
        let leader = player(&g, "a").name.clone();
        let version = g.map_version;
        stand_on_stairs(&mut g, "a");

        let messages = g.handle_command(&confirm_stairs(), "a");

        assert_eq!(g.level, 2);
        assert!(g.map_version > version, "a new map goes out");
        assert_eq!(g.descended_by, leader);
        assert!(messages[0].text.contains("depth 2"), "{}", messages[0].text);
        assert_eq!(player(&g, "a").gold, 7, "gold comes along");
        assert_eq!(player(&g, "b").current_health, 33, "health comes along");
        assert_eq!(g.run.kills, 4, "the run's totals carry on");
        let (a, b) = (player(&g, "a"), player(&g, "b"));
        assert!(a.x.abs_diff(b.x) + a.y.abs_diff(b.y) <= 2, "the party arrives together");
    }

    #[test]
    fn the_stairs_do_nothing_for_someone_not_on_them() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        stand_on_stairs(&mut g, "a");
        let messages = g.handle_command(&confirm_stairs(), "b");
        assert!(messages.is_empty());
        assert_eq!(g.level, 1);
    }

    #[test]
    fn a_fallen_dwarf_comes_back_on_the_next_level_with_half_health() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 0;
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        let b = player(&g, "b");
        assert_eq!(b.current_health, b.max_health / 2);
    }

    #[test]
    fn the_last_level_has_the_boss_instead_of_stairs_and_he_grows_with_the_party() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        for _ in 0..2 {
            stand_on_stairs(&mut g, "a");
            g.handle_command(&confirm_stairs(), "a");
        }
        assert_eq!(g.level, 3);
        assert_eq!(g.stairs_position, None);
        let boss = g.entities.iter().find(|e| e.id == BOSS_ID).expect("the boss is here");
        assert_eq!(boss.object_id, "orc_warchief");
        assert_eq!(boss.max_health, 80 * 2, "80 health per dwarf");
        assert_eq!(boss.current_health, boss.max_health);
    }

    #[test]
    fn killing_the_boss_wins_and_the_game_waits_to_be_played_again() {
        let mut g = levelled_game();
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        // Put the boss, nearly dead, right below the dwarf
        let (x, y) = park_below_wall(&mut g, "a");
        let boss = g.object_registry.get_object("orc_warchief").unwrap();
        let mut boss = Entity::from_object(boss, BOSS_ID.into(), x, y + 1, EntityController::AI);
        boss.current_health = 1;
        boss.defense = 0;
        g.entities.push(boss);

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(g.victory);
        assert!(messages.iter().any(|m| m.text.contains("fallen")));
        assert!(g.run.kills >= 1);

        // Nothing moves while the victory screen is up...
        let before = (player(&g, "a").x, player(&g, "a").y);
        g.handle_command(&cmd("move_up"), "a");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!((player(&g, "a").x, player(&g, "a").y), before);

        // ...until someone plays again: level 1, full health, no gold, fresh totals
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 9;
        g.handle_command(&cmd("play_again"), "a");
        assert!(!g.victory);
        assert_eq!(g.level, 1);
        assert_eq!(g.run, RunStats::default());
        let a = player(&g, "a");
        assert_eq!((a.gold, a.current_health), (0, a.max_health));
    }

    #[test]
    fn play_again_does_nothing_mid_run() {
        let mut g = levelled_game();
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        g.handle_command(&cmd("play_again"), "a");
        assert_eq!(g.level, 2);
    }

    #[test]
    fn a_wipe_starts_the_run_over_from_level_1() {
        let mut g = levelled_game();
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 12;
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().current_health = 0;
        g.new_run();
        assert_eq!(g.level, 1);
        assert_eq!(g.descended_by, None);
        let a = player(&g, "a");
        assert_eq!((a.gold, a.current_health), (0, a.max_health));
        assert!(g.stairs_position.is_some());
    }

    #[test]
    fn a_monster_phase_counts_the_round_and_any_dwarf_who_falls() {
        let mut g = levelled_game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let orc = g.object_registry.get_object("orc").unwrap();
        let mut orc = Entity::from_object(orc, "orc_1".into(), x + 1, y + 1, EntityController::AI);  // next to where the dwarf steps
        orc.attack = 1000;
        orc.speed = 100;
        orc.energy = 0;
        g.entities.push(orc);
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().current_health = 1;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.run.turns, 1);
        assert_eq!(g.run.falls, 1);
    }

    // ---- Dwarf levels ----

    fn kill_next_to(g: &mut GameState, killer: &str, monster: &str) -> Vec<GameMessage> {
        let (x, y) = park_below_wall(g, killer);
        let mut m = Entity::new("m_1".into(), x, y + 1, monster.into(), 1, EntityController::AI);
        m.speed = 0;  // it never gets to hit back
        g.entities.push(m);
        let messages = g.handle_command(&cmd("move_down"), killer);
        assert!(!g.entities.iter().find(|e| e.id == "m_1").unwrap().is_alive(), "the monster should die");
        messages
    }

    #[test]
    fn the_config_sets_monster_xp_and_the_level_curve() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        let xp = |id: &str| config.game_objects.iter().find(|o| o.id == id).unwrap().xp;
        assert_eq!((xp("week_ork"), xp("orc")), (Some(1), Some(3)));
        let p = &config.progression;
        assert_eq!((p.health_per_level, p.attack_per_level, p.heal_percent), (10, 1, 30));
        let curve: Vec<u32> = (1..=6).map(|l| p.xp_to_next(l)).collect();
        assert_eq!(curve, vec![5, 8, 12, 17, 26, 38]);
    }

    #[test]
    fn a_kill_gives_its_xp_to_every_living_dwarf_but_not_the_fallen() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.add_player("c".into());
        g.entities.iter_mut().find(|e| e.id == "c").unwrap().current_health = 0;
        kill_next_to(&mut g, "a", "orc");
        let xp = |id: &str| player(&g, id).xp;
        assert_eq!((xp("a"), xp("b"), xp("c")), (3, 3, 0));
    }

    #[test]
    fn a_level_up_raises_health_and_attack_and_heals_thirty_percent() {
        let mut g = game();
        g.add_player("a".into());
        {
            let a = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
            a.xp = 4;  // one short of level 2
            a.current_health = 50;
        }
        let messages = kill_next_to(&mut g, "a", "orc");  // +3 XP: 7, level 2 needs 5
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp), (2, 2), "the XP past the level carries over");
        assert_eq!((a.max_health, a.attack), (110, 11));
        assert_eq!(a.current_health, 50 + 33, "30% of the new max health");
        let up = messages.iter().find(|m| m.message_type == crate::message::MessageType::LevelUp).expect("a level-up message");
        assert_eq!((up.target_id.as_deref(), up.damage), (Some("a"), Some(2)));
        assert_eq!(up.target_pos, Some([a.x, a.y]));
    }

    #[test]
    fn a_level_up_never_heals_past_max_health() {
        let mut g = game();
        g.add_player("a".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().xp = 4;
        kill_next_to(&mut g, "a", "orc");
        let a = player(&g, "a");
        assert_eq!(a.current_health, a.max_health);
    }

    #[test]
    fn enough_xp_at_once_gains_several_levels() {
        let mut g = game();
        g.add_player("a".into());
        let messages = g.award_xp(5 + 8 + 12 + 1);
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp), (4, 1));
        assert_eq!((a.max_health, a.attack), (130, 13));
        assert_eq!(messages.len(), 3);
    }

    #[test]
    fn levels_carry_down_the_stairs_and_the_fallen_lose_only_their_progress() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.award_xp(5 + 2);  // both: level 2 with 2 XP toward 3
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 0;
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 2);
        let (a, b) = (player(&g, "a"), player(&g, "b"));
        assert_eq!((a.level, a.xp, a.max_health, a.attack), (2, 2, 110, 11));
        assert_eq!((b.level, b.xp, b.max_health, b.attack), (2, 0, 110, 11));
    }

    #[test]
    fn a_new_run_starts_every_dwarf_back_at_level_1() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.award_xp(30);
        g.new_run();
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp, a.max_health, a.attack), (1, 0, 100, 10));
    }
}
