use crate::dungeon::Dungeon;
use crate::tile_registry::TileRegistry;
use crate::game_object::GameObjectRegistry;
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::shop::{Shop, ShopItem, SHOP_CHANCE, SHOP_SLOTS};
use crate::message::{GameMessage, PlayerCommand};
use crate::map_generator::MapGenerator;
use crate::combat::{self, Fight, Kill};
use crate::ai::{process_ai_turns, MonsterStep, AGGRO_RANGE};
use crate::items::{self, Effect, FireTile};
use crate::config::{LevelConfig, Progression};
use crate::map_generator::BOSS_ID;

/// Player names: dwarves from the list in the Old Norse Völuspá. Each player gets a random
/// one that nobody else in the game has.
pub const DWARF_NAMES: &[&str] = &[
    "Austri", "Vestri", "Nordri", "Sudri", "Nori", "Oin", "Thrain", "Thorin", "Thror",
    "Regin", "Fili", "Kili", "Fundin", "Nali", "Vili", "Frar", "Loni", "Jari", "Draupnir",
    "Gloin", "Dori", "Ori", "Andvari", "Alf", "Yngvi", "Fjalar", "Frosti", "Durin", "Dvalin",
    "Bombor", "Bivor", "Bavor", "Anar", "Vindalf", "Hannar", "Ginnar", "Skirfir", "Har",
];

