use axum::{
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    response::{Html, Json, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

use crate::game_state::{GameState, GoneForGood, JoinError, JoinOutcome, RejoinWaits, TurnPhase, WaitingRun};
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
    /// Items that broke (a canary that saved you), to show greyed out (left out when empty)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub broken_items: crate::items::Inventory,
    /// Burning, bleeding (stacks) and chilled, for the client to show
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub burning: bool,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub bleeding: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chilled: bool,
    /// A monster sleeping in an alcove (see `Entity::asleep`)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asleep: bool,
    /// Knocked silly by a skill: it loses its next action
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stunned: bool,
    /// A monster whose chop is ready: its next blow leaves a dwarf bleeding, and its cleaver glints
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chop_ready: bool,
    /// What a monster has warned it does next round: the squares a trunk or shears will hit, or a rage
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<crate::entity::Warning>,
    /// A hound with nowhere to run
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cornered: bool,
    /// A brass gardener with its shears stuck: it does nothing next round
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jammed: bool,
    /// The skill this dwarf has learned (left out until they learn one)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<crate::entity::Skill>,
    /// Fight rounds before this dwarf can toss or slam again (left out when ready)
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub toss_cooldown: u32,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub slam_cooldown: u32,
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
    pub object_id: String,  // Reference to GameObject - client looks up sprites from this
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
    pub idle: bool,  // Has held up the fight so long that whoever is waiting may skip them
    pub skipped: bool,  // Was skipped for that; does not hold up the turn until they do something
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

/// The game as every client in a room sees it. The same update goes to all of them, so
/// nothing in it is about one particular player: each client knows its own ID from the
/// welcome message and works out the rest (whose turn, who is on the stairs) itself.
#[derive(Serialize, Debug, Clone)]
pub struct GameUpdate {
    /// The tiles. Only sent when a client needs them: on joining, after a new map is
    /// generated, or on request. Clients keep the last map they got for `map_version`.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub map: Option<Vec<Vec<TileData>>>,
    pub map_version: u32,
    /// Changes to this map since it was made (walls punched through): the map comes again
    /// with each, but it's still the same depth
    pub map_edits: u32,
    pub entities: Vec<EntityData>,  // All entities (player + AI)
    pub consumables: Vec<ConsumableData>,  // All consumables on the map
    pub chests: Vec<ChestData>,  // All chests on the map
    /// Vending machines, gambling machines, shrines, anvils, dummies and wardrums: where, which kind, what they
    /// offer, a gambling machine's next price, and whether they're spent. A client names one
    /// by its index here.
    #[serde(default)]
    pub features: Vec<crate::feature::Feature>,
    /// Tiles on fire, and how many rounds each has left
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fires: Vec<crate::items::FireTile>,
    /// Brambles in the way, and how many rounds before each wilts
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brambles: Vec<crate::dungeon::Bramble>,
    pub players: Vec<PlayerData>,  // List of all players
    pub width: usize,
    pub height: usize,
    pub messages: Vec<GameMessage>,  // Game messages (combat, level events, system)
    pub stairs_position: Option<(usize, usize)>,  // Position of stairs (goal)
    /// Walls with a sealed alcove behind them, which a dwarf can punch through. The client
    /// draws cracks on them; what lies behind stays rock on the map until one is opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cracked_walls: Vec<(usize, usize)>,
    /// Which level the party is on (from 1), the last one, and the current one's name
    pub level: u32,
    pub final_level: u32,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub level_name: Option<String>,
    /// The `id` of the location this depth is in, whose walls, light and growth the client
    /// draws (`locations` in the config)
    #[serde(default)]
    pub location: String,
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
    /// Everyone fell; the game waits for someone to play again
    pub all_players_dead: bool,
    /// What the party didn't get to see, for the death screen. Only once everyone has fallen.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub beyond: Option<String>,
    /// Most players this game takes. 1 is a solo game, until its player invites a friend.
    pub capacity: usize,
    /// "player" or "ai". Each client works out whether it is its own turn from `players`.
    pub turn_phase: TurnPhase,
    pub current_turn: u32,
    /// The monster actions behind this update, in the order they happened, for clients to
    /// play one by one. Only in the broadcast that follows a monster phase.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub monster_steps: Vec<crate::ai::MonsterStep>,
}

/// The update for everyone in `game`'s room, with the tiles if `include_map`.
pub fn game_state_to_update(game: &GameState, include_map: bool) -> GameUpdate {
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
                broken_items: entity.broken_items.clone(),
                burning: entity.statuses.burn.is_some(),
                bleeding: entity.statuses.bleed.as_ref().map_or(0, |b| b.stacks),
                chilled: entity.statuses.chill.is_some(),
                asleep: entity.asleep,
                stunned: entity.statuses.stunned,
                chop_ready: !entity.asleep && entity.cooldowns.chop == 0
                    && game.object_registry.get_object(&entity.object_id).is_some_and(|o| o.chop_cooldown.is_some()),
                warning: entity.warned.clone(),
                cornered: entity.cornered,
                jammed: entity.jammed,
                skill: entity.skill,
                toss_cooldown: entity.cooldowns.toss,
                slam_cooldown: entity.cooldowns.slam,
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
                object_id: chest.object_id.clone(),
                x: chest.x,
                y: chest.y,
                is_open: chest.is_open,
            }
        })
        .collect();
    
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
                away: game.away.contains_key(&entity.id),
                idle: game.is_idle(&entity.id),
                skipped: game.skipped.contains(&entity.id),
            }
        })
        .collect();
    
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
        map_edits: game.map_edits,
        entities,
        consumables,
        chests,
        features: game.features.clone(),
        fires: game.fires.clone(),
        brambles: game.dungeon.brambles.clone(),
        players,
        width: game.dungeon.width,
        height: game.dungeon.height,
        messages: Vec::new(),
        stairs_position: game.stairs_position,
        cracked_walls: game.dungeon.secrets.iter().map(|s| s.wall).collect(),
        level: game.level,
        final_level: game.final_level(),
        level_name: game.level_name(),
        location: game.location().id,
        descended_by: game.descended_by.clone(),
        boss_name: game.boss_name(),
        victory: game.victory,
        run: game.run.clone(),
        all_players_dead: game.are_all_players_dead(),
        beyond: game.beyond(),
        capacity: game.capacity,
        turn_phase: game.turn_phase,
        current_turn: game.current_turn,
        monster_steps: Vec::new(),
    }
}

