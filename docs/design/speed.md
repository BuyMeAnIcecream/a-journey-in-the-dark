# Speed

Status: implemented for monsters (December 2026). Players are fixed at 1.0 for now.

## The stat

`speed` is how many actions an entity gets per round, on average.

| Entity | `id` | Speed | Over 10 rounds |
|---|---|---|---|
| Player | `player` | 1.0 | 10 actions |
| Orc | `orc` | 0.8 | 8 actions |
| Orc squire | `week_ork` | 1.1 | 11 actions |

- Set per object as `speed = 0.8` in `game_config.toml`. Range 0 to 2; values outside it are clamped. Leaving it out means 1.0.
- The player's `speed` is not read yet: players always act once per round.
- 0 never acts (totems, turrets). 2 acts twice every round.
- Speed is exact over time: a 0.9 entity gets 9 actions in any 10 rounds, 90 in 100.

## How turns work with speed

The round structure doesn't change: all players act, then all monsters act.

Each monster has an **energy** counter:

1. At the start of the monster phase it gains energy equal to its speed.
2. It takes one action for every full 1.0 of energy and spends 1.0 per action.
3. The leftover fraction carries over to the next round.

Energy starts at 0.5, half full. So anything with speed 0.5 or more acts on its first round, and a skipped or extra action lands mid-cycle rather than on first contact.

Because energy never ends a round at 1.0 or more, speed 2 is the most a monster can get: 2 actions per round.

The server counts energy in hundredths (integers), so 0.1 steps never drift from float rounding.

Speed is deterministic, with no dice roll. Players can learn a monster's rhythm and plan around it.

## Co-op

Players stay at speed 1.0, one action each per round, so the player phase is unchanged.

When haste or slow effects arrive, the same energy rule extends to players. A player with energy left gets another action in the same player phase, and the phase ends when every player is out of energy.

## Not done yet

- **Showing speed.** The client snaps entities to their new tile, so a monster's two actions in one round look like a two-tile jump. The plan for pawn-style movement:
  - play each action as its own hop, with a short pause between them;
  - fast monsters hop quickly, slow ones slide heavily;
  - pips on the pawn's base show whether it acts next round, skips, or acts twice.

  This needs the server to send each action in order, not just the end-of-round snapshot.
- **Player speed** through items and status effects (see Co-op).

## Considered and left out for now

Speed comes first. Candidates for later:

- **Perception radius** (how far a monster notices players; hardcoded to 5 tiles in `src/ai.rs` today). Cheap, and it makes sneaking possible.
- **Light radius** for players. Fits the theme, and gives torches and items something to change.
- **Regeneration**, better as one flat out-of-combat rule than as a per-entity stat.
- **Accuracy/evasion**: probably never. Defense already reduces damage and crits already add randomness, so misses would be a third dice roll.
