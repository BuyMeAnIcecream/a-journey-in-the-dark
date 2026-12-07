# A Journey in the Dark

A turn-based multiplayer roguelike. A Rust server owns the whole game: it generates the dungeon, runs the monsters and resolves combat. Browsers connect over WebSockets and draw what the server sends.

![Two players and an orc in a generated dungeon](docs/screenshot.png)

## Features

- **Procedural dungeons.** Rooms and corridors are generated fresh for each level, with stairs down to the next one.
- **Turn-based multiplayer.** Everyone in the dungeon takes a turn, then the monsters take theirs. Open the game in two tabs to see it.
- **Monsters with simple AI.** Orcs path toward players and attack, with attack spread and critical hits.
- **Loot.** Chests and healing potions.
- **Data-driven content.** Tiles, monsters, items and levels live in `game_config.toml`, so new content needs no code changes.
- **Editor tool.** A Python GUI for editing game objects and laying out levels, with a visual sprite picker.
- **Lighting.** A WebGL layer adds a pulsing light around the player.

## Running it

You need Rust (stable) and a modern browser.

```bash
cargo run
```

Then open <http://localhost:3000>. Move with the arrow keys or WASD.

To use another port, pass it as an argument or set `PORT`:

```bash
cargo run -- 3001
```

### Sprites

The game uses the [32rogues](https://sethbb.itch.io/32rogues) tileset by Seth Boyles. Its license does not allow redistribution, so the images are not in this repo. Download the pack and copy its `.png` files into `assets/`. Without them the game still runs and draws each object as a colored square.

## Editing content

```bash
./run_editor.sh
```

The script creates a Python virtual environment in `tools/` and opens the editor. It has two tabs:

- **Game Objects:** edit tiles, characters, items and their properties, and click on the sprite sheet to pick each object's sprite.
- **Level Editor:** set room counts, monsters per room, chest counts and which monsters can appear on each level, and preview a generated map.

Changes are saved to `game_config.toml`, which the server reads on startup.

## How it's built

```
src/
├── main.rs            HTTP and WebSocket server (axum), port selection
├── api.rs             WebSocket session per player, map and config endpoints
├── game_state.rs      turns, players, levels, restarts
├── map_generator.rs   dungeon generation and monster and chest placement
├── ai.rs              monster turns and pathfinding
├── combat.rs          attacks, spread and critical hits
├── chest.rs, consumable.rs
└── game_object/       data-driven object registry and schema
client/
├── game.js            input, game state, UI
├── webgl_renderer.js  sprite rendering
└── webgl_lighting.js  lighting overlay
tools/
└── game_object_editor.py
```

The server is authoritative: clients only send commands such as "move left", and every result comes back from the server, so all players always see the same game.
