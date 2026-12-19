# Speed

Status: implemented for monsters and dwarves (December 2026). Dwarves start at 1.0; a shrine can make one faster (see [rooms.md](rooms.md)).

## The stat

`speed` is how many actions an entity gets per round, on average.

| Entity | `id` | Speed | Over 10 rounds |
|---|---|---|---|
| Player | `player` | 1.0 | 10 actions |
| Orc | `orc` | 0.8 | 8 actions |
| Orc butcher | `orc_butcher` | 0.8 | 8 actions |
| Goblin slinger | `goblin_slinger` | 0.9 | 9 actions |
| Giant rat | `giant_rat` | 1.5 | 15 actions |
| Troll | `troll` | 0.7 | 7 actions |
| Orc Warchief | `orc_warchief` | 0.9 | 9 actions |

- Set per object as `speed = 0.8` in `game_config.toml`. Range 0 to 2; values outside it are clamped. Leaving it out means 1.0.
- A dwarf's speed only counts in a fight: out of one they walk freely anyway.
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

Only dwarves in a fight (a monster within `AGGRO_RANGE`) take part in a round; the rest walk freely, and their steps tick the monsters only while nobody is fighting (see the README).

Dwarves use the same energy rule as monsters. A dwarf's first fight action in a round adds their speed to their energy and gives them that many actions (always at least one); the round waits until every dwarf in the fight has used theirs. At 1.0 that is one action a round, as before. A dwarf blessed to 1.1 by a shrine gets a second action every tenth round, before the monsters move (`spend_fight_action` in `src/game_state.rs`). Energy starts half full on every depth.

## Showing speed

Each monster action plays as its own pawn move, so a double move reads as two hops, not a two-tile jump.

- **Server.** The monster phase records every move and attack in order (`MonsterStep` in `src/ai.rs`: entity, kind, from, to, which action of the round, speed). They go out once, as `monster_steps`, with the broadcast after that phase. A blocked move records nothing.
- **Client** (`client/monster_steps.js`). Each move is a one-tile hop. A monster's second action waits a short beat after its first. Monsters play at the same time as each other, after any blow the player just struck. An attack plays the usual lunge (`hit_effects.js`), timed to land after the monster's move.
- **Timing only, no new art.** A speed 1.0 hop takes 240 ms; faster monsters hop quicker and higher, slower ones slide lower with a heavy start and stop. The Giant rat (1.5) hops in 160 ms; the Orc (0.8) slides in 300 ms.
- **Status panel.** Your speed shows under Attack and Defense.
- **Input.** A move pressed while monsters on screen are still stepping is held and sent the moment they finish (at most about 0.6 s for a double action). Monsters off screen don't hold you up.

## Not done yet

- **Speed pips** on the pawn's base, showing whether it acts next round, skips, or acts twice.
- **Player moves** still snap; only monster actions are played step by step.
- **Player speed** through items and status effects. Only the shrine changes it so far.

## Considered and left out for now

Speed comes first. Candidates for later:

- **Perception radius** (how far a monster notices players; hardcoded to 5 tiles in `src/ai.rs` today). Cheap, and it makes sneaking possible.
- **Light radius** for players. Fits the theme, and gives torches and items something to change.
- **Regeneration**, better as one flat out-of-combat rule than as a per-entity stat.
- **Accuracy/evasion**: probably never. Defense already reduces damage and crits already add randomness, so misses would be a third dice roll.
