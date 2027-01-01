# Balance

How we tune monsters, items and depths: what we're aiming for, the simulator that measures
it, and what it found.

## Targets

Agreed in December 2026:

- **Solo, the bot wins about 10% of runs** (it was 30% until the great rebalance), with
  deaths spread over all three depths.
- **Items snowball, like Risk of Rain 2.** Modest at first, a lucky stack makes you strong by
  depth 3, and the monsters scale up so it's still a fight.
- **The bot clears everything:** every monster, every chest, then the stairs. That's how
  we play.
- **Co-op: about the same as solo,** with more monsters, more health for each and more
  chests per extra dwarf (see "Co-op, December 2026").

## The simulator

`src/sim.rs`. Bots play whole runs through the same `GameState` the server uses, with the
real `game_config.toml`, and a report sums the runs up. Thousands of runs take seconds.

```bash
cargo run --release -- sim                          # 1000 solo runs
cargo run --release -- sim --runs 5000 --players 2
cargo run --release -- sim --give glass_of_milk:5   # every dwarf starts with 5 milks
cargo run --release -- sim --csv runs.csv           # one row per run, for a spreadsheet
cargo run --release -- sim --skip anvil,shrine      # the bot leaves those features alone
cargo run --release -- sim --no-skills              # the bot never tosses or slams
cargo run --release -- sim --miss-warnings 50       # it overlooks half of the monsters' warnings
cargo run --release -- sim --config try.toml        # try numbers without editing the real file
cargo run --release -- sim --save-winners w.jsonl   # keep the dwarves who beat the next boss (or this depth, with none left)
cargo run --release -- sim --from w.jsonl           # start with them, on the depth after
```

The report gives:

- the win rate (with its ± margin), and where runs died
- the party's health, level, items, rounds and kills when it left each depth
- damage dealt by source: plain blows, crits, and each item effect
- the gold on each depth against the price of everything for sale there, and what one more
  prospector's pan adds (see "The economy")
- per-run totals: potions, item healing, spills, canary saves, gold, purchases
- what killed the party
- the win rate of runs that ended holding each item

`SIM_DEBUG=1` prints the game state of any run where the bot got stuck.

**The bot:**

- **In a fight:** it hits the weakest monster next to it, closes in otherwise, and goes for a
  potion within 3 steps when below 60% health.
- **Out of a fight, in this order:**
  1. a potion, if hurt
  2. loot
  3. chests
  4. every monster it can reach
  5. the room features, nearest first:
     - a vending machine: the dearest item it can afford
     - a gambling machine: pull while an item from it costs, on average, no more than the
       vending machines' average price
     - a shrine: pray only at 75% health or more
     - an anvil: trade only for an item clearly worth more than what the anvil may take,
       judged by rarity and counting the stacks it may break
  6. the stairs

  Below 60% health once a boss is dead, it picks up what he dropped and takes the stairs: the next depth
  heals everyone.
