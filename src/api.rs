use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    response::{Html, Json, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use std::fs::OpenOptions;
use std::io::Write;

fn log_debug(msg: &str) {
    eprintln!("{}", msg);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("server_debug.log")
    {
        let _ = writeln!(file, "{}", msg);
    }
}

use crate::game_state::{GameState, JoinError, JoinOutcome};
use crate::message::{GameMessage, PlayerCommand};
use crate::entity::EntityController;
use crate::consumable::Consumable;
use crate::game_object::schema;

pub type SharedState = Arc<Mutex<GameState>>;
pub type Tx = broadcast::Sender<String>;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct EntityData {
    pub id: String,
    pub object_id: String,  // Reference to GameObject (e.g., "orc", "player") - client looks up sprites from this
    pub x: usize,
    pub y: usize,
    pub controller: EntityController,
    pub current_health: u32,
    pub max_health: u32,
    pub attack: i32,
    pub defense: i32,
    pub crit_chance_percent: u32,
    pub crit_damage_percent: u32,
    pub facing_right: bool,  // true = facing right, false = facing left (needs mirroring)
    /// Actions per round in hundredths (110 = 1.1), shown in the Status panel
    pub speed: u32,
    /// Which of the object's sprites to draw (left out when it is the first)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub variant: usize,
    /// Gold carried (players), shown in the Status panel
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub gold: u32,
    /// A dwarf's level, the XP they have toward the next one, and how much that takes.
    /// Left out for monsters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_next: Option<u32>,
    /// Items carried: item object id -> copies (players; left out when empty)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub items: crate::items::Inventory,
    /// Canary saves left on this depth (left out at 0)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub canaries_left: u32,
    /// Burning, bleeding (stacks) and chilled, for the client to show
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub burning: bool,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub bleeding: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chilled: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ConsumableData {
    pub id: String,
    pub object_id: String,  // Reference to GameObject - client looks up sprites from this
    pub x: usize,
    pub y: usize,
    /// Which of the object's sprites to draw: bigger gold piles show more coins
    #[serde(default, skip_serializing_if = "is_zero")]
    pub variant: usize,
    /// Gold in the pile (0, and left out, for anything else)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub amount: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ChestData {
    pub id: String,
    pub object_id: String,  // Reference to GameObject (contains interactable data) - client looks up sprites from this
    pub open_object_id: Option<String>,  // Deprecated - no longer used
    pub x: usize,
    pub y: usize,
    pub is_open: bool,  // Current state: false = closed (sprites[0]), true = open (sprites[1])
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayerData {
    pub id: String,
    pub name: String,  // Display name (from GameObject or player_id)
    pub is_alive: bool,
    pub has_acted_this_turn: bool,  // Whether this player has taken their turn this round
    /// A monster is close: this dwarf takes turns (one action, then wait for the round).
    /// Otherwise they walk freely.
    pub in_fight: bool,
    pub away: bool,  // Disconnected but can still rejoin; does not hold up the turn
}

// Lightweight tile data for transmission (without sprites array)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TileData {
    pub walkable: bool,
    pub tile_id: String,  // GameObject ID for client-side sprite lookup
    /// Which of the object's sprites this tile shows (e.g. one of several floor stones).
    /// Left out when it is the first, to keep the map message small.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub variant: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GameUpdate {
    /// The tiles. Only sent when a client needs them: on joining, after a new map is
    /// generated, or on request. Clients keep the last map they got for `map_version`.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub map: Option<Vec<Vec<TileData>>>,
    pub map_version: u32,
    pub entities: Vec<EntityData>,  // All entities (player + AI)
    pub consumables: Vec<ConsumableData>,  // All consumables on the map
    pub chests: Vec<ChestData>,  // All chests on the map
    /// Vending machines: where, what they sell and for how much, and whether they're spent
    #[serde(default)]
    pub shops: Vec<crate::shop::Shop>,
    /// Tiles on fire, and how many rounds each has left
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fires: Vec<crate::items::FireTile>,
    pub players: Vec<PlayerData>,  // List of all players
    pub current_player_id: Option<String>,  // ID of the current player (for highlighting)
    pub width: usize,
    pub height: usize,
    pub messages: Vec<GameMessage>,  // Game messages (combat, level events, system)
    pub stairs_position: Option<(usize, usize)>,  // Position of stairs (goal)
    pub on_stairs: bool,  // Whether the current player is on stairs
    /// Which level the party is on (from 1), the last one, and the current one's name
    pub level: u32,
    pub final_level: u32,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub level_name: Option<String>,
    /// Who took the party down to this level, for the card between levels
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub descended_by: Option<String>,
    /// This level's boss, by name; its entity has the ID "boss"
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub boss_name: Option<String>,
    /// The party won; the victory screen shows `run`
    pub victory: bool,
    #[serde(default)]
    pub run: crate::game_state::RunStats,
    pub all_players_dead: bool,  // Whether all players are dead
    pub restart_confirmed: bool,  // Whether all players confirmed restart
    pub turn_phase: String,  // Current turn phase: "player" or "ai"
    pub current_turn: u32,  // Current turn number
    pub is_my_turn: bool,  // Whether it's the current player's turn (they haven't acted yet)
    /// The monster actions behind this update, in the order they happened, for clients to
    /// play one by one. Only in the broadcast that follows a monster phase.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub monster_steps: Vec<crate::ai::MonsterStep>,
}

/// Convert GameState to GameUpdate for a specific player
pub fn game_state_to_update(
    game: &GameState,
    player_id: Option<&str>,
    include_map: bool,
) -> GameUpdate {
    // Convert entities to EntityData
    let entities: Vec<EntityData> = game.entities.iter()
        .filter(|e| e.is_alive())  // Only send alive entities
        .map(|entity| {
            let is_player = entity.controller == EntityController::Player;
            EntityData {
                id: entity.id.clone(),
                object_id: entity.object_id.clone(),
                x: entity.x,
                y: entity.y,
                controller: entity.controller,
                current_health: entity.current_health,
                max_health: entity.max_health,
                attack: entity.attack,
                defense: entity.defense,
                // What the dwarf actually rolls, with the loaded die and count's tooth
                crit_chance_percent: (entity.crit_chance_percent
                    + crate::items::bonus_crit(entity, &game.object_registry)).min(100),
                crit_damage_percent: entity.crit_damage_percent,
                facing_right: entity.facing_right,
                speed: entity.effective_speed(),
                variant: entity.variant,
                gold: entity.gold,
                level: is_player.then_some(entity.level),
                xp: is_player.then_some(entity.xp),
                xp_next: is_player.then(|| game.progression.xp_to_next(entity.level)),
                items: entity.items.clone(),
                canaries_left: crate::items::canaries_left(entity, &game.object_registry),
                burning: entity.statuses.burn.is_some(),
                bleeding: entity.statuses.bleed.as_ref().map_or(0, |b| b.stacks),
                chilled: entity.statuses.chill.is_some(),
            }
        })
        .collect();
    
    // Convert consumables to ConsumableData
    let consumables: Vec<ConsumableData> = game.consumables.iter()
        .map(|consumable| {
            let sprite_count = game.object_registry.get_object(&consumable.object_id)
                .map(|obj| obj.get_sprites_vec().len())
                .unwrap_or(1);
            ConsumableData {
                id: consumable.id.clone(),
                object_id: consumable.object_id.clone(),
                x: consumable.x,
                y: consumable.y,
                variant: if consumable.amount > 0 { Consumable::gold_sprite(consumable.amount, sprite_count) } else { 0 },
                amount: consumable.amount,
            }
        })
        .collect();
    
    // Convert chests to ChestData
    let chests: Vec<ChestData> = game.chests.iter()
        .map(|chest| {
            ChestData {
                id: chest.id.clone(),
                object_id: chest.object_id.clone(),  // Chest object ID (contains interactable data)
                open_object_id: None,  // Deprecated - no longer used
                x: chest.x,
                y: chest.y,
                is_open: chest.is_open,  // Current state: false = closed (sprites[0]), true = open (sprites[1])
            }
        })
        .collect();
    
    // Check if current player is on stairs
    let on_stairs = if let Some(pid) = player_id {
        game.stairs_position.map_or(false, |(sx, sy)| {
            game.entities.iter().any(|e| e.id == pid && e.x == sx && e.y == sy)
        })
    } else {
        false
    };
    
    // Build players list
    let players: Vec<PlayerData> = game.entities.iter()
        .filter(|e| e.controller == EntityController::Player)
        .map(|entity| {
            let name = entity.display_name(&game.object_registry);
            
            // Check if this player has acted this turn
            let has_acted = game.players_acted_this_turn.contains(&entity.id);
            
            PlayerData {
                id: entity.id.clone(),
                name,
                is_alive: entity.is_alive(),
                has_acted_this_turn: has_acted,
                in_fight: game.in_fight(&entity.id),
                away: game.away.contains(&entity.id),
            }
        })
        .collect();
    
    // Whether the current player can act now: out of a fight always, in one until they've acted
    let is_my_turn = if let Some(pid) = player_id {
        game.turn_phase == crate::game_state::TurnPhase::PlayerPhase &&
        !(game.in_fight(pid) && game.players_acted_this_turn.contains(pid)) &&
        game.entities.iter().any(|e| e.id == pid && e.controller == EntityController::Player && e.is_alive())
    } else {
        false
    };
    
    // Convert tiles to lightweight format (without sprites array), only if asked
    let map: Option<Vec<Vec<TileData>>> = include_map.then(|| game.dungeon.tiles.iter()
        .map(|row| row.iter()
            .map(|tile| TileData {
                walkable: tile.walkable,
                tile_id: tile.tile_id.clone(),
                variant: tile.sprites.iter()
                    .position(|s| s.x == tile.sprite_x && s.y == tile.sprite_y)
                    .unwrap_or(0),
            })
            .collect())
        .collect());
    
    GameUpdate {
        map,
        map_version: game.map_version,
        entities,
        consumables,
        chests,
        shops: game.shops.clone(),
        fires: game.fires.clone(),
        players,
        current_player_id: player_id.map(|s| s.to_string()),
        width: game.dungeon.width,
        height: game.dungeon.height,
        messages: Vec::new(),
        stairs_position: game.stairs_position,
        on_stairs,
        level: game.level,
        final_level: game.final_level(),
        level_name: game.level_name(),
        descended_by: game.descended_by.clone(),
        boss_name: game.boss_name(),
        victory: game.victory,
        run: game.run.clone(),
        all_players_dead: game.are_all_players_dead(),
        restart_confirmed: false,
        turn_phase: match game.turn_phase {
            crate::game_state::TurnPhase::PlayerPhase => "player".to_string(),
            crate::game_state::TurnPhase::AIPhase => "ai".to_string(),
        },
        current_turn: game.current_turn,
        is_my_turn,
        monster_steps: Vec::new(),
    }
}

pub async fn index() -> Html<&'static str> {
    Html(include_str!("../client/index.html"))
}

pub async fn schema_endpoint() -> Json<schema::GameObjectSchema> {
    Json(schema::GameObjectSchema::generate())
}

/// The config the server loaded at startup, as JSON. The client builds its sprite lookup
/// from this, so it always matches the server's registries, and serving it never touches the file.
static STARTUP_CONFIG_JSON: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn set_startup_config(config: &crate::config::GameConfig) {
    let json = serde_json::to_string(config).expect("game config serializes to JSON");
    let _ = STARTUP_CONFIG_JSON.set(json);
}

/// Endpoint to get game config (for client-side sprite lookups)
pub async fn config_endpoint() -> impl axum::response::IntoResponse {
    let json = STARTUP_CONFIG_JSON.get().cloned().unwrap_or_else(|| "{}".to_string());
    ([(axum::http::header::CONTENT_TYPE, "application/json")], json)
}

pub async fn generate_map_endpoint(
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<GameUpdate>, (axum::http::StatusCode, String)> {
    // Load the current config from disk (the editor previews unsaved-to-server changes).
    // Never write the file here: a parse error must not replace the user's config with defaults.
    let config = crate::config::GameConfig::load("game_config.toml").map_err(|e| {
        (axum::http::StatusCode::INTERNAL_SERVER_ERROR, format!("Could not read game_config.toml: {}", e))
    })?;

    let tile_registry = crate::tile_registry::TileRegistry::load_from_config(&config);
    let object_registry = crate::game_object::GameObjectRegistry::load_from_config(&config);
    
    // Get level config if level parameter is provided
    let level_config = if let Some(level_str) = params.get("level") {
        if let Ok(level_num) = level_str.parse::<u32>() {
            log_debug(&format!("[MAP API] Looking for level {} in {} levels", level_num, config.levels.len()));
            let found = config.levels.iter().find(|l| l.level_number == level_num);
            if let Some(level) = found {
                log_debug(&format!("[MAP API] Found level {}: min_rooms={}, max_rooms={}", 
                    level.level_number, level.min_rooms, level.max_rooms));
            } else {
                log_debug(&format!("[MAP API] Level {} not found! Available levels: {:?}", 
                    level_num, config.levels.iter().map(|l| l.level_number).collect::<Vec<_>>()));
            }
            found
        } else {
            log_debug(&format!("[MAP API] Invalid level number: {}", level_str));
            None
        }
    } else {
        log_debug("[MAP API] No level parameter provided, using defaults");
        None
    };
    
    let mut game_state = if let Some(level) = level_config {
        // A game starts on level 1, so preview the chosen level as if it were the first
        let mut level = level.clone();
        level.level_number = 1;
        GameState::new_with_levels(tile_registry, object_registry, vec![level])
    } else {
        log_debug("[MAP API] Using default map generation (8-12 rooms)");
        GameState::new_with_registry(tile_registry, object_registry)
    };
    
    // Add a preview player for the map editor
    let preview_player_id = "preview_player".to_string();
    game_state.add_player(preview_player_id.clone());
    
    let mut update = game_state_to_update(&game_state, Some(&preview_player_id), true);
    
    // Check if preview player is on stairs
    update.on_stairs = game_state.stairs_position.map_or(false, |(sx, sy)| {
        game_state.entities.iter().any(|e| e.id == preview_player_id && e.x == sx && e.y == sy)
    });
    
    Ok(Json(update))
}

/// Send the current state to every client. `for_player` is the player whose command caused
/// the update (None for server-side events such as a disconnect or a restart).
fn broadcast_state(game: &mut GameState, tx: &Tx, for_player: Option<&str>, messages: Vec<GameMessage>) {
    broadcast_update(game, tx, for_player, messages, false);
}

/// Broadcast an update. The map goes along only if it changed since the last broadcast
/// (a new level); otherwise clients keep the one they have.
fn broadcast_update(
    game: &mut GameState,
    tx: &Tx,
    for_player: Option<&str>,
    messages: Vec<GameMessage>,
    restart_confirmed: bool,
) {
    let include_map = game.map_version != game.map_version_broadcast;
    let mut update = game_state_to_update(game, for_player, include_map);
    update.messages = messages;
    update.restart_confirmed = restart_confirmed;
    update.all_players_dead = game.are_all_players_dead();
    // Each monster phase is played once, by the broadcast right after it
    update.monster_steps = std::mem::take(&mut game.monster_steps);
    if let Ok(json) = serde_json::to_string(&update) {
        let _ = tx.send(json);
    }
    game.map_version_broadcast = game.map_version;
}

/// The full state, map included, for one client (on joining, or when it asks to resync).
fn full_state_json(game: &GameState, player_id: &str) -> Option<String> {
    let mut update = game_state_to_update(game, Some(player_id), true);
    update.all_players_dead = game.are_all_players_dead();
    serde_json::to_string(&update).ok()
}

/// How long the "YOU DIED" screen stays up before a party wipe starts the run over.
const RESTART_DELAY: std::time::Duration = std::time::Duration::from_secs(5);  // long enough to read the death screen

/// If every player is dead, start the run over from level 1 after a short pause and tell everyone.
fn schedule_restart_if_wiped(game: &mut GameState, state: &SharedState, tx: &Tx) {
    if !game.are_all_players_dead() || game.restart_pending {
        return;
    }
    game.restart_pending = true;
    let state = state.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        tokio::time::sleep(RESTART_DELAY).await;
        let mut game = state.lock().unwrap();
        if game.restart_pending {
            game.new_run();
            let msg = GameMessage::level_event("Everyone fell. The journey starts over from depth 1.".to_string());
            broadcast_state(&mut game, &tx, None, vec![msg]);
        }
    });
}

