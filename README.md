# A Journey in the Dark

A turn-based multiplayer roguelike. A Rust server owns the whole game: it generates the dungeon, runs the monsters and resolves combat. Browsers connect over WebSockets and draw what the server sends.

![Two players and an orc in a generated dungeon](docs/screenshot.png)

## Features

- **Three depths and a boss.** Rooms and corridors are generated fresh for each depth (the code and `game_config.toml` call them levels). Whoever reaches the stairs can take the whole party down (Enter); everyone else sees who led them. Health and gold come along, and anyone who fell comes back at half health. The Orc Warchief waits in the last depth's farthest room, with 80 health per dwarf in the party. Killing him wins the game; if everyone falls, the run starts over from depth 1.
- **Corridors with a way round.** Once every room can be reached, a few more corridors join rooms that are close together but a long walk apart, so a dead end rarely means walking all the way back, and in co-op you can split up or come at a fight from behind. About a third of corridors are two squares wide, room for two dwarves to pass. Each depth sets these with `extra_corridors` and `wide_corridor_percent` in `game_config.toml` (2 and 33 if left out).
- **Alcoves.** Small round caves off the corridors, 5 or 7 squares across, each reached by a passage a square or two long and with something in the middle: a pile of gold, a potion, or a giant rat asleep. A sleeping monster does nothing and doesn't start a fight until a dwarf stands right next to it or it gets hurt, and waking takes its turn, so creeping up on it gets you the first blow. Each depth sets how many with `alcoves` and what they can hold with `alcove_contents` (object ids; a monster sleeps, gold is a pile of `gold_min` to `gold_max` from the gold object, times the depth's `gold_percent`, anything else lies there to pick up). Left out, a depth has none.
- **Four kinds of monster, and a boss.** Giant rats are quick and frail, orcs are the steady middle, goblin slingers throw stones, and trolls (from depth 2) are slow, tough and hit hard. Some monsters do more than walk up and swing, set on their object in `game_config.toml`:
  - **Goblin slingers** (`ranged_reach = 4`) throw at a dwarf up to 4 squares away along a clear straight line, diagonals too; anyone standing in the line blocks the throw. A dwarf who gets next to one sees it step back to a square no dwarf is next to, and a cornered slinger fights. It throws on every action it gets, with no cooldown.
  - **The Warchief** (`charge_reach = 4`) charges a dwarf up to 4 squares away in a straight line (not diagonally) across open floor: he runs up to them and hits them in the same action, so running from him doesn't work.
  - **Trolls** (`fears_fire = true`) never step onto a burning square. They walk round fire, or wait for it to burn down, so the smoking sleepers' trail holds them off but never burns them.

  Each depth's mix and how many share a room are its `allowed_monsters` and `min_monsters_per_room`/`max_monsters_per_room` in `game_config.toml`.
