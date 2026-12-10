# Art style guide

This is the look of the game. The block under "The prompt block" goes in front of every image
request. [README.md](README.md) explains how we make and cut the art.

The sheets in `assets/` are still in the old look (muted, "minimal" sprites), which didn't work
out. They get redrawn in this style, starting with the first three depths. Don't use them as a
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
  outlines, shading and detail. Ask for silhouettes and flat colour, then simplify what comes back.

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
- **Neon pink and magenta.** Magenta stays the cut-out background and never appears in a sprite.
- **Busy screens.** Ours stay calm, so a turn-based player can read the board at a glance.
- **Decor you mistake for something to use.** We keep the curiosity and lose the confusion:
  see "Decor and things you can use".

## Where: the overgrown dwarf halls (depths 1 to 3)

The first three depths are one place with one color scheme. Later locations get their own
scheme and their own section here; the rest of this guide stays the same for them.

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

## Darkness and light

Light comes from things in the world, not from darkness around them. A dungeon that is only
dark is just hard to look at; what makes it beautiful is the glow of fungus, runes, torches and
orc steel. Light falls off in visible steps, like pixel art, not in a smooth gradient, and it
can lift what it falls on above how it's drawn.

**For now nothing is darkened** (`base_light` is `#FFFFFF` in `game_config.toml`): the floor is
a lighter navy so a room reads on its own, and the lights pool colour on top. Once the dungeon
is full of glowing things (fungus, runes, braziers, lit doorways), bring the base light down,
a step at a time, and only as far as the rooms still look inviting. Darker than the glow can
fill, and the room disappears.

Each kind of light says who it belongs to:

- **Teal is the world:** fungus and runes. It shows the shape of a room before you get there.
- **Amber is the players:** the torch around each dwarf, and fire. Where it meets the teal,
  the scene looks its best.
- **Red is the orcs:** their eyes, the vents in their armour, their braziers and furnaces.
  Red light in the dark always means orcs.
- **Glowing things are not dimmed.** A fungus cap, a rune line or an orc's eye stays bright in
  the dark part of the screen, because it is the light.

Decor gives light with `light_color` on its object, like the fungus does. Glowing pixels that
the darkness doesn't cover come with the first dark base light; while nothing is darkened, they
need nothing.

## Scale and the grid

The game keeps its 32×32 tiles and its 10×10 view. The grid must not show:

- **Big decor:** pillars, statues, fungus trees, doorways and orc machines span 2 to 4 tiles
  and stand in front of the floor and walls. A room has one or two big pieces, not a field of
  one-tile props.
- **Floors that ignore the tile edges:** large flagstones that run across tiles, moss patches
  and cracks that cross seams, darker worn paths. Every floor tile must still join every other
  without a visible seam.
- **Ragged walls:** wall tops and faces break up with missing blocks, roots and moss, so a
  wall reads as a ruin rather than a row of identical squares.

## Decor and things you can use

A player must be able to tell at a glance what they can pick up, open, use or fight, and what
is only the room. Decor should still make you want to explore, but it shouldn't trick you.

- **Things you can use are bright.** Chests, items, gold, potions, the shrine, the anvil, the
  gambling machine and the stairs carry the bright accents (gold, amber, bone, violet, azure)
  and the strongest contrast in the room. Decor stays in the room's own colours (stone, moss,
  teal glow, and orc iron and red) and never uses those accents.
- **Things you can use stand clear.** They fill one tile, sit on the floor with a clean
  silhouette and nothing growing over them. Decor sits against walls and in corners, is
  overgrown, and is often bigger than a tile.
- **Things you can use catch the light.** A small glint that comes and goes marks them; decor
  never glints.
- **Decor leads you; it doesn't stand in.** A trail of fungus light can lead to a side room or a
  chest, but nothing in the decor is shaped like an item you could pick up.
- **The mimic is the one deliberate lie.** It looks exactly like a chest, and that's the joke.

## Characters

Characters are small and very simple: a silhouette and one signature color, almost no face.
You recognise a character by shape and color, not detail. Three-quarter view, facing left;
the game mirrors a sprite to face right.

