# Art style guide

This is the look of the game's own art. The block under "The prompt block" is sent at the
top of every image request: paste it above your own prompt in the Gemini app.
(`tools/gen_art.py`, the API route we don't use, reads it from this file too.) Change the look here, in one place.

The style is the one we landed on in the dwarf sprite chat: the second dwarf lineup
(`assets/dwarves.png`) and the item icons (`assets/item_icons.png`). Look at those two
sheets before you ask for anything new; new art should sit next to them without standing
out.

## The look, in short

- **Low-res pixel art.** Every art pixel is a crisp square block on one grid. A character
  fills most of a 32×32 cell. An item icon is 10 to 16 art pixels across and is doubled
  into its 32×32 cell.
- **No outline.** Shapes are separated by color, not by a dark line around them. This was
  the one thing we changed after the first try, and it's the rule Gemini breaks most often.
- **Flat color.** One base color per material and at most one darker shade. No gradients,
  dithering, texture, noise or soft edges.
- **Bright and saturated.** The dungeon floor is near black and the lighting darkens
  everything further, so dark sprites disappear. No dark grey or black bodies.
- **Chunky and readable.** Big heads on characters, short stocky bodies. Detail only where
  it matters: eyes, beards, weapons, the one feature that names an item.
- **Flat magenta background** (`#FF00FF`). Our tools turn it transparent. No shadow under
  anything, no ground, no text, no frame.

## Colors that work

Taken from `assets/dwarves.png`. They're anchors, not a strict palette:

| Use | Color |
|---|---|
| Steel, light | `#E6EFF0` |
| Steel | `#9AADB9` |
| Leather, wood, dark brown | `#8C4E28` |
| Tan leather | `#B2672C` |
| Skin | `#FEAC84`, shade `#F78F55` |
| Darkest shade (eyes, boots) | `#342933` |
| Sky blue cloth | `#3DADFE` |
| Purple cloth | `#922FDE` |
| Orange-red beard | `#E23E08` |
| Gold | `#FCD137` |
| Ice | `#9ACEE6` |

Every character should have one strong main color of their own, so players can tell them
apart at a glance.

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
Art style for "A Journey in the Dark", a dark-fantasy dungeon roguelike. Follow it exactly.

- True low-resolution pixel art. Every art pixel is a crisp square block, all blocks the same size and aligned to one grid. No anti-aliasing, no soft edges, no blur.
- No outline. Never draw a dark line around a shape; separate shapes and parts by color only.
- Flat color. Each material gets one flat base color and at most one darker shade. No gradients, no dithering, no texture, no noise, no highlights that blend.
- Bright, saturated, light colors that stand out on a near-black dungeon floor. Never dark grey or black bodies; the darkest color is used only for small details like eyes and boots.
- Chunky, simple silhouettes that read instantly at small size. Keep detail only where it matters (eyes, beards, weapons, the one feature that names an object). No rivets, stitching, straps, armor plates or fur texture.
- Characters: designed on a 32x32 grid, about 24 art pixels tall, a big head (about a third of the height), a short stocky body and short legs, standing in a front-facing three-quarter view.
- Objects and item icons: designed on a 16x16 grid, filling most of it, shown from a slight three-quarter angle.
- Background: flat pure magenta (#FF00FF) everywhere else. No shadows, no ground, no text, no labels, no numbers, no borders, no frames.
- When several things are in one image, put each in its own equal cell of a grid, centered, with wide even gaps of magenta between them, in the exact order listed.
```
