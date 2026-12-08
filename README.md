# A Journey in the Dark

A turn-based multiplayer roguelike. A Rust server owns the whole game: it generates the dungeon, runs the monsters and resolves combat. Browsers connect over WebSockets and draw what the server sends.

![Two players and an orc in a generated dungeon](docs/screenshot.png)

## Features

- **Three depths and a boss.** Rooms and corridors are generated fresh for each depth (the code and `game_config.toml` call them levels). Whoever reaches the stairs can take the whole party down (Enter); everyone else sees who led them. Health and gold come along, and anyone who fell comes back at half health. The Orc Warchief waits in the last depth's farthest room, with 80 health per dwarf in the party. Killing him wins the game; if everyone falls, the run starts over from depth 1.
- **Play solo or with a friend.** The start screen offers a private solo game or a two-player game with an invite link (`/?room=K7MQX`). A friend can also type the five-letter code. Each game is its own dungeon, and one server runs many at once.
- **Walk freely, fight in turns.** Out of a fight, each dwarf walks freely and nobody waits for anyone. A dwarf with a monster within 5 tiles (the range at which monsters start chasing) is in a fight: everyone in a fight takes one action, then the monsters take theirs. Walking into range counts as your first fight move, and a dwarf who steps out of range with their fight move can't step back in until the round is over. Dwarves who aren't in the fight keep walking and don't hold it up. While nobody is fighting, the monsters get a round for every step per dwarf in the game, so they still wander; solo, that's every step, as before. A player who drops out is shown as away and doesn't hold up the others.
- **Rejoin as yourself.** The browser keeps a small token per game, so a reload, a dropped connection or reopening the tab puts you back in your own character. Two tabs in one browser play as two different players.
- **Monsters with simple AI.** Orcs path toward players and attack, with attack spread and critical hits.
- **Dwarf levels.** Every kill gives the whole party XP (an Orc squire 1, an Orc 3), so nobody steals a kill. Each level takes 1.5 times the XP of the one before; it adds 10 max health and 1 attack and heals 30% of max health. Levels carry down the stairs; a dwarf who fell keeps their level but loses the XP toward the next one, and a party wipe starts everyone over at level 1. All the numbers are in the `[progression]` section of `game_config.toml`.
- **Items that stack.** Seventeen items a dwarf keeps for the whole run: a match box that sets orcs on fire, smoking sleepers that leave burning tiles behind you, a glass of milk that sometimes spills a blow, a canary that takes a killing blow for you, and more. Step on one to pick it up; a second copy of the same item stacks on the first and makes it stronger. Chests drop them and the vending machine sells them (commons 12 gold, uncommons 20, rares 35). They show under your stats, with what each does when you hover it. The rules, numbers and ideas for later are in [docs/design/items.md](docs/design/items.md).
- **Loot.** Chests, healing potions, and gold that monsters drop. Each monster's gold range and chance of dropping a potion (`potion_drop_percent`, 25 if left out) are set in `game_config.toml`. Monsters walk around closed chests.
- **Shop.** Half of all dungeons have a vending machine. Bump into it to pick one of three items: A and D choose, W buys, S leaves. Items you can't afford are greyed out. After one purchase the machine goes dark and the item drops onto it, like a chest's. Anything with a `price` in `game_config.toml` can be sold.
- **Data-driven content.** Tiles, monsters, items and levels live in `game_config.toml`, so new content needs no code changes. Each level has a name for the card shown between levels, and a level can name a `boss` to stand where its stairs would be.
- **Editor tool.** A Python GUI for editing game objects and laying out levels, with a visual sprite picker.
- **Lighting.** A WebGL layer adds a pulsing light around the player.

## Running it

You need Rust (stable) and a modern browser.

```bash
cargo run
```

Then open <http://localhost:3000>, choose **Play solo** or **Play with a friend**, and move with the arrow keys or WASD. To try two players on one machine, copy the invite link into a second tab.

To use another port, pass it as an argument or set `PORT`:

```bash
cargo run -- 3001
```

A player who disconnects keeps their character for two minutes. Set `REJOIN_GRACE_SECS` to change that.

### Hosting

The game runs on [Railway](https://railway.com), in the `a-journey-in-the-dark` project (service `game`), at <https://game-production-fab60a17.up.railway.app>. The `Dockerfile` builds the server and ships it with `game_config.toml`, `client/` and `assets/`; it listens on the `PORT` Railway gives it.

To deploy what's in your checkout (log in once with `railway login`, and link the folder with `railway link` if it isn't yet):