- **Dwarves:** short and wide, about 12 to 14 art pixels tall in their 16-pixel tile, so they
  look small in the halls. A rounded mass of beard, a hood or helmet, a weapon. No eyes, mouth or facial
  detail; at most a dark gap under the helmet. Each player has their own signature colour on a
  cloak or hood: orange, crimson, azure or violet. Orange stands out most against the blue
  dark, so the first player gets it. Crimson is flat cloth and never glows, which keeps it apart
  from the orcs' red-hot light. Beards are bone, a step brighter than the stone, so they stay
  white under any light.
- **Orcs:** invaders, and not a backwards horde. They are a modern, industrial evil: an army
  that came down into the dwarves' ruins with forges and machines. About 14 to 16 art pixels tall, broad
  and hunched, their shapes angular where the dwarves' are round. They wear heavy plate of
  blackened steel, riveted and welded, with big shoulder plates, visored helmets and vents and
  pipes that glow red-hot. They fight with heavy machine-made blades, cleavers, hammers and
  chain weapons. Not medieval: no fur, no horned helmets, no wooden shields, no rags. No guns
  either. Their eyes and vents are their only bright pixels, so they read as dark iron shapes
  with red light, watching from the dark. Rank shows in size and armour: a squire is small with
  scraps of plate, the warchief is huge and fully armoured.
- **Beasts:** their own shape first (the rat low and long, the troll a hulking mass), in the
  room's colours with one accent.

## Pixels

- **16 art pixels per tile, everywhere.** Every sprite, tile, icon and piece of decor is drawn
  at 16×16 per tile, and each art pixel shows as a 2×2 block on the game's 32-pixel grid. Mixed
  pixel sizes made the old art look off, so nothing is drawn at 32, and nothing at 32 is shrunk
  down to 16 (shrinking leaves mushy pixels). 16 is small enough that a shape has to be
  suggested rather than defined; at 32 every empty spot invites another buckle.
- **Sizes, in art pixels:** a dwarf about 12 to 14 tall, an orc about 14 to 16 (a warchief can
  overflow his tile), an item icon within 12×12 so it has a margin, big decor 2 to 4 tiles
  (32 to 64 art pixels).
- **No outline.** Shapes are separated by color and value.
- **Flat areas, few shades.** Each material has a base color, one shadow, and a highlight
  only where light hits.
- **No dithering or noise.** Texture comes from shapes (blocks, cracks, clumps of moss,
  rivets on a plate), not from scattered pixels.

## The palette: teal glow, warm stone

Depths 1 to 3 use these 34 colors and no others. They are in
[`art/palette.txt`](../../art/palette.txt), and the cut tools snap every pixel to them.

| Group | Colors |
|---|---|
| The dark (floor, shadow) | `#07090F` void · `#0C1220` deep shadow · `#132036` shadow · `#1B2C46` floor · `#243A57` floor light |
| Stone (warm sandstone) | `#5A4636` stone dark · `#7E644C` stone · `#A8876A` stone lit · `#CFB48A` stone light · `#EEDDB8` stone edge |
| Growth and glow (teal) | `#0E3A3A` moss dark · `#17605A` moss · `#23857A` moss light · `#2FC4B2` glow · `#6FF2DF` glow bright · `#D4FFF8` glow core |
| Fire and torchlight | `#7A2E1C` ember · `#D2642A` torch · `#FFB54A` amber · `#FFE7A6` flame core |
| Players | `#E8762E` orange · `#E5483A` crimson · `#4FA3FF` azure · `#9A6BE0` violet |
| Things you can use, beards | `#F2EEE2` bone · `#E8C547` gold |
| Blood (small stains only) | `#8E2A2E` blood |
| Orcs | `#6E7A3A` orc skin · `#454A24` orc shade · `#1E1D25` black steel · `#3E3F4C` steel · `#6C6E80` steel edge |
| Orc fire | `#9E1E10` hot iron · `#FF4A1C` red-hot |

The rules behind it:

