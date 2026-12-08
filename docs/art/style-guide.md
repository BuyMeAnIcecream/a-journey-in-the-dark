# Art style guide

This is the look of the game's own art. The block under "The prompt block" is sent at the
top of every image request: paste it above your own prompt in the Gemini app.
(`tools/gen_art.py`, the API route we don't use, reads it from this file too.) Change the look here, in one place.

The look is serious and minimal. Our first sprites (big heads, front-facing, toy colors)
read as cartoonish next to a game called *A Journey in the Dark*. A good sprite here uses
few pixels and few colors, and still you see at once what it is, because its silhouette
and proportions say it: a dwarf is short, broad and mostly beard and kit; an orc is tall,
hunched and long-armed. Bodies are light against the dark floor, colors are few and flat,
and bright color is kept for small accents.

The look was settled by four style tests (`art/style-test-*.jpeg`, each with its prompt)
and fixed by one sheet, [`art/dwarves-anchor-source.webp`](../../art/dwarves-anchor-source.webp):
eight dwarves, of which the players are the plate-armor dwarf, the barbarian, the miner
and the berserker. When in doubt, new art should look like it came from that sheet.

Gemini keeps a style best when it sees it, so every request also attaches
[`art/style-reference.png`](../../art/style-reference.png): our sprites in this style,
enlarged 8× on magenta, with the palette as a strip underneath. It holds only our own art.
Rebuild it with `python3 tools/style_reference.py` when one of those sheets changes.

## What the style tests taught

- **Light bodies win.** Sprites drawn in dark armor or shadow sank into the floor and read as
  blurry. The anchor's bodies are pale steel, skin and rust, all far lighter than the floor.
- **Richer is worse.** A grimmer, more shaded take was harder to read, not more serious.
  Serious comes from proportions and stance, not from detail or darkness.
- **No checker patterns.** Gemini draws chain mail as a checkerboard of light and dark
  pixels. At 32 px that is noise: ask for armor as one flat color with one solid shade.
- **Say the whole picture's size.** Asked for "32x32 cells", Gemini drew 40 or 48 pixel
  cells, and shrinking them blurs them. Adding "so the whole picture is 128 by 32 big
  pixels" got exact 32-pixel cells. Ask for weapons held close, or they stick out of the cell.
- **Faces are fine when they are small and stern.** The barbarian and the berserker show
  theirs and still look serious; big eyes, cheeks and smiles do not.

## The look, in short

- **Low-res pixel art.** Every art pixel is a crisp square block on one grid. A character
  is drawn on a 32×32 grid and fills its height. An item icon or tile is drawn on a 16×16
  grid and doubled into its 32×32 cell.
- **No outline.** Shapes are separated by color, not by a dark line around them. It's the
  rule Gemini breaks most often.
- **Minimal.** Few pixels and 5 to 8 colors per sprite, in big flat areas: each material a
  base color and one darker shade. A detail is there only if it says what the thing is
  (the beard, the helmet, the weapon). No highlights, rivets, straps, texture or dithering.
- **Read by silhouette.** The outline of the shape alone should tell you what it is. The
  proportions of the kind carry it: dwarves short and nearly as wide as tall, orcs tall and
  hunched, humans upright.
- **Muted and dusty.** Grey-lavender steel, olive, rust, plum shadows. A strong color only on
  a small accent: a scarf, a buckle, a gem, fire, blood.
- **Serious proportions.** Small heads, never chibi. A dwarf is about 22 pixels tall and
  nearly as wide, with short legs and a beard down to the belt; an orc or a human is about
  30 pixels tall with long limbs. Weaker monsters are smaller and hunched, stronger ones broad.
- **Three-quarter view, facing left** (the game mirrors a sprite to face right), in a
  ready stance with the weapon out to one side.
- **Small, stern faces.** Eyes are a dark slit; a face shows a brow, a beard, at most a
  shout. No pupils, eye whites, cheeks or smiles. Helmets and hoods hide many faces.
- **Thin, long weapons**, 1 or 2 art pixels wide, at real size: a sword is taller than the
  head.
- **Flat magenta background** (`#FF00FF`). Our tools turn it transparent. No shadow under
  anything, no ground, no text, no frame.

## The palette

Every sprite uses the same 32 colors, listed with what each is for in
[`art/palette.txt`](../../art/palette.txt): plum-tinted darks for the floor and shadows, grey
lavender steel, warm stone for walls, rust and leather browns, olive for orc skin, and a
few saturated accents (accent red, gold, pale flame) kept for small things. Most come in
ramps of a base color and a darker shade.

The palette is kept in two ways. Gemini sees it, as the strip in the reference image and as
the list in the prompt block, which brings its colors close. Then the cut tools snap every
pixel to the nearest palette color, which makes them exact: the same steel is the same
steel on every sprite, whichever request drew it.

To change a color, change `art/palette.txt`, run `python3 tools/style_reference.py`, update
the list in the prompt block below, and re-cut the sheets from their sources. Every
character should still have one main color of their own, so players can tell them apart at
a glance.

## Things Gemini gets wrong

- It adds a dark outline. Say "no outline" again in the request when it matters.
- It drifts off the grid: pixels of mixed sizes, or soft edges. Ask for "every art pixel the
  same size, aligned to one grid".
- It draws the wrong small symbol: the ace of spades came back with a club. Check the
  details at full size before cutting.
- Fixes come back with smaller pixels: asked to swap the club for a spade, it drew the
  spade with half-size pixels. Say "with the same pixel size as the rest", and check.
- The app sometimes answers a long follow-up with an error. Shorten it and send again.
- It puts things in the wrong order or count in a grid. Number the things in the prompt
  and say "left to right, top to bottom".

## Never use the 32rogues art

The 32rogues license forbids using its art with generative AI. Never attach anything from
the 32rogues pack as a reference: no sheet from `assets/` that isn't committed to this repo,
no screenshot of the game that shows it. Use only our own art (`art/`, `assets/dwarves.png`,
`assets/shop.png`, `assets/item_icons.png`) as a reference. `tools/gen_art.py` refuses any
reference file git doesn't track.

## The prompt block

```text
Art style for "A Journey in the Dark", a dark-fantasy dungeon roguelike. Serious and minimal, not cute or cartoonish. Follow it exactly.

- True low-resolution pixel art. Every art pixel is a crisp square block, all the same size on one grid. No anti-aliasing, no blur, no gradients, no dithering, no texture noise.
- No outline. Never a dark line around a shape; shapes and parts are separated by color only.
- Minimal: very few, big pixels and only 5 to 8 colors per sprite, in big flat areas. Each material is a base color and one darker shade. Draw a detail only if it says what the thing is. No highlights, no rivets, no straps, no texture.
- Readable by silhouette alone: the outline of the shape tells you what it is, through the proportions of its kind.
- Palette: only these 32 colors, the strip in the attached image: #0E0C12, #1A1620, #26212D, #362C3A, #4E4452, #6E6A80, #9C9AB2, #CBCADB, #E8E6EE, #4A3E3A, #6B5A50, #8C7866, #4A2A22, #73402C, #9C5A36, #D49473, #F8B895, #B0482A, #D07A3A, #3E4A2A, #5E7038, #889A52, #5A1A24, #8E2A2E, #C8423A, #A8782A, #E0B84A, #F0E08A, #2E3A58, #4A6488, #7A9CB8, #5A3A6A. Never magenta in a sprite.
- Muted, dusty colors: grey-lavender steel, olive, rust, plum shadows. A strong color only on a small accent (a scarf, a buckle, a gem, fire, blood).
- Characters: on a 32x32 grid, small heads, never chibi. A dwarf is about 22 pixels tall and nearly as wide, short legs, a big beard down to the belt, a helmet. An orc or human is about 30 pixels tall with long limbs. Three-quarter view facing left, in a ready stance with the weapon out to one side.
- Faces: small and stern. Eyes are a short dark slit. No pupils, no eye whites, no smile, no cheeks. Helmets and hoods often hide the face.
- Bodies light: armor, skin and cloth are much lighter than the floor so the figure pops out of the dark. Armor and mail are one flat color with one solid shade, never a checker pattern.
- Weapons and tools: thin (1 or 2 art pixels wide) and long, at real size: a sword is taller than the head. Never oversized or chunky.
- Monsters: their own skin color and the same proportions. Weaker kinds are smaller and hunched, stronger ones broad and fill the cell.
- Objects and item icons: on a 16x16 grid, filling most of it, from a slight three-quarter angle, plain and believable, not toy-like.
- Floor and wall tiles: on a 16x16 grid, filled edge to edge, seen from above, no magenta inside. Floors are near black with a few slightly lighter flat stones in the middle, never at the edges, so floors sit side by side without a seam. Walls are lighter and warmer than any floor.
- Animation frames: the same thing at the same size, on the same bottom line in every frame, changing a little between frames.
- Background: flat pure magenta (#FF00FF). No shadows, no ground, no text, no labels, no borders, no frames.
- Several things in one image: each in its own equal grid cell, centered, with wide even magenta gaps, in the exact order listed.
```
