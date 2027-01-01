# Plans

Ideas we want to come back to. Nothing here is built or settled: every number and limit is a
question until someone decides it. When one is picked up, move what was decided to the doc it
belongs in and delete it here.

Most of these came from holding the game against
[a list of 20 mechanics that make games fun](https://x.com/gognaa/status/2137959034422776174)
in December 2026. The rough order is what it costs against what it gives.

## 1. "So close" on the death screen

Dying tells you what killed you, not how near you were. Nothing remembers your best run either.

- Say how much health the Warchief had left when he wins.
- Keep the best run in the browser (depth, kills, turns) and say when this one beat it.
- No effect on balance, and it helps the thing short runs live on: one more go.
- To decide: what counts as "best"; what to say when you die on depth 1.

## 2. A choice at each level-up

Every level is a fixed +10 health and +1 attack, so levelling is never a decision.

- Offer three, pick one.
- Careful with attack: +1 roughly doubled the bot's wins, so the choices can't be raw stats of
  equal size. Measure each with the simulator.
- To decide: what's on offer; whether a fight waits while a dwarf picks (nobody waits for
  anybody in this game); what happens to a pick you walk away from.

## 3. Items that work on each other

Items mostly stack with copies of themselves. Fire hardly touches anything but its target.

- **Bellows** (in the ideas list in [items.md](items.md)) is a good first one: a burning monster
  that dies sets the tiles around it alight, which ties the fire items together.
- Then look for a second pair, say frost with something that shatters.
- Snowballing is the aim (see [balance.md](balance.md)), but pairs multiply: measure with `--give`.

## 4. A moment of being unstoppable

Dwarves get steadily stronger, but nothing makes one briefly enormous.

- A rare find or a shrine blessing that lasts a few rounds, loud enough to change how you play them.
- To decide: where it comes from, how long it lasts, whether the party shares it.

## 5. Press your luck

The gambling machine gets dearer with each pull, but never puts what you've already won at risk.

- Something with "stop now or go again" where going again can lose it: double or nothing on an
  item, or a chest that gets better and nastier the longer you leave it.
- To decide: what may be lost. Losing an item you came in with may just feel bad.

## 6. Does a wardrum pay enough?

Beating drums took the bot's solo wins from 10.8% to 9.8% for about 1 gold more a run (see
"Wardrums" in [balance.md](balance.md)). A gamble that mostly loses stops being one.

- Raise what its monsters drop, or have it pay something of its own.

## 7. The King's Garden's monsters, less predictable

`skill_chance_percent` came with the Warchief's warning, for him and the Orc butcher. The
garden's monsters still use their skill the moment they can.

- Once it has reached the `garden` branch, roll it in `special::begin` for the corrupt tree, the
  werewolf, the pack leader, the spiky flower and the brass gardener.
- The merge will meet itself: both branches have `Warning`, `warned`, `StepKind::Warn`,
  `MonsterStep::squares`, `passesAt` and `laid`, under the same names on purpose. The Warchief's
  charge should become one more kind of `Warning` in `special`.

## Looked at and left out

- **Already in the game:** risk and reward, one resource with two uses, surprise rewards, hidden
  rooms, instant retry, tension and release, comebacks, telegraphed danger, hard counters.
- **Doesn't fit:** combo timers and perfect timing (turns have no clock), a shrinking map, racing
  your own ghost, tools that open up the map.