/// One game: its state and the channel its updates go out on.
/// Random id for this run of the server. A page that reconnects and sees a different one
/// knows the server was restarted, likely with new code, and reloads itself.
pub fn server_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(random_token)
}

pub struct Room {
    pub state: SharedState,
    pub tx: Tx,
}

/// Everything the HTTP handlers share: the open games, keyed by room code, and the config
/// new games are built from.
#[derive(Clone)]
pub struct AppState {
    pub rooms: Arc<Mutex<std::collections::HashMap<String, Arc<Room>>>>,
    pub config: Arc<crate::config::GameConfig>,
}

impl AppState {
    pub fn new(config: crate::config::GameConfig) -> Self {
        Self { rooms: Arc::new(Mutex::new(std::collections::HashMap::new())), config: Arc::new(config) }
    }

    /// The room with this code, created (with room for `capacity` players) if it doesn't exist.
    fn room(&self, code: &str, capacity: usize) -> Arc<Room> {
        let mut rooms = self.rooms.lock().unwrap();
        rooms.entry(code.to_string()).or_insert_with(|| {
            let mut game = GameState::new_with_levels(
                crate::tile_registry::TileRegistry::load_from_config(&self.config),
                crate::game_object::GameObjectRegistry::load_from_config(&self.config),
                self.config.levels.clone(),
            );
            game.progression = self.config.progression.clone();
            game.capacity = capacity;
            eprintln!("[ROOM] Created room {} for {} player(s)", code, capacity);
            let (tx, _rx) = broadcast::channel(100);
            Arc::new(Room { state: Arc::new(Mutex::new(game)), tx })
        }).clone()
    }

