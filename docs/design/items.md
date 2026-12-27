# Items

Status: first set of 17 implemented (December 2026).

Items are things a dwarf carries for the rest of the run. They don't take a slot and can't be
used up: you pick one up by stepping on it, and a second copy of the same item stacks on the
first and makes it stronger. A small chance on one copy becomes a real plan at three.

## Rules

- **Where they come from.** Chests drop an item (they used to drop a potion), and each depth
  has one more chest than before: 3, 3 and 4. The vending machine sells them. Potions still
  drop from monsters, and the vending machine can still offer one.
- **The Warchief's.** He leaves three random items when he falls, at a chest's odds. Any monster can:
  `item_drops` is how many it always leaves.
- **Rarity.** Each item is common, uncommon or rare. Chests roll 70 / 25 / 5; the shop uses the
  same weights. Commons cost 18 gold, uncommons 30, rares 50.
- **Who gets it.** Whoever steps on it first. In co-op the party sorts that out between them.
- **How long they last.** Items carry down the stairs, like levels and gold. A dwarf who falls
  keeps them. A party wipe or a new run starts everyone with none.
- **Stacking.** Each item has what its first copy gives (`amount`) and what each copy after
  that adds (`per_stack`). Chances add up and stop at 100%. Stacking should be slow, since
  more depths will mean big stacks. Two other ways to stack, set in the item's table:
  - `stacking = "curve"`: each copy helps less than the one before and it never reaches
    100%: `100 × (1 − 1/(1 + amount% × copies))`. The glass of milk, the snowflake and the
    morning star.
  - `damage_per_stack`: each copy after the first adds that much to `damage`, and
    `per_stack = 0` keeps the chance where it is. The serrated dagger and the gunpowder.
- **Broken items.** A canary that saves you breaks: it leaves your items and shows greyed
  out after them, doing nothing. A new run clears them. Its tooltip is the item's
  `broken_description`, or its `description` when it has none.
- **Where the numbers live.** Every item is a game object with `object_type = "item"` in
  `game_config.toml`, and its numbers are in an `[game_objects.item]` table under it. The code in
  `src/items.rs` and `src/combat.rs` only knows the effects; changing a number needs no code.
- **Retired items.** `retired = true` in an item's table takes it out of the game for now:
  chests, monster drops, the gambling machine, the vending machine and the anvil all skip it.
  Its code stays and the test room still shows it, so bringing it back is deleting that line.
  The smoking sleepers are retired.

## Item damage

Burns, bleeds, blasts, zaps and thorns are **item damage**:

- It ignores defense. With flat defense and a minimum of 1, a 3-damage burn on an orc (defense
  5) would otherwise always do 1.
- It never sets off on-hit or on-crit items, so items can't loop off each other.
- A kill from it still counts: it goes to the dwarf whose item did it, sets off their on-kill
  items (so gunpowder can chain), and gives the whole party XP.

## Statuses

- **Burning:** 3 damage a round for 3 rounds. Setting a burning monster on fire again resets
  the timer to full; burns don't add up.
- **Bleeding:** 2 damage a round per stack, for 3 rounds. Every new stack adds to the others
  and resets the timer, so bleeding grows the longer you keep hitting. Dwarves bleed too: an
  orc butcher's chop adds 2 stacks at once (see the README). When stacks come from two places,
  the newest one's damage a stack and length count for all of them.
- **Chilled:** acts less often. The slow is a share of the monster's speed (30% makes an orc's
  0.8 into 0.56), at most 80%, for 3 rounds.

Burning and bleeding tick once a round, at the end of the player phase, before monsters act. A
monster you set on fire this turn takes its first tick before it can swing back.

## The first set

Numbers as tuned in [balance.md](balance.md).