```bash
railway up
```

The upload leaves out what git ignores, and `.railwayignore` also leaves out what the server doesn't need (the art sources, docs and tools). Never deploy with `--no-gitignore`: it would send along any 32rogues sheets in your `assets/`, and the server would hand them to anyone who asks, which their license forbids. `.dockerignore` keeps them out of a local `docker build` too.

Games live in the server's memory, so it runs as one instance, and every deploy ends the games in progress. It costs Railway's Hobby minimum, $5 a month; the server itself uses a few MB of memory.

### Sprites

The game's own art is drawn with Gemini's image model and cut into sheets by our tools. [docs/art/README.md](docs/art/README.md) is how we do it, and [docs/art/style-guide.md](docs/art/style-guide.md) is the look, with the block every prompt starts with.

The player dwarves are the game's own art, in `assets/dwarves.png`. Each player in a game gets a different one. The sheet is cut from the lineup in `art/dwarves-source.webp`:

```bash
python3 tools/cut_sprites.py art/dwarves-source.webp assets/dwarves.png --grid 128x32 --colors 0
```

The source is pixel art drawn on a 128×32 grid and scaled up, so `--grid` reads one color from each of those blocks and keeps the pixels exactly as drawn, with no shrinking. `--colors 0` keeps every color; the script otherwise redraws the dwarves with a shared 16-color palette (change the count with `--colors`), which suits painted sources that were shrunk down.

The item icons, `assets/item_icons.png`, are cut from the generated sheet in `art/items-source.jpeg`, one 32×32 cell per item in the order of `game_config.toml`:

```bash
python3 tools/cut_items.py art/items-source.jpeg assets/item_icons.png
```

The vending machine, `assets/shop.png`, is drawn pixel by pixel in code. Change `tools/draw_shop.py` and run it again to redraw it.

Everything else still uses the [32rogues](https://sethbb.itch.io/32rogues) tileset by Seth Boyles, which the game's own art will replace over time. Its license does not allow redistribution, so those images are not in this repo. Download the pack and copy its `.png` files into `assets/`. Without them the game still runs and draws each missing object as a colored square.

## Editing content

```bash
./run_editor.sh
```

The script creates a Python virtual environment in `tools/` and opens the editor. It has two tabs:

- **Game Objects:** edit tiles, characters, items and their properties, and click on the sprite sheet to pick each object's sprite.
- **Level Editor:** set room counts, monsters per room, chest counts and which monsters can appear on each level, and preview a generated map.

Changes are saved to `game_config.toml`, which the server reads on startup (it won't start without it). Saving drops any comments in the file.

## How it's built

```
src/
├── main.rs            HTTP and WebSocket server (axum), port selection
├── api.rs             rooms, WebSocket session per player, rejoin tokens
├── game_state.rs      turns, players, levels, restarts
├── map_generator.rs   dungeon generation and monster and chest placement
├── ai.rs              monster turns and pathfinding
├── combat.rs          blows, item effects, burning and bleeding, and every way to die
├── items.rs           item stats, stacking, chance rolls, statuses and burning tiles
├── chest.rs, consumable.rs
├── shop.rs            vending machines: what they sell, one purchase each
└── game_object/       data-driven object registry and schema
client/
├── session.js         start screen, room codes, rejoin token
├── game.js            connection, input, the HUD, and drawing the game view
├── gameconsole.js     the message log
├── hit_effects.js     lunge, flash, sparks and damage numbers when someone is hit
├── death_screen.js    the "You died" screen
├── shop_menu.js       the vending machine's pick-one menu
├── monster_steps.js   plays each monster action as its own hop
├── level_flow.js      the stairs prompt, the card between levels, the boss's health bar, the victory screen
├── sound.js           sound effects (M mutes)
└── webgl_lighting.js  lighting overlay
tools/
├── game_object_editor.py
├── cut_sprites.py     cuts a generated character lineup into a sprite sheet
├── cut_items.py       cuts the generated item icon sheet into the items' sprite sheet
├── gen_art.py         asks Gemini's image model for art through the paid API (unused: we use the Gemini app)
└── draw_shop.py       draws the vending machine sprite
art/                   source images for the game's own sprites
```

The server is authoritative: clients only send commands such as "move left", and every result comes back from the server, so all players always see the same game.