- **Play solo or with a friend.** The start screen offers a private solo game or a two-player game with an invite link (`/?room=K7MQX`). A friend can also type the five-letter code. Each game is its own dungeon, and one server runs many at once. **Invite a friend**, under the log in a solo game, turns it into a game for two mid-run and copies the link, so a friend joins the dungeon you're already in. **Leave game** (two clicks, so a stray one doesn't end a run) takes you back to the start screen: your dwarf goes and the seat is free at once, with no rejoin wait.
- **Links that say what they are.** A link to the game pasted into Discord, Reddit, iMessage or a search result shows a picture of a fight in a lit room and a line about the game; a link to a game with a seat still free shows "A dwarf wants you in their dungeon" instead, for a friend who hasn't heard of it (a solo game, or one that's full or over, gets the plain preview). The tab shows the orange-cloaked dwarf, and the start screen says in a paragraph what the game is, since search engines can't read the canvas.
- **The dungeon grows with the party.** Each dwarf after the first brings 60% more monsters, 20% more health for every monster, 75% more chests and 50% more vending machines (in rooms that have no feature yet, so usually one more at most), set by `extra_monsters_percent`, `extra_health_percent`, `extra_chests_percent` and `extra_shops_percent` in the `[party]` section of `game_config.toml`. A friend who joins mid-depth gets their share at once, the monsters placed out of everyone's reach. Someone leaving doesn't shrink the depth. The Warchief is apart: his health is multiplied by the party size.
- **Walk freely, fight in turns.** Out of a fight, each dwarf walks freely and nobody waits for anyone. A dwarf with a monster within 5 tiles (the range at which monsters start chasing) is in a fight: everyone in a fight takes one action, then the monsters take theirs. Walking into range counts as your first fight move, and a dwarf who steps out of range with their fight move can't step back in until the round is over. Dwarves who aren't in the fight keep walking and don't hold it up. While nobody is fighting, the monsters get a round for every step per dwarf in the game, so they still wander; solo, that's every step, as before. Holding a key walks a step every 150 ms without waiting for the server to answer the last one, so a slow answer doesn't make your dwarf stall; the server drops a held-key step (or a held Space's wait) that arrives once you're already in a fight, so it never becomes your fight move by accident. Space waits: in a fight it's your move for the round (handy when teammates box you in); out of one it lets the monsters take a step. A player who drops out is shown as away and doesn't hold up the others.
- **The screen.** The game view sits in the middle, zoomed by the biggest whole number that fits the window (twice its size on a laptop, three times on a big monitor), so every art pixel stays the same size. On the left is you: your portrait (gold while it's your move in a fight), health, level and XP, gold, your stats and your items. Under the view is your skill's slot (its icon and key, the rounds left while it cools down, a gold edge while a slam waits for a direction, and what it does on hover), then the depth, whose move it is and the keys. On the right, in a game for two, are the other dwarves (portrait, health, and whether they've made their move) with the invite link while a seat is free, and under them the log, with Leave game under it. A solo game has only the log there, and an Invite a friend button beside Leave game. A window too narrow for all three (under about 950 pixels) puts the right column under the view.
- **On a phone.** A window under 700 pixels wide, or a touch screen under 520 tall (a phone on its side), gets its own screen: your health, XP, level and gold in a strip at the top with a chip for each other dwarf, the view, the depth and whose move it is, your items in a row, the latest lines of the log, and a thumb bar at the bottom. Touch the map above, below, left or right of your dwarf to step that way (measured from your dwarf, not the middle of the screen); hold to keep walking. The thumb bar has Wait and your skill (with the rounds left while it cools down); a slam asks you to touch a way and offers Cancel; a room feature's menu turns the bar into its verb and Leave, and you tap a choice to pick it and tap it again to use it. The stairs prompt's Descend and Stay are buttons. When it isn't your move in a fight, the bar becomes "Waiting for Bori…" or "Monsters' move", and the view's border, your portrait and the buttons go gold on your move and orange while you wait; an Android phone buzzes when your move comes back. The bag button opens a sheet from the bottom with your stats and every item with what it does, the whole log, the party in co-op, and Mute, Invite a friend and Leave game; the game keeps going under it, and a drag down or a touch above it closes it. Touching an item in the row opens the sheet at it, and the bag glows when your stats or items change. On a phone's side the view sits on the left and the rest beside it. The page stops pull-to-refresh, double-tap zoom and the long-press menu; iPhone Safari's swipe back from the screen's edge can't be stopped, except by adding the game to the home screen, where it opens full screen. The view is zoomed so every art pixel covers a whole number of the screen's pixels, so most phones show it 1:1.
- **Rejoin as yourself.** The browser keeps a small token per game, so a reload, a dropped connection or reopening the tab puts you back in your own character. Two tabs in one browser play as two different players.
- **Monsters with simple AI.** Monsters path toward players and attack, with attack spread and critical hits.
- **Dwarf levels.** Every kill gives the whole party XP (a giant rat 1, a goblin slinger 2, an Orc 3, a troll 6), so nobody steals a kill. Each level takes 1.5 times the XP of the one before; it adds 10 max health and 1 attack and heals 25% of max health. Levels carry down the stairs; a dwarf who fell keeps their level but loses the XP toward the next one, and a party wipe starts everyone over at level 1. All the numbers are in the `[progression]` section of `game_config.toml`.
- **Items that stack.** Seventeen items a dwarf keeps for the whole run: a match box that sets orcs on fire, smoking sleepers that leave burning tiles behind you, a glass of milk that sometimes spills a blow, a canary that takes a killing blow for you, and more. Step on one to pick it up; a second copy of the same item stacks on the first and makes it stronger. Chests drop them and the vending machine sells them (commons 18 gold, uncommons 30, rares 50). They show under your stats, bigger than in the game; hovering one says what it does, without numbers, the way Risk of Rain 2 does it. The rules, numbers and ideas for later are in [docs/design/items.md](docs/design/items.md).
- **Skills.** A dwarf starts with none and learns one at a **training dummy**, a room feature, for gold; learning another replaces it. Each has a cooldown in fight rounds that only counts down in a fight. Every skill is on **Q**. **Toss** grabs whoever stands next to you, a friend before a monster, and throws them up to 4 squares at the biggest crowd of monsters in a clear line; the landing hurts and stuns every monster around it, and a thrown friend lands unhurt with their move still to take. **Shoulder slam** (Q, then a direction; Q or Esc cancels) charges up to 4 squares: a monster in the way takes a blow and you ram it along in front of you for the rest of the charge; if it hits a wall, anything solid, another monster or a dwarf, you both stop and it's stunned. With nothing in the way it's a dash. A stunned monster loses its next action: stars circle its head until that turn comes, it stands still while the others act, then the stars fly off. Trolls and the Warchief (`heavy = true` on their object) can't be thrown or shoved; a slam stuns them where they stand. Reach, damage and cooldowns are the `[skills]` section of `game_config.toml`, and each skill's name, icon and `description` (shown at the dummy and on the skill slot) are its object there, with `object_type = "skill"`; the design and what the simulator found are in [docs/design/skills.md](docs/design/skills.md).
- **Loot.** Chests, healing potions, and gold that monsters drop. Each monster's gold range, chance of dropping a potion (`potion_drop_percent`, 25 if left out; every monster sets 15 now) and chance of dropping an item (`item_drop_percent`, 0 if left out) are set in `game_config.toml`. Each depth sets how rich it is with `gold_percent` (100 if left out): every monster's gold and every alcove pile there is that share of its range, so depth 3, with twice the monsters, holds about as much gold as depth 1. They're tuned so a depth's gold buys about 80% of what it has for sale; see "The economy" in [docs/design/balance.md](docs/design/balance.md). Monsters walk around closed chests and room features.
- **Room features.** 85% of rooms have one of five things to use (shrines, anvils and training dummies turn up half as often as vending and gambling machines; the `*_weight` settings set the mix). Bump into it to open its menu: A and D choose, Space uses it, Esc leaves, and none of it uses your turn (with no menu open, Space is still Wait). A **vending machine** sells one of three items (anything with a `price` in `game_config.toml`), then goes dark and drops the item onto itself. A **gambling machine** costs 5 gold a pull, doubling with every pull, for a 30% chance of an item, until it has paid out 2. Anything used up is greyed out and can be walked over, like an opened chest. A **shrine** takes health worth 40% of your max health (your max stays the same) for one random blessing (+2 defense, +15 max health or +0.1 speed), once. An **anvil** offers one item and swaps a random item of yours for it, as often as you like. A **training dummy** teaches one skill (its card says what it does) for 20 gold, in place of the one you had, and never runs out. The numbers are in the `[room_features]` section of `game_config.toml`; the rules are in [docs/design/rooms.md](docs/design/rooms.md).
- **Mimics.** About one chest in five is a mimic (`mimic_percent`). Try to open it and it becomes a monster that fights you; killing it drops an item half the time (`item_drop_percent` on the `mimic` object).
- **Data-driven content.** Tiles, monsters, items and levels live in `game_config.toml`, so new content needs no code changes. Each level has a name for the card shown between levels, and a level can name a `boss` to stand where its stairs would be.
- **Editor tool.** A Python GUI for editing game objects and laying out levels, with a visual sprite picker.
- **Lighting.** The halls are dim, with violet shadows and a slate-teal floor; the light comes from what's in them. Glowing fungus, the orcs' red-hot armour, fires and each dwarf's small lamp pool their own coloured light, falling off in visible steps, one art pixel at a time, and lifting what it falls on above how it's drawn. The base light under it all is `[lighting]` in `game_config.toml`: `base_light` is a colour, how much of each of red, green and blue is left where no light falls (`#FFFFFF` would darken nothing), `light_steps` how many steps the light falls off in, `edge_dark` how much darker the edges of the view are than its middle (0 to 1), and `void_color` the colour of solid rock and everything off the map (the darkest violet, not black). A character, effect or decor gives light with `light_color`, `light_radius` (in squares) and `light_intensity` (1.0 is full); a monument or tree can raise its light off the floor with `light_rise` (in squares).
- **Glowing fungus.** Rooms grow clusters of teal fungus along their walls, each clump giving light. Smaller sprigs (`fungus_sprig`) grow on the room floor touching it, on `scatter_percent` of those squares. Both are floor, walked over like any other, and never grow in a doorway or a corridor. The server picks the squares; the client draws each clump and sprig off the grid, spilling into the next square but never onto a wall, and lets spores (`spore_color`) drift up out of the fungus. Where each sits comes from its square's position, so every player sees the same room. Each depth sets how much with `fungus_percent`, the chance a room's floor square beside a wall grows it (none if left out). The look it serves is in [docs/art/style-guide.md](docs/art/style-guide.md).
- **Monuments.** The fallen dwarves' great works stand in the big rooms. Once a run, in the middle of one room, a colossal statue of their king, five squares tall: the run picks its depth at random when it starts, and the depth a room big enough for it. Elsewhere, pairs of massive pillars either side of the middle with three squares of floor between them, each one whole or snapped off over its rubble. Moss and glowing fungus have grown over them, and their teal glows in the dark. They are solid (a statue covers three squares by two, a pillar three by one): you fight around them, and a monster has to go round too. Each has floor all round it, so it never touches a wall, a doorway or another monument, and nothing is ever cut off; a room without the space gets none. A monument rises over the squares behind it, over whoever stands there, and opens a see-through window around anyone or anything behind it, the rest of the stone staying solid, so it never hides an orc, a chest or the stairs. Each depth sets the chance a room gets pillars with `pillar_percent` (none if left out) and whether it may hold the king's statue with `statue = true` (the run picks one of those depths). A monument object has `width` (squares across), `depth` (rows of floor it stands on, solid) and `height` (squares tall its picture is), and its sprite is the top left square of a picture that size.
- **Glowing plants.** Odd alien plants push up through the flagstones, so a room feels like a bioluminescent forest breaking into dwarven stone. Trees (a `tree_fern`, three squares tall, and a `dragon_tree`, two tall) keep a dark trunk under a glowing crown. Now and then a room holds a giant, two squares across and four tall, for a landmark: a `lantern_tree`, curtains of glowing strands hanging off dark arching boughs, or `giant_fiddleheads`, three towering stalks each tipped with a coil of light. Each depth's `giant_percent` is the chance a room grows one (one at most, by its walls if there is space; none if left out). They are solid like a monument, one square each, and have floor all round, so a tree never touches a wall, a doorway, a corridor or another tree, and nothing is ever cut off, the stairs included. A tree's picture rises over the squares behind it and opens a window around anything there, like a monument's. Bushes (a `lantern_pitcher`, a `sundew` and `fiddlehead`s) glow nearly all over and are walked through like the fungus, drawn off the grid, never in a doorway. Both grow within two squares of something solid (a wall, a monument, another tree); in the open trees grow half as often and bushes not at all, so the middle of a hall stays bare stone, easy to read and to fight in. Each depth sets how much with `tree_percent` and `bush_percent`, the chance a room's floor square grows one (none if left out). Each plant gives its own light, teal (the ferns and fiddleheads) or pink (the dragon's-blood and lantern trees, pitchers and sundews), so a room glows in both; a tree's sits in its crown, `light_rise` squares above its foot.
- **Glowing walls.** Here and there teal crystals, climbing fungus or a vein of light break out of a wall's face, each giving a little light (`wall_glow`), on `scatter_percent` of the wall faces with fungus growing at their foot, where it has climbed the wall. Looks only; which walls glow comes from their position, so every player sees the same ones.

## Running it

You need Rust (stable) and a modern browser.

```bash
cargo run
```

Then open <http://localhost:3000>, choose **Play solo** or **Play with a friend**, and move with the arrow keys or WASD. Space waits a turn. To try two players on one machine, copy the invite link into a second tab.

To use another port, pass it as an argument or set `PORT`:

```bash
cargo run -- 3001
```

To serve the game from a folder instead of the root of its domain, set `BASE_PATH`. Every address then sits under it (the page, `/ws`, `/api/...`, `/assets`, `/client`), the folder without its slash sends you on to it with the slash, and anything outside it is a 404:

```bash
BASE_PATH=/games/journey cargo run
```

Then open <http://localhost:3000/games/journey/>. Left unset, the game lives at `/` as before. The page's scripts, pictures and connection are all relative to the folder: the server writes it into the page's `<base href>` as it sends it, so the same build works either way. The editor (`./run_editor.sh`) talks to `http://localhost:3000/api/...`, so run the server without `BASE_PATH` while you edit.

To give the game one public address, set `PUBLIC_URL` to it, folder included (`PUBLIC_URL=https://starodub.me/games/journey/`). The link previews, canonical link, robots.txt and sitemap then always name it, whatever address the request came in on, and the page, robots.txt and sitemap asked for on any other host send the visitor there with a permanent redirect, invite and all. Its folder has to be `BASE_PATH`'s, or the server won't start. Scripts, pictures, the API and the game's connection still answer on any host, and so does Railway's health check (`healthcheck.railway.app`). Left unset, everything follows the host the request came in on, which is what you want on a laptop.

A player who disconnects keeps their character for two minutes. Set `REJOIN_GRACE_SECS` to change that.

To try the room features by hand, or to see a sprite in the game, set `SANDBOX=1`. Every new game then starts in one hall that shows everything in `game_config.toml`: a vending machine, a gambling machine, two shrines, an anvil, a training dummy for each skill, a chest, a mimic and an open chest, then every monster, every potion and item lying on the floor, gold as a coin, a small stack and a big stack, every monument, and patches of each floor decor (fungus, sprigs) along the bottom wall. The monsters stand still to be looked at; they never move or swing. Each dwarf arrives with 500 gold and three items, and the stairs lead to the real depth 2. A monster, item or decor object added to the config shows up in the hall on its own, so it's the place to check new art under the game's lighting.

```bash
SANDBOX=1 cargo run -- 3001
```

### Hosting

The game runs on [Railway](https://railway.com), in the `a-journey-in-the-dark` project (service `game`), at <https://game-production-fab60a17.up.railway.app>. The `Dockerfile` builds the server and ships it with `game_config.toml`, `client/` and `assets/`; it listens on the `PORT` Railway gives it.

Its own domain is <https://starodub.me/games/journey/>: `starodub.me` is a custom domain on the same `game` service (DNS at Cloudflare: a CNAME for `@` to the service's `*.up.railway.app` target, DNS only, plus Railway's `_railway-verify` TXT record). The game shares that domain with other things to come, so the service runs with `BASE_PATH=/games/journey` and the rest of the domain, `starodub.me/` included, is a 404. With `BASE_PATH` set the Railway address moves into the folder too (`https://game-production-fab60a17.up.railway.app/games/journey/`), since one server answers both. The service also runs with `PUBLIC_URL=https://starodub.me/games/journey/`, so the Railway address sends players and search engines to starodub.me instead of being a second copy of the game that search engines would count as a duplicate.

Railway deploys `main`: every merge into `main` builds and ships it, and nothing else does (see [Branches and releases](#branches-and-releases)). That needs the `game` service's source set to this repository's `main` branch in Railway's settings; until it is, a merge deploys nothing. Don't deploy from your checkout with `railway up`: it would ship whatever is on your disk, and the next merge into `main` would replace it anyway. The build clones the repo, so it only ever has what git tracks, which keeps any 32rogues sheets in your `assets/` off the server (their license forbids handing them out). `.dockerignore` keeps them out of a local `docker build` too.

The bottom-right corner of the page shows which build is running, with the credit and a contact address: the version from `Cargo.toml` and the commit it runs, for example `v0.1.0 · d187e78`. On Railway the commit comes from `RAILWAY_GIT_COMMIT_SHA`, which Railway sets on every deploy. A server run from a checkout asks git, as it starts, which commit the checkout is on (with `cargo run` that's the one just built, though uncommitted edits don't show), and shows the version alone when it can't tell. The server also logs it at startup (`[Server] Build ...`). `/client/index.html` is the same page as `/` (both inside `BASE_PATH` when it is set), filled in the same way. So a player reporting a bug can say which build they met it in, and you can tell whether the latest release has gone out yet.

The server fills in the page's link-preview tags as it sends it (`src/share.rs`): the title and text, and the whole address of the picture, which come from `PUBLIC_URL` when it is set and from the address the request came in on when it isn't. Only the second trusts the request's host, so keep `PUBLIC_URL` set before putting a caching CDN in front: otherwise one forged request could be cached for everyone. `/robots.txt` and `/sitemap.xml` are made the same way; with `BASE_PATH` set every address in them is in the folder, and they are served from it too (`/games/journey/robots.txt`). Search engines only look for robots.txt at the root of a domain, so with `BASE_PATH` set the server also answers `/robots.txt` with the same file, the one address it takes outside its folder. It closes nothing but the game's `api/` folder, so the rest of the domain stays open to search engines; if something else is to own the domain's root, that robots.txt should carry the game's `Sitemap:` line instead. The picture is `client/share.png`, 1200×630, and the tab's icons are `client/favicon.png` and `client/apple-touch-icon.png`; `python3 tools/make_share_image.py capture.png` makes all three again from a capture of the game view (how to take one is at the top of the script). After the game moves to a new address, paste a link into a Discord message to yourself to see the preview the way others will (Discord keeps an old preview for a while, so add `?v=2` to see a fresh one).

Games live in the server's memory, so it runs as one instance, and every deploy ends the games in progress. It costs Railway's Hobby minimum, $5 a month; the server itself uses a few MB of memory.

### Run recordings

The server records every run, so we can see how people really play: where they die, what they buy, how long a depth takes, when they give up. It records only when `RUNS_DIR` is set, into that folder, one file per run:

```bash
RUNS_DIR=runs RUNS_KEY=some-long-secret cargo run
```

Each file is `<unix time it started>-<room>-<random>.jsonl.gz`: gzipped JSON, one line per thing that happened, each with `t` (what it is) and `ms` (milliseconds since the run began):

- `start`: when the run began (`at`, Unix milliseconds), the build (`v0.2.4 · 8679836`), the room, its seats and whether it was the test room.
- `state`: the whole game right after something changed, in `update`: exactly what the players were sent (`GameUpdate` in `src/api.rs`), with the messages and monster steps. The first one, and the first on each new depth, carries the map.
- `cmd`: a command, in `cmd`, as the `player` sent it, before the game applied it (`{"action":"move_up","exploring":true}`).
- `join`, `rejoin`, `disconnect`, `left`: a `player` came, came back, lost their connection or ran out of time to come back.
- `end`: why the run ended (`won`, `wiped`, `everyone left`, `server stopped`, or `server stopped without warning` for a file a crash left open, which the next server closes as it starts), with the depth reached and `run` (rounds, kills, falls).

That is enough to replay a run step by step. A new run in the same room (after a wipe, or Play again) starts a new file. Players are only `player_3` and the random dwarf name the game gave them: no IP address, account or rejoin token goes in. A file is written to as the run goes, ending in `.jsonl.gz.part`, and gets its final name when the run ends.

Players are told: the page's corner says "We record runs." with a **Don't record mine** switch, kept in the browser. A browser that switched it off connects with `record=0`. While a dwarf who said no is in the game nothing is written, and the run they join or switch off in is thrown away, so they're never in a file; switching back on records from then.

To download the finished runs, the server needs `RUNS_KEY` too: `GET /api/runs` lists them (name, tab, size in bytes) and `GET /api/runs/<name>` sends one, both only with `Authorization: Bearer <RUNS_KEY>`. Without `RUNS_KEY`, or with recording off, they're a 404. `tools/fetch_runs.sh` downloads every run the folder doesn't have yet, into `runs/` (which git ignores):

```bash
RUNS_KEY=some-long-secret tools/fetch_runs.sh                      # from starodub.me
RUNS_KEY=some-long-secret tools/fetch_runs.sh http://localhost:3000
```

Read one with `gzip -dc runs/<name>`, or in Python with `gzip.open(path, 'rt')`, one `json.loads` per line.

On Railway, recordings live on a volume, since the service's own disk is wiped on every deploy: the `game` service has a volume mounted at `/data`, and runs with `RUNS_DIR=/data/runs` and a long random `RUNS_KEY`. The volume costs $0.15 per GB a month for the space actually used (and downloading costs $0.05 per GB of traffic); a solo run is about 40 KB and a long two-player run about 250 KB, so a thousand runs cost a few cents a month. The Hobby plan's volume starts at 5 GB. Nothing deletes old runs: when the volume is full, a room whose file can't be written stops recording (the log says `[RUNS]`) and the game goes on, so grow the volume or clear it before then. With a volume attached, a deploy has a moment of downtime while the old server lets go of it. A deploy stops the old server with SIGTERM, which finishes the runs in progress (`server stopped`) before it exits.

### Sprites

The game's own art is drawn with Gemini's image model and cut into sheets by our tools. [docs/art/README.md](docs/art/README.md) is how we do it, and [docs/art/style-guide.md](docs/art/style-guide.md) is the look, with the block every prompt starts with. The look is overgrown dwarf halls lit by teal fungus on warm stone; the dwarves, the orcs and the halls are in it, and the other sheets below are still in the old look and get redrawn in it, depth by depth.

All of the game's art is its own. Each sheet in `assets/` is cut from a generated source image in `art/`, which sits next to the prompt that made it:

| Sheet | What's on it | Source | Cut with |
|---|---|---|---|
| `dwarves.png` | the four player dwarves, one figure in an orange, crimson, azure or violet cloak; each player in a game gets a different one | `art/dwarves-16-source.png`, made in Gemini from `art/dwarves-16-source.prompt.txt` in the orcs' chat, so they match the orcs; all four are the same figure with the cloak recoloured | `tools/cut_sprites.py art/dwarves-16-source.png assets/dwarves.png --grid 64x16 --same-scale --scale 2` |
| `dwarves_menu.png` | the same four dwarves drawn twice as fine, 32 art pixels a square, square for square like `dwarves.png`; your portrait and the party's in the side panels (`menu_sprite_sheet`) | `art/menu-32-source.png`, Gemini's up-res of the 16-pixel dwarf from `art/menu-32-source.prompt.txt`; the cloak recoloured for each player | `python3 tools/draw_menu_dwarves.py` |
| `orcs.png` | two orc warriors (a cleaver, a hammer), three goblins (a blade, a pipe, a sling; the goblin slinger is the one with the sling, the other two aren't used), the warchief; in the new look, 16 art pixels a square | `art/orcs-16-source.png`, made in Gemini from `art/orcs-16-source.prompt.txt` with `art/orcs-16-reference.png` attached | `tools/cut_sprites.py art/orcs-16-source.png assets/orcs.png --grid 96x16 --same-scale --scale 2` |
| `beasts.png` | the giant rat and the troll; in the new look, 16 art pixels a square, no outline | `art/beasts-16-source.png`, made in Gemini from `art/beasts-16-source.prompt.txt` with `art/beasts-16-reference.png` (a dwarf and an orc on the same grid) attached | `tools/cut_sprites.py art/beasts-16-source.png assets/beasts.png --grid 32x16 --scale 2 --cells 2` |
| `halls.png` | the floor, three big flagstones two squares by two, each cut into its four squares (the game lays them staggered like bricks so the floor doesn't show the grid); four clumps of glowing fungus and three sprigs, on nothing so the game can lay them over the floor; the wall pieces: three wall tops, four sandstone front faces, three lit rims and the shadow under a face; three kinds of glow for a wall's face; the stairs down, cut into the floor. The art in the new look, 16 art pixels a square | drawn pixel by pixel in the new palette | `python3 tools/draw_halls.py` |
| `flora.png` | the glowing plants: two teal tree ferns a square wide and three tall, two pink dragon's-blood trees two tall, and two each of the pink lantern pitchers and sundews and the teal fiddleheads, a square each on nothing so the game can lay them over the floor. To their right, the giants, two squares across and four tall: two pink lantern trees and two teal giant fiddleheads. In the new look, 16 art pixels a square | drawn pixel by pixel in the new palette | `python3 tools/draw_flora.py` |
| `monuments.png` | the monuments, each a picture three squares wide: a statue of a dwarf king five squares tall, a pillar four tall and a snapped pillar three tall, overgrown with moss and glowing fungus. In the new look, 16 art pixels a square | `art/monuments-source.png`, drawn by Gemini at its true size | `python3 tools/scale_art.py art/monuments-source.png assets/monuments.png` |
| `dungeon.png` | the old floors, walls and stairs, no longer drawn; the game's default sheet for an object that names none | `art/tiles-source.jpeg` | `tools/cut_tiles.py art/tiles-source.jpeg assets/dungeon.png` |
| `objects.png` | the potion, gold (one coin, a stack, a heap), the chest shut and open, and the mimic, the same chest with teeth; in the new look, 16 art pixels a square | `art/props-16-source.png`, made in Gemini from `art/props-16-source.prompt.txt` with `art/props-16-reference.png` attached | `tools/cut_sprites.py art/props-16-source.png assets/objects.png --grid 112x16 --scale 2` |
| `flames.png` | a fire on the floor and flames on someone burning, six frames each | `art/flames-source.jpeg` | `tools/cut_items.py art/flames-source.jpeg assets/flames.png --count 12 --columns 6 --bottom --block 12` |
| `item_icons.png` | one icon per item, in the order of `game_config.toml` | `art/items-source.jpeg`; after the cut, the loaded die's pips were repainted by hand (Gemini drew three on every face; now one, two and three), so a re-cut needs that fix again | `tools/cut_items.py art/items-source.jpeg assets/item_icons.png` |
| `training.png` | the training dummy, then the icons of the skills it teaches: Toss (a dwarf shot off a spring) and Shoulder slam (a shoulder plate dashing left to right), both at 32 art pixels a square since they only show in the menus. In the new look | the dummy drawn pixel by pixel in the new palette; the icons by Gemini (`art/toss-*`, and `art/menu-32-*`, the up-res of the 16-pixel slam icon in `art/skills-16-source.png`) | `python3 tools/draw_training.py` |
| `features.png` | the gambling machine, the shrine, the anvil and the vending machine; in the new look, 16 art pixels a square | `art/features-16-source.png`, made in Gemini from `art/features-16-source.prompt.txt` in the props' chat | `tools/cut_sprites.py art/features-16-source.png assets/features.png --grid 64x16 --scale 2` |

Every tool snaps the pixels to the game's palette in `art/palette.txt` (the 39 colours of the new look, the same ones `tools/pixel_art.py` draws with), so all the sheets share the same colors. Re-cutting a source made before the new look gives different colors from its sheet in `assets/`; The stairs' lift in `tools/cut_tiles.py` still uses the old colors; nothing the game draws comes from it now. `--grid` tells `cut_sprites.py` the art's own pixel grid, so it keeps each pixel as drawn; a figure too big for its 32×32 cell loses the lines most like their neighbours until it fits. `--same-scale` shrinks every figure on the sheet by the same amount, so a goblin stays smaller than a warrior, `--fit INDEX:WxH` sets one figure's size by hand, `--cells N` cuts figures that touch into N equal columns, and `--scale 2` cuts art in the new look: each figure fits into 16 art pixels, each drawn as a 2×2 block. Squeezing bigger art down that far turns it to mush, so art for the new look has to be generated at 16 pixels a tile to begin with (`art/orcs-16-source.prompt.txt` is the prompt for the orcs). Art with the pink glow in it goes through `cut_sprites.py --grid` or `scale_art.py`: in a JPEG, `cut_items.py` can't tell the brightest pink from the magenta background.

The map is seen from above and a little from the south. The server only says which squares are wall; the client picks each wall's piece from its neighbours. A wall with a room south of it shows its front face (`wall_face` in `game_config.toml`, one of four looks chosen by where it stands), any other wall next to a room shows its top (the `wall_dirt_top` tile, three looks) with a lit rim on each side that faces the room (`wall_rim_north`, `wall_rim_west`, `wall_rim_east`), and the floor at the foot of a face gets its shadow (`wall_shadow`). Solid rock away from every room is left empty, showing `void_color` from `[lighting]`, the darkest violet. The shadow is see-through, so it darkens whichever floor it falls on.

The sheets made before this art came from the [32rogues](https://sethbb.itch.io/32rogues) pack, whose license doesn't allow redistribution or use with generative AI. Nothing in the game uses it any more; never send it to an image model.

### Balancing

`cargo run --release -- sim` has bots play thousands of runs with the current config and reports win rates, deaths by depth, damage by source and more. What we aim for, how the bot plays and what it has found are in [docs/design/balance.md](docs/design/balance.md).

## Branches and releases

- **`dev`** is where work lands. Branch from `dev`, and open pull requests into `dev`.
- **`main`** is what's live. It only changes when `dev` is ready to ship: open a pull request from `dev` into `main` and merge it with a merge commit (not squash or rebase, so `dev`'s commits land on `main` as they are and each release shows as one merge commit). Railway deploys it within a few minutes, which ends any games in progress, so release when nobody is mid-run.
- **After the release is merged, fast-forward `dev` to `main`**: `git fetch origin && git push origin origin/main:refs/heads/dev`. The merge commit only exists on `main`, so without this GitHub shows `main` one more commit "ahead" of `dev` after every release, even though both have the same files. It moves `dev` forward without making a commit, and git refuses it (no force) if `dev` got something new in the meantime; then merge `main` into `dev` with a pull request instead.
- **A release that only touches docs doesn't redeploy.** The Railway service's Watch Paths (Settings → Build) watch everything except what the server doesn't use: `docs/`, `art/`, `tools/`, every `*.md`, `game_object_schema.json`, `run_editor.sh`, `run_server.sh`, `.claude/`, `.gitignore` and `.worktreeinclude`. A push to `main` that changes only those starts no deployment, so nobody's game ends. If you add a file or folder the server doesn't need, add a `!/path` rule there too; one you forget only costs an extra deploy. Tests live inside `src/`, so a test change still redeploys.
- Nothing is pushed or merged into `main` directly, fixes included: they go into `dev` first and ship with the next release.
- **Every release bumps the version, by hand.** The version in the page's corner and in the server's startup log is `version` in `Cargo.toml`; nothing changes it on its own. Just before the release pull request, open one into `dev` titled `chore: version X.Y.Z` that changes it in `Cargo.toml` (`Cargo.lock` is ignored by git, so that's the whole change). While the game is 0.x, raise the middle number (0.1.0 to 0.2.0) when the release changes something a player can see: a feature, a monster or item, a rule, the balance. Raise the last number (0.2.0 to 0.2.1) when it only fixes things. Then title the release pull request with the version, `Release 0.2.0`. Between releases `dev` keeps the last release's version, and the commit next to it in the corner tells its builds apart. Feature and fix pull requests never touch the version.

## Editing content

```bash
./run_editor.sh
```

The script creates a Python virtual environment in `tools/` and opens the editor. It has two tabs:

- **Game Objects:** edit tiles, characters, items and their properties, and click on the sprite sheet to pick each object's sprite.
- **Level Editor:** set room counts, monsters per room, chest counts, extra and wide corridors, alcoves and what's in them, and which monsters can appear on each level, and preview a generated map.

Changes are saved to `game_config.toml`, which the server reads on startup (it won't start without it). Saving drops any comments in the file.

## How it's built

```
src/
├── main.rs            HTTP and WebSocket server (axum), port selection
├── api.rs             rooms, WebSocket session per player, rejoin tokens
├── game_state.rs      turns, players, levels, restarts
├── game_state/features.rs  placing room features and mimics, and using each kind
├── game_state/sandbox.rs   the test room you get with `SANDBOX=1`, which shows every sprite
├── game_state/skills.rs    the dwarves' skills: Toss and Shoulder slam
├── map_generator.rs   dungeon generation and monster and chest placement
├── ai.rs              monster turns and pathfinding
├── combat.rs          blows, item effects, burning and bleeding, and every way to die
├── items.rs           item stats, stacking, chance rolls, statuses and burning tiles
├── share.rs           what a link to the game shows (preview tags, invite text), robots.txt, sitemap.xml
├── recorder.rs        records every run to RUNS_DIR, and the download address for them
├── sim.rs             the balance simulator: bots play whole runs (`cargo run --release -- sim`)
├── chest.rs, consumable.rs
├── feature.rs         room features: vending machine, gambling machine, shrine, anvil, training dummy
└── game_object/       data-driven object registry and schema
client/
├── session.js         start screen, room codes, rejoin token, the invite and leave buttons
├── share.png, favicon.png, apple-touch-icon.png  the link preview's picture and the tab's dwarf
├── game.js            connection, input, your panel, the view's zoom, and drawing the game view
├── party.js           the other dwarves beside the view (or as chips in a phone's header), or the invite while a seat is free
├── phone_layout.js    the phone layout: moves the panels into a stacked screen and the bottom sheet, and nudges the bag when stats or items change
├── touch_controls.js  touch: tap or hold beside your dwarf to walk, taps in a room feature's menu, and the thumb bar's buttons
├── gameconsole.js     the message log
├── hit_effects.js     lunge, flash, sparks and damage numbers when someone is hit
├── death_screen.js    the "You died" screen
├── feature_menu.js    the menu a room feature opens: buy, pull, pray or trade
├── monster_steps.js   plays each monster action as its own hop
├── own_steps.js       shows your dwarf's held-key steps at an even pace, however unevenly the server's answers arrive
├── level_flow.js      the stairs prompt, the card between levels, the boss's health bar, the victory screen
├── sleep_marks.js     the "z" over a monster asleep in an alcove
├── skills.js          the skill key, the skill slot under the view, the slam's aiming arrows and the stars over a stunned monster
├── decor.js           fungus off the grid, the sprigs and spores, glowing walls, where monuments stand
├── sound.js           sound effects (M mutes)
├── recording.js       the note that runs are recorded, and the switch to stop it
└── webgl_lighting.js  the light, in two layers that dim and lift the view
tools/
├── game_object_editor.py
├── cut_sprites.py     cuts a generated character lineup into a sprite sheet
├── cut_items.py       cuts the generated item icon sheet into the items' sprite sheet
├── cut_tiles.py       cuts the generated map tiles into dungeon.png
├── draw_halls.py      draws the floor, fungus, walls, wall glow and stairs into halls.png
├── draw_flora.py      draws the glowing trees and bushes into flora.png
├── draw_training.py   draws the training dummy and lays Gemini's skill icons into training.png
├── draw_menu_dwarves.py  lays the 32-pixel dwarves for the portraits into dwarves_menu.png
├── scale_art.py       turns art Gemini drew at its true size into a sheet (monuments.png)
├── make_share_image.py  makes the link preview's picture and the tab's icons from a capture of the game
├── fetch_runs.sh      downloads the finished run recordings from the server
├── pixel_art.py       the palette and drawing helpers the draw_ scripts for the new look share
└── gen_art.py         asks Gemini's image model for art through the paid API (unused: we use the Gemini app)
art/                   source images for the game's own sprites
```

The server is authoritative: clients only send commands such as "move left", and every result comes back from the server, so all players always see the same game.
