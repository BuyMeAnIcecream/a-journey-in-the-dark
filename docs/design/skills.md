# Skills

Status: built (December 2026), as written below. The "Proposed" parts were built as proposed
and are still open to change. Balance isn't settled: see "What the simulator says" at the end.

Keys: **Q** uses your skill, whichever it is: it tosses, or gets a shoulder slam ready. One key for every skill, so learning a new skill never means learning a new key. The numbers are the `[skills]` section of
`game_config.toml`; a monster with `heavy = true` (the troll and the Warchief) can't be thrown or
shoved.

## Learning a skill (agreed)

- **A dwarf starts a run with no skill.** You learn one at a **training dummy**, a room
  feature like the anvil: bump it and its menu shows what it teaches.
- **One skill at a time.** Learning another replaces the one you had. In co-op that means
  "you toss, I slam".
- **It costs gold.**
- **Each dummy teaches one skill,** picked at random when the depth is made. For the other one,
  find another dummy.
- **Learning is a choice.** Esc walks away, as at any feature.

Proposed, mine to tune: a dummy turns up as often as a vending machine or an anvil
(`dummy_weight = 2`), costs 20 gold (`dummy_price`), and learning doesn't use the turn, like
every feature. It teaches once, then it's used up for everyone, like an opened chest. The skill is kept down the stairs and when you fall, and lost when the
whole party falls and the run starts over. A dummy won't sell you the skill you already have.

**Cooldowns (agreed).** Each skill has a cooldown in fight rounds: Toss 6, Slam 8 to start
with, numbers to tune. It counts fight rounds only, so walking about between fights doesn't
bring a skill back any sooner. The key hint under the game shows the rounds left ("Q Toss in 3").
(The first version had every skill ready again at the start of each fight; in the simulator
that let a solo dwarf open every fight with a stun, and the win rate went from 10% to 59%.)

Items are all passive: a dwarf in a fight can step, swing or wait, and the items do the rest.
Skills are the other half, something a dwarf presses. The point of them is co-op: skills
that two dwarves play off each other, where one sets something up and the other finishes it
in the same round, before the monsters answer. Every skill still does something solo.

The first two are **Toss**, after Tiny's toss in Dota 2, and **Shoulder slam**. Toss is
about crowds and picks its own target; Shoulder slam picks out one monster, the player
chooses the direction, and what matters is what stands behind the monster.

## Toss

Grab whoever stands nearest, friend or foe, and throw them at the biggest crowd of monsters
in reach. They land next to the monsters with a slam that hurts and stuns everything
around them.

### Agreed

- **Nobody aims.** One key press: the game picks who flies and where they land. That keeps
  it a single action, like every other fight move, and as predictable as the rest of the
  game, so players learn where a toss will go.
- **They land at the biggest crowd.** The landing square is the free square in reach with
  the most monsters in the 8 squares around it. On a tie, the one nearest the thrower.
  This is where a player would aim anyway, and it means the slam always has something to
  hit. (Closest was mostly a wasted throw, since in a fight the closest monster is usually
  already next to you; furthest sent a dwarf off alone to the back of the fight.)
- **Only someone close by can be thrown:** they have to stand in one of the 8 squares
  around the thrower. A dwarf further off can walk up to be thrown, or stay out of it.
- **Dwarves and monsters can both be thrown,** as in Dota, so the skill works solo as well
  as in co-op. Solo, it's always a monster: throw the rat at its friends. In co-op you will
  sometimes throw the orc when you meant your friend, and that's half the fun.
- **A dwarf next to you is thrown before a monster.** A friend and an orc both stand next to
  you all the time on a grid; throwing the friend is what the skill is for, and this way
  both of you can count on it.
- **The dwarf lands next to the monsters,** on a free square beside them, never on top of
  one.
- **The landing hurts and stuns.** It hits every monster in the 8 squares around the
  landing square, and each one it hits loses its next action (its energy, the way the speed
  system counts it).

