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

use crate::game_state::GameState;
use crate::message::{GameMessage, PlayerCommand};
use crate::entity::EntityController;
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
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ConsumableData {
    pub id: String,
    pub object_id: String,  // Reference to GameObject - client looks up sprites from this
    pub x: usize,
    pub y: usize,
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
}

// Lightweight tile data for transmission (without sprites array)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TileData {
    pub walkable: bool,
    pub tile_id: String,  // GameObject ID for client-side sprite lookup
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
    pub players: Vec<PlayerData>,  // List of all players
    pub current_player_id: Option<String>,  // ID of the current player (for highlighting)
    pub width: usize,
    pub height: usize,
    pub messages: Vec<GameMessage>,  // Game messages (combat, level events, system)
    pub stairs_position: Option<(usize, usize)>,  // Position of stairs (goal)
    pub on_stairs: bool,  // Whether the current player is on stairs
    pub level_complete: bool,  // Whether level is complete (all players confirmed)
    pub all_players_dead: bool,  // Whether all players are dead
    pub restart_confirmed: bool,  // Whether all players confirmed restart
    pub turn_phase: String,  // Current turn phase: "player" or "ai"
    pub current_turn: u32,  // Current turn number
    pub is_my_turn: bool,  // Whether it's the current player's turn (they haven't acted yet)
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
                crit_chance_percent: entity.crit_chance_percent,
                crit_damage_percent: entity.crit_damage_percent,
                facing_right: entity.facing_right,
            }
        })
        .collect();
    
    // Convert consumables to ConsumableData
    let consumables: Vec<ConsumableData> = game.consumables.iter()
        .map(|consumable| {
            ConsumableData {
                id: consumable.id.clone(),
                object_id: consumable.object_id.clone(),
                x: consumable.x,
                y: consumable.y,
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
            }
        })
        .collect();
    
    // Determine if it's the current player's turn
    let is_my_turn = if let Some(pid) = player_id {
        game.turn_phase == crate::game_state::TurnPhase::PlayerPhase &&
        !game.players_acted_this_turn.contains(pid) &&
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
            })
            .collect())
        .collect());
    
    GameUpdate {
        map,
        map_version: game.map_version,
        entities,
        consumables,
        chests,
        players,
        current_player_id: player_id.map(|s| s.to_string()),
        width: game.dungeon.width,
        height: game.dungeon.height,
        messages: Vec::new(),
        stairs_position: game.stairs_position,
        on_stairs,
        level_complete: false,
        all_players_dead: game.are_all_players_dead(),
        restart_confirmed: false,
        turn_phase: match game.turn_phase {
            crate::game_state::TurnPhase::PlayerPhase => "player".to_string(),
            crate::game_state::TurnPhase::AIPhase => "ai".to_string(),
        },
        current_turn: game.current_turn,
        is_my_turn,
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
        GameState::new_with_level(tile_registry, object_registry, Some(level))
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
    broadcast_update(game, tx, for_player, messages, false, false);
}

/// Broadcast an update. The map goes along only if it changed since the last broadcast
/// (a new level); otherwise clients keep the one they have.
fn broadcast_update(
    game: &mut GameState,
    tx: &Tx,
    for_player: Option<&str>,
    messages: Vec<GameMessage>,
    level_complete: bool,
    restart_confirmed: bool,
) {
    let include_map = game.map_version != game.map_version_broadcast;
    let mut update = game_state_to_update(game, for_player, include_map);
    update.messages = messages;
    update.level_complete = level_complete;
    update.restart_confirmed = restart_confirmed;
    update.all_players_dead = game.are_all_players_dead();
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

/// How long the "YOU DIED" screen stays up before a party wipe restarts the level.
const RESTART_DELAY: std::time::Duration = std::time::Duration::from_secs(3);

/// If every player is dead, restart the level after a short pause and tell everyone.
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
            game.restart_level();
            let msg = GameMessage::level_event("Everyone fell. A new dungeon awaits...".to_string());
            broadcast_state(&mut game, &tx, None, vec![msg]);
        }
    });
}