- **Items change how it fights:**
  - With the **smoking sleepers**, when a monster next to it isn't burning yet and is no
    faster than it, it steps away (if it isn't hurt), so the monster follows over the fire.
  - With **back to the wall**, it hunts monsters that have company first, and in a fight
    against one monster with more coming it steps out of a corridor into open floor.
- **It never flees,** and it never pulls monsters into a corridor to fight them one at a
  time. It judges items by rarity, which is a poor guide (the morning star is common and
  one of the best), so it plays the anvil badly: see "The great rebalance". A careful
  person does better than it, so use its numbers to **compare settings**,
  not as the win rate players will see.

Bonus damage from items like the morning star and back to the wall is inside the blow
numbers. To measure what one item is worth, compare a `--give` run against a plain one.

## Baseline, December 2026

The config as merged with the 17 items: 5,000 solo runs, and 2,000 runs each for 2, 3 and 4
players.

### Solo: too easy overall, and hardest at the start

| | |
|---|---|
| Won | **42%** (± 1.4), target 30% |
| Died on depth 1 | 23% of runs (23% of those who got there) |
| Died on depth 2 | 24% of runs (**31%** of those who got there) |
| Died on depth 3 | 12% of runs (22% of those who got there) |

| Leaving depth | Health | Dwarf level | Items | Rounds | Kills |
|---|---|---|---|---|---|
| 1 | 60% | 2.2 | 3.3 | 245 | 5.6 |
| 2 | 56% | 3.9 | 6.8 | 328 | 10.2 |
| 3 (the win) | 51% | 5.3 | 9.9 | 228 | 13.1 |

The difficulty runs backwards. Depth 2 kills the most players, and depth 3 the fewest of
those who reach it, because the monsters don't change between depths: the same orc
(40 health, attack 10, defense 5) and orc squire (20, 5, 3) on all three. Meanwhile a dwarf
gains about 4 levels (+43 health, +4 attack) and about 10 items.

**Orcs out-trade a new dwarf.** Defense is subtracted from every hit, so a level-1 dwarf deals
10 − 5 = 5 to an orc (8 hits to kill it) while the orc deals 10 − 3 = 7 back. Orcs land 88%
of the killing blows. The orc squire lands 7%, and the Warchief 6%.

### Damage: crits dominate, item effects barely register

| Source | Share of damage dealt |
|---|---|
| Plain blows | 59% |
| Crits | **32%** |
| Porcupine quills | 5.2% |
| Bleed | 1.4% |
| Burn | 1.2% |
| Zap | 0.4% |
| Gunpowder blast | 0.1% |

- **Crits are worth far more than their 15% chance suggests.** The ×2 applies before defense,
  so against an orc a crit does 20 − 5 = 15 against a normal 5: three times as much. The same
  goes for every percentage bonus (loaded die, morning star, back to the wall): defense makes
  them count double.
- **The damage items are too weak to feel.** Even together, burn, bleed, zap and blast deal
  about 3% of the damage.

### Stacking barely happens

A winning run ends with about 10 items, but its most-copied item averages 2.5 copies, and
only 43% of winners hold any item 3 or more times. With 10 chests and about half a shop
purchase per run (56 gold found, 0.55 items bought), there aren't enough items for a
snowball. The shop hardly matters.

### Co-op: far too easy

| Players | Won | Items per dwarf at the end |
|---|---|---|
| 1 | 42% | 9.9 |
| 2 | 91% | 4.8 |
| 3 | 99% | 3.2 |
| 4 | 97% (2.5% stuck, see below) | 2.4 |

The monsters don't grow with the party. A dwarf who falls comes back on the next depth, so
only a wipe ends a run. The items are shared out, so each dwarf's build is thin.

### A bug the simulator found

In a fight, a dwarf boxed in by teammates and walls has no legal move. Bumping a teammate
does nothing, so the round waits for that dwarf forever and the game is stuck. This happened
in 2.5% of 4-player runs and 0.2% of 2-player ones. Fixed: space now waits a turn, and the
bot waits when it has nowhere to step.

## Item power, December 2026

Measured before the retune below; kept to show why each change was made.

Each item was given to the dwarf at the start, at 1, 3 and 5 copies, for 2,000 solo runs per
setting. The baseline was 5,000 runs with no starting items, which won **41.0%**. The table
shows how many points each setting adds to that win rate; with 2,000 runs, each number is
good to about ± 2 points.

| Item | Rarity | ×1 | ×3 | ×5 | Why |
|---|---|---|---|---|---|
| Count's tooth | uncommon | **+40** | +53 | +55 | each crit heals 30% of its damage, plus +5% crit chance |
| Snowflake | uncommon | **+40** | +59 | +59 | slows every monster hitting you by 30% for the whole fight |
| Morning star | common | +28 | +56 | +59 | +50% on the first hit, doubled again by defense |
| Canary in a cage | rare | +25 | +54 | +59 | one saved death per depth per copy |
| Porcupine vest | common | +22 | +48 | +57 | 2 damage per hit taken, ignoring defense; your own blow does 5 |
| Rage snack | common | +13 | +35 | +50 | stacks well |
| Trophy belt | uncommon | +13 | +10 | +12 | **doesn't stack:** copies only raise a cap that's never reached |
| Serrated dagger | common | +12 | +29 | +42 | stacks well |
| Match box | common | +10 | +23 | +31 | stacks well |
| Ace of spades | rare | +8 | +19 | +24 | only as good as the other items you hold |
| Loaded die | common | +7 | +23 | +34 | stacks well |
| Glass of milk | uncommon | +7 | +21 | +34 | stacks well |
| Back to the wall | uncommon | +6 | +11 | +14 | the bot rarely has 2+ monsters on it |
| Key in the thunder | uncommon | +4 | +5 | +12 | 20% for 6 damage, and only with a second monster close by |
| Prospector's pan | common | +2 | +1 | +1 | gold buys almost nothing (about half an item a run) |
| Smoking sleepers | uncommon | 0 | −1 | 0 | monsters rarely walk over the trail |
| Gunpowder pouch | uncommon | −2 | +1 | +3 | 15% for 8 damage, and only to monsters next to the one that died |

**What it says:**

- **Five items are too strong from one copy:** the tooth, snowflake, morning star, canary and
  vest each add 22 to 40 points. One of them nearly decides a run, and three to five copies
  win almost every time. For a snowball, one copy should add a few points and the stack
  should do the rest.
- **The middle group already plays the way we want:** the rage snack, serrated dagger, match
  box, loaded die and glass of milk add 7 to 13 points at one copy and 31 to 50 at five.
- **Four items do almost nothing:** the prospector's pan, smoking sleepers, gunpowder pouch
  and key in the thunder. The pan needs the shop to matter. The other three need crowds:
  more monsters per room, or monsters that follow you over the fire.
- **The trophy belt has a stacking bug in its numbers.** It gives +1 health per kill whatever
  the copies, so setting `per_stack = 1` would make each copy add 1 per kill.
- **Defense inflates every percentage.** It's subtracted after bonuses, so +50% on a 10-attack
  hit against 5 defense doubles the damage. Changing how defense works would shift most of
  this table.

**Caveats:**

- These numbers are measured against today's monsters, which are too easy and don't scale
  with depth. Flat-damage items (vest, bleed, burn, zap) will lose value once monsters get
  more health, and percentage items will keep theirs. So retune the items **after** the
  monsters scale, then run this table again.
- A starting copy is worth more than one found on depth 3.
- The bot doesn't play to an item's strengths: it never lures monsters over fire or into a
  crowd.

To rerun the table (bash):

```bash
for id in match_box counts_tooth smoking_sleepers glass_of_milk gunpowder_pouch porcupine_vest loaded_die canary morning_star trophy_belt serrated_dagger prospectors_pan ace_of_spades rage_snack key_in_the_thunder back_to_the_wall snowflake; do
  for c in 1 3 5; do echo "$id x$c: $(cargo run -q --release -- sim --runs 2000 --give $id:$c | grep '  won')"; done
done
```

## Retune, December 2026

Three changes, then the depths tuned back to the target.

**Two new monsters, and more of them.** Every depth now has at least one monster a room.

| Monster | Health | Attack | Defense | Speed | XP | Job |
|---|---|---|---|---|---|---|
| Giant rat | 12 | 5 | 0 | 1.5 | 1 | fast fodder in numbers; feeds the on-kill and crowd items |
| Troll | 60 | 12 | 2 | 0.6 | 6 | slow brute; low defense, so it rewards flat damage over percentages |

| Depth | Monsters a room (was) | Monsters |
|---|---|---|
| 1 | 1–2 (0–2) | orc, orc squire, giant rat |
| 2 | 1–2 (1–2) | orc, orc squire, giant rat, troll |
| 3 | 2–3 (1–3) | orc, giant rat, troll, and the Warchief |

**Items.** The count's tooth lost its +5% crit chance. Number changes:

| Item | Was | Now |
|---|---|---|
| Count's tooth | heals 30% of a crit (+30%) | 10% (+10%) |
| Snowflake | 30% chill (+30%) | 10% (+10%) |
| Morning star | +50% (+50%) | +25% (+25%) |
| Porcupine vest | 2 back (+2) | 1 back (+1) |
| Trophy belt | +1 a kill whatever the copies | +1 a kill per copy |
| Gunpowder pouch | 15% (+15%) for 8 | 35% (+25%) for 15 |
| Key in the thunder | 20% (+10%) for 6 | 30% (+20%) for 10 |
| Back to the wall | +30% (+30%) | +50% (+50%) |
| Prospector's pan | 2 gold (+2) | 4 gold (+4) |
| Smoking sleepers | 20% (+10%), 3 a round | 40% (+20%), 4 a round |

**Result, 4,000 solo runs:** wins **29.5%** (± 1.4). Deaths: 19% of runs on depth 1, 21% on
depth 2 and 30% on depth 3, so half the runs that reach depth 3 die there. Orcs land 53% of
the killing blows, trolls 35%, the Warchief 9%.

**Item table after the retune.** Measured with the base at 19% (the troll still had 13
attack and depth 2 up to 3 monsters a room), the tooth at 15% and the gunpowder at 25% for
12. Points over that base, ± 2:

| Item | ×1 | ×3 | ×5 |
|---|---|---|---|
| Canary in a cage (rare) | +26 | +67 | +79 |
| Count's tooth | +24 | +54 | +64 |
| Snowflake | +16 | +47 | +68 |
| Rage snack | +15 | +45 | +65 |
| Trophy belt | +15 | +48 | +68 |
| Ace of spades (rare) | +15 | +28 | +38 |
| Morning star | +14 | +49 | +72 |
| Back to the wall | +13 | +19 | +23 |
| Porcupine vest | +12 | +28 | +40 |
| Serrated dagger | +10 | +28 | +44 |
| Glass of milk | +10 | +28 | +42 |
| Loaded die | +10 | +26 | +39 |
| Match box | +9 | +21 | +31 |
| Key in the thunder | +9 | +23 | +35 |
| Prospector's pan | +4 | +3 | +1 |
| Smoking sleepers | +4 | +2 | +3 |
| Gunpowder pouch | +3 | +9 | +11 |

- Most items now add 9 to 16 points from one copy and 30 to 70 from five: the snowball.
- The tooth was still the strongest uncommon at 15%, so it went down to 10% after this table.
  The gunpowder went up after it too. Both need the table run again.
- The pan and the sleepers still do nothing **for the bot**: it spends gold only when it
  passes a shop, and it never leads monsters over fire. Judge those two by playing.

## Co-op, December 2026

Before: only the Warchief grew with the party, and 2 dwarves won 90%. Now each dwarf after
the first brings more monsters, more health for each and more chests (`[party]` in `game_config.toml`),
added when a depth is built and when someone joins mid-depth. 600 runs each, ± 4:

| Extra monsters / health per dwarf, no extra chests | 2 dwarves | 3 | 4 |
|---|---|---|---|
| none (before) | 90% | 99% | 97% |
| +25% / +5% | 71% | 88% | 92% |
| +30% / +10% | 60% | 66% | 65% |
| +40% / +10% | 58% | 58% | 52% |
| +50% / +10% | 51% | 48% | 37% |
| +60% / +10% | 46% | 40% | 28% |
| +40% / +15% | 44% | 37% | 23% |
| +50% / +15% | 44% | 24% | 15% |
| +50% / +20% | 33% | 15% | 5% |

The game only makes solo and 2-dwarf games (3 or 4 need `?players=` in the URL), so it's
tuned for 2. At +50% monsters and +20% health, 2 dwarves won 29.6%, but each ended a run with
about 5 items, half of solo's 10: the chests didn't grow with the party.

So the chests grow too, by 75% per extra dwarf (3 become 5 on depth 1). That lifted 2 dwarves
to 58% and about 8 items each, and the monsters went up to match (2,000 runs, ± 2):

| Extra monsters / health per dwarf, with +75% chests | 2 dwarves |
|---|---|
| +50% / +20% | 58% |
| +75% / +20% | 47% (1,000 runs) |
| +60% / +30% | 35% (1,000 runs) |
| **+70% / +30%** | **31%** |
| +75% / +30% | 25% |

**Chosen: +70% monsters, +30% health, +75% chests.** Over 3,000 runs, 2 dwarves win **29.1%**
(± 1.6), the same as solo. 46% of runs die on depth 3. Trolls and orcs each land about 40% of
the killing blows, the Warchief 18%. Three and four dwarves weren't re-measured; with the
old +50% / +20% they were already much too hard.

Space now waits a turn. That fixed the bot getting stuck when teammates boxed it in (0.1% of
2-dwarf runs now). Four-dwarf runs still get stuck 3% of the time, for some other reason.

## The great rebalance, December 2026

Solo had drifted to about 50% after the room features and mimics came in. The new target is
**about 10%**, reached mostly by toning down items, features and level-ups. First, where the
power comes from. The bot now uses the room features; all numbers below are with
`--skip anvil` (see the anvil, below). Solo, ± 2 unless noted.

**Base: 55.2%** (8,000 runs, ± 1.1).

### Level-ups and potions: the biggest levers

| Change | Won | Points |
|---|---|---|
| No healing on level-up (`heal_percent` 30 → 0) | 5% | −50 |
| No attack per level (1 → 0) | 10% | −45 |
| No health per level (10 → 0) | 32% | −24 |
| Lesser potion heals 10, not 20 | 20% | −35 |
| No levels at all | 0% | −55 |

### Room features

| Change | Won | Points |
|---|---|---|
| No room features at all | 38% | −17 |
| Bot skips the vending machine (4,000 runs, anvil on) | 41% | −7 |
| Bot skips the gambling machine (same) | 44% | −4 |
| Bot skips the shrine (same; it prays 0.2 times a run) | 45% | −2 |
| Shrine gives no attack | 54% | −1 |
| No mimics | 62% | **+7** |
| Bot skips the anvil (4,000 runs) | 56% | **+8** |

- **The anvil:** the bot judges items by rarity, so its trades throw away good commons and
  it does better without it. A player who knows the items can funnel junk into their best
  stack, so it's likely strong in people's hands; judge it by playing.
- **Mimics** cost more than the item they drop.

### Crits

| Change | Won | Points |
|---|---|---|
| Dwarf crit chance 15% → 10% | 44% | −12 |
| Dwarf crit damage ×2 → ×1.5 | 39% | −16 |

### Items

Starting with 1 or 3 copies, 2,000 runs each; points over the 55.2% base. A higher base
squeezes these, so they read lower than the same items would at 10%.

| Item | Rarity | ×1 | ×3 |
|---|---|---|---|
| Canary in a cage | rare | **+24** | **+43** (98% won) |
| Snowflake | uncommon | +15 | +37 |
| Morning star | common | +15 | +35 |
| Trophy belt | uncommon | +14 | +33 |
| Rage snack | common | +14 | +33 |
| Count's tooth | uncommon | +14 | +26 |
| Porcupine vest | common | +12 | +28 |
| Serrated dagger | common | +11 | +27 |
| Glass of milk | uncommon | +10 | +23 |
| Ace of spades | rare | +9 | +17 |
| Key in the thunder | uncommon | +9 | +18 |
| Match box | common | +9 | +21 |
| Loaded die | common | +8 | +20 |
| Back to the wall | uncommon | +8 | +12 |
| Prospector's pan | common | +5 | +9 |
| Gunpowder pouch | uncommon | +3 | +8 |
| Smoking sleepers | uncommon | +1 | −1 |

### First item changes

The canary breaks after one save, the snowflake has a chance to chill (25% slower) instead
of always chilling, the trophy belt stops at 10 a copy, the dagger and gunpowder stack
damage instead of chance (the gunpowder always goes off), and back to the wall gives +25%
(+10% a copy). The bot kites with the sleepers and seeks crowds with back to the wall (see
"The bot"). Then the table again, with 10 copies to show how far each stacks. Base
**50.0%** (8,000 runs), anvil off; points over it, ± 2:

| Item | ×1 | ×3 | ×10 |
|---|---|---|---|
| Canary in a cage | **+22** | +43 | +50 (every run won) |
| Morning star | +15 | +38 | +50 (every run won) |
| Rage snack | +15 | +37 | +50 (every run won) |
| Ace of spades | +14 | +22 | +29 |
| Count's tooth | +13 | +30 | +42 |
| Porcupine vest | +13 | +29 | +46 |
| Serrated dagger | +12 | +17 | +29 |
| Snowflake | +11 | +20 | +27 |
| Trophy belt | +10 | +17 | +18 |
| Glass of milk | +9 | +25 | +46 |
| Loaded die | +9 | +22 | +46 |
| Match box | +8 | +23 | +36 |
| Key in the thunder | +8 | +19 | +22 |
| Prospector's pan | +7 | +7 | +8 |
| Smoking sleepers | +7 | +13 | +14 |
| Back to the wall | +5 | +5 | +12 |
| Gunpowder pouch | +3 | +7 | +19 |

- **The canary is still the strongest item.** One save is worth almost as much as one save
  per depth was (+24): the bot mostly needs it once.
- **Linear stacks run away:** the morning star, rage snack, vest, loaded die and tooth win
  nearly every run at 10 copies. With more depths, those need a curve.
- **Kiting works:** with the sleepers the bot takes about 17 kiting steps a run and burns do
  3 times the damage (6% of it, from 2%); the item went from +1 to +7.
- **Crowds don't form:** with back to the wall the bot steps into the open and hunts groups,
  but only about 6% of its blows have 2 or more monsters around, with or without the item.
  Rooms hold 1 to 3 monsters, spread out.

### The result

From the 45% that the item changes above left (with the latest `dev`: the anvil offers one
item, the shrine gives defense), each candidate measured solo:

| Candidate | Won |
|---|---|
| The item changes above | 45% |
| E: curves for the rage snack, loaded die, count's tooth, match box and key; canary leaves 10%; level-up heals 25%; potion drops 20%; mimics drop an item half the time; shop prices ×1.5; gambling wins 30% | 20% |
| F: E, plus smaller numbers for the strongest items and potion drops at 15% | **9.3%** (10,000 runs, ± 0.6) |

The item table on E, which decided F's cuts (points over its 19% base, ± 2): the tooth
+13 / +30 (one copy / three), canary +10 / +31, ace +11 / +23, rage snack +9 / +24, morning
star +9 / +19, vest +8 / +25, match box +8 / +13, milk +7 / +24; the rest +2 to +7 from one
copy. So F took the tooth to 5, the rage snack and match box to 7, the morning star to 18 and
the milk to 4 (all curved), and made the vest uncommon.

**Chosen: F.** What changed, from before the rebalance:

| Setting | Was | Now |
|---|---|---|
| Level-up heal (`heal_percent` in `[progression]`) | 30% | 25% |
| Monster potion drop (`potion_drop_percent`, each monster) | 25% | 15% |
| Mimic item drop | 100% | 50% |
| Gambling win (`gamble_win_percent`) | 40% | 30% |
| Shop prices: common / uncommon / rare | 12 / 20 / 35 | 18 / 30 / 50 |
| Canary leaves you at | 20% | 10% |
| Count's tooth | 10% (+10%) | 5%, curved |
| Rage snack | 10% (+10%) | 7%, curved |
| Match box | 10% (+10%) | 7%, curved |
| Loaded die | 4% (+4%) | 5%, curved |
| Key in the thunder | 30% (+20%) | 23%, curved |
| Morning star | 20%, curved (25) | 15%, curved (18) |
| Glass of milk | about 5%, curved | about 4%, curved |
| Porcupine vest | common | uncommon |

Solo, 10,000 runs: **9.3%** won (± 0.6). Deaths: 30% of runs on depth 1, 32% on depth 2,
29% on depth 3. A run ends with about 5 items (it was 8), finds 74 gold and drinks 4
potions. Orcs land half the killing blows, trolls 30%, mimics 8%.

**Fewer shrines.** After playing it, shrines felt too common, so they now have half the weight of
the other features (`shrine_weight = 1`, the rest 2): one feature in seven instead of one in
four. Solo moved from 9.3% to 9.9% (± 0.6, 10,000 runs), within reach of noise; the extra
vending machines, gambling machines and anvils help a little more than the lost shrines did.

### Co-op, retuned

With the solo numbers above and the old `[party]` (+70% monsters, +30% health, +75% chests per
extra dwarf), 2 dwarves won 2.8%. Each dwarf left depth 2 with about 6 items to solo's 8: the
dearer shops and rarer drops are shared out between two. The chests stayed at +75%; the
monsters came down (2,000 runs each, ± 2):

| Extra monsters / health per dwarf | +10% health | +20% | +30% |
|---|---|---|---|
| +30% | 37.0% | 21.7% | 9.6% |
| +40% | 29.0% | 16.2% | 7.4% |
| +50% | 25.9% | 12.2% | 4.9% |
| +60% | 21.2% | 9.2% | 3.4% |
| +70% | 17.3% | 8.4% | 2.8% |

Monster health matters more than their number. At 5,000 runs with +20% health: +60% monsters
won 10.2% (± 0.8), +65% 8.2%, +70% 7.2%.

**Chosen: +60% monsters, +20% health, +75% chests.** 2 dwarves win **10.2%** (± 0.8), the
same as solo. They die later than a solo dwarf: 11% of runs end on depth 1, 27% on depth 2 and
52% on depth 3, where orcs and trolls land 80% of the killing blows and the Warchief 10%.
With these numbers 3 dwarves win 7.0% and 4 win 1.8% (1,000 runs each).

## The economy, December 2026

**Target:** the gold on a depth buys **75 to 85%** of what that depth has for sale, without the
prospector's pan, and each pan adds about **5%** more.

**What counts as for sale**, as the sim prices a depth when the party arrives (`economy` in
`src/sim.rs`):

- one item from each vending machine, at its three items' average price
- each gambling machine's first **2** pulls (5 + 10 gold). The first two cost less together
  than a common item; the third costs 20, more than a common, for a 30% chance, so from there
  on it's a real gamble, not shopping. To count 3, change `PRICED_PULLS`.
- each training dummy's skill (20)

**The gold** is what the depth holds on arrival: the alcove piles, and the average gold of every
monster and mimic on it. Gold carried down from the last depth doesn't count. A pan copy is
worth the depth's kills times its gold a kill.

**Before:** depth 1's gold bought 41% of it, depth 2's 59%, depth 3's 100%, and one pan added
70% of a depth. Prices are the same on every depth, but depth 3 has twice the monsters (2 to 3 a
room, and trolls), so monster gold alone couldn't even it out. Each depth now has
`gold_percent`, which scales its monsters' gold and its alcove piles. The pan drops 0.3 gold a
kill, rounded up at random (a 1-gold nugget on 30% of kills), from 4.

| Depth | `gold_percent` | Gold | For sale | Buys (was) | One more pan (was) |
|---|---|---|---|---|---|
| 1 | 195 | 49 | 60 | **81%** (41%) | +5% (+68%) |
| 2 | 140 | 58 | 70 | **82%** (59%) | +5% (+68%) |
| 3 | 78 | 63 | 80 | **78%** (100%) | +6% (+73%) |

**What it did to the win rate** (the config before this had drifted to 14% solo since "The
result" above):

| | Solo (8,000 runs) | 2 dwarves (3,000 runs) |
|---|---|---|
| Before | 14.3% (± 0.8) | 15.2% (± 1.3) |
| After | **18.6%** (± 0.9) | **21.2%** (± 1.5) |

The bot buys 1.2 items a run (it was 0.96), wins 0.42 items from the gambling machines (0.38)
and learns a skill in 0.40 runs (0.30). Deaths moved a little from depths 1 and 2.

**Co-op:** a bigger party brings more monsters (+60% a dwarf), so 2 dwarves found 125 to 134%
of a depth between them, about 65% each. Each dwarf after the first now brings 50% more vending
machines (`extra_shops_percent` in `[party]`), but only in rooms without a feature, and a depth
has about one of those, so +100% does no more than +50%. 2 dwarves, 3,000 runs each:

| | For sale (depth 1 / 2 / 3) | Buys | Items bought a run | Won |
|---|---|---|---|---|
| No extra machines | 60 / 68 / 75 | 125 / 133 / 134% | 1.72 | 19.7% (± 1.4) |
| **+50% (chosen)** | 70 / 79 / 87 | **107 / 114 / 115%** | 2.20 | 20.0% (± 1.4) |
| +100% | 70 / 80 / 88 | 107 / 112 / 112% | 2.16 | 19.9% (± 1.4) |

So about 55% each, short of solo's 80% on purpose, and the win rate doesn't move.

## Next experiments

1. **Rerun the item table** on the final numbers.
2. **Co-op deaths pile up on depth 3** (half of all 2-dwarf runs). Fewer extra monsters on
   depth 3, or more on depth 1, would spread them out like solo's.
3. **Depth 1 deaths** are 30% of solo runs, as many as on depth 3. Items barely help there
   (a run holds about 3 when it leaves depth 1), so a gentler first floor would leave more
   of the difficulty for later.
4. **3 and 4 dwarves** (7% and 1.8%), if the game ever offers them: a per-party-size table, or a gentler boss.

## Monsters that answer kiting, December 2026

The Orc squire (20 health, attack 5, defense 3, speed 1.1) was a giant rat with more armour,
and it's gone. In its place, from depth 1, the **goblin slinger** (14 health, attack 5,
defense 1, speed 0.9, 2 XP) throws at a dwarf up to 4 squares away in a clear straight line and
steps back from one next to it. The **Warchief** charges a dwarf up to 4 squares away in a
straight line and hits in the same action. The **troll** went from speed 0.6 to 0.7. Together
they stop a dwarf with the smoking sleepers from winning by walking away from everything.

The bot now opens about 3 in 4 hidden alcoves (it notices 75% of cracked walls), and doesn't
try to lead a slinger over its fire, since a slinger throws at its back instead. 3000 runs each,
with that bot, `dev`'s config against the new one:

| | `dev` | New monsters |
|---|---|---|
| Solo, wins | 12.0% (± 1.2) | 11.7% (± 1.2) |
| Two dwarves, wins | 18.2% (± 1.4) | 18.6% (± 1.4) |
| Solo, killed by a goblin slinger | (squire 3.1%) | 6.8% |
| Solo, runs ending with the smoking sleepers that won | 20% | 20% |

No change in the win rate. The bot kites badly (a fraction of a kiting step a run), so these
runs can't show what the slinger and the charge do to a player who runs from everything; that
was the point of them, and it needs playing to judge.

Playing it, chasing a slinger was the frustrating part: dwarves move first and it hopped
away right after, so a dwarf only got a swing on the one round in ten it didn't act, or once
it was in a corner. Now it hops back only once: a dwarf who catches up with it gets a fight,
and it hops again only after it got clear (no dwarf next to it on one of its actions).
3000 runs each, hopping every time against hopping once:

| | Every time | Once |
|---|---|---|
| Solo, wins | 10.5% (± 1.1) | 10.6% (± 1.1) |
| Two dwarves, wins | 14.8% (± 1.3) | 18.0% (± 1.4) |
| Solo, killed by a goblin slinger | 6.9% | 6.1% |

Solo is no easier, since the bot doesn't chase slingers much; two dwarves win a little more
often, likely because one of them can now pin a slinger while the other gets there.

## The Orc butcher's chop, December 2026

The orc with the cleaver became its own monster, the **Orc butcher**, and from depth 2 it
takes the plain orc's place (orcs stay on depth 1). Its chop: while it's ready the cleaver
glints, and the butcher's next blow on a dwarf also adds bleeding; then it's 4 of the butcher's
rounds before the next. A first try, an orc with a 2-stack, 2-damage chop added next to the
orcs, took solo wins from 12% to 3%. Some of that was only the mix: a fifth monster type that's
another orc, even with no chop, made more of every room orcs (7.6%). Solo, 2000 runs each
(3000 for the first two rows):

| Butcher | Wins |
|---|---|
| None (before) | 12.3% (± 1.2) |
| Next to the orcs, 40 health, chop 2 stacks of 2 | 2.9% (± 0.6) |
| Instead of the orcs, 40 health, no chop | 11.2% (± 1.4) |
| Instead of the orcs, 40 health, chop 2 stacks of 2 | 4.1% (± 0.9) |
| Instead of the orcs, 40 health, chop 1 stack of 2 | 7.7% (± 1.2) |
| Instead of the orcs, 40 health, chop 2 stacks of 1 | 7.0% (± 1.1) |
| Instead of the orcs, attack 9, chop 2 stacks of 1 | 8.0% (± 1.2) |
| **Instead of the orcs, 32 health, chop 2 stacks of 1** | **10.8% (± 1.4)** |

The last one is in the config: a butcher hits harder over time and falls sooner, so killing it
first pays. Two dwarves win 14.8% (± 1.6) with it, down from 18.8%: both of them get chopped.
Butchers kill 16% of solo runs, and bleeding finishes another 6%.

## No mimics on depth 1, no rats on depth 3, December 2026

Depth 1 lost its mimics (`mimic_percent = 0` on the depth), so a new party meets plain chests
first. The Warchief's Hall lost its giant rats, from the rooms and the alcoves: rats were a
quarter of its monsters and the easy ones, so every room got harder and solo wins fell from
10.3% to 7.4%. Fewer monsters a room on depth 3 won it back. Solo, 4,000 runs each:

| Depth 3 | Wins | Died on depth 1 / 2 / 3 | Depth 3's gold buys |
|---|---|---|---|
| Before: rats, mimics on depth 1, 2–3 a room | 10.3% (± 0.9) | 30% / 39% / 21% | 64% |
| No rats, no depth-1 mimics, 2–3 a room | 7.4% (± 0.8) | 23% / 39% / 30% | 82% |
| … 1–3 a room | 11.7% (± 1.0) | 20% / 42% / 26% | 67% |
| … 6–8 rooms instead of 7–9 | 8.6% (± 0.9) | 22% / 40% / 29% | 83% |
| … 1–3 a room and 6–8 rooms | 12.0% (± 1.0) | 20% / 43% / 26% | 68% |
| **… 2 a room** | **9.9% (± 0.9)** | 22% / 40% / 28% | 67% |

The last one is in the config. Measured again after the training dummy started getting used
up: solo 10.4% (± 0.9) before, 11.3% (± 1.0) after; two dwarves (3,000 runs) 17.2% (± 1.4)
before, 16.1% (± 1.3) after. Deaths move from depth 1 to depth 3, where the Warchief's Hall
is now the hardest stretch rather than the rat-padded one.

## Wardrums, December 2026

A wardrum calls three of the depth's monsters (more for two dwarves) and pays nothing itself:
the gold is what they drop. The bot beats one when it has enough health left, so the threshold
stands in for how bold a player is. 8,000 runs each; wins are ± 0.7 solo:

| Beats a drum | Solo wins | Drums a run | Gold a run | Two dwarves win | Drums a run | Gold a run |
|---|---|---|---|---|---|---|
| Never | 10.8% | 0 | 74 | 13.1% | 0 | 165 |
| At 75% health or more | 10.0% | 0.07 | 74 | 12.8% | 0.24 | 167 |
| **At 60% or more (the bot's rule)** | **9.8%** | 0.33 | 75 | **11.4%** | 0.57 | 168 |
| At 40% or more | 9.3% | 0.49 | 77 | 10.7% | 0.76 | 170 |

A drum is a gamble that costs more runs than it saves, for a little more gold. The bot only
looks at its health before it drums, so a careful player should do better than this. More
`wardrum_monsters` means more gold and more risk; to make it pay better for the same risk,
raise what monsters drop.

## The second chapter, December 2026

The garden's depths (4 to 6) are tested with the dwarves who really get there. `sim/` holds
the bots who beat the Warchief, as they arrive on depth 4: health, level, stats, items, gold
and skill, one party to a line.

```bash
cargo run --release -- sim --from sim/depth_4_solo.jsonl --config try.toml
```

Each saved party plays in turn, so two configs are tried by the same dwarves. The party's size
comes from the file. The config needs the depth they're on.

They get there by the game's own rules (see [garden.md](garden.md)): the stairs open where the
Warchief falls, and everyone arrives at full health, the fallen too. A bot below 60% health when
he falls picks up what he dropped and goes straight down; a healthier one finishes his depth
first. Most are hurt (they leave
at 27% on average), so they come with gold they never spent. The averages:

| Who arrives | Parties | Health | Level | Max health | Attack | Items | Gold |
|---|---|---|---|---|---|---|---|
| Solo | 1,789 | 100% | 6.4 | 159 | 15.4 | 15.5 | 62 |
| Two dwarves | 728 | 100% | 7.1 | 164 | 16.1 | 10.5 each | 61 each |

**Save them again whenever depths 1 to 3, the items or the dwarves change:**

```bash
cargo run --release -- sim --runs 17000 --save-winners sim/depth_4_solo.jsonl
cargo run --release -- sim --runs 7500 --players 2 --save-winners sim/depth_4_pair.jsonl
```

A first look at how strong they are, on a stand-in depth 4: the Warchief's Hall again without
him, with the garden's four in it. Their health and damage were still placeholders, so this is
where we started from; see "Depth 4" below for what they are now. 1,500 runs each:

| He drops | The four's own attacks | Who arrives | Get through | Health left |
|---|---|---|---|---|
| Nothing | not built yet | Solo | 70% (± 2) | 43% |
| Three rare items | not built yet | Solo | 92% (± 1) | 50% |
| Three rare items | not built yet | Two dwarves | 82% (± 2) | 41% |
| Three random items | not built yet | Solo | 81% (± 2) | 48% |
| Three random items | not built yet | Two dwarves | 69% (± 2) | 42% |
| **Three random items** | **in** | Solo | **84% (± 2)** | 56% |
| **Three random items** | **in** | Two dwarves | **83% (± 2)** | 48% |

The attacks made the depth easier, most of all for two: a tree
or a werewolf spends a round on its warning, and the bot always steps out of the way of what it
can. A person won't every time. The spiky flower now lands about half of the killing blows on a
solo dwarf (it was about 5%), the corrupt tree a third.

Rares count for so much because only the canary, a spare life each, and the ace of spades are
rare: with three of them a solo dwarf arrived with about two of both.

### Depth 4, December 2026

**The target: as hard as the depths before it.** This is how many of the bots who start a depth
get through it:

| Depth | Solo | Two dwarves |
|---|---|---|
| 1 | 77% | 92% |
| 2 | 47% | 66% |
| 3, with the Warchief | 27% | 19% |
| Average for one depth | 47% | 49% |

(The average is the rate that, three times in a row, gives the same share of whole runs won.)

Each monster alone on the stand-in depth, with the placeholder numbers, showed what was wrong:

| Only this monster | Solo | Two dwarves |
|---|---|---|
| Corrupt tree | 63% | 28% |
| Spiky flower | 70% | 76% |
| Werewolf | 98% | 97% |
| Hound | 100% | 100% |

So the hound and the werewolf went up a lot, the flower a little, and the tree stayed:

| | Health | Attack |
|---|---|---|
| Corrupt tree | 90 | 16 |
| Spiky flower | 26 | 8 → **10** |
| Werewolf | 48 → **60** | 12 → **16** |
| Hound | 20 → **28** | 8 → **12** |

**Now 59% (± 3) get through solo and 41% (± 3) in pairs,** 1,500 runs each, with 44% and 37%
health left. That's 50% between the two, about the average above. Two dwarves always have it
harder here than one, as on depth 3: they meet 60% more monsters and share the items. Nothing we
tried on the four closed that gap without the flower doing half of the killing.

The killing blows are spread over all four: solo the flower 37%, the tree 26%, the hound 18% and
the werewolf 16%; in pairs 29%, 29%, 16% and 23%.

**Those bots step out of the way of every warning they can.** With bots that miss some:

| Warnings missed | Solo | Two dwarves |
|---|---|---|
| None | 59% | 41% |
| Half | 37% | 15% |
| All | 17% | 5% |

So depth 4 is mostly a test of watching the monsters, and the werewolf is what kills a dwarf who
doesn't. If players find it too hard, start there: `rage_blows`, then its `attack`.

### Depth 4, made much harder, December 2026

Played by hand with an average dwarf, the depth above was easy. **The new target: 10 to 15% of
the solo bots who reach depth 4 get through it.** The dwarves were saved again first (1,796 solo
and 822 pairs, all with the Warchief's three items).

What each change does by itself, 800 runs each:

| Change | Solo | Two dwarves |
|---|---|---|
| None (2 monsters a room) | 57% | 37% |
| 2 to 3 a room | 41% | 19% |
| 3 a room | 26% | 10% |
| 3 to 4 a room | 19% | not tried |
| All four's attack up 25% | 33% | not tried |
| All four's health up 25% | 35% | not tried |

We took **3 to 4 a room, the werewolf's attack 16 → 18 and the hound's 12 → 14.** Of the mixes
that got there it spreads the killing most evenly: solo the flower 29%, the werewolf 26%, the
tree 22%, the hound 21%.

**In pairs that was far too hard: 2% (± 1).** The second dwarf brought 60% more monsters, as on
every depth, to rooms that were already full. So a depth can now have its own
`extra_monsters_percent`. Tried with 1,600 runs each (800 for the 30%):

| More monsters for the second dwarf | Two dwarves |
|---|---|
| 60%, as on the other depths | 2% |
| 30% | 6% |
| 20% | 9% |
| **15%** | **13%** |
| 10% | 15% |
| 5% | 17% |

**Now 13% (± 1) get through solo and 13% (± 1) in pairs,** 3,592 and 4,110 runs, with 38% and 32%
health left. In pairs the killing is as even as solo: the flower 27%, the werewolf 26%, the tree
26%, the hound 18%.

A whole run in the simulator now goes on to depth 4, so its win rate is far below the 10% we aim
for on depths 1 to 3. For that number, look at how many runs leave depth 3.

### Depth 5 and the brass gardener, December 2026

**The target is depth 4's: 10 to 15% of the bots who reach depth 5 get through it,** alone and in
pairs. They're the bots who beat depth 4, saved as they arrive:

| Who arrives | Parties | Health | Level | Max health | Attack | Items | Gold |
|---|---|---|---|---|---|---|---|
| Solo | 1,672 | 36% | 8.2 | 181 | 17.2 | 22.6 | 110 |
| Two dwarves | 798 | 40% | 8.4 | 179 | 17.4 | 15.6 each | 82 each |

They come hurt, since only a boss's stairs heal. **Save them again whenever depth 4 changes, or
anything above it:**

```bash
cargo run --release -- sim --from sim/depth_4_solo.jsonl --runs 12000 --save-winners sim/depth_5_solo.jsonl
cargo run --release -- sim --from sim/depth_4_pair.jsonl --runs 6500 --save-winners sim/depth_5_pair.jsonl
```

Started on depth 4 without `--save-winners`, a run now goes on to the last depth, so "won" means all of them. For
depth 4 alone, look at "died on depth 4".

**First the bots had to learn to fight the gardener.** They already stepped out of its row, but 13%
of its charges still hit a lone bot and 17% a pair, nearly all of them in corridors with a wall on
both sides. Now they:

- step aside, or slam it so it forgets, before they think of using a skill on anyone else;
- back out of a corridor when it's ready to charge down it, and wait for it on open floor;
- hit it first while its shears are stuck.

That brought it down to about 11% and 14%. The report now lists how often each monster's warned move
hits someone. Depth 4 is as hard as it was with these bots: 13% and 12 to 13%.

What each change to the depth does, starting from depth 4's rooms with the gardener added (75
health, 18 attack). 2,000 to 5,000 runs each, with the dwarves of a first save, before the doorway was
clear:

| Change | Solo | Two dwarves |
|---|---|---|
| None (3 to 4 a room, 15% more monsters for two) | 25% | 15% |
| 4 a room | 21% | 12% |
| 4 to 5 a room | 18% | 9% |
| The gardener at 90 health, 22 attack | 19% | 10% |
| Both of the last two, no extra monsters for two | 12% | 8% |
| 4 to 5 a room, the gardener at 80 and 20, no extra monsters for two | 15% | 11% |
| **4 to 5 a room, the gardener at 85 and 21, 5% more monsters and 5% more health for two** | **13%** | **13%** |

Even with no extra monsters, pairs stayed well behind, because every monster has 20% more health for
them. So a depth can now have its own `extra_health_percent` too.

**Now 12% (± 1) get through solo and 12% (± 1) in pairs,** 6,000 runs each with newly saved dwarves
and a clear doorway (below), with 45% and 39% health left. The gardener lands the most killing blows,
without taking over: solo it has 28%, the flower 24%, the hound 19%, the werewolf 16%, the tree 13%;
in pairs 32%, 21%, 16%, 16% and 15%.

Bots that miss warnings, 2,500 runs each:

| Warnings missed | Solo | Two dwarves | The gardener's charges that hit |
|---|---|---|---|
| None | 12% | 12% | 10% and 14% |
| Half | 5% | 4% | 44% and 50% |
| All | 2% | 1% | 82% and 88% |

So this depth, even more than the last, is about watching the ground. The gold is set
(`gold_percent = 42`) so that it buys about 80 to 85% of what the depth has for sale.

### Depth 6 and the pack leader, December 2026

**The same target: 10 to 15% of the bots who reach depth 6 get through it.** They're the bots who
beat depth 5, saved as they arrive:

| Who arrives | Parties | Health | Level | Max health | Attack | Items | Gold |
|---|---|---|---|---|---|---|---|
| Solo | 1,471 | 44% | 9.8 | 199 | 18.8 | 29.4 | 134 |
| Two dwarves | 759 | 43% | 8.9 | 186 | 17.9 | 19.6 each | 92 each |

```bash
cargo run --release -- sim --from sim/depth_5_solo.jsonl --runs 12000 --save-winners sim/depth_6_solo.jsonl
cargo run --release -- sim --from sim/depth_5_pair.jsonl --runs 6500 --save-winners sim/depth_6_pair.jsonl
```

Only one in eight beats depth 5, so the ones who do are its strongest, and the same rooms with the leader
added were easy for them. 1,000 to 3,000 runs solo and 500 to 3,000 in pairs, with the dwarves of a
first save:

| Change | Solo | Two dwarves |
|---|---|---|
| Depth 5's rooms, the leader at 90 health and 20 attack | 43% | not run |
| 6 to 7 a room | 34% | 28% |
| 6 to 7 a room, the leader at 110 and 26 | 22% | 19% |
| 6 to 7 a room, the leader at 130 and 30 | 16% | 16% |
| 6 to 7 a room in 9 or 10 rooms, 3 chests, the leader at 125 and 28 | 14% | 15% |
| **The same with the leader at 125 and 30, less gold, and 10% more health for two** | **11%** | **13%** |

**Now 12% (± 1) get through solo and 12% (± 1) in pairs,** 5,000 and 4,000 runs with the dwarves in `sim/`,
with 52% and 61% health left. The gold (`gold_percent = 28`) buys 80 to 90% of what the depth has for sale.

The leader lands about half of the killing blows (53% solo, 51% in pairs), more than the gardener does on
depth 5 (28% and 32%). He is the only monster made stronger for this depth, so that was the price of
leaving the others as they are.

**The howl itself does little to a careful bot.** With a leader who enrages only himself, 12.4% (± 1.0)
get through solo and 13.9% (± 1.1) in pairs: a point or so more. The bots nearly always find a
square no wolf reaches: a leader's rage hits 2% of the time solo and 3% in pairs. Trying to teach them more (hit the
leader first, leave before he howls, take the fewest hits if every square is bad) changed nothing we could
measure, so they fight wolves as before.

We tried letting raging wolves run at a dwarf before they hit. Then stepping away doesn't help, more than
half of the rages hit, and under 2% get through. Not kept.

| Warnings missed | Solo | Two dwarves | The leader's rages that hit |
|---|---|---|---|
| None | 12% | 12% | 2% and 3% |
| Half | 4% | 4% | 25% and 26% |
| All | 2% | 3% | 49% and 50% |

### A clear doorway, December 2026

Monsters used to stand anywhere but next to an arriving dwarf, so a dwarf could walk off the stairs
into a fight. On depth 5, where they arrive hurt, 25% of solo dwarves were dead within 15 rounds of
arriving, against 1% on depth 4. **Now, on every depth, no monster starts within 6 squares of the
start:** one more than monsters notice from, so there's room for a friend on the next square too.
A room that is all doorway stays empty. The extra monsters for a second dwarf may stand 6 squares off,
still too far to notice anyone.

| Get through | Solo before | Solo now | Two before | Two now |
|---|---|---|---|---|
| Depths 1 to 3 | 9.5% (± 0.7) | 10.7% (± 0.9) | 9.8% (± 1.0) | 10.6% (± 1.2) |
| Depth 4 | 13% | 13.9% (± 0.6) | 12 to 13% | 12.3% (± 0.8) |
| Depth 5 | 12.9% (± 0.8) | 11.9% (± 0.8) | 13.2% (± 0.9) | 11.8% (± 0.8) |

"Now" is with dwarves saved again from the top. With the old set, depth 5 went up to 16% solo; the
new one arrives a little weaker, having had an easier way down, and brings it back. So nothing had to
be retuned. Within 15 rounds of arriving on depth 5, 14% of solo dwarves are dead now, and under 2%
of pairs.

## The Warchief warns, and skills keep you guessing, December 2026

The Warchief used to charge and hit in one action, every time a dwarf was in line. Now he marks
the row a round ahead, only does so 60% of the times he could, and hits for 150% if someone is
still there. The butcher's chop used to come back after exactly 4 rounds; now it's 3 at the
least, then a 50% chance each round, which is still 4 on average. The bot steps out of a marked
row, or slams the Warchief out of it.

| | Solo wins | Two dwarves win |
|---|---|---|
| Before (6,000 runs each) | 9.9% (± 0.8) | 11.1% (± 0.8) |
| **After (8,000 solo, 4,000 for two)** | **9.9% (± 0.7)** | **11.7% (± 1.0)** |
| After, missing half of the warnings (8,000) | 9.7% (± 0.6) | not measured |

None of these differ by more than chance. Solo, 19% of his charges hit a bot that sees every
warning and 54% one that misses half. But he only charges about 0.04 times a run, roughly once in
every four fights with him: he's soon next to a dwarf, and there he only swings. So the
warning changes how the charge feels much more than how often anyone wins.

### The garden's monsters keep you guessing too, January 2027

The tree, the werewolf, the pack leader, the flower and the gardener made their big move exactly
every fourth turn. Now each rolls for it (`skill_chance_percent`) every turn it could. The first
numbers, a 50% chance from the third turn on, kept the wait at four turns on average but made
the garden harder: a monster now often holds back its first move as well, so there were a third
fewer warnings and more plain blows, and the bots can dodge only the first. Solo, 2,000 runs each (± 1.5):

| First turn it can come again, chance | Depth 4 | Depth 5 | Depth 6 |
|---|---|---|---|
| 4th, always (before) | 13.4% | 11.4% | 12.2% |
| 3rd (`_cooldown = 3`), 50% | 11.3% | 8.2% | 8.2% |
| 3rd, 70% | 14.1% | 12.4% | 11.8% |
| 2nd (`_cooldown = 2`), 40% | 10.5% | 7.7% | 8.6% |
| **2nd, 50%** | 15.9% | 10.7% | 13.2% |

(A cooldown counts the warning itself as the first turn, so with 2 the next warning can come right
after the blow.) 70% from the third turn was as close, but seven waits in ten would have been the same. We took
the last one, which varies the most.

The flower then went back to 4, still at 50%: at 2 it could regrow brambles a dwarf had just cut, before
they could step through. Measured again with that, 4,000 runs solo and 2,500 in pairs:

| Get through | Solo before | Solo now | Two before | Two now |
|---|---|---|---|---|
| Depth 4 | 13.8% (± 1.1) | 15.3% (± 1.1) | 13.1% (± 1.3) | 14.6% (± 1.4) |
| Depth 5 | 11.7% (± 1.0) | 10.3% (± 0.9) | 11.8% (± 1.3) | 10.6% (± 1.2) |
| Depth 6 | 12.2% (± 1.0) | 12.4% (± 1.0) | 12.5% (± 1.3) | 13.7% (± 1.3) |

That's about the 10 to 15% we aim for. Bots that miss half of the warnings
get through 4.7%, 4.0% and 3.5% of the time solo. The dwarves in `sim/` are the ones saved before this.