    /// Forget a room once nobody is in it any more.
    fn drop_room_if_empty(&self, code: &str) {
        let mut rooms = self.rooms.lock().unwrap();
        let empty = rooms.get(code).map_or(false, |room| room.state.lock().unwrap().player_count() == 0);
        if empty {
            rooms.remove(code);
            eprintln!("[ROOM] Closed room {}", code);
        }
    }
}

/// Room codes are 3-16 letters, digits or dashes, case-insensitive.
fn normalize_room_code(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_uppercase();
    let ok = (3..=16).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(code)
}

/// Rejoin tokens are random strings the browser makes up and keeps.
fn valid_token(token: &&String) -> bool {
    (16..=64).contains(&token.len()) && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn random_token() -> String {
    use rand::Rng;
    rand::thread_rng().sample_iter(&rand::distributions::Alphanumeric).take(32).map(char::from).collect()
}

fn control_json(kind: &str, fields: serde_json::Value) -> String {
    let mut msg = serde_json::json!({ "type": kind });
    if let (Some(obj), Some(extra)) = (msg.as_object_mut(), fields.as_object()) {
        obj.extend(extra.clone());
    }
    msg.to_string()
}

/// How long a disconnected player keeps their character and slot. REJOIN_GRACE_SECS overrides it.
fn rejoin_grace() -> std::time::Duration {
    let secs = std::env::var("REJOIN_GRACE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(120);
    std::time::Duration::from_secs(secs)
}

/// A player's connection ended. They stay in the game as "away" (not holding up turns) and can
/// rejoin with their token; if they don't within the grace period, they are removed.
fn connection_closed(app: &AppState, code: &str, room: &Arc<Room>, player_id: &str, epoch: u64) {
    {
        let mut game = room.state.lock().unwrap();
        let Some((name, mut messages)) = game.connection_lost(player_id, epoch) else {
            return;  // a newer connection already took this player over
        };
        eprintln!("[WS] {} ({}) disconnected from room {}", player_id, name, code);
        messages.insert(0, GameMessage::level_event(format!("{} disconnected.", name)));
        broadcast_state(&mut game, &room.tx, None, messages);
    }

    let app = app.clone();
    let code = code.to_string();
    let room = room.clone();
    let player_id = player_id.to_string();
    tokio::spawn(async move {
        tokio::time::sleep(rejoin_grace()).await;
        {
            let mut game = room.state.lock().unwrap();
            if let Some((name, mut messages)) = game.expire_if_away(&player_id, epoch) {
                eprintln!("[WS] {} ({}) left room {}", player_id, name, code);
                messages.insert(0, GameMessage::level_event(format!("{} left the game.", name)));
                broadcast_state(&mut game, &room.tx, None, messages);
                schedule_restart_if_wiped(&mut game, &room.state, &room.tx);
            }
        }
        app.drop_room_if_empty(&code);
    });
}

/// The server pings each client this often; a client that sends nothing back
/// (not even a pong) for CLIENT_TIMEOUT is treated as gone, e.g. after a laptop sleeps.
const PING_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);
const CLIENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// `/ws?room=CODE&token=TOKEN&players=N`: join (or create, for N players) the game with this code.
pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    axum::extract::State(app): axum::extract::State<AppState>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, app, params))
}

