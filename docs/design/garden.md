# The King's Garden: how it plays

The rules of the second chapter, depths 4 to 6. How it looks, and what its monsters are
like, is in the [style guide](../art/style-guide.md). All three
are in the game, and the stairs on depth 6 lead out and win the run.

## Between the chapters

Decided and built, December 2026:

- **The stairs are where the boss is.** His depth has none until he falls; then they open on the
  square he died on. Nobody gets past him, and nobody has to go looking for the way down.
- **Everyone reaches the depth below a boss at full health,** the fallen too (they still lose the
  XP toward their next level, as on every depth). So finishing his depth first is a choice: more
  loot and gold, for a risk of falling but not of arriving hurt.

- **The Warchief leaves three random items,** at a chest's odds, side by side round the stairs
  (`item_drops = 3` on his object). Three for the party, not for each dwarf: whoever
  steps on one first has it, as with any item.

Decided, not built:

- **More items are coming,** some of them top tier. None are picked yet.

## Depth 4

- **Crowded and deadly.** Three or four monsters a room, and 10 to 15% of the bots who get there
  get through, alone or in pairs. How we got there is in [balance.md](balance.md).
- **A second dwarf brings fewer extra monsters here** (`extra_monsters_percent` on the depth: 15%,
  against 60% in the halls), because the rooms are already full.

## Depth 5, the Long Hedges

- **One new monster comes in on each depth,** beside depth 4's four. Depth 5's is the brass
  gardener. It punishes standing in line: it marks a row, charges down it for double damage, hits its
  own side too, and is jammed for a round after. Its rules are in the README.
- **Nobody is healed on the way down.** Depth 4 has no boss, so a dwarf arrives as they left it, at
  under 40% health on average.
- **As hard as depth 4:** four or five monsters a room, and 12% of the bots who get there get through,
  alone or in pairs. A second dwarf brings 5% more monsters with 5% more health. How we got there
  is in [balance.md](balance.md).

## Depth 6, the Wild Garden

- **No new kind of monster, but one that breaks its own rule.** The pack leader is the werewolf, older
  and bigger, and his howl enrages every wolf within 5 squares along with him. Players know what a
  howl means by now; here they have to look where the other wolves are before they step away.
- **A howl calls once.** A second leader who is roused by the first rages too, but doesn't pass it on, and
  a roused wolf's own next howl comes later for it. Stunning the leader calms only him: the pack has
  already heard.
- **The biggest depth:** 9 or 10 rooms with six or seven monsters each, and one chest fewer. The dwarves who
  get here are strong, so the rooms of depth 5 were easy for them. About 12% of the bots who
  get there get through, alone or in pairs. See [balance.md](balance.md).
- **The same art, more of it:** more avenues of trees and a bed in every room.
- **No boss yet.** The chapter ends at the stairs. Whether someone should wait there isn't decided.

## Testing it

The garden's depths are balanced with dwarves who really got there, not with new ones: the
simulator keeps the winners of each depth and starts them on the next. See "The second chapter" in
[balance.md](balance.md). They need saving again when new items are added, because
they would arrive with some.
