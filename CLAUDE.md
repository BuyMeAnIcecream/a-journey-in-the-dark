# Notes for Claude

## Branches: work goes into `dev`, `main` is live

Every merge into `main` deploys to Railway and ends the games people are playing.

- Start work from `origin/dev`, not `main` (`git fetch origin && git switch -c <branch> origin/dev`).
  A worktree that was cut from `main` gets rebased onto `origin/dev` before its first commit.
- Open pull requests into `dev`: `gh pr create --base dev`. Never leave the base to the
  default, and never open one into `main` for feature work or a fix.
- Never push or merge into `main` yourself. A release is a pull request from `dev` into
  `main`, opened only when the user asks for a release, and merged with a merge commit
  (`gh pr merge --merge`), never squash or rebase.
- Once a release is merged, fast-forward `dev` to `main` so the release's merge commit is on
  both and `main` doesn't show as "ahead": `git fetch origin && git push origin origin/main:refs/heads/dev`.
  Never add `--force`; if git refuses because `dev` moved on, open a PR from `main` into `dev` instead.
- Don't deploy with `railway up`; Railway builds `main` on its own.
- The version (`version` in `Cargo.toml`, shown in the page's corner) is bumped by hand, once
  per release, never in a feature or fix PR. When the user asks for a release, first open a PR
  into `dev` titled `chore: version X.Y.Z` that changes it in `Cargo.toml` (`Cargo.lock` is
  ignored by git, so there's nothing else to commit), then title the release PR `Release X.Y.Z`. While it's 0.x: the middle
  number when players can see something new or different (a feature, content, a rule, balance),
  the last number when the release only fixes things. Going to 1.0 is the user's call.
- **The King's Garden (depths 4 to 6) is built on its own branch, `garden`,** until the whole
  expansion is ready, so `dev` can still be released at any time. For garden work, and only
  that, read `garden` where the rules above say `dev`: start from `origin/garden`, and open the
  pull request with `gh pr create --base garden`.
  - Anything the game can use without the garden (a fix, a balance change, a halls feature)
    goes into `dev` as usual, and reaches `garden` from there.
  - Keep `garden` close to `dev`: merge `origin/dev` into it before starting a piece of garden
    work and after each release. Merge, never rebase or force-push: other branches are cut
    from it.
  - `garden` goes into `dev` once, as one pull request with a merge commit, when the user says
    the expansion is ready. Then delete the branch and this rule.
- The README's "Branches and releases" section is the same process for people.

## Before you call a change done

- `cargo test` passes and `cargo build` has no warnings. Don't add `cargo clippy` warnings
  in code you touch (there are older ones; fixing them in passing is welcome).
- A new game rule gets a test in `src/game_state.rs`, named as a sentence about what the
  player sees (`walking_into_a_wall_does_not_use_the_turn`). Start from the helpers there:
  `game()` loads the real `game_config.toml`, `park_below_wall` puts a player somewhere quiet.
- A change you can see in the browser: run the game and look at it, solo and with two tabs.
- Update `README.md` when you add a feature, a file, or a setting in `game_config.toml`.

## How the game is split

- The server decides everything. The client sends commands and draws what comes back; it
  never works out a game rule itself (damage, who moves, what is walkable).
- Commands are the `PlayerCommand` enum in `src/message.rs`, sent as
  `{"action":"move_up"}` or `{"action":"use_feature","feature":2,"slot":1}`. A new one is a new variant there and
  a `sendCommand(...)` call on the client. Anything that doesn't parse is ignored.
- One update (`GameUpdate` in `src/api.rs`) goes to every client in a room, so it never holds
  a value that differs per player. The client knows its own ID from the welcome message and
  works the rest out (`isMyTurn()` in `game.js`, `standingOnStairs` in `level_flow.js`).
- Content lives in `game_config.toml`: stats, sprites, drop chances, prices. Don't put a
  sprite coordinate or a balance number in Rust or JS; add a field to `GameObject` (and to
  `game_object_schema.json`, which the editor reads) instead.
- The editor rewrites `game_config.toml` and drops its comments. Explain settings in the
  README or the code, not only in a comment in the toml.

## Words

- The dungeon has **depths** (1 to 3); a dwarf has **levels** (from XP). Player-facing text
  must say "depth" for the first. Code still calls depths `level` in places (`GameState::level`,
  `LevelConfig`); in new code name it `depth`.
- Players are dwarves, `EntityController::Player`; monsters are `EntityController::AI`.
- The game's voice is fantasy that doesn't take itself too seriously, in the spirit of the
  Munchkin card game: dry jokes, puns, a wink at the player. Write our own jokes, never lines
  from Munchkin or any other game, and no ad slogans.
- An item's `description` is what the item does, in plain words, then a short joke:
  "Chance on hit to set a monster on fire. Orcs are mostly grease anyway." No numbers and no
  stacking math, the way Risk of Rain 2 shows items; the numbers live in
  `docs/design/items.md`. A player should still know what the item does from the first
  sentence alone.

## Writing code here

- Before writing a helper, look for one. In particular: `Entity::from_object` builds a
  character from its config object, `Dungeon::start` is where players start,
  `GameObjectRegistry::random_of_type` picks a random potion/chest/shop, `dungeon.blocked`
  holds solid squares (closed chests, unsold shops) that everyone but their user walks around,
  anything that hurts goes through a `combat::Fight` (then `fight.finish()`, and the kills to
  `count_kills`) so items and deaths work the same everywhere, and on the client `toScreen`, `inView` and `drawSprite` place and draw things in the view.
- Comments say why, in plain words, from the player's point of view, like the doc comments on
  `GameState`'s methods. Don't write comments that repeat the line under them ("// Check bounds").
- Delete code you replace. No "Deprecated - no longer used" fields, no "for now" empty
  blocks, no debug borders or `console.log` left in. Git has the old version.
- Keep functions small enough to read in one screen. `handle_command` hands each command to
  its own function (`player_step`, `use_feature`, `confirm_stairs`), and `render()` draws one layer per
  function; add new behaviour the same way rather than growing them.
- Server logs go to stderr with a tag (`eprintln!("[WS] ...")`). Don't write log files.
- A client feature is its own file: an IIFE that sets `window.Name` and has
  `update(gameState, myPlayerId)` and `draw(...)` (see `level_flow.js`, `shop_menu.js`). Load it
  in `client/index.html` before `game.js`. Don't copy constants from `game.js`; share them.

## Client canvases: always at screen resolution

The game view is 320×320 game pixels, but every 2D canvas is backed at the screen's own
resolution (2× on Retina) so text, lines and glows stay sharp.

- Get a 2D canvas's context from `sharpContext(canvas)` in `client/game.js`. It sizes the
  bitmap, sets the scale and turns off smoothing; draw in game pixels after that. Never set a
  2D canvas's `width`/`height` to 320 yourself: its text would come out blurry.
- Use `VIEW_PX` for the view's size, not `canvas.width` (that is in screen pixels).
- `shadowBlur` ignores the scale: multiply it by `screenScale()`.
- Text that must not be dimmed by the lighting goes on the `uiOverlay` canvas (see
  `HitEffects.drawText`, `ShopMenu.draw`). The WebGL lighting canvas stays at 320px; it draws
  no text.