async fn handle_socket(socket: WebSocket, app: AppState, params: std::collections::HashMap<String, String>) {
    let (mut sender, mut receiver) = socket.split();

    let Some(code) = params.get("room").and_then(|r| normalize_room_code(r)) else {
        let msg = control_json("error", serde_json::json!({ "code": "bad_room", "message": "That room code isn't valid." }));
        let _ = sender.send(Message::Text(msg)).await;
        return;
    };
    let capacity = params.get("players").and_then(|p| p.parse::<usize>().ok()).unwrap_or(2).clamp(1, 4);
    let token = params.get("token").filter(valid_token).cloned().unwrap_or_else(random_token);
    let room = app.room(&code, capacity);
    let (state, tx) = (room.state.clone(), room.tx.clone());
    let mut rx = tx.subscribe();
    let (kick_tx, mut kick_rx) = tokio::sync::oneshot::channel::<()>();

    // Attach this connection to a player: their own character if the token is known, else a new one
    let joined = {
        let mut game = state.lock().unwrap();
        match game.join(&token) {
            Ok(outcome) => {
                let (player_id, epoch, rejoined) = match outcome {
                    JoinOutcome::New { player_id, epoch } => (player_id, epoch, false),
                    JoinOutcome::Rejoined { player_id, epoch } => (player_id, epoch, true),
                };
                // If this player was still connected elsewhere (another tab, or a dead
                // connection the server hasn't noticed yet), that connection is closed.
                if let Some(old) = game.kickers.insert(player_id.clone(), kick_tx) {
                    let _ = old.send(());
                }
                let welcome = control_json("welcome", serde_json::json!({
                    "room": code, "capacity": game.capacity, "player_id": player_id, "rejoined": rejoined,
                    "server": server_id(),
                }));
                let initial = full_state_json(&game, &player_id).unwrap_or_default();
                Some((player_id, epoch, rejoined, welcome, initial))
            }
            Err(JoinError::Full) => None,
        }
    };
    let Some((player_id, epoch, rejoined, welcome, initial_state)) = joined else {
        let msg = control_json("error", serde_json::json!({ "code": "full", "message": "This game is full." }));
        let _ = sender.send(Message::Text(msg)).await;
        return;
    };
    eprintln!("[WS] {} {} room {}", player_id, if rejoined { "rejoined" } else { "joined" }, code);

    if sender.send(Message::Text(welcome)).await.is_err() || sender.send(Message::Text(initial_state)).await.is_err() {
        connection_closed(&app, &code, &room, &player_id, epoch);
        return;
    }

    // Tell everyone already playing that someone joined or came back
    {
        let mut game = state.lock().unwrap();
        if let Some(name) = game.entities.iter().find(|e| e.id == player_id).map(|e| e.display_name(&game.object_registry)) {
            let text = if rejoined { format!("{} is back.", name) } else { format!("{} joined the game.", name) };
            broadcast_state(&mut game, &tx, None, vec![GameMessage::level_event(text)]);
        }
    }

    // Messages for this client only (a resync it asked for)
    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    // Send task: forward broadcast updates to this client and ping it regularly.
    let state_for_send = state.clone();
    let player_id_for_send = player_id.clone();
    let mut send_task = tokio::spawn(async move {
        let mut ping = tokio::time::interval(PING_INTERVAL);
        ping.tick().await;  // the first tick fires immediately
        loop {
            tokio::select! {
                msg = rx.recv() => match msg {
                    Ok(msg) => {
                        if sender.send(Message::Text(msg)).await.is_err() {
                            break;
                        }
                    }
                    // This client fell behind and missed some updates, possibly including a new
                    // map. Send it the full current state instead of the backlog.
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let full = {
                            let game = state_for_send.lock().unwrap();
                            full_state_json(&game, &player_id_for_send)
                        };
                        if let Some(full) = full {
                            if sender.send(Message::Text(full)).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                Some(msg) = direct_rx.recv() => {
                    if sender.send(Message::Text(msg)).await.is_err() {
                        break;
                    }
                },
                // A newer connection took this player over: tell this client, so it doesn't
                // reconnect and take the player back, then close.
                _ = &mut kick_rx => {
                    let msg = control_json("replaced", serde_json::json!({ "message": "You're playing this game in another tab or window." }));
                    let _ = sender.send(Message::Text(msg)).await;
                    let _ = sender.close().await;
                    break;
                },
                _ = ping.tick() => {
                    if sender.send(Message::Ping(Vec::new())).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Receive task: apply this client's commands. Anything from the client (including the
    // browser's automatic pong) counts as a sign of life; silence for CLIENT_TIMEOUT ends it.
    let player_id_clone = player_id.clone();
    let state_for_recv = state.clone();
    let tx_for_recv = tx.clone();
    let mut recv_task = tokio::spawn(async move {
        loop {
            let next = match tokio::time::timeout(CLIENT_TIMEOUT, receiver.next()).await {
                Ok(next) => next,
                Err(_) => {
                    eprintln!("[WS] {} sent nothing for {:?}; dropping the connection", player_id_clone, CLIENT_TIMEOUT);
                    break;
                }
            };
            match next {
                Some(Ok(Message::Text(text))) => {
                    if text == r#"{"action":"ping"}"# {
                        continue;
                    }
                    if let Ok(cmd) = serde_json::from_str::<PlayerCommand>(&text) {
                        let mut game = state_for_recv.lock().unwrap();
                        
                        // The client is missing the current map: send it the full state
                        if cmd.action == "resync" {
                            if let Some(full) = full_state_json(&game, &player_id_clone) {
                                let _ = direct_tx.send(full);
                            }
                            continue;
                        }
                        
                        let (combat_messages, restart_confirmed) = game.handle_command(&cmd, &player_id_clone);
                        broadcast_update(&mut game, &tx_for_recv, Some(&player_id_clone), combat_messages, restart_confirmed);
                        
                        // If that turn killed the last living player, restart after a short pause
                        schedule_restart_if_wiped(&mut game, &state_for_recv, &tx_for_recv);
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Err(e)) => {
                    log_debug(&format!("[WS] Error receiving message from {}: {:?}", player_id_clone, e));
                    break;
                }
                Some(Ok(_)) => {} // Ping, Pong, Binary: just proof the client is alive
            }
        }
    });

    // Whichever side ends first, stop the other; the player goes "away" unless replaced
    tokio::select! {
        _ = (&mut send_task) => recv_task.abort(),
        _ = (&mut recv_task) => send_task.abort(),
    };
    connection_closed(&app, &code, &room, &player_id, epoch);
}

pub fn create_default_config() -> crate::config::GameConfig {
    use crate::game_object::{GameObject, SpriteCoord};
    
    let mut objects = Vec::new();
    
    // Wall tiles (non-walkable)
    let mut wall_dirt_top = GameObject::new(
        "wall_dirt_top".to_string(),
        "Dirt Wall (Top)".to_string(),
        "tile".to_string(),
        false,
        0, 0,
    );
    wall_dirt_top.sprite_sheet = Some("tiles.png".to_string());
    objects.push(wall_dirt_top);
    
    let mut wall_dirt_side = GameObject::new(
        "wall_dirt_side".to_string(),
        "Dirt Wall (Side)".to_string(),
        "tile".to_string(),
        false,
        1, 0,
    );
    wall_dirt_side.sprite_sheet = Some("tiles.png".to_string());
    objects.push(wall_dirt_side);
    
    let mut wall_stone_top = GameObject::new(
        "wall_stone_top".to_string(),
        "Stone Wall (Top)".to_string(),
        "tile".to_string(),
        false,
        0, 1,
    );
    wall_stone_top.sprite_sheet = Some("tiles.png".to_string());
    objects.push(wall_stone_top);
    
    // Floor tiles (walkable) - with multiple sprite variations for randomization
    let mut floor_dark = GameObject::new(
        "floor_dark".to_string(),
        "Dark Floor".to_string(),
        "tile".to_string(),
        true,
        0, 6,
    )
    .with_sprites(vec![
        SpriteCoord { x: 0, y: 6 },  // 7.a - blank floor (dark grey)
    ]);
    floor_dark.sprite_sheet = Some("tiles.png".to_string());
    objects.push(floor_dark);
    
    let mut floor_stone = GameObject::new(
        "floor_stone".to_string(),
        "Stone Floor".to_string(),
        "tile".to_string(),
        true,
        1, 6,
    )
    .with_sprites(vec![
        SpriteCoord { x: 1, y: 6 },  // 7.b - floor stone 1
        SpriteCoord { x: 2, y: 6 },  // 7.c - floor stone 2
        SpriteCoord { x: 3, y: 6 },  // 7.d - floor stone 3
    ]);
    floor_stone.sprite_sheet = Some("tiles.png".to_string());
    objects.push(floor_stone);
    
    // Stairs (goal object - not a tile!)
    let mut stairs = GameObject::new(
        "stairs".to_string(),
        "Stairs Down".to_string(),
        "goal".to_string(),  // New type: "goal" instead of "tile"
        true,  // Walkable (players can step on it)
        0, 7,  // Default sprite - should be set via editor
    );
    stairs.sprite_sheet = Some("tiles.png".to_string());
    objects.push(stairs);
    
    // Character/Player
    let mut player = GameObject::new(
        "player".to_string(),
        "Player Character".to_string(),
        "character".to_string(),
        true,  // Characters can move
        0, 0,  // Default sprite - should be set via editor
    )
    .with_health(100);
    player.sprite_sheet = Some("rogues.png".to_string());
    player.attack = Some(10);
    objects.push(player);
    
    // Orc monster
    let mut orc = GameObject::new(
        "orc".to_string(),
        "Orc".to_string(),
        "character".to_string(),
        true,
        0, 0,  // Default sprite - should be set via editor
    )
    .with_health(50);
    orc.sprite_sheet = Some("rogues.png".to_string());
    orc.attack = Some(5);
    orc.monster = Some(true);
    objects.push(orc);
    
    // Stairs (goal)
    let mut stairs = GameObject::new(
        "stairs".to_string(),
        "Stairs Down".to_string(),
        "goal".to_string(),
        true,
        7, 16,  // Stairs sprite coordinates
    );
    stairs.sprite_sheet = Some("tiles.png".to_string());
    objects.push(stairs);
    
    // Health potion (consumable)
    let mut health_potion = GameObject::new(
        "health_potion".to_string(),
        "Health Potion".to_string(),
        "consumable".to_string(),
        true,
        0, 0,  // Default sprite - should be set via editor
    );
    health_potion.sprite_sheet = Some("tiles.png".to_string());
    health_potion.healing_power = Some(20);
    objects.push(health_potion);
    
    crate::config::GameConfig { 
        game_objects: objects,
        levels: Vec::new(),
        progression: Default::default(),
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_registry(
            crate::tile_registry::TileRegistry::load_from_config(&config),
            crate::game_object::GameObjectRegistry::load_from_config(&config),
        )
    }

    fn step(id: &str) -> crate::ai::MonsterStep {
        crate::ai::MonsterStep {
            entity_id: id.into(),
            kind: crate::ai::StepKind::Move,
            from: [1, 1],
            to: [2, 1],
            action_index: 0,
            speed: 110,
        }
    }

    #[test]
    fn monster_steps_go_out_once_with_the_next_broadcast() {
        let mut g = game();
        let (tx, mut rx) = broadcast::channel(4);
        g.monster_steps = vec![step("orc_1")];

        broadcast_state(&mut g, &tx, None, Vec::new());
        let first: serde_json::Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(first["monster_steps"][0]["entity_id"], "orc_1");
        assert_eq!(first["monster_steps"][0]["kind"], "move");
        assert!(g.monster_steps.is_empty());

        broadcast_state(&mut g, &tx, None, Vec::new());
        let second: serde_json::Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert!(second.get("monster_steps").is_none(), "nothing to replay: the field is left out");
    }
}