| Item | Rarity | What it does | Each extra copy |
|---|---|---|---|
| Match box | common | 7% chance on hit to set the monster burning | curved: 12%, 17% ... 26% at 5, 41% at 10 |
| Count's tooth | uncommon | A crit heals you 5% of the damage it did | curved: 9%, 13% ... 20% at 5, 33% at 10 |
| Smoking sleepers (retired) | uncommon | 40% chance the tile you step off burns for 4 rounds. A monster that steps on it, or stands on it at the end of a round, starts burning | +20% chance |
| Glass of milk | uncommon | 4% chance to take no damage from a blow ("Spilled!") | curved: 7%, 11% ... 17% at 5, 29% at 10 |
| Gunpowder pouch | uncommon | Every kill blows up, dealing 6 to the 8 tiles around it. A kill from the blast can blow up again, up to 3 in a row | +3 damage |
| Porcupine vest | uncommon | A monster that hits you takes 1 back | +1 |
| Loaded die | common | +5% crit chance | curved: +9%, +13% ... +20% at 5, +33% at 10 |
| Canary in a cage | rare | A blow that would kill you leaves you at 10% of your max health instead. Then the canary breaks | one more save |
| Morning star | common | +15% damage against a monster at 90% health or more | curved: 26%, 35% ... 47% at 5, 64% at 10, never past 100% |
| Trophy belt | uncommon | +1 max health for every kill, up to 10 | 10 more |
| Serrated dagger | common | 15% chance on hit to add a stack of bleeding (2 a round) | +1 bleed damage |
| Prospector's pan | common | 0.3 gold a kill on average: a 1-gold nugget on 30% of kills, on a free tile next to the monster | +0.3 (2 copies: 1 gold on 60%; 4 copies: 1 gold, 2 on 20%) |
| Ace of spades | rare | Every chance on your items is rolled twice, and the better result counts | one more roll |
| Rage snack | common | 7% chance to swing again right away. The extra swing can't set off another | curved: 12%, 17% ... 26% at 5, 41% at 10 |
| Key in the thunder | uncommon | 23% chance on hit to zap the nearest other monster within 3 tiles for 10 | curved: 38%, 47% ... 60% at 5, 75% at 10 |
| Back to the wall | uncommon | +25% damage while 2 or more monsters stand in the 8 tiles around you | +10% |
| Snowflake | uncommon | When a monster's blow lands on you, a 20% chance to chill every monster in the 8 tiles around you: 25% slower for 3 rounds | curved chance: 20%, 33%, 43% ... 56% at 5, 71% at 10; never slower |

### How a blow resolves

1. Base damage: attack, plus or minus its spread.
2. Morning star and back to the wall add their bonus (they add to each other).
3. Crit: the attacker's crit chance plus the loaded die.
4. Minus the target's defense, at least 1.
5. The target's glass of milk can spill it. A spilled blow sets off nothing on either side.
6. The damage lands. A blow that would kill a dwarf with a canary leaves them at 20%, and
   breaks the canary.
7. A kill: drops, then the attacker's on-kill items (gunpowder, trophy belt, prospector's pan).
8. The attacker's on-hit items: match box and serrated dagger (only if the target lived), key
   in the thunder. On a crit, count's tooth heals.
9. The target's porcupine vest and snowflake answer the attacker.
10. Rage snack may swing again, if the target is still standing.

### Choices made without asking

- The **prospector's pan** gives gold on a kill only. Gold when you're hit was the other half of
  the idea; it's in "Later".
- The **ace of spades** improves item chances only, not your base crit.
- Names that came from Risk of Rain 2 got our own: the bleed item is the **serrated dagger**,
  the gold one the **prospector's pan**.

### Sprites

Every item has its own icon in `assets/item_icons.png`: one row of 32×32 cells, in the order
the items appear in `game_config.toml` (match box at x = 0, snowflake at x = 16).

