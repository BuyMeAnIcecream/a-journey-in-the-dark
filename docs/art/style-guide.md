# Art style guide

This is the look of the game. The block under "The prompt block" goes in front of every image
request. [README.md](README.md) explains how we make and cut the art.

What's in this look so far: the dwarves (`dwarves.png`), the orcs (`orcs.png`) and the halls
(`halls.png`: the floor, walls, glowing fungus, glowing walls), the monuments
(`monuments.png`: a colossal statue, a pillar and a snapped pillar) and the alien plants
(`flora.png`: tree ferns, dragon's-blood trees, giant lantern trees and fiddleheads, lantern pitchers, sundews, fiddleheads),
under the dark, coloured light. The other sheets in `assets/` (the beasts, objects, flames, item
icons, the shop, the machines and the stairs) are still in the old look (muted, "minimal"
sprites), which didn't work out. They get redrawn in this style next. Don't use them as a
style reference.

## In one sentence

You walk, small and alone, through the vast ruins of a dwarf kingdom that nature has taken
back: geometric stone halls in darkness, lit by glowing fungus, moss and old runes, and now
held by an orc army that brought its machines underground.

## The one rule: suggest, don't define

Show the shape and the light, and let the player's imagination finish the rest. A dwarf is a
block of colour, a white beard and an axe; a cave full of fungus is a pool of teal and a few
drifting specks. Nothing tries to look defined or realistic, and nothing needs to be perfect: a
crooked edge or a lumpy clump of moss feels found rather than made, which suits a ruin.

- **Very few pixels.** If a shape reads with fewer pixels, use fewer. Add a pixel only when the
  thing stops reading without it.
- **No fine detail.** No buckles, rivets, strands of hair, faces or texture. The eye fills them in.
- **Light does most of the work.** Where light falls and where it doesn't says more than any
  sprite detail, so a simple sprite in good light beats a detailed one.
- **When a tool adds definition, take it away.** Image models (Gemini, PixelLab) push toward
  shading and detail. Ask for silhouettes and flat colour, then simplify what comes back,
  and take off the dark outline they put around everything (see "Characters").

Hyper Light Drifter and Risk of Rain both work this way: very few pixels, and you still get the
idea at once.

## The feeling: lonely grandeur

A great people built this and is gone. The halls are huge, quiet and beautiful, and a little
sad. The player should stop for a moment when a new room comes into view. Danger is there,
but the first thing you feel is how big and old the place is, not how grim it is.

## What we take from Hyper Light Drifter and Risk of Rain

Hyper Light Drifter is the game we look at most, and Risk of Rain shows how few pixels a
character needs. We learn from them; we don't copy them. Never send their screenshots or any
of their art to an image model, and never trace them. Describe what you want in words, as this
guide does.

What we take:

- **Hard ruins, soft growth.** Architecture is geometric: straight edges, right angles, big
  blocks, carved panels. Plants are the opposite: round, blobby, dripping, spilling over the
  edges of the stone. The contrast between the two is most of the beauty.
- **Few colors that fight.** A place has two or three hues and keeps to them. Ours are warm
  stone against cold teal light (see the palette).
- **Big flat shapes.** Areas of one color with one or two shades. Detail goes where the eye
  should go (a rune panel, a fungus cluster), and the rest stays calm.
- **The world is the star.** Characters are small and simple. Decor is large and does the
  storytelling: a toppled statue, a pillar wrapped in roots, a carved door taller than three dwarves.
- **Light you can see.** Glowing things bleed color into the dark around them.

What we leave out:

- **Gore.** No piles of bodies, sprays of blood or gibs. A fight leaves at most a small dark
  stain that fades; the dead disappear. The ruins are sad, not gruesome.
- **Sci-fi effects:** screens, glitch effects, chromatic aberration, scanlines. The dwarves'
  ancient craft is runes and stonework, not electronics.
- **Pure magenta, and pink as decoration.** Pure magenta `#FF00FF` stays the cut-out background and never appears in a sprite. Our pink glow is only for things that give light (alien plants), never for stone, cloth or trim.
- **Busy screens.** Ours stay calm, so a turn-based player can read the board at a glance.
- **Decor you mistake for something to use.** We keep the curiosity and lose the confusion:
  see "Decor and things you can use".

## Where: the overgrown dwarf halls (depths 1 to 3)

The first three depths are one place with one color scheme. Later locations get their own
scheme and their own section here; the rest of this guide stays the same for them.

One look and one set of colours for all three; what changes on the way down is how much has
grown and what you find:

- **Growth.** Depth 1 is mostly bare stone with a few sprigs, on depth 2 plants push through, and
  depth 3 is properly overgrown, with the most trees and giants. Plants cover about an eighth, a
  quarter and over a third of the rooms' floor. Don't go past that: at two fifths a fight on
  depth 3 got busy, and at half a room is hard to read.
- **A landmark each.** Depth 1 has the king's statue, the first grand thing a player sees. Still to
  be drawn: a mine cart on broken rails for depth 2, and for depth 3 the king's throne, which the
  Warchief has claimed.

What's in the halls:

- **Stonework:** walls of large cut blocks, square pillars with plain capitals, carved panels
  with runes, stairs, doorways, broken statues of dwarves. Edges are straight but worn and
  chipped; some pillars stand whole, some are snapped in half with rubble around them.
- **Growth:** glowing fungus in clusters on floors and walls, moss creeping up from the
  floor and hanging from ledges, roots coming through cracks, pale shelf mushrooms. It grows
  in clumps where stone meets floor, never evenly over everything.
- **Light sources:** fungus clusters, rune panels that still glow faintly, the players'
  torches, fires, and the orcs' red-hot iron.
- **What the dwarves left:** a toppled statue, a cart on broken rails, a cold forge. Telling
  details, few and far apart, in the room's own colours so they never look like something to
  pick up.
- **What the orcs brought:** iron barricades, chains, braziers, furnaces, banners of black
  metal. Angular and ugly next to the dwarves' calm stonework, and lit red.

## Where: the King's Garden (depths 4 to 6)

Status: a first draft, December 2026. Decided: a garden in autumn, golden and brown and warm,
just before the leaves fall, and a little otherworldly: not a Victorian garden, but one where
stones float and trees spin, with a touch of brass and machinery. One look and one set of
colours for all three depths; that it's drawn in the same style as the halls; the thick, leafy
golden hedges for walls; the paving; the decor below; and the four monsters, with the look they
have in `art/garden-monsters-draft.png`. The story, the exact colours and the numbers are
proposals. Hedges, paving, decor and monsters, attacks and all, are in the game:
`SANDBOX=garden` shows them, and a monster there fights back once you hurt it. No depth uses them yet. The concept art is `art/garden-*-concept.png`, with its
prompts beside it.

In one sentence: a dwarf king once saw an English garden and ordered one for downstairs, and
it has been kept at its golden best ever since, because nobody told the leaves they may fall.

**The feeling** is the last warm afternoon of the year, underground. The halls are grand and
sad; the garden is lovely and a little wrong. It's too tidy, too quiet and too golden, and
something in it has gone bad.

### Same hand, different place

The garden has to look like the next level of the same game, not another game. **Only the place
and the colours change; how things are drawn doesn't.** Put a garden room next to a halls room and
these must match:

![A halls room and a garden room side by side](garden-concept.png)

*Left, the halls' own sprites. Right, a garden room by Gemini put on our pixel grid, with the
four monsters in it: a picture of where this is going, not a screenshot.*

- **The walls are seen the same way:** the tops from above all round, and one front face on the far
  side only, a square tall. Here they're bushes, not blocks (see "Hedges are the walls"), but
  drawn as flat and as crisp as the halls' stone.
- **The floor is built the same way:** the same big slabs, two squares by two, laid staggered,
  with a dark joint, a lit top edge and the odd crack or pebble.
- **Flat blocks, hard edges.** One solid colour, one shade, one highlight, and growth that spreads
  in stair steps like the halls' moss. No soft shading, no speckle.
- **Plants are thin and spiky:** dark stems and single-pixel lines with light tips, like the
  halls' tree ferns and dragon's-blood trees. Never a round, shaded ball of leaves.
- **The same contrast:** a warm bright wall round a cooler, darker floor, with the dark beyond
  clearly darker than both. Gold over dusky mauve here, pink over slate-teal there.

So the floor should come out of `tools/draw_halls.py`'s own code with the garden's colours, the
hedges are drawn pixel by pixel the same way, and every picture we ask Gemini for goes
with a halls room attached.

What's in the garden:

- **Hedges are the walls,** and they look like bushes: thick, leafy and overgrown, never blocks with
  leaves on. The top is flat old gold with a clump of leaves every square or so, a few pixels each.
  The edges are ragged, with single leaves sticking out over the floor. The far hedge's face is
  the darker brown, with the top's leaves hanging down over it. All the leafiness is in the edges
  and the few clumps, never a texture all over. A hedge doesn't end at its
  square's border: it has a leafy edge on every side, and its top shows behind the far face too,
  where the halls show only the dark.
- **Old paving is the floor:** big worn slabs with lawn creeping in at a few corners. It's
  the calmest thing on screen, because everything has to read against it.
- **Pale stone that has let go of the ground:** a stack of slabs, a broken column, stones circling
  something dark, a ring with a small sun in it. Each hangs in the air over its own shadow and
  bobs an art pixel at a time. Never carved with runes.
- **Trees, one of each kind, never a wood:** dark trunks and one impossible thing apiece. A ring of
  leaves turns round one, another's leaves stream in a wind nobody feels, one is cut through and
  carries on above the gap, one is a spiral, one a circuit, and the biggest hangs upside down
  over the floor. The ones that stand came up through the paving: a dark hole no wider than it
  needs, hairline cracks running out from it, and the slabs' ends tipped up at the trunk. The
  roots are under the paving: the trunk goes straight down into the hole, and a root shows only
  down the hole or in the open mouth of a crack, never spread across the slabs. The pieces are
  the floor itself, level with it further out; they never lie on top of it.
- **Plants to walk through:** combed grass, coiled ferns, horn flowers, a light in a cage, a ring of
  seeds.
- **Patterns on the floor:** roots, laid square with the slabs, and leaves that never land over a
  brass ring, in a flat layer and round a tuning fork. They part round a dwarf.
- **A leaf never lies alone.** Leaves are always held in a shape (a ring, a layer, a stream), since
  they're forbidden to fall.

**The same place all the way down.** Colours, light, hedges and floor never change between
depths 4, 5 and 6. A depth differs in how much grows there (tidy at 4, overgrown at 6, with the
same art) and in a piece or two of its own.

### The garden's light

- `base_light`, about `#E8CDB4`: a warm, low peach where no other light falls, instead of the
  halls' lavender. Dim, not dark, as in the halls.
- `void_color`, about `#24122A`: a dark plum, never black and never brown.
- **Soft gold is the world:** the trees glow a little at their tips, wide and weak. Nothing in the
  garden is as strong as the halls' fungus.
- **Amber is still the players.** It stands out less here than against teal, so the garden's
  own light has to stay weaker than a dwarf's lamp.
- **Blight green is the enemy:** a cold, sickly green in the eyes, thorns and warnings of
  everything that wants to hurt you, the job red does for the orcs. Nothing harmless is ever
  this green, and no decor glows with it, so green light in the garden always means trouble.
  There is no orc red here, and no teal.

### The garden's colours

![The garden's colours](garden-palette.svg)

| Group | Colors |
|---|---|
| The dark | `#24122A` void · `#3A1C3C` shadow · `#552C48` joint |
| Paving floor | `#6B4A58` paving · `#7E5A64` paving light · `#9C7678` paving high |
| Hedges and gold leaves | `#6E3E1E` hedge dark · `#A8682A` hedge · `#CC8E40` hedge lit · `#E2B27C` hedge edge |
| Russet leaves | `#A8402A` russet |
| Lawn | `#4A4A22` lawn dark · `#6E6A2A` lawn |
| Weathered stone | `#86727E` stone dark · `#B4A0A4` stone · `#DCCBC4` stone light |
| Bark and stems | `#2A1430` bark dark · `#4A2238` bark |
| Blight (enemies only) | `#5E8A2A` blight dark · `#A8E04A` blight · `#E4FF9A` blight core |
| Wood and petals (monsters only) | `#2F1830` wood dark · `#5E3638` wood · `#8A5A3C` wood lit · `#5E1E2C` petal dark · `#CC5A40` petal lit · `#6A3A58` stem lit |
| Fur (monsters only) | `#4A2A46` hound · `#7A5270` hound lit · `#4E3A50` wolf dark · `#6A5468` wolf shade |

The players, the things you can use and the fire keep their colours from the main palette.

- **The garden's gold is orange-brown, a coin is yellow.** Coins (`#E8C547`) and lamplight
  (`#FFB54A`) stay the brightest golds in the room. The hedges' big areas are the
  browner `#A8682A`; their two light golds are only ever single leaves, because they're the
  nearest of these to a coin.
- **A leaf never lies alone in the open,** where it would look like a coin.
- **Bark is darker than the paving,** so a tree or a monster reads as a dark shape on the floor.
- **Russet stays dark,** so it never looks like the orange or crimson cloak.

### The garden's monsters

They are the garden gone bad, in the garden's own browns and stone greys, with blight green
where the eye should go. No outlines, as everywhere. They have to stand apart from the harmless
plants round them, so **a monster has blight green on it even when it's standing still, and
decor never does.**

![The first four beside a dwarf and an orc, and their attacks](garden-monsters.png)

**They're serious.** The jokes are in the words, never in the monsters: nothing in the garden is
cute or comical. What does it at this size, as with the orcs and the troll:

- An eye is one pixel, or two at most, deep in shadow. A big eye makes a toy.
- Half the body is in shade, in chunky patches that show muscle and weight.
- The pose is lopsided, with the head low and the weight forward, and the edge is ragged.
- No outline. Dark lines are fine inside the body, never round the outside.

They're drawn by Gemini from a rough on our own pixel grid (`art/garden-*-sprite.prompt.txt`), one
enemy to a picture; asked for several at once, it draws them too fine. Then only clean-up by hand:
redrawing them by hand is what made the first ones look silly.

**The corrupt ent** (a working name). A big tree in the shape of a man, slow, tough and strong.

- *Shape:* a hunched giant of old dead wood under a ragged cloak of autumn leaves. A long gaunt
  face like a skull, low on its chest, with a beard of roots. Massive arms, and a broken tree
  trunk dragged behind it as a club.
- *Size:* it stands on one square and is 25 art pixels tall, nearly twice a dwarf, and 36 wide
  with its trunk, so it reaches over the squares beside and behind it. The biggest thing in the
  garden that walks.
- *Colours:* dead wood, `#8A5A3C` lit, `#5E3638` and `#2F1830` in shade, under the hedges' golds with
  a little russet at the cloak's torn edge. Its two blight eyes are its only bright pixels.
- *Its mighty swing:* it warns a turn ahead. It heaves the trunk up over its shoulder and holds
  it there, the eyes flare, and the three squares it will hit are marked on the ground: the
  dwarf's own and the one on each side. The marks are blight green cracks in the paving with a clear edge to
  each square, drawn over leaves and under characters, so you can count them at a glance.
  Then the trunk sweeps across all three in one go.

**The spiky flower** (a working name). Alive, rooted-looking and rude.

- *Shape:* a flower first of all: six pointed petals like a star round a dark throat with a glow
  deep inside, on a bent thorny stem, with jagged leaves on the ground. No eyes and no face.
- *Size:* 18 art pixels tall and 15 wide, just over its square in height.
- *Colours:* russet petals, lit `#CC5A40` and dark `#5E1E2C` at the root, a bark stem lit `#6A3A58`,
  lawn-green leaves, and blight only in the throat.
- *Its seeds:* the petals reach forward like jaws and the glow swells, then it spits. A seed
  is two or three blight pixels with a short trail, so it can't be taken for a coin or a leaf.
- *Its growth:* brambles burst up in front of it and a dwarf has to go round. They're a low
  tangle that fills its square edge to edge, bark with blight thorns, no higher than a dwarf's
  belt, so you can still see the flower over them. Bushes you can walk through never have
  thorns or green; that's how you tell which is which. In their last round they sink and turn the
  brown of a dead hedge.

**The hound** (a working name). The great black hound of the moors, let loose in a tidy garden:
fast, and a nuisance.

- *Shape:* a starved wolfhound on the prowl: a long narrow skull held low, ears laid back, ragged
  hackles higher than its head, a tucked-up waist and long legs. Daylight between the legs keeps
  it apart from the giant rat, which is a low lump.
- *Size:* about 26 art pixels long and 16 tall, as high as a dwarf at the shoulder.
- *Colours:* bark dark and `#4A2A46`, with `#7A5270` only along the top of its back and brow. One
  blight eye, and a little more blight deep in its mouth, behind two pale fangs. No drool, no blood.
- *How it moves:* never still. It hops quicker and lower than anything else in the garden, and
  in the dark part of a room you see the green in its mouth coming before you see the dog.
- *Its bite and run:* it bites, then darts off before you can hit back. Two clear beats, a snap
  of its jaws and then a low, flat dash away with the tail out behind it, so you see
  that it ran rather than missing it. With no way out behind it, it stands and fights: head
  down, ears back.

**The werewolf** (a working name). The middle of the pack: tougher than the hound, quicker than
the ent. Nobody has told it there's no moon down here.

- *Shape:* a hunched back with a jagged ridge of fur, a long narrow wolf's skull carried below its
  shoulders with the jaws open, heavy arms reaching past its knees, bent hind legs. It stands on
  two legs and the hound on four, so the two never look alike. The rags of a gardener's leather
  apron hang from its waist: it used to work here. No tail.
- *Size:* 22 art pixels tall, a head and shoulders over a dwarf and a little under the ent.
- *Colours:* old-wolf grey, the garden's stone, with `#6A5468` and `#4E3A50` in shade and a dark brown
  apron. It's the only pale monster here, but for the pack leader's mane. One blight eye, blight claws, pale fangs.
- *Its rage:* it warns a turn ahead. It throws its head back and howls, its fur stands up so the
  whole shape grows spikier, and its eyes and claws flare to blight core and glow until its
  next turn. No squares are marked, because the danger is the wolf and not the ground. Then three
  quick swipes, left, right, left, each its own beat with its own number, so you can count them.
  After that the glow dies down and it's an ordinary wolf again.

**The pack leader.** The oldest and biggest of the werewolves. The others do as he does.

- *Shape:* a werewolf, plainly, but heavier in the shoulders, with a huge ragged mane from his brow
  halfway down his back. The torn strips of a gardener's coat hang from his waist.
- *Size:* 27 art pixels tall, five more than the others, so he stands out at the back of a room.
- *Colours:* the werewolf's turned round: bone-white mane (`#DCCBC4`, `#B4A0A4`) over dark fur
  (`#6A5468`, `#4E3A50`, `#24122A`), the coat russet (`#A8402A`, `#5E2620`). One blight eye, blight claws.
- *His howl:* the werewolf's, and every wolf that heard it flares and glows along with him.

**The brass gardener.** The machine that kept the hedges straight, still at it with nobody left to
stop it. The only thing here that was built and not grown.

- *Shape:* a bull of a machine: a huge hunched back of brass plates with moss in the seams, a small
  head sunk between the shoulders, thick legs, and hedge shears as long as it is tall.
- *Size:* 22 art pixels tall, as tall as the werewolf and much broader, and 29 wide with its shears
  open.
- *Colours:* the hedges' golds and browns for its brass, pale stone for the blades. One blight eye,
  which goes out while it's jammed.
- *Its cut:* it warns a turn ahead. The shears open wide and stay open, and the row it will run
  lights up with the same blight green cracks as the ent's swing. Then it runs low and fast with
  the blades out in front, and the marks go out as it passes over them.
- *Its jam:* the blades are down in the paving, it's bent over them, and its eye is dark. This
  has to read as "hit me now".

### Before drawing the full set

1. Mock one room in the real game: hedges, paving, a tree, a coin, a chest, a dwarf in each
   cloak, and all four monsters.
2. Check that the coin, the chest and the three marked squares are the first things you see,
   on a phone too.
3. Then settle the colours, give the garden its own palette file for the cut tools (they snap
   everything to the halls' `art/palette.txt` today) and write its version of the prompt block,
   which describes only the halls.

## Darkness and light

Light comes from things in the world, not from darkness around them. A dungeon that is only
dark is just hard to look at; what makes it beautiful is the glow of fungus, runes, torches and
orc steel. Light falls off in visible steps, like pixel art, not in a smooth gradient, and it
can lift what it falls on above how it's drawn.

**The halls are dim, not dark.** The halls' entry in `[[locations]]` in `game_config.toml`
sets how dim, and `[lighting]` how light looks everywhere:

- `base_light = "#B8C0E8"` (the location's): where no light falls, a cool lavender light is
  left. You see the whole room; the lights are pools of colour on top of it, not the only way
  to see.
- `void_color = "#1C1433"` (the location's): solid rock and everything off the map, the darkest
  violet, never black.
- `light_steps = 16`: how many steps a light falls off in.
- `edge_dark = 0.15`: the edges of the view are a little darker than the middle, so the eye
  rests on the dwarf and the room around them.

Most of the mood is in the colours rather than the light. The game was darker (`#3C4A78`,
`edge_dark` 0.4, navy floors and near-black shadows), and turning the light up alone didn't
fix it: dark colours stay dark however much light falls on them. What brightened it was the
palette: violet shadows, a slate-teal floor and dusty pink stone.

The light is drawn in two layers (`client/webgl_lighting.js`): one darkens the view, the other
lifts what a light falls on above how it's drawn, so a lit sprite glows rather than clipping.

Each room still needs something glowing in it: the fungus along its walls, glowing crystals on
a wall face, the fungus on a monument. The glow is the beauty of the place; the base light only
makes sure you can see where you are.

Each kind of light says who it belongs to:

- **Teal is the world:** fungus and runes. It shows the shape of a room before you get there.
- **Amber is the players:** the torch around each dwarf, and fire. Where it meets the teal,
  the scene looks its best.
- **Red is the orcs:** their eyes, the vents in their armour, their braziers and furnaces.
  Red light in the dark always means orcs.
- **Glowing things are not dimmed.** A fungus cap, a rune line or an orc's eye stays bright in
  the dark part of the screen, because it is the light.

What gives light now: the fungus (teal, the strongest in the world), the sprigs around it (a
little), glowing wall faces (teal, small), monuments (teal, from the fungus round their foot), the
alien plants (teal or pink; a tree's from its crown),
each dwarf's lamp (amber, reaching about three squares) and the orcs (red). A light belongs to its object, with
`light_color`, `light_radius` and `light_intensity`. Everything else, the spores drifting up
from fungus and a monument's teal included, is drawn under the light like any sprite: the dark
dims it, and it glows where its own light or another's falls on it.

## Scale and the grid

The game keeps its 32×32 tiles and its 10×10 view. The grid must not show. What we do:

- **Floors of big flagstones.** Each stone is two squares by two, cut into its four squares,
  and the game lays them staggered like bricks, picking each stone's look (cracked, worn,
  mossy) from its position. The joints run on a bigger grid than the squares', so the squares
  don't show. Every stone still joins every other without a seam.
- **Decor off the grid.** A clump of fungus slides up to a few art pixels off its square and
  spills into the next; smaller sprigs scatter on the floor around it; a wall's glow slides a little along its face. Every shift is a whole number of
  art pixels, so the art stays on its own grid, and nothing slides onto a wall's top.
- **The same room for everyone.** Where decor sits, which stone goes where and which walls
  glow all come from the square's position, never from chance in the client, so every player
  sees the same room and it doesn't jump as the view moves. Which squares hold fungus
  and monuments is the server's call, because monuments change the rules.
- **Monuments.** The dwarves built to be remembered, so their works dwarf the player: a statue
  of a king three squares wide and five tall (one a run, in the biggest room of depth 1), pillars three wide and four tall, some snapped
  off over their rubble. A monument stands on a few solid squares and its picture rises over
  the squares behind, over whoever stands there; around anything behind it a round window opens
  in the stone, on the art's pixel grid and fading at its rim, so it never hides an orc, a chest
  or the stairs, and the rest of the monument stays solid. It lights the floor round its
  foot, and that light lifts the fungus on it.
- **Alien plants.** The halls are being taken back by a forest that glows: odd land plants
  (tree ferns, dragon's-blood trees, pitcher plants, sundews, fiddleheads) gone
  bioluminescent, pushing up through the flagstones. Soft growth against hard stone, like the
  fungus, but upright. Trees keep a dark trunk (stem blue, or the violet shadows) under a
  glowing crown, a square wide and two or three tall, and stand solid like a small monument;
  their light sits in the crown. A few giants, two squares wide and four tall, are landmarks:
  the lantern tree's glow hangs in strands with gaps between them, so the floor shows
  through, and the giant fiddleheads' glow is in their coils. Bushes glow nearly all over, a square or less, on nothing so
  they slide off the grid like the fungus, and are walked through. They grow only along a
  room's edges and round its monuments and trees, never out in the open, so a hall's middle
  stays bare stone that's easy to read; trees grow there at half the rate. Both glows grow side by side: the tree ferns and fiddleheads teal like the fungus,
  the dragon's-blood and lantern trees, pitchers and sundews pink, each giving light in its own colour.
  Moving a plant to the other glow is a swap of the ramp's keys in `tools/draw_flora.py`.
- **Walls with height.** Dark tops, sandstone faces with a lit rim where they meet the floor,
  and a shadow at their foot. Some faces glow with crystals or climbing fungus, only where
  fungus grows at their foot.

Still to come: more big pieces (carved doorways, orc machines, a toppled
statue), rune panels, and wall faces broken up with missing blocks and roots, so a
wall reads as a ruin rather than a row of the same squares. A room has one or two big pieces,
not a field of one-tile props.

## Decor and things you can use

A player must be able to tell at a glance what they can pick up, open, use or fight, and what
is only the room. Decor should still make you want to explore, but it shouldn't trick you.

- **Things you can use are bright.** Chests, items, gold, potions, the shrine, the anvil, the
  gambling machine and the stairs carry the bright accents (gold, amber, bone, violet, azure)
  and the strongest contrast in the room. Decor stays in the room's own colours (stone, moss,
  teal glow, and orc iron and red) and never uses those accents.
- **Things you can use stand clear.** They fill one tile, sit on the floor with a clean
  silhouette and nothing growing over them. Decor sits against walls, in corners or in a set
  pattern (a pair of pillars), is overgrown, and is often bigger than a tile.
- **Things that stand cast a shadow.** The game draws a small one at the feet of every chest,
  room feature, character and stone monument, in the wall shadow's two shades, a little longer
  on the right, away from the light. Leave it out of their sprites, or they get two, and stand
  the feet on the sprite's bottom row, where the shadow starts. Plants have theirs painted in.
- **Things you can use catch the light.** A small glint that comes and goes marks them; decor
  never glints.
- **Decor leads you; it doesn't stand in.** A trail of fungus light can lead to a side room or a
  chest, but nothing in the decor is shaped like an item you could pick up.
- **The mimic is the one deliberate lie.** It looks exactly like a chest, and that's the joke.
- **Terrain says what it does by what it is.** Some decor changes how a room plays: pillars and
  statues and the trees are solid, so you fight around them. It stays in the room's colours like any decor,
  and its shape tells you what it does: a pillar is plainly in the way. It never glints.

## Characters

Characters are small and very simple: a silhouette and one signature color, almost no face.
You recognise a character by shape and color, not detail. Three-quarter view, facing left;
the game mirrors a sprite to face right.

- **No outlines, characters included.** Nothing gets a dark line around it: not a floor,
  a chest or a statue, and not a dwarf, an orc or a beast either. A figure's edge is its own
  colour against the room, and its darker shade goes inside the body, underneath and on the
  side away from the light.
  An outline is a ring of a darker colour running round the outside of a shape, on its lit
  side as well as its shadow side. Dark shading inside the shape is not one, and neither is
  shadow that reaches the edge underneath or away from the light: the test is whether the lit
  side of the figure meets the room in its own colour. That keeps everything in one world instead of cut out and laid
  on top. The giant rat and the troll were drawn this way; the dwarves and orcs still carry
  some dark edge pixels from earlier art and lose them when they are next redrawn.

- **Dwarves:** short and wide, 14 art pixels tall in their 16-pixel tile, so they look small
  in the halls. A steel helmet, a big white beard, dark steel armour, a one-sided axe held out
  to the side, and a cloak. No eyes, mouth or facial detail; at most a dark gap under the
  helmet. All four are one figure with the cloak recoloured, so players tell them apart by
  colour alone, never by kit: orange, crimson, azure or violet. Orange stands out most against the blue
  dark, so the first player gets it. Crimson is flat cloth and never glows, which keeps it apart
  from the orcs' red-hot light. Beards are bone, a step brighter than the stone, so they stay
  white under any light.
- **Orcs:** invaders, and not a backwards horde. They are a modern, industrial evil: an army
  that came down into the dwarves' ruins with forges and machines. About 14 to 16 art pixels tall, broad
  and hunched, their shapes angular where the dwarves' are round. They wear heavy plate of
  blackened steel, welded, with big shoulder plates, visored helmets and vents and
  pipes that glow red-hot. They fight with heavy machine-made blades, cleavers, hammers and
  chain weapons. Not medieval: no fur, no horned helmets, no wooden shields, no rags. No guns
  either. Their eyes and vents are their only bright pixels, so they read as dark iron shapes
  with red light, watching from the dark. Rank shows in size and armour: a squire is small
  (11 or 12 art pixels) with olive skin showing and scraps of plate, a warrior is 14 to 16 in
  blackened plate, and the warchief fills his tile, huge and fully armoured.
- **Beasts:** their own shape first (the rat low and long, the troll a hulking mass), in the
  room's colours with one accent.

## Pixels

- **16 art pixels per tile, everywhere.** Every sprite, tile, icon and piece of decor is drawn
  at 16×16 per tile, and each art pixel shows as a 2×2 block on the game's 32-pixel grid. Mixed
  pixel sizes made the old art look off, so nothing is drawn at 32, and nothing at 32 is shrunk
  down to 16 (shrinking leaves mushy pixels). 16 is small enough that a shape has to be
  suggested rather than defined; at 32 every empty spot invites another buckle.
- **Menu art is the one exception: 32 art pixels a square.** The side panels, the skill slot
  and the room menus show items, skills and your portrait bigger than the view does, so their
  art is drawn at 32, one sheet pixel to each art pixel, and fills most of its square (the
  slot's frame is its margin). Today that's the item icons (`item_icons.png`), the skill icons
  (`training.png`) and the dwarves' portraits (`dwarves_menu.png`, an up-res of the 16-pixel
  dwarf). The item icons also stand in for the items on the floor for now; that use is
  old-look art and gets a 16 redraw like the rest, while the menu keeps the 32 drawing. A
  24-pixel version of the menu icons was tried and came out muddier than the 32.
- **Sizes, in art pixels:** a dwarf 14 tall, an orc squire 11 or 12, an orc warrior 14 to 16
  (a warchief can overflow his tile), an item icon within 12×12 so it has a margin, big decor
  2 to 4 tiles (32 to 64 art pixels).
- **No outlines.** Not on anything, characters included; shapes are separated by color
  and value.
- **Flat areas, few shades.** Each material has a base color, one shadow, and a highlight
  only where light hits.
- **No dithering or noise.** Texture comes from shapes (blocks, cracks, clumps of moss,
  a seam on a plate), not from scattered pixels.

## The palette: teal glow, warm stone

Depths 1 to 3 use these 39 colors and no others. (The garden's are in [its own section](#the-gardens-colours).) They are in
[`art/palette.txt`](../../art/palette.txt), and the cut tools snap every pixel to them.

| Group | Colors |
|---|---|
| The dark (floor, violet shadow) | `#1C1433` void · `#2A1F4E` deep shadow · `#382F63` shadow · `#36608A` floor · `#4C6D8C` floor light · `#5A82A6` floor high |
| Stone (dusty pink sandstone) | `#78445E` stone dark · `#A6667E` stone · `#D28E9E` stone lit · `#E6BDB4` stone light · `#FBE6DA` stone edge |
| Growth and glow (teal) | `#0E3A3A` moss dark · `#17605A` moss · `#23857A` moss light · `#2FC4B2` glow · `#6FF2DF` glow bright · `#D4FFF8` glow core |
| The second glow (pink) and alien plants | `#5A1E5C` pink dark · `#C23A9E` pink glow · `#FF6FCF` pink bright · `#FFD6F2` pink core · `#3348C8` stem blue |
| Fire and torchlight | `#7A2E1C` ember · `#D2642A` torch · `#FFB54A` amber · `#FFE7A6` flame core |
| Players | `#E8762E` orange · `#E5483A` crimson · `#4FA3FF` azure · `#B57CFF` violet |
| Things you can use, beards | `#F2EEE2` bone · `#E8C547` gold |
| Blood (small stains only) | `#8E2A2E` blood |
| Orcs | `#8FA845` orc skin · `#5C6E30` orc shade · `#382F63` armour (the shadow colour) · `#5E5788` steel · `#9A93C4` steel edge |
| Orc fire | `#9E1E10` hot iron · `#FF4A1C` red-hot |

The rules behind it:

- **Two hues carry the place:** dusty pink stone and cold teal glow, over violet shadows and a
  slate-teal floor. Everything else is an accent.
- **Two lights glow in it: teal and pink.** Teal is the world (fungus, runes); pink is the
  second glow, for alien plants, so a room can glow in two colours like a bioluminescent
  forest. The pinks are not pure magenta `#FF00FF`, which stays banned in sprites.
- **The darks are violet, never black, grey or brown,** so the pink stone and teal glow stand out, and a monster in shadow still belongs to the room.
- **The brightest colors are glow, flame, red-hot iron, the players and the things you can
  use.** Nothing else may be as bright, so the eye goes to light, to the players, to enemies
  and to what they can take.
- **Each accent has one owner.** Orange, crimson, azure and violet belong to the players; gold
  and bone to things you can use (and the beards); red-hot light belongs to orcs; teal belongs to the world. Never borrow one for something else.

To change a color, change `art/palette.txt` and this table, run
`python3 tools/style_reference.py`, update the list in the prompt block below, and re-cut the
sheets from their sources.

## Animation

Still to be decided, in its own section. The status panel and menus get their own guide.

## How we get there

1. **Judge it in the game.** Depth 1 is the mock room now: the floor, walls, fungus, the
   monuments, the dwarves and orcs, at game size and under the lighting. Judge new art
   there, next to what's already in, not on single sprites.
2. **Characters and monuments from Gemini, the halls by hand.** The orcs and dwarves were drawn
   by Gemini and cut with `tools/cut_sprites.py`; the monuments came back at their true size
   (one image pixel per art pixel) and only needed `tools/scale_art.py`. Floors, walls and
   small decor that must join exactly or sit on the floor art are drawn pixel by pixel in
   `tools/draw_halls.py`, in the palette's colours. Big decor is drawn by Gemini: ask for it
   with our halls art attached, and say how big it is next to a dwarf.
3. **Keep a golden set.** The dwarves and orcs are in `tools/style_reference.py`'s `SHEETS`, so
   every request attaches them and every new sprite is judged against them. Add a sheet there
   once we're happy with it in the game.
4. **Then replace the rest,** depth by depth: the beasts, objects, flames, item icons, the shop,
   the machines and the stairs.

## What never goes to an image model

- **Hyper Light Drifter, or any other game's art.** We describe what we like in words.
- **The 32rogues pack.** Its license forbids using its art with generative AI. Never attach
  anything from it: no sheet from `assets/` that isn't committed to this repo, no screenshot of
  the game that shows it. `tools/gen_art.py` refuses any reference file git doesn't track.

Only our own art goes in as a reference.

## Things Gemini gets wrong

- It adds a dark outline to everything, and keeps it when asked once. Say "no outline" in
  every request, characters included, and ask again in the same chat when one comes back.
- It drifts off the grid: pixels of mixed sizes, or soft edges. Ask for "every art pixel the
  same size, aligned to one grid".
- It draws its own pixel size. Asked for "32x32 cells" it drew 40 or 48 pixel cells; saying
  the whole picture's size ("so the whole picture is 128 by 32 big pixels") got exact cells.
  For our 16-pixel cells, a row of four is "64 by 16 big pixels".
- It draws chain mail and texture as a checkerboard of light and dark pixels. Ask for one flat
  color with one solid shade.
- It draws the wrong small symbol: the ace of spades came back with a club. Check the details
  at full size before cutting.
- Fixes come back with smaller pixels. Say "with the same pixel size as the rest", and check.
- The app sometimes answers a long follow-up with an error. Shorten it and send again.
- It puts things in the wrong order or count in a grid. Number the things in the prompt and
  say "left to right, top to bottom".

## The prompt block

```text
Art style for "A Journey in the Dark", a turn-based dungeon roguelike set in the vast, dark, ruined halls of a lost dwarf kingdom, overgrown by glowing fungus and now held by an industrial orc army. Lonely and grand. Not cute, not gory. Follow it exactly.

- True low-resolution pixel art at 16 art pixels per tile: a character or item fits a 16 by 16 cell, nothing finer. Suggest shapes with very few pixels; no fine detail, no faces, no texture. Every art pixel is a crisp square block, all the same size on one grid. No anti-aliasing, no blur, no gradients, no dithering, no texture noise.
- No outline on anything, characters included: no dark line around a dwarf, an orc, a beast, a floor, a wall, a plant, decor or an item. Shapes are separated by color and value only; a figure's darker shade goes inside its body, underneath and away from the light.
- Big flat areas of color. Each material is a base color, one shadow, and a highlight only where light hits. Detail only where the eye should go.
- Palette: only these 39 colors, the strip in the attached image: #1C1433, #2A1F4E, #382F63, #36608A, #4C6D8C, #5A82A6, #78445E, #A6667E, #D28E9E, #E6BDB4, #FBE6DA, #0E3A3A, #17605A, #23857A, #2FC4B2, #6FF2DF, #D4FFF8, #5A1E5C, #C23A9E, #FF6FCF, #FFD6F2, #3348C8, #7A2E1C, #D2642A, #FFB54A, #FFE7A6, #E8762E, #E5483A, #F2EEE2, #E8C547, #B57CFF, #4FA3FF, #8E2A2E, #8FA845, #5C6E30, #5E5788, #9A93C4, #9E1E10, #FF4A1C. Never pure magenta #FF00FF in a sprite.
- Two hues carry the world: dusty pink sandstone and cold teal glow, on slate-teal stone floors with violet shadows, never black. Orange, crimson, azure and violet are the player dwarves' cloaks; gold and bone are for things a player can use. Red-hot light is only for orcs; a crimson cloak never glows.
- Architecture: huge geometric dwarven stonework with straight edges and right angles, square pillars, carved rune panels, worn, chipped and broken. Plants: round, blobby glowing fungus and moss that spill over the stone in clumps.
- Characters are small and very simple: a silhouette and one signature color, no mouth or facial detail. Three-quarter view facing left.
- A dwarf is 14 pixels tall in its 16-pixel cell, short and wide: a steel helmet, a big white beard, dark steel armour, a one-sided axe held out to the side, and a cloak in its signature color.
- An orc is about 14 to 16 pixels tall, broad and hunched, angular: heavy plate of blackened steel, big shoulder plates, a visored helmet, vents and pipes glowing red-hot, red eyes, a heavy machine-made blade, cleaver or hammer. Not medieval: no fur, no horns, no wooden shields, no rags. No guns.
- Things a player can use (chests, items, gold, potions, shrines): one tile, a clean silhouette, bright accent colors and the strongest contrast; nothing growing over them. Decor never uses the accent colors.
- No gore: no corpses, no blood sprays. No sci-fi: no screens, no glitch effects, no scanlines.
- Floor and wall tiles: seen from above at a three-quarter angle, filled edge to edge, joining their neighbours without a seam. Floors are dark blue flagstones that run across tile edges.
- Animation frames: the same thing at the same size, on the same bottom line in every frame, changing a little between frames.
- Background: flat pure magenta (#FF00FF). No shadows under things, no ground, no text, no labels, no borders, no frames.
- Several things in one image: each in its own equal grid cell, centered, with wide even magenta gaps, in the exact order listed.
```