/// The game's page. Its link preview says what the game is, or, for a link to a game with a
/// seat still free, that a friend is waiting (see `share`). A solo game's address, or a game
/// that's full or over, gets the plain preview: it would be promising a seat nobody has.
pub async fn index(
    axum::extract::State(app): axum::extract::State<AppState>,
    host: Option<axum::extract::Host>,
    uri: axum::http::Uri,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
    headers: axum::http::HeaderMap,
) -> Response {
    if let Some(elsewhere) = crate::share::send_to_public_address(host.as_ref(), &uri) {
        return elsewhere;
    }
    let invite = params.get("room").and_then(|r| normalize_room_code(r)).filter(|code| app.has_free_seat(code));
    let site = crate::share::game_url(host.as_ref().map(|h| h.0.as_str()), &headers);
    axum::response::IntoResponse::into_response(Html(crate::share::fill(page(), &site, invite.as_deref())))
}

/// The game a browser was last in, and the rejoin token it kept for it
#[derive(Deserialize)]
pub struct LastGame {
    room: String,
    token: String,
}

/// Whether the run a browser last played still waits for it, for the start screen's Continue
/// button: the run, or null. A POST, so the token stays out of addresses and logs.
pub async fn waiting_run_endpoint(
    axum::extract::State(app): axum::extract::State<AppState>,
    Json(last): Json<LastGame>,
) -> Json<Option<WaitingRun>> {
    Json(normalize_room_code(&last.room).and_then(|code| app.waiting_run(&code, &last.token)))
}