The icons were drawn with Gemini (nano banana) as one sheet, `art/items-source.jpeg`, in
the same flat, no-outline style as the rest of the game's art. `tools/cut_items.py` turns it
into the game's sheet: it reads each art pixel back off its grid, drops the
magenta background and centers each icon in its cell. To redo an icon, regenerate the
source sheet in the same layout (6 columns, magenta background) and run the tool again. The
whole process is in [docs/art/README.md](../art/README.md).

Burning tiles and burning characters use the two six-frame animations in `assets/flames.png`.

## Later

Ideas we talked about and haven't built, roughly in the order they'd be worth doing.

### Getting stacks in a short run

A run is three depths, so a dwarf finds maybe 8 to 10 items. With 17 kinds, a third copy of
anything is rare. Ways to fix that, from Risk of Rain 2's playbook:

- **A dwarven anvil** (their printer): melt any one of your items into another copy of the one
  the anvil offers.
- **A smelter** (their cauldron): three commons become one uncommon.
- A **skeleton key** item: each depth gets a locked box with an uncommon or rare item.
- More chests per depth, or monsters that sometimes drop an item.

### More items

| Item | Idea | Needs |
|---|---|---|
| Tankard of ale | Heal 3 on a kill, +3 per copy | nothing new |
| Bellows | A burning monster that dies sets fire to the tiles around it | nothing new; ties the fire items together |
| Friendship bracelet | When you heal, your partner heals 50% of it | co-op only |
| Magpie feather | +1 gold for every pile you pick up | nothing new |
| Roll of pennies | Gold when a blow lands on you | nothing new |
| Pocket watch | Every 8th round you get an extra action | player speed |
| Blood rush | A kill gives you another action this round | player speed |
| Climbing spikes | You can move diagonally | movement rules |
| Walking stick | With no monster within 5 tiles, every other step is free | player speed |
| Iron boots (cursed) | +40 max health, but you skip every 5th turn | player speed |
| Headbutt | Chance on hit that the monster loses its next action | nothing new (energy) |
| Sticky tar | A monster you hit is chilled for 3 rounds | nothing new |
| Clockwork crossbow | Opening a chest builds a turret that shoots for 10 rounds | allied entities |
| Clan banner | On a level up, plant a banner: dwarves within 3 tiles get +2 attack | auras |
| Smoke bomb | Dropping below 25% health makes monsters lose track of you for 2 rounds | AI notice range |
| Bandage roll | Heal 15 two rounds after you're hit | delayed effects |
| Lit fuse | Chance to stick a bomb on a monster; it goes off next round | delayed effects |
| Ghost lantern | A killed monster rises on your side for 5 rounds | allied AI |
| Greedy gauntlet (cursed) | Gold for every hit you land, gold lost every time you're hit | nothing new |
| Mail-order catalogue | Each depth starts with a package next to you | nothing new |
| Pantry key | Kills drop potions more often | nothing new |
| Cracked heirloom (cursed) | Double damage, half max health | nothing new |
| Lantern | Bigger light radius | the lighting |
| Bustling mushroom | Heal while you wait a turn | a "wait" action |

### Bigger ideas

- **Cursed items** (their "lunar" items): strong with a drawback. Iron boots, the greedy
  gauntlet and the cracked heirloom above are the first candidates.
- **Burning tiles that light up the dark.** `client/webgl_lighting.js` lights only the area
  around the player; fire as a light source needs it to take several lights.
- **Monsters with items.** Items live on `Entity`, and the combat code reads them from either
  side, so an elite orc with a match box would mostly need spawning rules and a way to show it.
- **Monsters that avoid fire.** Monsters walk straight through burning tiles, which is what
  makes the smoking sleepers a kiting item; a troll that walked round them was tried and dropped,
  since burning trolls is the fun part. Running away for good is answered elsewhere: goblin
  slingers throw at a fleeing dwarf, and the Warchief charges one (see the README).
- **A "wait" action.** Several ideas (the mushroom, letting a burning monster come to you) want it.
- **Active items** with a cooldown in rounds: one per dwarf, on a "use" key.
