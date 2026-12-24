# Rooms

Status: implemented (December 2026): the vending machine, gambling machine, shrine, anvil,
training dummy, wardrum and mimic.

Rooms used to hold only monsters, chests and, in half the dungeons, one vending machine.
Now most rooms have a **feature**: something to use that turns gold or health into items or
stats. The aim is to give gold a use (a winning run found about 56 gold and bought half an
item, see [balance.md](balance.md)) and to help stacks happen (most items ended at one or two
copies, see [items.md](items.md)).

## Where they stand

- **85% of rooms get one feature** (`percent` in `[room_features]`), its kind picked by weight:
  vending machines and gambling machines 2 each, anvils, training dummies, shrines and wardrums
  1 each (`shop_weight`, `gamble_weight`, `anvil_weight`, `dummy_weight`, `shrine_weight`,
  `wardrum_weight`), so about one feature in eight is an anvil, one a dummy, one a shrine and one
  a wardrum: under one of each a depth, and two on the same depth only now and then. A weight of 0 leaves a kind out. A room never has two.
  Each dwarf after the first brings 50% more vending machines (`extra_shops_percent` in
  `[party]`), in rooms without a feature: about one a depth has one free, so it's usually one
  more at most. Chests are placed apart from this, so a room can
  have a feature and a chest.
- A feature stands on open floor: all 8 squares around it are floor, with nothing solid on
  them, so it never blocks a corridor or doorway and there's always a side to use it from.
  It keeps clear of chests, other features (two squares) and the stairs, and stays more than
  3 squares from where the party starts.
- Features are solid: monsters walk around them. A vending machine's square opens up once it
  has sold its item (the item drops onto it).
- Each kind is a GameObject whose `object_type` names it: `shop`, `gamble`, `shrine`, `anvil`,
  `dummy`, `wardrum`.
  A kind the config has no object for never turns up.

## Using one

Bump into a feature and its menu opens above it, the way the vending machine's always has:
A and D choose (when there's a choice), Space (or Enter) uses it, Esc leaves. With no menu
open, Space is Wait as before: in a fight, your action for the round. Using a feature doesn't use up
your turn, in a fight or out of one. The client only shows the menu and sends
`{"action":"use_feature","feature":N,"slot":S}`, where N is the feature's index in the
update's `features`. The server checks you're next to it and can pay.

| Feature | Space does | Cost | Uses |
|---|---|---|---|
| Vending machine | Buy one of three items (`shop_items`) | its price in gold (commons 18, uncommons 30, rares 50, a potion 5) | once, then it goes dark and the item drops onto it |
| Gambling machine | Pull | 5 gold, doubling with every pull: 5, 10, 20, 40… | until it has paid out 2 items |
| Shrine | Pray | health worth 40% of your max health, never your last point | once, for the whole party |
| Anvil | Trade for its one item | one random item of yours | as often as you have items |
| Training dummy | Learn its one skill, in place of yours | 20 gold (`dummy_price`) | once, for the whole party |
| Wardrum | Call a group of monsters to a fight | nothing but the fight | once, for the whole party |

### Gambling machine

Each pull has a 30% chance (`gamble_win_percent`) of an item, picked by rarity the way a
chest's is; the item goes straight into your pack. The price belongs to the machine, not to
you: in co-op your friend's pull doubles it for you too. Every machine starts at
`gamble_first_price` (5). After paying out 2 items (`gamble_prizes`) it is used up: greyed
out, and it can be walked over, like every used-up feature and opened chest.

### Shrine

You give the shrine health worth `shrine_sacrifice_percent` (40%) of your max health and get
one blessing at random:

- `+2 defense` (`shrine_defense`): taken off every hit, so it counts most against many small hits
- `+15 max health` (`shrine_max_health`), which also heals 15
- `+0.1 speed` (`shrine_speed`): see [speed.md](speed.md). A dwarf already at speed 2 can't
  roll this one.

The amount comes from your max health, so it's the same whether you're hurt or not: a dwarf
with 100 max health gives 40. It comes out of your current health; your max health stays, so
a potion or a level-up wins it back. The risk is praying hurt or with monsters about. It never
takes your last point: with less than the cost you're left on 1, and with 1 health you can't
pray. The first dwarf to pray uses the
shrine up for everyone; it stays in the room, dimmed.

### Anvil

It offers one item (`anvil_items`). Trade and it takes one copy of a random item you carry,
never a copy of the one it offers, and gives you its item. It never runs out, so you can feed
it your odds and ends to grow that stack. With nothing else to give, the choice is greyed out.

### Training dummy

It teaches one skill, picked at random when the depth is made from the objects with
`object_type = "skill"` (Toss and Shoulder slam). Its menu shows the skill's icon and price
beside a card with its name and `description`. Learning it replaces the skill you had; a dwarf
has one at a time. It won't sell you the skill you already have. It teaches once: the first
dwarf to learn uses it up for everyone, and it stays in the room, dimmed, and can be walked
over like an opened chest. In co-op, decide who gets it before someone bumps it. The skills themselves are in [skills.md](skills.md).

### Wardrum

Feeling rich in health and poor in gold? Beat the drum and three monsters (`wardrum_monsters`)
answer it. They are picked at random from the depth's `allowed_monsters` and are the same ones
you'd meet there anyway: the same health, blows, gold, potions and XP. **The drum pays nothing
itself**; the money is in their pockets, so you earn it by winning. A bigger party gets a bigger
group, by the same share as the rest of the depth (`extra_monsters_percent`), each as tough as
the depth's others.

They turn up wide awake on free floor within 5 squares of the drummer, at least 3 squares from
every dwarf when there's room (never right next to one) and never behind a wall. The fight is on
at once and the first move is yours. If there's nowhere for anyone to stand, nothing happens and
the drum isn't used up. After one beating it's dimmed and can be walked over.

## Mimics

About one chest in five (`mimic_percent`, 20) is a **mimic**, from depth 2 on. A depth can set
its own `mimic_percent`; depth 1 sets 0, so a new party learns what a chest is before one
bites back. It looks and blocks like any
closed chest; the server never tells clients which chests are mimics. Try to open it and it
turns into a monster on the chest's square. Opening it was your action, so you're now in a
fight and it gets its first bite as soon as the round goes on.

The mimic is the `mimic` character in `game_config.toml`: 45 health, 9 attack, speed 0.9,
4 XP, 4 to 8 gold, never a potion, and an item half the time (`item_drop_percent = 50`, a field any
monster can use). It is as tough as the depth's other monsters for the party's size. It
isn't in any depth's `allowed_monsters`, so it only ever comes out of a chest. The extra
chests a bigger party gets can be mimics too.

## Not done yet

- **The balance bot** (`cargo run --release -- sim`) uses all four features now (see
  [balance.md](balance.md)), but it judges items by rarity, so its anvil trades lose more
  than they win. Measure the others with `--skip anvil`.
- **A sound** for the shrine and the anvil, and for a mimic waking.
- **A wake animation** for the mimic: it swaps from the chest sprite to its own at once.

## Ideas for later

From the same brainstorm, not built:

- **Fountain:** heals the party once per depth, or a gamble: heal, poison or a buff.
- **Explosive barrels:** hit one and it blows up, hurting everything around it.
- **Pillars and rubble:** solid squares in big rooms that make choke points.
- **Locked vault and key:** one monster carries the key; the vault holds two chests.
- **Campfire:** a rest spot that heals and gives light (the lighting needs several lights).
- **Captive dwarf:** free them for an item or gold, maybe a helper who follows you.