/// The page with the build written into its corner, so a player who meets a bug can say
/// which version they met it in, and the game's folder as the page's base, so its scripts,
/// pictures and game are found next to it wherever the server put it.
fn page() -> &'static str {
    static PAGE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    PAGE.get_or_init(|| page_in_folder(&page_with_version(version()), crate::share::base_path()))
}

fn page_in_folder(page: &str, base: &str) -> String {
    page.replace("{{BASE_PATH}}", base)
}

/// Which build this server is, as the page's corner shows it. Worked out once; `main` asks
/// for it at startup, so the first player never waits on git.
pub fn version() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VERSION.get_or_init(|| version_label(running_commit().as_deref()))
}

fn page_with_version(version: &str) -> String {
    include_str!("../client/index.html").replace("{{VERSION}}", version)
}

/// The commit this server is running. Railway names the commit it deployed in
/// `RAILWAY_GIT_COMMIT_SHA`; a server run from a checkout takes the commit the checkout is
/// on as it starts, which is the one `cargo run` just built, uncommitted edits aside.
fn running_commit() -> Option<String> {
    std::env::var("RAILWAY_GIT_COMMIT_SHA").ok().or_else(|| {
        let out = std::process::Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    })
}

/// "v0.1.0 · d187e78": the crate's version, then the commit shortened the way GitHub shows
/// it. Just the version when the commit is unknown.
fn version_label(commit: Option<&str>) -> String {
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    match commit.map(|c| c.trim().chars().take(7).collect::<String>()) {
        Some(short) if !short.is_empty() => format!("{version} · {short}"),
        _ => version,
    }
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
    
    // Preview the chosen level (or default settings) as if it were the first: a game starts there
    let levels: Vec<crate::config::LevelConfig> = params.get("level")
        .and_then(|l| l.parse::<u32>().ok())
        .and_then(|n| config.levels.iter().find(|l| l.level_number == n))
        .map(|level| vec![crate::config::LevelConfig { level_number: 1, ..level.clone() }])
        .unwrap_or_default();
    let mut game_state = GameState::new_with_levels(tile_registry, object_registry, levels, config.locations.clone());
    // A preview player shows where the party would start
    game_state.add_player("preview_player".to_string());
    let update = game_state_to_update(&game_state, true);
    Ok(Json(update))
}

/// Send the current state and `messages` to every client in the room. The map goes along
/// only if it changed since the last broadcast (a new depth); otherwise clients keep theirs.
fn broadcast_state(game: &mut GameState, tx: &Tx, messages: Vec<GameMessage>) {
    let include_map = (game.map_version, game.map_edits) != game.map_broadcast;
    let mut update = game_state_to_update(game, include_map);
    update.messages = messages;
    // Each monster phase is played once, by the broadcast right after it
    update.monster_steps = std::mem::take(&mut game.monster_steps);
    if let Ok(json) = serde_json::to_string(&update) {
        crate::recorder::state(game, &json);
        let _ = tx.send(json);
    }
    game.map_broadcast = (game.map_version, game.map_edits);
}

/// The full state, map included, for one client (on joining, or when it asks to resync).
pub fn full_state_json(game: &GameState) -> Option<String> {
    serde_json::to_string(&game_state_to_update(game, true)).ok()
}

/// If a fight has started waiting for someone, look again once they've had their time, and if
/// it is still waiting tell everyone, so the dwarf left waiting is offered to go on without them.
fn watch_for_idle(game: &mut GameState, state: &SharedState, tx: &Tx) {
    if !game.time_waits() {
        return;
    }
    let limit = game.idle_limit();
    let state = state.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        tokio::time::sleep(limit).await;
        let mut game = state.lock().unwrap();
        if game.entities.iter().any(|e| game.is_idle(&e.id)) {
            broadcast_state(&mut game, &tx, Vec::new());
        }
    });
}

