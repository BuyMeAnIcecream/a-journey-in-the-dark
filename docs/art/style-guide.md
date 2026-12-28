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

Depths 1 to 3 use these 39 colors and no others. They are in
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