- **Two hues carry the place:** warm sandstone and cold teal. Everything else is an accent.
- **The darks are blue, never grey or brown,** so the warm stone and torchlight stand out.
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

1. **Mock one room first.** Floor, walls, two pillars (one broken), fungus, a rune panel, a
   dwarf and two orcs, at game size and with the lighting. Judge the style on that screen, not
   on single sprites.
2. **Try PixelLab for the tiles and characters.** It draws pixel art at its final size and
   makes floor and wall tilesets that join up. Compare its room with a Gemini one.
3. **Keep a golden set.** The first 5 or 6 sprites we're happy with go into
   `tools/style_reference.py`'s `SHEETS`, so every later request attaches them and every new
   sprite is judged against them. Until then the reference image holds only the palette.
4. **Then replace the sheets,** depth by depth.

## What never goes to an image model

- **Hyper Light Drifter, or any other game's art.** We describe what we like in words.
- **The 32rogues pack.** Its license forbids using its art with generative AI. Never attach
  anything from it: no sheet from `assets/` that isn't committed to this repo, no screenshot of
  the game that shows it. `tools/gen_art.py` refuses any reference file git doesn't track.

Only our own art goes in as a reference.

## Things Gemini gets wrong

- It adds a dark outline. Say "no outline" again in the request when it matters.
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
- No outline. Never a dark line around a shape; shapes are separated by color and value only.
- Big flat areas of color. Each material is a base color, one shadow, and a highlight only where light hits. Detail only where the eye should go.
- Palette: only these 34 colors, the strip in the attached image: #07090F, #0C1220, #132036, #1B2C46, #243A57, #5A4636, #7E644C, #A8876A, #CFB48A, #EEDDB8, #0E3A3A, #17605A, #23857A, #2FC4B2, #6FF2DF, #D4FFF8, #7A2E1C, #D2642A, #FFB54A, #FFE7A6, #E8762E, #E5483A, #F2EEE2, #E8C547, #9A6BE0, #4FA3FF, #8E2A2E, #6E7A3A, #454A24, #1E1D25, #3E3F4C, #6C6E80, #9E1E10, #FF4A1C. Never magenta in a sprite.
- Two hues carry the world: warm sandstone and cold teal glow, on deep navy stone floors. Orange, crimson, azure and violet are the player dwarves' cloaks; gold and bone are for things a player can use. Red-hot light is only for orcs; a crimson cloak never glows.
- Architecture: huge geometric dwarven stonework with straight edges and right angles, square pillars, carved rune panels, worn, chipped and broken. Plants: round, blobby glowing fungus and moss that spill over the stone in clumps.
- Characters are small and very simple: a silhouette and one signature color, no eyes, mouth or facial detail. Three-quarter view facing left.
- A dwarf is about 12 to 14 pixels tall in its 16-pixel cell, short and wide: a rounded mass of beard, a hood or helmet, a weapon, and a cloak or hood in its signature color.
- An orc is about 14 to 16 pixels tall, broad and hunched, angular: heavy riveted plate of blackened steel, big shoulder plates, a visored helmet, vents and pipes glowing red-hot, red eyes, a heavy machine-made blade, cleaver or hammer. Not medieval: no fur, no horns, no wooden shields, no rags. No guns.
- Things a player can use (chests, items, gold, potions, shrines): one tile, a clean silhouette, bright accent colors and the strongest contrast; nothing growing over them. Decor never uses the accent colors.
- No gore: no corpses, no blood sprays. No sci-fi: no screens, no glitch effects, no scanlines.
- Floor and wall tiles: seen from above at a three-quarter angle, filled edge to edge, joining their neighbours without a seam. Floors are dark blue flagstones that run across tile edges.
- Animation frames: the same thing at the same size, on the same bottom line in every frame, changing a little between frames.
- Background: flat pure magenta (#FF00FF). No shadows under things, no ground, no text, no labels, no borders, no frames.
- Several things in one image: each in its own equal grid cell, centered, with wide even magenta gaps, in the exact order listed.
```