/// A random dwarf name not in `taken`. If every name is used, adds a number ("Thorin 2").
fn pick_dwarf_name(taken: &std::collections::HashSet<String>) -> String {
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

/// "a Match box", "an Ace of spades": the name with the article that goes in front of it
fn with_article(name: &str) -> String {
    let vowel = name.chars().next().map_or(false, |c| "AEIOUaeiou".contains(c));
    format!("{} {}", if vowel { "an" } else { "a" }, name)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TurnPhase {
    PlayerPhase,  // Players are taking their turns
    AIPhase,      // AI entities are taking their turns
}

pub struct GameState {
    pub dungeon: Dungeon,
    pub entities: Vec<Entity>,  // All entities (player + AI)
    pub consumables: Vec<Consumable>,  // All consumables on the map
    pub chests: Vec<Chest>,  // All chests on the map
    pub shops: Vec<Shop>,  // Vending machines on the map (0 or 1)
    pub tile_registry: TileRegistry,
    pub object_registry: GameObjectRegistry,
    pub stairs_position: Option<(usize, usize)>,  // Position of stairs (goal tile)
    pub restart_confirmations: std::collections::HashSet<String>,  // Players who confirmed they want to restart after death
    pub turn_phase: TurnPhase,  // Current phase of the turn
    pub players_acted_this_turn: std::collections::HashSet<String>,  // Players who have taken their turn this round
    /// Steps taken by dwarves out of any fight since the last monster phase. While nobody is
    /// in a fight, the monsters get a round once this reaches the number of active dwarves.
    pub free_moves: usize,
    pub current_turn: u32,  // Current turn number
    pub restart_pending: bool,  // A party wipe was detected and a restart is scheduled
    pub map_version: u32,  // Bumped whenever a new map is generated; clients only get the map when it changes
    pub map_version_broadcast: u32,  // The last map version broadcast to all clients
    pub capacity: usize,  // Most players this game takes (1 = solo)
    pub sessions: std::collections::HashMap<String, String>,  // Rejoin token -> player ID
    pub away: std::collections::HashSet<String>,  // Players whose connection dropped; kept for a while so they can rejoin
    pub connection_epoch: std::collections::HashMap<String, u64>,  // Bumped on every (re)connection of a player
    pub kickers: std::collections::HashMap<String, tokio::sync::oneshot::Sender<()>>,  // Closes a player's current connection
    /// Monster actions from the last monster phase, in order, waiting to go out with the next
    /// broadcast so clients can play them step by step. The broadcast takes them.
    pub monster_steps: Vec<MonsterStep>,
    /// Which level of the dungeon the party is on, from 1
    pub level: u32,
    /// Every level's config, from the game config. Empty means one level with default settings.
    pub levels: Vec<LevelConfig>,
    /// The party won: the boss is dead (or, with no boss, they took the last level's stairs).
    /// The game waits for someone to play again.
    pub victory: bool,
    /// The name of whoever took the party down to this level; None on level 1
    pub descended_by: Option<String>,
    /// Totals for this run, from level 1, for the victory screen
    pub run: RunStats,
    /// How dwarves earn XP and level up, from the game config
    pub progression: Progression,
    /// Tiles on fire (from the smoking sleepers)
    pub fires: Vec<FireTile>,
}

/// What a run added up to, across its levels.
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
    pub fn new_with_registry(tile_registry: TileRegistry, object_registry: GameObjectRegistry) -> Self {
        Self::new_with_levels(tile_registry, object_registry, Vec::new())
    }

    /// A game on level 1 of `levels` (see `level_config`).
    pub fn new_with_levels(tile_registry: TileRegistry, object_registry: GameObjectRegistry, levels: Vec<LevelConfig>) -> Self {
        let level_config = levels.iter().find(|l| l.level_number == 1).cloned();
        let (dungeon, entities, consumables, chests, stairs_pos) = 
            MapGenerator::generate_map(&tile_registry, &object_registry, level_config.as_ref());
        
        let mut game = Self {
            dungeon,
            entities,
            consumables,
            chests,
            shops: Vec::new(),
            tile_registry,
            object_registry,
            stairs_position: stairs_pos,
            restart_confirmations: std::collections::HashSet::new(),
            turn_phase: TurnPhase::PlayerPhase,
            players_acted_this_turn: std::collections::HashSet::new(),
            free_moves: 0,
            current_turn: 1,
            restart_pending: false,
            map_version: 1,
            map_version_broadcast: 1,
            capacity: usize::MAX,
            sessions: std::collections::HashMap::new(),
            away: std::collections::HashSet::new(),
            connection_epoch: std::collections::HashMap::new(),
            kickers: std::collections::HashMap::new(),
            monster_steps: Vec::new(),
            level: 1,
            levels,
            victory: false,
            descended_by: None,
            run: RunStats::default(),
            progression: Progression::default(),
            fires: Vec::new(),
        };
        game.maybe_place_shop();
        game
    }

    /// The config for level `n`, if the game config has one.
    pub fn level_config(&self, n: u32) -> Option<&LevelConfig> {
        self.levels.iter().find(|l| l.level_number == n)
    }

    /// The last level: the highest one in the config, or 1 if there are none.
    pub fn final_level(&self) -> u32 {
        self.levels.iter().map(|l| l.level_number).max().unwrap_or(1)
    }

    /// The name of the current level's boss, if it has one ("Orc Warchief").
    pub fn boss_name(&self) -> Option<String> {
        let id = self.level_config(self.level)?.boss.as_deref()?;
        Some(self.object_registry.get_object(id)?.name.clone())
    }

    /// The current level's name, for the card shown between levels.
    pub fn level_name(&self) -> Option<String> {
        self.level_config(self.level).and_then(|l| l.name.clone())
    }

    pub fn handle_command(&mut self, cmd: &PlayerCommand, player_id: &str) -> (Vec<GameMessage>, bool) {
        let mut messages = Vec::new();
        let mut restart_confirmed = false;
        
        // After a win the game waits for someone to play again; nothing else does anything
        if self.victory {
            if cmd.action == "play_again" {
                self.new_run();
                messages.push(GameMessage::level_event("A new journey into the dark begins.".to_string()));
            }
            return (messages, restart_confirmed);
        }

        // While everyone is dead the server has a restart scheduled; ignore commands until then
        if self.are_all_players_dead() {
            return (messages, restart_confirmed);
        }
        
        // Handle restart confirmation if present (allowed outside of turn)
        if let Some(true) = cmd.confirm_restart {
            if let Some(msg) = self.confirm_restart(player_id) {
                messages.push(msg);
                restart_confirmed = true;
            }
            return (messages, restart_confirmed);
        }
        
        // Handle stairs confirmation if present (allowed outside of turn)
        if let Some(true) = cmd.confirm_stairs {
            if let Some(msg) = self.confirm_stairs(player_id) {
                messages.push(msg);
            }
            return (messages, restart_confirmed);
        }
        
        // Buying from a shop doesn't use up the turn, so it's allowed whenever you're alive
        if cmd.action == "buy" {
            if let Some(msg) = self.buy(player_id, cmd.slot.unwrap_or(usize::MAX)) {
                messages.push(msg);
            }
            return (messages, restart_confirmed);
        }
        
        if self.turn_phase != TurnPhase::PlayerPhase {
            // Not player phase, ignore movement commands
            return (messages, restart_confirmed);
        }
        
        // A dwarf in a fight takes one action per round and then waits for the monsters.
        // Out of a fight they walk freely (see `in_fight`).
        let fighting = self.in_fight(player_id);
        if fighting && self.players_acted_this_turn.contains(player_id) {
            return (messages, restart_confirmed);
        }
        
        // Find the specific player entity by ID
        let player_idx = self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive());
        
        if let Some(idx) = player_idx {
            let (dx, dy) = match cmd.action.as_str() {
                "move_up" => (0, -1),
                "move_down" => (0, 1),
                "move_left" => (-1, 0),
                "move_right" => (1, 0),
                // Unknown actions do nothing and don't use up the turn
                _ => return (messages, restart_confirmed),
            };
            
            // Whether this command did something (moved, attacked or opened a chest).
            // Bumping into a wall, a teammate or the map edge doesn't use up the turn.
            let mut acted = false;
            
            // Check if there's an enemy at the target position
            let entity = &self.entities[idx];
            let new_x = (entity.x as i32 + dx) as usize;
            let new_y = (entity.y as i32 + dy) as usize;
            
            // A dwarf who already took their fight move this round (and stepped out of range
            // with it) can't step back into a fight before the round is over
            if self.players_acted_this_turn.contains(player_id) && self.monster_within_range(new_x, new_y) {
                return (messages, restart_confirmed);
            }
            
            // Check bounds
            if new_x < self.dungeon.width && new_y < self.dungeon.height {
                // Check if there's a closed chest at target position (highest priority)
                if let Some(chest_idx) = self.chests.iter().position(|c| c.x == new_x && c.y == new_y && !c.is_open) {
                    // Open chest instead of moving
                    let chest = &mut self.chests[chest_idx];
                    chest.is_open = true;
                    
                    // An item drops onto the chest's square (a potion if the config has no items)
                    let loot = items::random_item(&self.object_registry).or_else(|| {
                        use rand::seq::SliceRandom;
                        let potions: Vec<_> = self.object_registry.get_all_objects()
                            .into_iter()
                            .filter(|obj| obj.object_type == "consumable")
                            .collect();
                        potions.choose(&mut rand::thread_rng()).copied()
                    });
                    if let Some(loot) = loot {
                        let dropped_from = self.consumables.len();
                        self.consumables.push(Consumable::new(new_x, new_y, loot.id.clone()));
                        self.spread_drops(dropped_from);
                        messages.push(GameMessage::level_event("Chest opened!".to_string()));
                    }
                    acted = true;
                }
                // Check if there's an enemy (AI-controlled entity) at target position
                else if let Some(target_idx) = self.entities.iter().position(|e| {
                    e.id != entity.id && 
                    e.x == new_x && 
                    e.y == new_y && 
                    e.is_alive() &&
                    e.controller == EntityController::AI
                }) {
                    // Attack instead of moving
                    let dropped_from = self.consumables.len();
                    let mut fight = Fight::new(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
                    combat::melee(&mut fight, idx, target_idx);
                    let (fight_messages, kills) = fight.finish();
                    self.spread_drops(dropped_from);
                    messages.extend(fight_messages);
                    messages.extend(self.count_kills(kills));
                    acted = true;
                } else {
                    // No enemy or closed chest, try to move
                    // Check if there's a chest and if it's walkable in its current state
                    let can_move = if let Some(chest) = self.chests.iter().find(|c| c.x == new_x && c.y == new_y) {
                        // Check if chest is walkable in its current state
                        if let Some(chest_obj) = self.object_registry.get_object(&chest.object_id) {
                            chest_obj.get_interactable_walkable(chest.is_open)
                        } else {
                            // Chest object not found, default to not walkable if closed
                            chest.is_open
                        }
                    } else {
                        // No chest at this position, can move
                        true
                    };
                    
                    if can_move {
                        let before = (self.entities[idx].x, self.entities[idx].y);
                        self.move_entity(idx, dx, dy);
                        acted = (self.entities[idx].x, self.entities[idx].y) != before;
                        if acted {
                            self.maybe_leave_fire(idx, before);
                        }
                    }
                    
                    // Check if player stepped on a consumable
                    let new_x = self.entities[idx].x;
                    let new_y = self.entities[idx].y;
                    // A monster can leave gold and a potion on one tile, so take everything there.
                    while let Some(gold_idx) = self.consumables.iter().position(|c| c.x == new_x && c.y == new_y && c.amount > 0) {
                        let pile = self.consumables.remove(gold_idx);
                        self.entities[idx].gold += pile.amount;
                        messages.push(GameMessage::gold(
                            self.entities[idx].display_name(&self.object_registry),
                            self.entities[idx].id.clone(),
                            pile.amount,
                            [new_x, new_y],
                        ));
                    }
                    // Items go into the pack, every one on the tile
                    while let Some(item_idx) = self.consumables.iter().position(|c| {
                        c.x == new_x && c.y == new_y
                            && self.object_registry.get_object(&c.object_id).and_then(items::stats).is_some()
                    }) {
                        let item = self.consumables.remove(item_idx);
                        items::give(&mut self.entities[idx], &item.object_id, 1);
                        let player = &self.entities[idx];
                        let item_name = self.object_registry.get_object(&item.object_id).map(|o| o.name.clone()).unwrap_or(item.object_id.clone());
                        let copies = player.items.get(&item.object_id).copied().unwrap_or(1);
                        let name = player.display_name(&self.object_registry);
                        let text = if copies > 1 {
                            format!("{} picked up {} ({} now)", name, with_article(&item_name), copies)
                        } else {
                            format!("{} picked up {}", name, with_article(&item_name))
                        };
                        let float = if copies > 1 { format!("{} x{}", item_name, copies) } else { item_name.clone() };
                        messages.push(GameMessage::effect("item", text, name, player.id.clone(), [new_x, new_y], None, Some(&float), false));
                    }
                    if let Some(consumable_idx) = self.consumables.iter().position(|c| c.x == new_x && c.y == new_y) {
                        // Player stepped on a consumable - consume it
                        let consumable = &self.consumables[consumable_idx];
                        if let Some(consumable_obj) = self.object_registry.get_object(&consumable.object_id) {
                            if let Some(healing_power) = consumable_obj.healing_power {
                                // Heal the player
                                let old_health = self.entities[idx].current_health;
                                self.entities[idx].heal(healing_power);
                                let new_health = self.entities[idx].current_health;
                                let healed_amount = new_health - old_health;
                                
                                // Create a healing message
                                messages.push(GameMessage::healing(
                                    consumable_obj.name.clone(),
                                    self.entities[idx].display_name(&self.object_registry),
                                    healed_amount,
                                    new_health,
                                ));
                                
                                // Remove the consumable
                                self.consumables.remove(consumable_idx);
                            }
                        }
                    }
                    
                    // Check if player stepped on stairs
                    if let Some((stairs_x, stairs_y)) = self.stairs_position {
                        if new_x == stairs_x && new_y == stairs_y {
                            // Player stepped on stairs - they need to confirm
                            // This will be handled by the client showing a confirmation dialog
                            // For now, we just note that the player is on stairs
                        }
                    }
                }
            }
            
            if acted {
                if fighting || self.in_fight(player_id) {
                    // A fight move, or a step that walked into one: it's this dwarf's action for
                    // the round, and the monsters act once every dwarf in a fight has had theirs
                    self.players_acted_this_turn.insert(player_id.to_string());
                    messages.extend(self.advance_turn_if_ready());
                } else {
                    messages.extend(self.free_move());
                }
            }
        }
        
        (messages, restart_confirmed)
    }
    
    /// Whether this dwarf is in a fight: alive, with a living monster within AGGRO_RANGE (the
    /// range at which monsters start chasing). Dwarves in a fight take turns: one action each,
    /// then the monsters act. Everyone else walks freely.
    pub fn in_fight(&self, player_id: &str) -> bool {
        let Some(p) = self.entities.iter()
            .find(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive())
        else {
            return false;
        };
        self.monster_within_range(p.x, p.y)
    }

    /// Whether a living monster is within AGGRO_RANGE of (x, y)
    fn monster_within_range(&self, x: usize, y: usize) -> bool {
        self.entities.iter().any(|m| {
            m.controller == EntityController::AI && m.is_alive()
                && m.x.abs_diff(x).max(m.y.abs_diff(y)) <= AGGRO_RANGE
        })
    }

    /// Living dwarves who are connected: the ones whose moves the game waits on or counts.
    fn active_players(&self) -> Vec<String> {
        self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive() && !self.away.contains(&e.id))
            .map(|e| e.id.clone())
            .collect()
    }

    /// A dwarf out of any fight took a step. It doesn't wait for anyone. So the monsters far
    /// away still wander, they get a round once the free steps add up to one per active dwarf,
    /// unless a fight somewhere is already driving the rounds. Solo, that's every step.
    fn free_move(&mut self) -> Vec<GameMessage> {
        self.free_moves += 1;
        let active = self.active_players();
        let someone_fighting = active.iter().any(|p| self.in_fight(p));
        if !someone_fighting && self.free_moves >= active.len() {
            return self.monster_phase();
        }
        Vec::new()
    }

    /// If every dwarf in a fight has acted this round, let the monsters act and start the next
    /// round. Dwarves out of a fight and dwarves who are away (connection dropped) don't hold it
    /// up. Called after a dwarf acts and after one leaves, so a departure can't strand the others.
    pub fn advance_turn_if_ready(&mut self) -> Vec<GameMessage> {
        if self.players_acted_this_turn.is_empty() {
            return Vec::new();
        }
        let waiting_on_someone = self.active_players().iter()
            .any(|p| self.in_fight(p) && !self.players_acted_this_turn.contains(p));
        if waiting_on_someone {
            return Vec::new();
        }
        self.monster_phase()
    }

    /// The monsters act, and the next round starts.
    fn monster_phase(&mut self) -> Vec<GameMessage> {
        self.turn_phase = TurnPhase::AIPhase;
        let standing = self.living_players();
        let dropped_from = self.consumables.len();
        let mut fight = Fight::new(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
        // Burns and bleeds tick before the monsters move, so one may die before it swings
        combat::tick_statuses(&mut fight);
        let steps = process_ai_turns(&mut fight);
        combat::end_round(&mut fight);
        let (mut messages, kills) = fight.finish();
        self.spread_drops(dropped_from);
        self.run.falls += (standing - self.living_players()) as u32;
        messages.extend(self.count_kills(kills));
        self.monster_steps.extend(steps);
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.free_moves = 0;
        self.current_turn += 1;
        self.run.turns += 1;
        messages
    }

    /// Count the monsters a fight killed: the run's kill count, XP for the party, and the game
    /// won if one was the boss. Returns the level-up and victory messages.
    fn count_kills(&mut self, kills: Vec<Kill>) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        for kill in kills {
            self.run.kills += 1;
            let xp = self.object_registry.get_object(&kill.object_id).and_then(|o| o.xp).unwrap_or(0);
            messages.extend(self.award_xp(xp));
            if kill.entity_id == BOSS_ID && !self.victory {
                self.victory = true;
                let boss = self.object_registry.get_object(&kill.object_id).map(|o| o.name.clone()).unwrap_or(kill.object_id);
                messages.push(GameMessage::level_event(format!("The {} has fallen. You have beaten the dark!", boss)));
            }
        }
        messages
    }

    /// The smoking sleepers: the tile a player just stepped off may catch fire
    fn maybe_leave_fire(&mut self, idx: usize, (x, y): (usize, usize)) {
        let player = &self.entities[idx];
        let Some(h) = items::held(player, &self.object_registry, Effect::FireTrail) else { return };
        if !items::roll(h.chance(), items::luck(player, &self.object_registry)) {
            return;
        }
        let fire = FireTile {
            x,
            y,
            rounds: h.rounds(),
            damage: h.damage(),
            burn_rounds: h.stats.burn_rounds.unwrap_or(3),
            source: Some(player.id.clone()),
        };
        self.fires.retain(|f| (f.x, f.y) != (x, y));
        self.fires.push(fire);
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

    fn living_players(&self) -> usize {
        self.entities.iter().filter(|e| e.controller == EntityController::Player && e.is_alive()).count()
    }
    
    pub fn are_all_players_dead(&self) -> bool {
        let alive_players = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive())
            .count();
        alive_players == 0 && self.entities.iter().any(|e| e.controller == EntityController::Player)
    }
    
    pub fn confirm_restart(&mut self, player_id: &str) -> Option<GameMessage> {
        // Add player to restart confirmations
        self.restart_confirmations.insert(player_id.to_string());
        
        // Check if all players have confirmed
        let all_players: Vec<String> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .map(|e| e.id.clone())
            .collect();
        
        let all_confirmed = !all_players.is_empty() && all_players.iter().all(|pid| self.restart_confirmations.contains(pid));
        
        if all_confirmed {
            // Reset the game state
            self.new_run();
            return Some(GameMessage::level_event("Back to depth 1.".to_string()));
        }
        
        None
    }
    
    /// Start the run over: level 1, a new dungeon, every player back at full health with no gold.
    /// Names and sprites stay. Used after a party wipe and to play again after a win.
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

    /// Take the whole party down to the next level. Players keep their health, gold and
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
        self.restart_confirmations.clear();
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.free_moves = 0;
        self.current_turn = 1;
        self.monster_steps.clear();  // they happened on the old map

        let level_config = self.level_config(self.level).cloned();
        let (dungeon, mut monsters, consumables, chests, stairs_pos) =
            MapGenerator::generate_map(&self.tile_registry, &self.object_registry, level_config.as_ref());
        self.dungeon = dungeon;
        self.map_version += 1;
        self.consumables = consumables;
        self.chests = chests;
        self.shops.clear();
        self.fires.clear();
        self.stairs_position = stairs_pos;
        self.entities.clear();

        // The start: the first floor tile, the same spot the map generator keeps monsters off
        let start = (0..self.dungeon.height)
            .flat_map(|y| (0..self.dungeon.width).map(move |x| (x, y)))
            .find(|&(x, y)| self.dungeon.tiles[y][x].walkable)
            .unwrap_or((1, 1));
        for mut player in players {
            let (x, y) = self.spawn_spot_near(start);
            player.x = x;
            player.y = y;
            player.facing_right = true;
            player.energy = crate::entity::starting_energy();
            // Canaries are per depth, and nothing burns or bleeds down the stairs
            player.canaries_used = 0;
            player.statuses = Default::default();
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

    /// `start` if it's free, else the nearest free floor tile around it.
    fn spawn_spot_near(&self, start: (usize, usize)) -> (usize, usize) {
        let free = |x: usize, y: usize| {
            x < self.dungeon.width && y < self.dungeon.height
                && self.dungeon.tiles[y][x].walkable
                && !self.entities.iter().any(|e| e.x == x && e.y == y)
        };
        for r in 0..6usize {
            for y in start.1.saturating_sub(r)..=start.1 + r {
                for x in start.0.saturating_sub(r)..=start.0 + r {
                    if x.abs_diff(start.0).max(y.abs_diff(start.1)) == r && free(x, y) {
                        return (x, y);
                    }
                }
            }
        }
        start
    }

    /// A new player character from the "player" GameObject, at (0, 0), with full health.
    fn new_player_entity(&self, id: String) -> Option<Entity> {
        let t = self.object_registry.get_object("player")?;
        Some(Entity::new(
            id,
            0,
            0,
            "player".to_string(),
            t.attack.unwrap_or(10),
            t.defense.unwrap_or(0),
            t.attack_spread_percent.unwrap_or(20),
            t.crit_chance_percent.unwrap_or(0),
            t.crit_damage_percent.unwrap_or(150),
            t.health.unwrap_or(100),
            EntityController::Player,
        ))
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
        let start = (0..self.dungeon.height)
            .flat_map(|y| (0..self.dungeon.width).map(move |x| (x, y)))
            .find(|&(x, y)| self.dungeon.tiles[y][x].walkable);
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
                        || self.stairs_position.map_or(false, |s| near(s, (x, y), 1))
                        || start.map_or(false, |s| near(s, (x, y), 3));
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
        let all = self.object_registry.get_all_objects();
        let machine = all.iter().find(|o| o.object_type == "shop")?;
        // Anything with a price, picked by rarity (a potion counts as common), all different
        // while there are enough to choose from
        let for_sale: Vec<&crate::game_object::GameObject> = all.iter().copied().filter(|o| o.price.is_some()).collect();
        let rarity = |o: &crate::game_object::GameObject| items::stats(o).map_or(items::Rarity::Common, |s| s.rarity);
        let mut pool = for_sale.clone();
        let mut items: Vec<ShopItem> = Vec::new();
        for _ in 0..SHOP_SLOTS {
            if pool.is_empty() {
                pool = for_sale.clone();
            }
            let Some(pick) = items::pick_by_rarity(&pool, rarity) else { break };
            pool.retain(|o| o.id != pick.id);
            items.push(ShopItem { object_id: pick.id.clone(), price: pick.price.unwrap_or(0) });
        }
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

    /// Loot that just dropped (the consumables from index `from` on) lies side by side instead
    /// of in a heap: an item that landed where another already lies moves to the nearest free
    /// floor tile, reached by walking from where it fell, so it never ends up behind a wall.
    /// If there is no free tile close by it stays where it fell.
    fn spread_drops(&mut self, from: usize) {
        for i in from..self.consumables.len() {
            let (x, y) = (self.consumables[i].x, self.consumables[i].y);
            let heaped = self.consumables.iter().enumerate().any(|(j, c)| j != i && (c.x, c.y) == (x, y));
            if heaped {
                if let Some((nx, ny)) = self.free_drop_tile(x, y, i) {
                    self.consumables[i].x = nx;
                    self.consumables[i].y = ny;
                }
            }
        }
    }

    /// The nearest tile to (x, y), at most DROP_SPREAD steps away, that loot can lie on alone:
    /// walkable, with no other consumable (ignoring consumable `skip`), no closed chest, no
    /// living creature standing on it and not the stairs. Neighbours are tried in random order
    /// so drops don't always spill the same way.
    fn free_drop_tile(&self, x: usize, y: usize, skip: usize) -> Option<(usize, usize)> {
        use rand::seq::SliceRandom;
        const DROP_SPREAD: usize = 3;
        let free = |tx: usize, ty: usize| {
            !self.consumables.iter().enumerate().any(|(j, c)| j != skip && (c.x, c.y) == (tx, ty))
                && !self.chests.iter().any(|c| !c.is_open && (c.x, c.y) == (tx, ty))
                && !self.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (tx, ty))
                && self.stairs_position != Some((tx, ty))
        };
        let mut seen = std::collections::HashSet::from([(x, y)]);
        let mut ring = vec![(x, y)];
        let mut rng = rand::thread_rng();
        for _ in 0..DROP_SPREAD {
            let mut next = Vec::new();
            for &(cx, cy) in &ring {
                let mut dirs = [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)];
                dirs.shuffle(&mut rng);
                for (dx, dy) in dirs {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx < 0 || ny < 0 {
                        continue;
                    }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if self.dungeon.is_walkable(nx, ny) && seen.insert((nx, ny)) {
                        next.push((nx, ny));
                    }
                }
            }
            next.shuffle(&mut rng);
            if let Some(&spot) = next.iter().find(|&&(tx, ty)| free(tx, ty)) {
                return Some(spot);
            }
            ring = next;
        }
        None
    }

    /// `player_id` buys item `slot` from the unsold shop next to them, if they can afford it.
    /// The gold is paid, the shop is spent and the item drops onto its square (which can now be
    /// walked onto), the way a chest's does. Does nothing and returns None if any of that fails.
    pub fn buy(&mut self, player_id: &str, slot: usize) -> Option<GameMessage> {
        let p = self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive())?;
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
        let dropped_from = self.consumables.len();
        self.consumables.push(Consumable::new(x, y, item.object_id.clone()));
        self.spread_drops(dropped_from);
        let item_name = self.object_registry.get_object(&item.object_id).map(|o| o.name.clone()).unwrap_or(item.object_id);
        Some(GameMessage::level_event(format!(
            "{} bought {} for {} gold",
            self.entities[p].display_name(&self.object_registry),
            with_article(&item_name),
            item.price,
        )))
    }
    
    /// A player standing on the stairs chose to go down: the whole party goes with them.
    /// On the last level the stairs lead out, and that wins the game.
    pub fn confirm_stairs(&mut self, player_id: &str) -> Option<GameMessage> {
        let player = self.entities.iter()
            .find(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive())?;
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
    
    pub fn add_player(&mut self, player_id: String) -> Option<usize> {
        // Get player object template from registry - must have id "player"
        let player_obj = self.object_registry.get_object("player");
        
        if let Some(player_template) = player_obj {
            // Find spawn position: next to first player if exists, otherwise first walkable tile
            let mut spawn_x = 1;
            let mut spawn_y = 1;
            let mut found = false;
            
            // First, try to find an existing player to spawn next to
            if let Some(first_player) = self.entities.iter().find(|e| e.controller == EntityController::Player && e.is_alive()) {
                // Try to spawn adjacent to the first player
                let adjacent_positions = [
                    (first_player.x.wrapping_sub(1), first_player.y),     // Left
                    (first_player.x + 1, first_player.y),                // Right
                    (first_player.x, first_player.y.wrapping_sub(1)),    // Up
                    (first_player.x, first_player.y + 1),                // Down
                ];
                
                for (x, y) in adjacent_positions.iter() {
                    if *x < self.dungeon.width && *y < self.dungeon.height {
                        if self.dungeon.tiles[*y][*x].walkable {
                            // Check if position is occupied
                            let occupied = self.entities.iter().any(|e: &Entity| e.x == *x && e.y == *y && e.is_alive());
                            if !occupied {
                                spawn_x = *x;
                                spawn_y = *y;
                                found = true;
                                break;
                            }
                        }
                    }
                }
            }
            
            // If we didn't find a spot next to first player, find first available walkable tile
            if !found {
                for y in 0..self.dungeon.height {
                    for x in 0..self.dungeon.width {
                        if self.dungeon.tiles[y][x].walkable {
                            // Check if position is occupied
                            let occupied = self.entities.iter().any(|e: &Entity| e.x == x && e.y == y && e.is_alive());
                            if !occupied {
                                spawn_x = x;
                                spawn_y = y;
                                found = true;
                                break;
                            }
                        }
                    }
                    if found {
                        break;
                    }
                }
            }
            
            let max_health = player_template.health.unwrap_or(100);
            let attack = player_template.attack
                .or_else(|| {
                    player_template.properties
                        .get("attack")
                        .and_then(|s| s.parse::<i32>().ok())
                })
                .unwrap_or(10);
            
            let defense = player_template.defense
                .or_else(|| {
                    player_template.properties
                        .get("defense")
                        .and_then(|s| s.parse::<i32>().ok())
                })
                .unwrap_or(0);
            
            let attack_spread = player_template.attack_spread_percent
                .or_else(|| {
                    player_template.properties
                        .get("attack_spread_percent")
                        .and_then(|s| s.parse::<u32>().ok())
                })
                .unwrap_or(20);
            
            let crit_chance = player_template.crit_chance_percent
                .or_else(|| {
                    player_template.properties
                        .get("crit_chance_percent")
                        .and_then(|s| s.parse::<u32>().ok())
                })
                .unwrap_or(0);
            
            let crit_damage = player_template.crit_damage_percent
                .or_else(|| {
                    player_template.properties
                        .get("crit_damage_percent")
                        .and_then(|s| s.parse::<u32>().ok())
                })
                .unwrap_or(150);  // Default 150% crit damage
            
            // A random dwarf name that no other player in this game has
            let taken: std::collections::HashSet<String> = self.entities.iter()
                .filter(|e| e.controller == EntityController::Player)
                .filter_map(|e| e.name.clone())
                .collect();
            let name = pick_dwarf_name(&taken);
            // A dwarf sprite no other player in this game has, while there are enough
            let taken_variants: Vec<usize> = self.entities.iter()
                .filter(|e| e.controller == EntityController::Player)
                .map(|e| e.variant)
                .collect();
            let variant = pick_variant(player_template.get_sprites_vec().len(), &taken_variants);
            
            let mut player = Entity::new(
                player_id,
                spawn_x,
                spawn_y,
                player_template.id.clone(),
                attack,
                defense,
                attack_spread,
                crit_chance,
                crit_damage,
                max_health,
                EntityController::Player,
            );
            
            player.name = Some(name);
            player.variant = variant;
            let idx = self.entities.len();
            self.entities.push(player);
            Some(idx)
        } else {
            None
        }
    }
    
    /// Remove a player who disconnected. Returns their display name and any messages from the
    /// monsters' turn, or None if they were already gone. If everyone left was waiting on them,
    /// the turn advances and the monsters act.
    pub fn remove_player(&mut self, player_id: &str) -> Option<(String, Vec<GameMessage>)> {
        let idx = self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player)?;
        let name = self.entities[idx].display_name(&self.object_registry);
        self.entities.remove(idx);
        self.players_acted_this_turn.remove(player_id);
        self.restart_confirmations.remove(player_id);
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
    
    fn move_entity(&mut self, entity_idx: usize, dx: i32, dy: i32) {
        if entity_idx >= self.entities.len() {
            return;
        }
        
        // Update facing direction based on horizontal movement
        if dx > 0 {
            // Moving right
            self.entities[entity_idx].facing_right = true;
        } else if dx < 0 {
            // Moving left
            self.entities[entity_idx].facing_right = false;
        }
        // If dx == 0, keep current facing direction
        
        let entity = &self.entities[entity_idx];
        let new_x = entity.x as i32 + dx;
        let new_y = entity.y as i32 + dy;
        
        if new_x >= 0 && new_y >= 0 {
            let new_x = new_x as usize;
            let new_y = new_y as usize;
            
            // Check bounds
            if new_x >= self.dungeon.width || new_y >= self.dungeon.height {
                return;
            }
            
            // Check if tile is walkable
            if !self.dungeon.is_walkable(new_x, new_y) {
                return;
            }
            
            // Check if another entity is at that position (but allow attacking enemies)
            let entity_id = self.entities[entity_idx].id.clone();
            let occupied = self.entities.iter().any(|e| e.id != entity_id && e.x == new_x && e.y == new_y && e.is_alive());
            if occupied {
                return;
            }
            
            // Move the entity
            self.entities[entity_idx].x = new_x;
            self.entities[entity_idx].y = new_y;
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::PlayerCommand;

    fn game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_registry(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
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
        let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1, 0, 0, 0, 100, 1000, EntityController::AI);
        orc.current_health = 1000;
        g.entities.push(orc);
        let (messages, _) = g.handle_command(&cmd("move_down"), "a");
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
    fn unknown_action_does_nothing() {
        let mut g = game();
        g.add_player("a".into());
        let turn = g.current_turn;
        g.handle_command(&cmd("dance"), "a");
        assert_eq!(g.current_turn, turn);
    }

    /// Swap the map for a long empty hall (floor at x 1..=38, y 1..=3) holding only the
    /// players, moved to the given spots. No monsters, chests, loot, shop or stairs.
    fn hall(g: &mut GameState, spots: &[(&str, usize, usize)]) {
        use crate::tile::Tile;
        let (w, h) = (40, 5);
        let tiles = (0..h)
            .map(|y| (0..w).map(|x| Tile::new(x > 0 && y > 0 && x < w - 1 && y < h - 1, 0, 0)).collect())
            .collect();
        g.dungeon = Dungeon { width: w, height: h, tiles, rooms: Vec::new(), blocked: Default::default() };
        g.entities.retain(|e| e.controller == EntityController::Player);
        g.chests.clear();
        g.consumables.clear();
        g.shops.clear();
        g.stairs_position = None;
        for &(id, x, y) in spots {
            let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
            p.x = x;
            p.y = y;
        }
    }

    /// A monster at (x, y) that never acts. Any dwarf within AGGRO_RANGE of it is in a fight.
    fn lurker(g: &mut GameState, x: usize, y: usize) {
        let mut m = Entity::new(format!("lurker_{x}_{y}"), x, y, "orc".into(), 1, 0, 0, 0, 100, 1000, EntityController::AI);
        m.speed = 0;
        g.entities.push(m);
    }

    fn pos(g: &GameState, id: &str) -> (usize, usize) {
        let p = g.entities.iter().find(|e| e.id == id).unwrap();
        (p.x, p.y)
    }

    #[test]
    fn dwarves_out_of_a_fight_walk_without_waiting_for_each_other() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 20, 2)]);
        let turn = g.current_turn;
        for _ in 0..4 {
            g.handle_command(&cmd("move_right"), "a");
        }
        assert_eq!(pos(&g, "a"), (9, 2), "every step went through, with b standing still");
        assert!(!g.in_fight("a") && !g.in_fight("b"));
        assert_eq!(g.current_turn, turn + 2, "the monsters get a round per two free steps, one per dwarf");
    }

    #[test]
    fn solo_out_of_a_fight_every_step_is_a_round() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_right"), "a");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(g.current_turn, turn + 2);
    }

    #[test]
    fn dwarves_in_a_fight_take_turns() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 1)]);
        lurker(&mut g, 10, 2);
        assert!(g.in_fight("a") && g.in_fight("b"));
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (5, 3));
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(pos(&g, "a"), (5, 3), "one action per round in a fight");
        assert_eq!(g.current_turn, turn, "waiting on b");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1, "both acted: the monsters' turn, then a new round");
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(pos(&g, "a"), (5, 2));
    }

    #[test]
    fn a_dwarf_out_of_the_fight_does_not_hold_it_up_and_walks_meanwhile() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 30, 2), ("b", 3, 2)]);
        lurker(&mut g, 34, 2);
        let turn = g.current_turn;
        for _ in 0..3 {
            g.handle_command(&cmd("move_right"), "b");
        }
        assert_eq!(pos(&g, "b"), (6, 2), "b walks freely while a fights");
        assert_eq!(g.current_turn, turn, "a's fight drives the rounds, not b's walking");
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.current_turn, turn + 1, "a doesn't wait for b");
    }

    #[test]
    fn walking_into_range_is_your_first_fight_move() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 3, 2), ("b", 12, 2)]);
        lurker(&mut g, 9, 2);  // 6 from a, just out of range; b is already fighting it
        assert!(!g.in_fight("a") && g.in_fight("b"));
        let turn = g.current_turn;
        g.handle_command(&cmd("move_right"), "a");
        assert!(g.in_fight("a"));
        assert!(g.players_acted_this_turn.contains("a"), "the step counts as a's action this round");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (4, 2), "now a waits like everyone in the fight");
        g.handle_command(&cmd("move_left"), "b");
        assert_eq!(g.current_turn, turn + 1);
    }

    #[test]
    fn stepping_out_of_a_fight_frees_you_while_the_others_finish_the_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 9, 1)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_left"), "a");  // 6 away now: out of the fight
        assert!(!g.in_fight("a"));
        assert_eq!(g.current_turn, turn, "b still has to act");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!(pos(&g, "a"), (3, 2), "a walks on without waiting");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1);
    }

    #[test]
    fn a_dwarf_who_stepped_out_of_the_fight_cannot_step_back_in_that_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 9, 1)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_left"), "a");  // 6 away: out of the fight, a's move for the round
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (4, 2), "back into range would be a second fight move");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!(pos(&g, "a"), (3, 2), "walking on away from it is fine");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1);
        g.handle_command(&cmd("move_right"), "a");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (5, 2), "a new round: a may walk back in");
    }

    #[test]
    fn leaving_player_does_not_strand_the_others() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 2)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (5, 3));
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
        hall(&mut g, &[(a.as_str(), 5, 2), (b.as_str(), 6, 2)]);
        lurker(&mut g, 10, 2);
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
        let (messages, _) = g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!(player.gold, 5);
        assert!(g.consumables.iter().all(|c| (c.x, c.y) != (x, y + 1)), "everything on the tile was taken");
        let loot: Vec<_> = messages.iter().filter(|m| m.message_type == crate::message::MessageType::Loot).collect();
        assert_eq!(loot.len(), 2);
        assert!(loot.iter().all(|m| m.target_id.as_deref() == Some("a") && m.target_pos == Some([x, y + 1])));
    }

    #[test]
    fn a_monsters_gold_and_potion_land_on_different_tiles() {
        // The potion is a 25% chance, so kill orcs until one leaves both
        for _ in 0..400 {
            let mut g = game();
            g.add_player("a".into());
            let (x, y) = park_below_wall(&mut g, "a");
            let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1, 0, 0, 0, 100, 1000, EntityController::AI);
            orc.current_health = 1;
            g.entities.push(orc);
            g.handle_command(&cmd("move_down"), "a");
            if g.consumables.len() < 2 {
                continue;
            }
            let tiles: std::collections::HashSet<_> = g.consumables.iter().map(|c| (c.x, c.y)).collect();
            assert_eq!(tiles.len(), g.consumables.len(), "drops share a tile: {:?}", g.consumables);
            assert!(tiles.contains(&(x, y + 1)), "one drop stays where the orc fell");
            assert!(tiles.iter().all(|&(tx, ty)| g.dungeon.is_walkable(tx, ty) && (tx, ty) != (x, y)),
                "drops lie on free floor, not under the player: {:?}", tiles);
            return;
        }
        panic!("no orc dropped a potion in 400 kills");
    }

    #[test]
    fn a_drop_spills_onto_the_nearest_free_floor() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let below = (x, y + 1);
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 3));
        g.consumables.push(Consumable::new(below.0, below.1, "lesser_potion".into()));
        g.spread_drops(1);
        assert_eq!((g.consumables[0].x, g.consumables[0].y), below, "what was there first stays");
        let spot = (g.consumables[1].x, g.consumables[1].y);
        assert_ne!(spot, below);
        assert_ne!(spot, (x, y), "not under the player");
        assert!(g.dungeon.is_walkable(spot.0, spot.1));
        assert_eq!(spot.0.abs_diff(below.0) + spot.1.abs_diff(below.1), 1, "right next to it: {:?}", spot);
    }

    #[test]
    fn a_drop_with_nowhere_to_go_stays_put() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let below = (x, y + 1);
        // Wall in every tile around except the player's own
        for ty in below.1.saturating_sub(4)..=below.1 + 4 {
            for tx in below.0.saturating_sub(4)..=below.0 + 4 {
                if (tx, ty) != below && (tx, ty) != (x, y) {
                    g.dungeon.blocked.insert((tx, ty));
                }
            }
        }
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 3));
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 2));
        g.spread_drops(1);
        assert!(g.consumables.iter().all(|c| (c.x, c.y) == below));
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
        for item in items {
            let object = g.object_registry.get_object(&item.object_id).unwrap();
            assert_eq!(Some(item.price), object.price, "{:?}", item);
        }
        let mut ids: Vec<&str> = items.iter().map(|i| i.object_id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), items.len(), "three different things: {:?}", items);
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
        let (messages, _) = g.handle_command(&buy(0), "a");
        assert!(messages.is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 4);
        assert!(!g.shops[0].sold);
        assert!(!g.dungeon.is_walkable(shop.0, shop.1));
    }

    #[test]
    fn buying_pays_spends_the_shop_and_drops_the_item_on_it() {
        let (mut g, shop) = at_a_shop(7);
        g.shops[0].items[1] = ShopItem { object_id: "lesser_potion".into(), price: 5 };
        let (messages, _) = g.handle_command(&buy(1), "a");
        assert_eq!(messages.len(), 1);
        assert!(messages[0].text.contains("bought a Lesser Potion for 5 gold"), "{}", messages[0].text);
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 2);
        assert!(g.shops[0].sold);
        assert!(g.consumables.iter().any(|c| (c.x, c.y) == shop && c.object_id == "lesser_potion"));
        assert!(!g.players_acted_this_turn.contains("a"), "buying doesn't use up the turn");

        // One purchase per shop
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 50;
        assert!(g.handle_command(&buy(0), "a").0.is_empty());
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
        assert!(g.handle_command(&buy(0), "a").0.is_empty());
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
            assert_eq!(g.dungeon.blocked.len(), g.shops.len());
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
        serde_json::from_str(r#"{"action":"","confirm_stairs":true}"#).unwrap()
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

        let (messages, _) = g.handle_command(&confirm_stairs(), "a");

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
        let (messages, _) = g.handle_command(&confirm_stairs(), "b");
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
        let mut boss = crate::map_generator::MapGenerator::spawn_monster(boss, BOSS_ID.into(), x, y + 1);
        boss.current_health = 1;
        boss.defense = 0;
        g.entities.push(boss);

        let (messages, _) = g.handle_command(&cmd("move_down"), "a");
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
        let mut orc = crate::map_generator::MapGenerator::spawn_monster(orc, "orc_1".into(), x + 1, y + 1);  // next to where the dwarf steps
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
        let mut m = Entity::new("m_1".into(), x, y + 1, monster.into(), 1, 0, 0, 0, 100, 1, EntityController::AI);
        m.speed = 0;  // it never gets to hit back
        g.entities.push(m);
        let (messages, _) = g.handle_command(&cmd("move_down"), killer);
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

    // Items (see docs/design/items.md)

    #[test]
    fn the_config_has_all_17_items_and_each_has_a_price_and_a_description() {
        let g = game();
        let items: Vec<_> = g.object_registry.get_all_objects().into_iter().filter(|o| items::stats(o).is_some()).collect();
        assert_eq!(items.len(), 17);
        for item in items {
            assert!(item.price.is_some(), "{} has no price", item.id);
            assert!(!items::stats(item).unwrap().description.is_empty(), "{} has no description", item.id);
        }
    }

    #[test]
    fn stepping_on_an_item_picks_it_up_and_copies_stack() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.consumables.push(Consumable::new(x, y + 1, "match_box".into()));
        g.consumables.push(Consumable::new(x, y + 1, "match_box".into()));
        let (messages, _) = g.handle_command(&cmd("move_down"), "a");
        assert_eq!(player(&g, "a").items.get("match_box"), Some(&2));
        assert!(g.consumables.is_empty());
        assert_eq!(messages.iter().filter(|m| m.effect.as_deref() == Some("item")).count(), 2);
        assert!(messages.last().unwrap().text.contains("(2 now)"), "{}", messages.last().unwrap().text);
    }

    #[test]
    fn a_chest_drops_an_item() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.chests.push(crate::chest::Chest { id: "c".into(), x, y: y + 1, object_id: "chest_wood".into(), is_open: false });
        g.handle_command(&cmd("move_down"), "a");
        let loot = g.consumables.iter().find(|c| (c.x, c.y) == (x, y + 1)).expect("something dropped");
        assert!(g.object_registry.get_object(&loot.object_id).and_then(items::stats).is_some(), "{}", loot.object_id);
    }

    #[test]
    fn items_carry_down_the_stairs_and_canaries_come_back() {
        let mut g = levelled_game();
        g.add_player("a".into());
        let p = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
        items::give(p, "canary", 1);
        p.canaries_used = 1;
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 2);
        assert_eq!(player(&g, "a").items.get("canary"), Some(&1));
        assert_eq!(items::canaries_left(player(&g, "a"), &g.object_registry), 1);
    }

    #[test]
    fn a_new_run_starts_with_no_items() {
        let mut g = levelled_game();
        g.add_player("a".into());
        items::give(g.entities.iter_mut().find(|e| e.id == "a").unwrap(), "loaded_die", 3);
        g.new_run();
        assert!(player(&g, "a").items.is_empty());
    }

    #[test]
    fn smoking_sleepers_can_leave_the_tile_you_step_off_burning() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        // Ten pairs of sleepers: a 100% chance
        items::give(g.entities.iter_mut().find(|e| e.id == "a").unwrap(), "smoking_sleepers", 10);
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.fires.iter().map(|f| (f.x, f.y)).collect::<Vec<_>>(), vec![(x, y)]);
        // It burns down a round at a time: the end of this round took one
        assert_eq!(g.fires[0].rounds, 3);
    }

    #[test]
    fn a_monster_burning_to_death_gives_the_party_xp() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let mut m = Entity::new("m_1".into(), x + 3, y + 3, "orc".into(), 1, 0, 0, 0, 100, 2, EntityController::AI);
        m.speed = 0;
        m.statuses.burn = Some(items::Burn { damage: 5, rounds: 3, source: Some("a".into()) });
        g.entities.push(m);
        g.handle_command(&cmd("move_down"), "a");
        assert!(!g.entities.iter().find(|e| e.id == "m_1").unwrap().is_alive());
        assert_eq!(g.run.kills, 1);
        assert_eq!(player(&g, "a").xp, 3, "an orc's xp");
    }

}
