use crate::dungeon::Dungeon;
use crate::tile_registry::TileRegistry;
use crate::game_object::GameObjectRegistry;
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::shop::{Shop, ShopItem, SHOP_CHANCE, SHOP_SLOTS};
use crate::message::{GameMessage, PlayerCommand};
use crate::map_generator::MapGenerator;
use crate::combat::attack_entity;
use crate::ai::{process_ai_turns, MonsterStep};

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
    pub player_confirmations: std::collections::HashSet<String>,  // Players who confirmed they want to end level
    pub restart_confirmations: std::collections::HashSet<String>,  // Players who confirmed they want to restart after death
    pub turn_phase: TurnPhase,  // Current phase of the turn
    pub players_acted_this_turn: std::collections::HashSet<String>,  // Players who have taken their turn this round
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
        Self::new_with_level(tile_registry, object_registry, None)
    }
    
    pub fn new_with_level(tile_registry: TileRegistry, object_registry: GameObjectRegistry, level_config: Option<&crate::config::LevelConfig>) -> Self {
        let (dungeon, entities, consumables, chests, stairs_pos) = 
            MapGenerator::generate_map(&tile_registry, &object_registry, level_config);
        
        let mut game = Self {
            dungeon,
            entities,
            consumables,
            chests,
            shops: Vec::new(),
            tile_registry,
            object_registry,
            stairs_position: stairs_pos,
            player_confirmations: std::collections::HashSet::new(),
            restart_confirmations: std::collections::HashSet::new(),
            turn_phase: TurnPhase::PlayerPhase,
            players_acted_this_turn: std::collections::HashSet::new(),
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
        };
        game.maybe_place_shop();
        game
    }

    pub fn handle_command(&mut self, cmd: &PlayerCommand, player_id: &str) -> (Vec<GameMessage>, bool, bool) {
        let mut messages = Vec::new();
        let mut level_complete = false;
        let mut restart_confirmed = false;
        
        // While everyone is dead the server has a restart scheduled; ignore commands until then
        if self.are_all_players_dead() {
            return (messages, level_complete, restart_confirmed);
        }
        
        // Handle restart confirmation if present (allowed outside of turn)
        if let Some(true) = cmd.confirm_restart {
            if let Some(msg) = self.confirm_restart(player_id) {
                messages.push(msg);
                restart_confirmed = true;
            }
            return (messages, level_complete, restart_confirmed);
        }
        
        // Handle stairs confirmation if present (allowed outside of turn)
        if let Some(true) = cmd.confirm_stairs {
            if let Some(msg) = self.confirm_stairs(player_id) {
                messages.push(msg);
                level_complete = true;
            }
            return (messages, level_complete, restart_confirmed);
        }
        
        // Buying from a shop doesn't use up the turn, so it's allowed whenever you're alive
        if cmd.action == "buy" {
            if let Some(msg) = self.buy(player_id, cmd.slot.unwrap_or(usize::MAX)) {
                messages.push(msg);
            }
            return (messages, level_complete, restart_confirmed);
        }
        
        // For movement commands, check if it's the player's turn and they haven't acted yet
        // Check if it's the player's turn and they haven't acted yet
        if self.turn_phase != TurnPhase::PlayerPhase {
            // Not player phase, ignore movement commands
            return (messages, level_complete, restart_confirmed);
        }
        
        // Check if this player has already taken their turn
        if self.players_acted_this_turn.contains(player_id) {
            // Player already acted this turn, ignore command
            return (messages, level_complete, restart_confirmed);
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
                _ => return (messages, level_complete, restart_confirmed),
            };
            
            // Whether this command did something (moved, attacked or opened a chest).
            // Bumping into a wall, a teammate or the map edge doesn't use up the turn.
            let mut acted = false;
            
            // Check if there's an enemy at the target position
            let entity = &self.entities[idx];
            let new_x = (entity.x as i32 + dx) as usize;
            let new_y = (entity.y as i32 + dy) as usize;
            
            // Check bounds
            if new_x < self.dungeon.width && new_y < self.dungeon.height {
                // Check if there's a closed chest at target position (highest priority)
                if let Some(chest_idx) = self.chests.iter().position(|c| c.x == new_x && c.y == new_y && !c.is_open) {
                    // Open chest instead of moving
                    let chest = &mut self.chests[chest_idx];
                    chest.is_open = true;
                    
                    // Spawn a potion at the chest location
                    let potion_templates: Vec<&crate::game_object::GameObject> = self.object_registry.get_all_objects()
                        .into_iter()
                        .filter(|obj| obj.object_type == "consumable")
                        .collect();
                    
                    if !potion_templates.is_empty() {
                        use rand::Rng;
                        let mut rng = rand::thread_rng();
                        let potion_template = potion_templates[rng.gen_range(0..potion_templates.len())];
                        
                        let consumable = Consumable::new(new_x, new_y, potion_template.id.clone());
                        
                        self.consumables.push(consumable);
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
                    if let Some(msg) = attack_entity(&mut self.entities, idx, target_idx, &self.object_registry, &mut self.consumables) {
                        messages.push(msg);
                    }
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
                // Mark this player as having acted this turn, then run the monsters if everyone has
                self.players_acted_this_turn.insert(player_id.to_string());
                messages.extend(self.advance_turn_if_ready());
            }
        }
        
        (messages, level_complete, restart_confirmed)
    }
    
    /// If every living player has acted this turn, let the monsters act and start the next turn.
    /// Called after a player acts and after a player leaves, so a departure can't strand the others.
    pub fn advance_turn_if_ready(&mut self) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        // Players who are away (connection dropped) don't hold up the turn
        let alive_players: Vec<String> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive() && !self.away.contains(&e.id))
            .map(|e| e.id.clone())
            .collect();
        
        let all_players_acted = !alive_players.is_empty() &&
            alive_players.iter().all(|pid| self.players_acted_this_turn.contains(pid));
        
        if all_players_acted {
            self.turn_phase = TurnPhase::AIPhase;
            let (ai_messages, steps) = process_ai_turns(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables);
            messages.extend(ai_messages);
            self.monster_steps.extend(steps);
            self.turn_phase = TurnPhase::PlayerPhase;
            self.players_acted_this_turn.clear();
            self.current_turn += 1;
        }
        messages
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
            self.restart_level();
            return Some(GameMessage::level_event("Level restarted!".to_string()));
        }
        
        None
    }
    
    pub fn restart_level(&mut self) {
        // Save player IDs and names before clearing entities
        let players: Vec<(String, Option<String>, usize)> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .map(|e| (e.id.clone(), e.name.clone(), e.variant))
            .collect();
        self.restart_pending = false;
        
        // Clear confirmations
        self.player_confirmations.clear();
        self.restart_confirmations.clear();
        
        // Reset turn system
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.current_turn = 1;
        self.monster_steps.clear();  // they happened on the old map
        
        // Remove all entities, consumables, and chests
        self.entities.clear();
        self.consumables.clear();
        self.chests.clear();
        self.shops.clear();
        
        // Generate completely new map (dungeon, monsters, chests, consumables, stairs)
        // TODO: Use current level config when level system is implemented
        let (dungeon, mut new_entities, new_consumables, new_chests, stairs_pos) = 
            MapGenerator::generate_map(&self.tile_registry, &self.object_registry, None);
        
        self.dungeon = dungeon;
        self.map_version += 1;
        self.consumables = new_consumables;
        self.chests = new_chests;
        self.stairs_position = stairs_pos;
        
        // Find first player spawn position (from newly generated map)
        let mut player_x = 1;
        let mut player_y = 1;
        for y in 0..self.dungeon.height {
            for x in 0..self.dungeon.width {
                if self.dungeon.tiles[y][x].walkable {
                    player_x = x;
                    player_y = y;
                    break;
                }
            }
            if self.dungeon.tiles[player_y][player_x].walkable {
                break;
            }
        }
        
        // Re-add all players at the spawn location
        for (player_id, player_name, variant) in players {
            // Find spawn position next to first player if exists
            let spawn_pos = if let Some(first_player) = self.entities.iter()
                .find(|e| e.controller == EntityController::Player) {
                // Try to spawn adjacent to the first player
                let adjacent_positions = [
                    (first_player.x.wrapping_sub(1), first_player.y),
                    (first_player.x + 1, first_player.y),
                    (first_player.x, first_player.y.wrapping_sub(1)),
                    (first_player.x, first_player.y + 1),
                ];
                
                let mut found = false;
                let mut spawn_x = player_x;
                let mut spawn_y = player_y;
                
                for (x, y) in adjacent_positions.iter() {
                    if *x < self.dungeon.width && *y < self.dungeon.height {
                        if self.dungeon.tiles[*y][*x].walkable {
                            let occupied = self.entities.iter().any(|e| e.x == *x && e.y == *y);
                            if !occupied {
                                spawn_x = *x;
                                spawn_y = *y;
                                found = true;
                                break;
                            }
                        }
                    }
                }
                
                if found {
                    (spawn_x, spawn_y)
                } else {
                    (player_x, player_y)
                }
            } else {
                (player_x, player_y)
            };
            
            // Add player at spawn position
            if let Some(player_template) = self.object_registry.get_object("player") {
                use crate::entity::Entity;
                let player_entity = Entity::new(
                    player_id.clone(),
                    spawn_pos.0,
                    spawn_pos.1,
                    "player".to_string(),
                    player_template.attack.unwrap_or(10),
                    player_template.defense.unwrap_or(0),
                    player_template.attack_spread_percent.unwrap_or(20),
                    player_template.crit_chance_percent.unwrap_or(0),
                    player_template.crit_damage_percent.unwrap_or(150),
                    player_template.health.unwrap_or(100),
                    EntityController::Player,
                );
                let mut player_entity = player_entity;
                player_entity.name = player_name;
                player_entity.variant = variant;
                self.entities.push(player_entity);
            }
        }
        
        // Add the monsters from the generated map, except any on or next to a player's spawn
        let spawns: Vec<(usize, usize)> = self.entities.iter().map(|e| (e.x, e.y)).collect();
        new_entities.retain(|m| !spawns.iter().any(|&(px, py)| px.abs_diff(m.x) <= 1 && py.abs_diff(m.y) <= 1));
        self.entities.extend(new_entities);
        self.maybe_place_shop();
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
        use rand::seq::SliceRandom;
        let all = self.object_registry.get_all_objects();
        let machine = all.iter().find(|o| o.object_type == "shop")?;
        let for_sale: Vec<ShopItem> = all.iter()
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
        self.consumables.push(Consumable::new(x, y, item.object_id.clone()));
        let item_name = self.object_registry.get_object(&item.object_id).map(|o| o.name.clone()).unwrap_or(item.object_id);
        Some(GameMessage::level_event(format!(
            "{} bought a {} for {} gold",
            self.entities[p].display_name(&self.object_registry),
            item_name,
            item.price,
        )))
    }
    
    pub fn confirm_stairs(&mut self, player_id: &str) -> Option<GameMessage> {
        // Add player to confirmations
        self.player_confirmations.insert(player_id.to_string());
        
        // Check if all players have confirmed
        let all_players: Vec<String> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive())
            .map(|e| e.id.clone())
            .collect();
        
        let all_confirmed = all_players.iter().all(|pid| self.player_confirmations.contains(pid));
        
        if all_confirmed {
            return Some(GameMessage::level_event("Level complete! All players confirmed. Preparing next level...".to_string()));
        }
        
        None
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
        self.player_confirmations.remove(player_id);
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
        let (messages, _, _) = g.handle_command(&cmd("move_down"), "a");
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
            g.restart_level();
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
        let (messages, _, _) = g.handle_command(&cmd("move_down"), "a");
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
        g.restart_level();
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
        let (messages, _, _) = g.handle_command(&buy(0), "a");
        assert!(messages.is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 4);
        assert!(!g.shops[0].sold);
        assert!(!g.dungeon.is_walkable(shop.0, shop.1));
    }

    #[test]
    fn buying_pays_spends_the_shop_and_drops_the_item_on_it() {
        let (mut g, shop) = at_a_shop(7);
        let (messages, _, _) = g.handle_command(&buy(1), "a");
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
            g.restart_level();
            assert!(g.shops.len() <= 1);
            assert_eq!(g.dungeon.blocked.len(), g.shops.len());
            seen[g.shops.len()] += 1;
        }
        assert!(seen[0] > 0 && seen[1] > 0, "sometimes a shop, sometimes not: {:?}", seen);
    }
}

