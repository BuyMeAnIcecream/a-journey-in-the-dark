use axum::{
    routing::get,
    Router,
};
use tower_http::services::ServeDir;

mod api;
mod config;
mod dungeon;
mod game;
mod game_object;
mod tile;
mod tile_registry;

// New modules
mod message;
mod entity;
mod consumable;
mod chest;
mod combat;
mod ai;
mod map_generator;
mod game_state;

// SharedState and Tx are used via api module
use game_state::GameState;
use std::sync::Mutex;

#[tokio::main]
async fn main() {
    // Load game configuration
    let config = match config::GameConfig::load("game_config.toml") {
        Ok(cfg) => {
            cfg
        }
        Err(e) => {
            // Check if file exists - only create default if it doesn't exist
            let config_path = std::path::Path::new("game_config.toml");
            if !config_path.exists() {
                eprintln!("game_config.toml not found. Creating default config.");
                let default_config = api::create_default_config();
                let _ = default_config.save("game_config.toml");
                default_config
            } else {
                // File exists but has parse errors - don't overwrite it!
                eprintln!("ERROR: Could not parse game_config.toml: {}", e);
                eprintln!("The file exists but has errors. Please fix it manually or use the editor.");
                eprintln!("Server will exit to prevent data loss.");
                std::process::exit(1);
            }
        }
    };

    api::set_startup_config(&config);
    let tile_registry = tile_registry::TileRegistry::load_from_config(&config);
    let object_registry = game_object::GameObjectRegistry::load_from_config(&config);
    let state = std::sync::Arc::new(Mutex::new(GameState::new_with_registry(tile_registry, object_registry)));
    let (tx, _rx) = tokio::sync::broadcast::channel(100);

    let app = Router::new()
        .route("/", get(api::index))
        .route("/ws", get(api::websocket_handler))
        .route("/api/map", get(api::generate_map_endpoint))
        .route("/api/schema", get(api::schema_endpoint))
        .route("/api/config", get(api::config_endpoint))
        .nest_service("/assets", ServeDir::new("assets"))
        .nest_service("/client", ServeDir::new("client"))
        .with_state((state, tx));

    // Port: first CLI argument, then the PORT environment variable, then 3000.
    let port: u16 = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("PORT").ok())
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let listener = match tokio::net::TcpListener::bind(("0.0.0.0", port)).await {
        Ok(listener) => listener,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            eprintln!("Error: Port {} is already in use.", port);
            eprintln!("Stop the other server, or pick another port: cargo run -- 3001");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Failed to bind to port {}: {}", port, e);
            std::process::exit(1);
        }
    };
    eprintln!("Server running at http://localhost:{}", port);
    axum::serve(listener, app).await.unwrap();
}
