use axum::{routing::{get, post}, Router};
use axum::http::{header, HeaderValue};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

mod api;
mod config;
mod dungeon;
mod game_object;
mod tile;
mod tile_registry;
mod message;
mod entity;
mod consumable;
mod chest;
mod feature;
mod combat;
mod items;
mod ai;
mod map_generator;
mod game_state;
mod sim;
mod share;
mod recorder;


#[tokio::main]
async fn main() {
    // `cargo run --release -- sim ...` plays bot runs for balancing instead of serving
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("sim") {
        sim::main(&args[2..]);
        return;
    }
    // Everything in the game comes from this file; don't start without it
    let config = match config::GameConfig::load("game_config.toml") {
        Ok(config) => config,
        Err(e) => {
            eprintln!("[CONFIG] Could not load game_config.toml: {}", e);
            eprintln!("[CONFIG] Run the server from the project folder, and fix the file by hand or with ./run_editor.sh.");
            std::process::exit(1);
        }
    };

    api::set_startup_config(&config);
    eprintln!("[Server] Build {}", api::version());
    recorder::init();
    // Each game (room) builds its own state from this config when it is first joined
    let app_state = api::AppState::new(config);

    // With BASE_PATH set every address sits in that folder, and anything outside it is a 404
    // but /robots.txt: the rest of the domain belongs to the website, which passes on only these.
    let base = share::base_path();
    let at = |path: &str| format!("{base}{path}");
    let mut app = Router::new()
        .route(&at("/"), get(api::index))
        .route(&at("/robots.txt"), get(share::robots_txt))
        .route(&at("/sitemap.xml"), get(share::sitemap_xml))
        // The same page by its file name, so nobody meets it with its blanks unfilled
        .route(&at("/client/index.html"), get(api::index))
        .route(&at("/ws"), get(api::websocket_handler))
        .route(&at("/api/waiting-run"), post(api::waiting_run_endpoint))
        .route(&at("/api/map"), get(api::generate_map_endpoint))
        .route(&at("/api/schema"), get(api::schema_endpoint))
        .route(&at("/api/config"), get(api::config_endpoint))
        .route(&at("/api/runs"), get(recorder::list))
        .route(&at("/api/runs/:name"), get(recorder::download))
        .nest_service(&at("/assets"), ServeDir::new("assets"))
        // Not the page for the folder itself: served raw, its <base> would be left unfilled
        // and none of its scripts would load
        .nest_service(&at("/client"), ServeDir::new("client").append_index_html_on_directories(false));
    if !base.is_empty() {
        app = app.route(base, get(share::into_game_folder));
        // Search engines only look for robots.txt at the domain's root, so the one in the folder
        // would point them to the sitemap only if they were already there
        app = app.route("/robots.txt", get(share::robots_txt));
        eprintln!("[Server] Serving the game under {base}/");
    }
    // Read now, so a PUBLIC_URL that doesn't match stops the server before anyone plays
    if let Some(public) = share::public_url() {
        eprintln!("[Server] Public address {public}; pages on other hosts send visitors there");
    }
    tokio::spawn(api::close_recordings_on_shutdown(app_state.clone()));
    let app = app
        // Browsers must check for a newer file every time, so a reload always gets the
        // current game (unchanged files still come back as a quick "not modified")
        .layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
        .with_state(app_state);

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
    eprintln!("Server running at http://localhost:{}{}/", port, base);
    axum::serve(listener, app).await.unwrap();
}