### Proposed, not yet agreed

**Who gets grabbed**

- With two monsters next to you and no dwarf, the one with the most health left flies: a
  thrown monster takes the slam too, so it's a better throw than a rat on its last legs.
  (Two dwarves next to you only happens with three or more in a party; pick either.)
- Not grabbed: a fallen dwarf, a troll (too heavy, and he'd like you to know it), the
  Warchief, a sleeping monster (you'd wake it, then throw it, which is rude in that order).

**Where they can land**

- **Reach:** 4 squares (the 8-around way of counting, like the items).
- **A clear line:** the flight goes over monsters and dwarves but never over a wall or
  anything solid (`dungeon.blocked`, monuments, trees). Otherwise the biggest crowd might
  be in the next room.
- **A free square** to land on: walkable, nobody on it, not solid.
- **Nothing to hit:** with no monster in reach, or nobody to grab, the toss does nothing and
  doesn't use the turn, like walking into a wall.

**What happens**

- **The thrower spends their action.** The thrown dwarf keeps theirs and can swing as soon
  as they land, before the monsters move. That's the reward for being thrown.
- **A thrown dwarf takes no damage.** Their slam counts as their own blow on each monster
  it hits, so their on-hit items go off on each one: throw the dwarf with the match boxes.
- **A thrown monster takes the slam too.** It hurts and stuns everything it lands next to
  as the thrower's blow, and takes the same hit itself.
- Watch it in the simulator: damage, a stun and a free swing for the thrown dwarf together
  may be too much. The free swing is the first thing to cut.
- **Out of a fight it still works.** Tossing a friend at a room of orcs starts the fight,
  and counts as the first fight move, as walking into range does now.

**Key**

- On the skill key (Q). A held key never throws: only a fresh press does.
- The numbers (reach, cooldown, slam damage) go in `game_config.toml`, not the code.

### Open questions

- **Being thrown without a say.** With a friend it's a funny story; with a stranger it can be
  grief. The no-damage landing and the free swing are meant to make it a good deal more
  often than not. If that isn't enough, a dwarf could turn off being grabbed.

### Building it

- A new `PlayerCommand::Toss` and a `sendCommand` on Q; the server works out who and where.
- Everything that hurts goes through a `combat::Fight`, so items and kills work as anywhere
  else.
- The update says who flew from where to where (a `fly` step in `monster_steps`), and
  `client/monster_steps.js` plays it as one high hop before anything else that round, the
  landing's blows timed to the moment they land.
- The rules are in `src/game_state/skills.rs`, the keys, arrows and stars in `client/skills.js`,
  and the tests at the end of `src/game_state.rs`.

## Shoulder slam

Pick a direction and charge. A monster in the way is hurt and rammed along in front of the
dwarf; if it's rammed into something solid or into another dwarf, it's stunned.

### Agreed

- **The player picks the direction.** Pressing the skill key gets the slam ready; the next
  direction key (arrows or WASD) charges that way. Pressing the skill key again cancels it.
- **The game makes it clear the slam is ready.** While it's waiting for a direction, the
  player must be able to tell at a glance, and know how to cancel (see "On the screen").
- **With no monster in the way, the dwarf just dashes** across the squares in that direction,
  up to the charge distance. It gets a dwarf out of a corner or across a room.
- **A monster in the way takes damage and is rammed.** The dwarf doesn't stop at it: they
  keep running for the rest of the charge with the monster in front of them, until it hits
  something. Run 1 square to reach an orc and you ram it 3 more; slam one right next to you
  and you ram it all 4. Corridors become places to fight: ram an orc down to the far end.
  (It used to slide back as far as the dwarf had run and the dwarf stopped where it met it;
  the user changed it to a ram, which read better than a shove.)
- **A monster shoved into an object or another dwarf is stunned:** it loses its next action.
  An object is anything solid: a wall, a monument, a tree, a closed chest, a room feature.
  In co-op this is the hammer and the anvil: stand behind an orc and your friend slams it
  into you. The dwarf behind takes nothing.
- **A monster shoved into another monster is stunned; the one it hits isn't,** and stays
  where it is. Another monster stops a slide like anything solid, but only the slammed
  monster is knocked silly.
- **Trolls and the Warchief are stunned but not shoved.** They take the damage and lose
  their next action, but they don't budge. Watch the Warchief in the simulator: two dwarves
  taking turns to slam him could keep him stunned.

### Numbers to start from

Picked to have something to play, then tuned with the simulator. They go in
`game_config.toml`.

| Setting | Start at | Why |
|---|---|---|
| Charge distance | 4 squares | the same reach as Toss |
| Slam damage | 120% of the dwarf's attack (12 at level 1) | a little more than a swing, since it has a cooldown; it grows with levels |
| Ram | the rest of the charge after reaching the monster | agreed; the dwarf ends right behind it |
| Stun | the monster's next action | the same as Toss's landing |
| Cooldown | 8 fight rounds | started at 4; the simulator found the stun far too strong at that (see the end) |

For scale: an orc squire has 20 health, an orc 40, a troll 60.

### Proposed, not yet agreed

**The charge**

- A dash stops early at a wall or anything solid, on the last free square.
- The first monster in the line is the one slammed. The dwarf rams it for the squares the
  charge has left and ends right behind it; pinned against something, both stop there.
- A dwarf can't charge through a friend: a dwarf in the line stops the charge like a wall,
  and nobody gets hurt.
- A direction with a wall or anything solid right next to the dwarf does nothing and doesn't
  use the turn, like walking into a wall. The slam stays ready for another direction.

**The shove**

- Slid over or onto a burning square: it starts burning, the way stepping on one does now.
- Slid all the way without hitting anything: it takes the damage, with no stun.
- Only monsters are shoved. Friends are moved around by Toss, where they have a say.

**Picking the direction**

- Getting the slam ready, cancelling it and the waiting in between never use the turn. In a
  fight there's no time limit: the round already waits for every dwarf.
- Esc cancels too, as it closes a feature's menu.
- A held direction key never charges: only a fresh press after the skill key does, so a dwarf
  walking with a held key can't slam by accident.
- With the slam on cooldown, the skill key does nothing but say how many rounds are left.

**On the screen**

- Four arrows round the dwarf, one on each side, on the `uiOverlay` canvas so the lighting
  doesn't dim them, pulsing while the slam is ready.
- The key hint under the game changes to say so, the way it does while a feature's menu is
  open: "WASD or arrows: Shoulder slam that way. Q, Esc: Cancel".
- The arrows don't preview where the charge would end or who it would hit: that would have
  the client working out what is walkable, and the server decides that.
- The slam plays as a quick dash, then, as the blow lands, the monster sliding on with the
  dwarf running right behind it. A stunned
  monster has three little stars going round its head until its turn comes round: the server
  sends the lost action as a `stunned` step, the monster stands still for it while the others
  act, and the stars fly apart and fade, so you see the stun end. (Not built
  yet: a shake when it hits something solid, and a sound for the slam and the landing.)

**Everything else**

- It's a blow through `combat::Fight`, so on-hit items go off: the match box can set the
  slammed orc on fire.
- Out of a fight it can open one, and counts as the first fight move.
- The simulator's bot slams whenever a monster in a straight line would be stunned.

### Building it

- `PlayerCommand::Slam { direction }`. Getting it ready and cancelling it happen only on the
  client, since neither changes the game; the command goes when a direction is picked.
- The dash, the monster's slide and the dwarf's run behind it are `dash`, `slide` and `ram`
  steps in the update's `monster_steps`; the slide and the ram play together.

## What the simulator says

The bot tosses when the landing would hit 2 or more monsters and slams whenever a monster in a
straight line would be stunned (`use_skill` in `src/sim.rs`); `sim --no-skills` turns that off.
It learns a skill at a training dummy when it has none and the gold (alone, it swaps Toss for
Slam), so many runs find a dummy late or never. Wins in 2000 runs, with the slam as a ram,
Toss every 6 rounds, Slam every 8:

| | Skills off | Skills on | Skills learned a run | Tosses a run | Slams a run |
|---|---|---|---|---|---|
| Solo | 7.5% | 17% | 0.44 | 0 | 2.0 |
| Two dwarves | 8.2% | 17% | 0.73 | 0.5 | 3.2 |

The ram changed little: before it (a monster slid only as far as the dwarf had run) the same
runs won 18% solo and 17% with two dwarves, with a few slams fewer. Skills still about double
the win rate where the aim is about 10% solo.

Before the training dummy, every dwarf started with both skills and won 42% solo and 73% with
two; the numbers below are from then.

With the aim about 10% solo (see balance.md), the skills were much too strong then, and it
wasn't one part of the slam: a solo bot slammed about 8 times a run, and each part alone (its damage, its
shove, its stun) roughly doubles the win rate, while a slam that does nothing but dash halves
it. The game itself is that sensitive: with no skills, one more point of attack for every dwarf
doubles the win rate, and two more triple it. A run is three depths in a row, so a small edge on
each one multiplies. Any skill will count for about as much as a point or two of attack, and has
to be paid for (tougher monsters, or the skill coming later) rather than tuned down to nothing.

Solo, 2000 runs each, with the slam taken apart (a temporary switch, not in the code) and with
small changes to the dwarf and no skills:

| | Wins |
|---|---|
| Skills off | 9.5% |
| Slam as built | 43% |
| Slam without damage (shove and stun) | 19% |
| Slam without stun | 20% |
| Slam with damage only | 17% |
| Slam that only dashes | 3.6% |
| Skills off, attack 11 instead of 10 | 21% |
| Skills off, attack 12 | 35% |
| Skills off, health 115 instead of 100 | 18% |

Toss hardly matters solo (a monster next to you and two more around one square is rare) and is
a co-op skill, as meant.

Other solo runs, 1000 each:

| Slam cooldown | Slam damage | Cooldowns at each fight | Wins |
|---|---|---|---|
| 4 | 120% | ready again | 59% |
| 8 | 120% | ready again | 49% |
| 12 | 100% | ready again | 43% |
| 4 | 120% | carried over | 59% |
| 8 | 120% | carried over | 45% |
| 12 | 120% | carried over | 36% |
| 20 | 100% (and Toss 10) | carried over | 23% |
| 4 | 120%, no stun | carried over | 23% |

Those runs were with every dwarf holding both skills from the start. Now a dwarf starts with
none and buys one at a dummy. The bot learns one when it has none, and alone swaps Toss for
Slam. 2000 runs each:

| | Skills off | Skills from dummies | Skills learned a run | Tosses | Slams |
|---|---|---|---|---|---|
| Solo | 8% | 16% | 0.4 | 0 | 1.6 |
| Two dwarves | 8% | 16% | 0.7 | 0.5 | 2.7 |

"Skills off" is lower than the 11% before the dummies because dummies take the place of some
vending machines, gambling machines and anvils, so there are fewer items about (the bot still
buys a skill there, then never uses it). The bot uses room features only once a depth is clear,
so it learns its skill late: under one skill a run. A player who goes looking for a dummy will
have theirs sooner and win more than this.

## Ideas for later skills that need two dwarves

From the same conversation, not designed yet:

- **Lamp flare and shatter.** One dwarf chills the monsters around them; a chilled monster
  hit by a *different* dwarf shatters for extra damage.
- **Switcheroo.** Swap places with a dwarf you can see within 5 squares. Solo, with a monster
  within 3.
- **War horn.** The dwarf next to you gets an extra action now. Solo, you get two next round.
- **Haul up.** Stand next to a fallen dwarf for 2 rounds to get them back on their feet. Better
  for everyone than as a skill: fallen dwarves already stay on the map until the next depth.