/// Random id for this run of the server. A page that reconnects and sees a different one
/// knows the server was restarted, likely with new code, and reloads itself.
pub fn server_id() -> &'static str {
    static ID: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ID.get_or_init(random_token)
}

/// One game: its state and the channel its updates go out on.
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
            // SANDBOX=1: every game starts in the test room with all the room features.
            // SANDBOX=garden: the same, built in that location.
            let place = std::env::var("SANDBOX").ok().filter(|v| v == "1" || self.config.locations.iter().any(|l| &l.id == v));
            let sandbox = place.is_some();
            let mut game = match &place {
                Some(place) => GameState::sandbox(&self.config, place),
                None => GameState::from_config(&self.config),
            };
            game.capacity = capacity;
            game.rejoin_waits = rejoin_waits();
            game.recorder = crate::recorder::Recorder::for_room(code);
            eprintln!("[ROOM] Created room {} for {} player(s){}", code, capacity, if sandbox { " in the test room" } else { "" });
            let (tx, _rx) = broadcast::channel(100);
            Arc::new(Room { state: Arc::new(Mutex::new(game)), tx })
        }).clone()
    }

    /// The run waiting in this room for the player with this rejoin token, if there is one.
    /// Asking never opens a room.
    fn waiting_run(&self, code: &str, token: &str) -> Option<WaitingRun> {
        let room = self.rooms.lock().unwrap().get(code).cloned()?;
        let game = room.state.lock().unwrap();
        game.waiting_run(token)
    }

    /// Whether a game with this code is open and has room for one more dwarf.
    fn has_free_seat(&self, code: &str) -> bool {
        let rooms = self.rooms.lock().unwrap();
        rooms.get(code).is_some_and(|room| {
            let game = room.state.lock().unwrap();
            game.player_count() < game.capacity
        })
    }

    /// Forget a room once nobody is in it any more.
    fn drop_room_if_empty(&self, code: &str) {
        let mut rooms = self.rooms.lock().unwrap();
        let empty = rooms.get(code).is_some_and(|room| {
            let mut game = room.state.lock().unwrap();
            let empty = game.player_count() == 0;
            if empty {
                crate::recorder::close(&mut game, "everyone left");
            }
            empty
        });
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

pub fn random_token() -> String {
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

/// How long a disconnected player keeps their character and slot, unless REJOIN_ALONE_SECS
/// (nobody left playing) or REJOIN_PARTY_SECS (a friend plays on) says otherwise.
fn rejoin_waits() -> RejoinWaits {
    let secs = |name: &str| std::env::var(name).ok().and_then(|s| s.parse().ok()).map(std::time::Duration::from_secs);
    let usual = RejoinWaits::default();
    RejoinWaits {
        alone: secs("REJOIN_ALONE_SECS").unwrap_or(usual.alone),
        party: secs("REJOIN_PARTY_SECS").unwrap_or(usual.party),
        ..usual
    }
}

/// A closed tab, a locked phone or lost signal drops the socket without the WebSocket goodbye,
/// either quietly or with a reset. That is an ordinary way to go, already logged as a
/// disconnect, so it isn't an error worth a line.
fn dropped_without_goodbye(e: &axum::Error) -> bool {
    use std::error::Error;
    use tungstenite::error::ProtocolError;
    match e.source().and_then(|inner| inner.downcast_ref::<tungstenite::Error>()) {
        Some(tungstenite::Error::Protocol(ProtocolError::ResetWithoutClosingHandshake)) => true,
        Some(tungstenite::Error::Io(io)) => io.kind() == std::io::ErrorKind::ConnectionReset,
        _ => false,
    }
}

/// A player's connection ended. They stay in the game as "away" (not holding up turns) and can
/// rejoin with their token for as long as the game waits for them (`wait_for_away`).
fn connection_closed(app: &AppState, code: &str, room: &Arc<Room>, player_id: &str, epoch: u64) {
    {
        let mut game = room.state.lock().unwrap();
        let Some((name, mut messages)) = game.connection_lost(player_id, epoch) else {
            return;  // a newer connection already took this player over
        };
        eprintln!("[WS] {} ({}) disconnected from room {}", player_id, name, code);
        crate::recorder::event(&mut game, "disconnect", player_id);
        messages.insert(0, GameMessage::level_event(format!("{} disconnected.", name)));
        broadcast_state(&mut game, &room.tx, messages);
        watch_for_idle(&mut game, &room.state, &room.tx);
        if !game.someone_is_playing() {
            crate::recorder::rest(&mut game);
        }
    }
    wait_for_away(app, code, room);
}

/// If anyone is away, look again once the game has waited long enough, remove those who still
/// aren't back, and close the room if that was everyone. Called whenever somebody comes, goes or
/// falls, since that can change how long the game waits; a look that comes too early finds
/// nobody overdue.
fn wait_for_away(app: &AppState, code: &str, room: &Arc<Room>) {
    let Some(wait) = room.state.lock().unwrap().time_left_for_away() else { return };
    let app = app.clone();
    let code = code.to_string();
    // Weak, so an hour's wait doesn't keep a room that closed in the meantime in memory
    let room = Arc::downgrade(room);
    tokio::spawn(async move {
        tokio::time::sleep(wait).await;
        let Some(room) = room.upgrade() else { return };
        let someone_went = {
            let mut game = room.state.lock().unwrap();
            let gone = game.give_up_on_away();
            let someone_went = !gone.is_empty();
            for GoneForGood { player_id, name, mut messages } in gone {
                eprintln!("[WS] {} ({}) left room {}", player_id, name, code);
                crate::recorder::event(&mut game, "left", &player_id);
                messages.insert(0, GameMessage::level_event(format!("{} left the game.", name)));
                broadcast_state(&mut game, &room.tx, messages);
                watch_for_idle(&mut game, &room.state, &room.tx);
            }
            someone_went
        };
        if someone_went {
            // Their going can end a round, and a dwarf still here may have fallen in it
            wait_for_away(&app, &code, &room);
            app.drop_room_if_empty(&code);
        }
    });
}

/// Railway stops the old server with SIGTERM on every deploy: finish the runs being recorded
/// first, so their files end properly, then stop. Ctrl-C does the same on a laptop.
pub async fn close_recordings_on_shutdown(app: AppState) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let Ok(mut term) = signal(SignalKind::terminate()) else { return };
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    let rooms: Vec<Arc<Room>> = app.rooms.lock().unwrap().values().cloned().collect();
    for room in rooms {
        crate::recorder::close(&mut room.state.lock().unwrap(), "server stopped");
    }
    eprintln!("[Server] Stopping");
    std::process::exit(0);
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
    // `record=0`: this player switched recording off (see `recorder`)
    let may_record = params.get("record").map(String::as_str) != Some("0");
    // `visitor=ID`: the random ID this browser keeps for itself, so its runs can be told apart
    let visitor = params.get("visitor").filter(valid_token).cloned();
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
                crate::recorder::set_visitor(&mut game, &player_id, visitor);
                crate::recorder::set_consent(&mut game, &player_id, may_record);
                crate::recorder::event(&mut game, if rejoined { "rejoin" } else { "join" }, &player_id);
                let welcome = control_json("welcome", serde_json::json!({
                    "room": code, "player_id": player_id, "rejoined": rejoined,
                    "server": server_id(),
                }));
                let initial = full_state_json(&game).unwrap_or_default();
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
            broadcast_state(&mut game, &tx, vec![GameMessage::level_event(text)]);
        }
        // Someone coming back mid-fight may be who the round now waits for
        watch_for_idle(&mut game, &state, &tx);
    }
    wait_for_away(&app, &code, &room);

    // Messages for this client only (a resync it asked for)
    let (direct_tx, mut direct_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    // Send task: forward broadcast updates to this client and ping it regularly.
    let state_for_send = state.clone();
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
                            full_state_json(&game)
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
    let (app_for_recv, code_for_recv, room_for_recv) = (app.clone(), code.clone(), room.clone());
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
                    // Anything that isn't a command is ignored
                    let Ok(cmd) = serde_json::from_str::<PlayerCommand>(&text) else { continue };
                    let mut game = state_for_recv.lock().unwrap();
                    // A tab that another one just took over must not take the dwarf away with it
                    if cmd == PlayerCommand::Leave && !game.is_current_connection(&player_id_clone, epoch) {
                        continue;
                    }
                    match cmd {
                        // The client is missing the current map: send it the full state
                        PlayerCommand::Resync => {
                            if let Some(full) = full_state_json(&game) {
                                let _ = direct_tx.send(full);
                            }
                        }
                        PlayerCommand::Record { on, ref visitor } => {
                            let visitor = visitor.clone().filter(|v| on && valid_token(&v));
                            crate::recorder::set_visitor(&mut game, &player_id_clone, visitor);
                            crate::recorder::set_consent(&mut game, &player_id_clone, on);
                        }
                        _ => {
                            crate::recorder::command(&mut game, &player_id_clone, &text);
                            let wait = game.rejoin_wait();
                            let messages = game.handle_command(&cmd, &player_id_clone);
                            broadcast_state(&mut game, &tx_for_recv, messages);
                            watch_for_idle(&mut game, &state_for_recv, &tx_for_recv);
                            // The last dwarf still here may have fallen
                            let wait_changed = game.rejoin_wait() != wait;
                            drop(game);
                            if wait_changed {
                                wait_for_away(&app_for_recv, &code_for_recv, &room_for_recv);
                            }
                        }
                    }
                    if cmd == PlayerCommand::Leave {
                        return true;
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Err(e)) => {
                    if !dropped_without_goodbye(&e) {
                        eprintln!("[WS] Error receiving message from {}: {:?}", player_id_clone, e);
                    }
                    break;
                }
                Some(Ok(_)) => {} // Ping, Pong, Binary: just proof the client is alive
            }
        }
        false
    });

    // Whichever side ends first, stop the other. A player who left is gone already; anyone
    // else goes "away" (unless replaced) and can come back.
    let left = tokio::select! {
        _ = (&mut send_task) => { recv_task.abort(); false }
        left = (&mut recv_task) => { send_task.abort(); left.unwrap_or(false) }
    };
    if left {
        eprintln!("[WS] {} left room {}", player_id, code);
        wait_for_away(&app, &code, &room);
        app.drop_room_if_empty(&code);
    } else {
        connection_closed(&app, &code, &room, &player_id, epoch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            crate::tile_registry::TileRegistry::load_from_config(&config),
            crate::game_object::GameObjectRegistry::load_from_config(&config),
            Vec::new(),
            config.locations.clone(),
        )
    }

    #[test]
    fn a_closed_tab_is_not_logged_as_an_error() {
        use tungstenite::error::ProtocolError;
        let closed_tab = axum::Error::new(tungstenite::Error::Protocol(ProtocolError::ResetWithoutClosingHandshake));
        assert!(dropped_without_goodbye(&closed_tab));
        let lost_signal = axum::Error::new(tungstenite::Error::Io(std::io::ErrorKind::ConnectionReset.into()));
        assert!(dropped_without_goodbye(&lost_signal));
        let garbled = axum::Error::new(tungstenite::Error::Utf8);
        assert!(!dropped_without_goodbye(&garbled), "a real fault still gets its error line");
    }

    #[test]
    fn the_page_shows_which_build_it_is() {
        let page = page_with_version("v9.9.9 · abc1234");
        assert!(page.contains("v9.9.9 · abc1234"));
        assert!(!page.contains("{{VERSION}}"), "no placeholder is left on the page");
    }

    #[test]
    fn every_share_tag_on_the_page_is_filled_in() {
        let page = page_in_folder(&page_with_version("v9.9.9"), "");
        let page = crate::share::fill(&page, "https://example.org", Some("K7MQX"));
        assert!(!page.contains("{{"), "no placeholder is left on the page");
        assert!(page.contains("content=\"https://example.org/client/share.png\""));
        assert!(page.contains("<base href=\"/\">"), "at the root the page's links start from /");
    }

    #[test]
    fn in_a_folder_the_page_finds_everything_inside_it() {
        let page = page_in_folder(&page_with_version("v9.9.9"), "/games/journey");
        let page = crate::share::fill(&page, "https://example.org/games/journey", None);
        assert!(page.contains("<base href=\"/games/journey/\">"));
        assert!(page.contains("content=\"https://example.org/games/journey/client/share.png\""));
        assert!(page.contains("href=\"https://example.org/games/journey/\""), "the canonical address is the folder");
        assert!(!page.contains("src=\"/") && !page.contains("href=\"/client"), "no script or icon is looked for at the domain's root");
    }

    #[test]
    fn only_a_game_with_a_seat_free_is_shared_as_an_invite() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let app = AppState::new(config);
        assert!(!app.has_free_seat("NOSUCH"), "a game that's over or never was has no seat");
        app.room("DUO12", 2).state.lock().unwrap().join("host-token-0123456789").unwrap();
        assert!(app.has_free_seat("DUO12"), "the host is waiting for a friend");
        app.room("SOLO1", 1).state.lock().unwrap().join("solo-token-0123456789").unwrap();
        assert!(!app.has_free_seat("SOLO1"), "a solo game is full with its one dwarf");
    }

    #[test]
    fn asking_about_a_run_that_is_gone_does_not_open_a_new_one() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let app = AppState::new(config);
        assert!(app.waiting_run("GONE1", "solo-token-0123456789").is_none());
        assert!(app.rooms.lock().unwrap().is_empty());
        app.room("SOLO2", 1).state.lock().unwrap().join("solo-token-0123456789").unwrap();
        assert!(app.waiting_run("SOLO2", "solo-token-0123456789").is_some());
    }

    #[test]
    fn the_corner_shows_the_short_commit_or_just_the_version() {
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        let full = "d187e78a0b1c2d3e4f5061728394a5b6c7d8e9f0\n";
        assert_eq!(version_label(Some(full)), format!("{version} · d187e78"));
        assert_eq!(version_label(Some("")), version, "an empty commit shows the version alone");
        assert_eq!(version_label(None), version);
    }

    fn step(id: &str) -> crate::ai::MonsterStep {
        crate::ai::MonsterStep {
            entity_id: id.into(),
            kind: crate::ai::StepKind::Move,
            from: [1, 1],
            to: [2, 1],
            action_index: 0,
            speed: 110,
            squares: Vec::new(),
        }
    }

    #[test]
    fn monster_steps_go_out_once_with_the_next_broadcast() {
        let mut g = game();
        let (tx, mut rx) = broadcast::channel(4);
        g.monster_steps = vec![step("orc_1")];

        broadcast_state(&mut g, &tx, Vec::new());
        let first: serde_json::Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(first["monster_steps"][0]["entity_id"], "orc_1");
        assert_eq!(first["monster_steps"][0]["kind"], "move");
        assert!(g.monster_steps.is_empty());

        broadcast_state(&mut g, &tx, Vec::new());
        let second: serde_json::Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert!(second.get("monster_steps").is_none(), "nothing to replay: the field is left out");
    }
}