/// Remove a disconnected player, advance the turn if others were waiting on them, and tell everyone.
fn disconnect_player(state: &SharedState, tx: &Tx, player_id: &str) {
    let mut game = state.lock().unwrap();
    let Some((name, mut messages)) = game.remove_player(player_id) else {
        return;  // already removed by the other cleanup path
    };
    eprintln!("[WS] Removed player {} ({})", player_id, name);
    messages.insert(0, GameMessage::level_event(format!("{} left the game.", name)));
    broadcast_state(&mut game, tx, None, messages);
    schedule_restart_if_wiped(&mut game, state, tx);
}

/// The server pings each client this often; a client that sends nothing back
/// (not even a pong) for CLIENT_TIMEOUT is treated as gone, e.g. after a laptop sleeps.
const PING_INTERVAL: std::time::Duration = std::time::Duration::from_secs(10);
const CLIENT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

pub async fn websocket_handler(
    ws: WebSocketUpgrade,
    axum::extract::State((state, tx)): axum::extract::State<(SharedState, Tx)>,
) -> Response {
    ws.on_upgrade(|socket| handle_socket(socket, state, tx))
}

async fn handle_socket(socket: WebSocket, state: SharedState, tx: Tx) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = tx.subscribe();
    
    // Generate unique player ID for this connection
    use std::sync::atomic::{AtomicU64, Ordering};
    static PLAYER_COUNTER: AtomicU64 = AtomicU64::new(0);
    let player_id = format!("player_{}", PLAYER_COUNTER.fetch_add(1, Ordering::Relaxed));
    
    // Add new player entity to game state
    {
        let mut game = state.lock().unwrap();
        eprintln!("[WS] Adding new player: {}", player_id);
        let player_count_before = game.entities.iter()
            .filter(|e| e.controller == crate::entity::EntityController::Player)
            .count();
        eprintln!("[WS] Players before add: {}", player_count_before);
        game.add_player(player_id.clone());
        let player_count_after = game.entities.iter()
            .filter(|e| e.controller == crate::entity::EntityController::Player)
            .count();
        eprintln!("[WS] Players after add: {}", player_count_after);
    }

    // Prepare initial game state
    let initial_state = {
        let game = state.lock().unwrap();
        let json_str = full_state_json(&game, &player_id).unwrap_or_default();
        log_debug(&format!("[WS] Prepared initial game state for {}: {} bytes", player_id, json_str.len()));
        json_str
    };

    // Small delay to ensure WebSocket connection is fully established
    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    // Send initial state synchronously BEFORE spawning tasks to ensure it's sent
    log_debug(&format!("[WS] Sending initial state to {} synchronously", player_id));
    match sender.send(Message::Text(initial_state.clone())).await {
        Ok(_) => {
            log_debug(&format!("[WS] Successfully sent initial state to {}", player_id));
            match sender.flush().await {
                Ok(_) => {
                    log_debug(&format!("[WS] Successfully flushed initial state to {}", player_id));
                }
                Err(e) => {
                    log_debug(&format!("[WS] Failed to flush initial state to {}: {:?}", player_id, e));
                }
            }
        }
        Err(e) => {
            log_debug(&format!("[WS] Failed to send initial state to {}: {:?}", player_id, e));
        }
    }

    // Tell everyone already playing that someone joined (they don't otherwise see a join until the next move)
    {
        let mut game = state.lock().unwrap();
        if let Some(name) = game.entities.iter().find(|e| e.id == player_id).map(|e| e.display_name(&game.object_registry)) {
            broadcast_state(&mut game, &tx, None, vec![GameMessage::level_event(format!("{} joined the game.", name))]);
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
        log_debug(&format!("[WS] Starting receiver task for {}", player_id_clone));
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
                        
                        let (combat_messages, level_complete, restart_confirmed) = game.handle_command(&cmd, &player_id_clone);
                        broadcast_update(&mut game, &tx_for_recv, Some(&player_id_clone), combat_messages, level_complete, restart_confirmed);
                        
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

    // Whichever side ends first, stop the other and remove the player
    tokio::select! {
        _ = (&mut send_task) => recv_task.abort(),
        _ = (&mut recv_task) => send_task.abort(),
    };
    disconnect_player(&state, &tx, &player_id);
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
    }
}

