# Making the game's art

The game's own art is drawn by Gemini's image model, nano banana, and cut into sprite sheets
by our tools. This is how we do it. The look itself is in [style-guide.md](style-guide.md);
its prompt block goes in front of every request.

## The short version

1. Write what you want: the things to draw, numbered, and how to lay them out.
2. Generate it in the Gemini app in Chrome, with the style block in front.
3. Check it at full size.
4. Cut it into sprites with our tools. The art is drawn at 16 art pixels per tile (see the
   [style guide](style-guide.md)), and each art pixel becomes 2×2 game pixels in the 32×32 cells.
5. Point `game_config.toml` at the new sheet and look at it in the game.
6. Commit the source image, its prompt and the cut sheet.

## 1. Write the prompt

Our prompts follow the same layout:

- **What it's for, in one line:** "Item icons for the same game", "Four monster sprites".
- **Layout:** how many things, in what grid ("17 icons in a grid of 6 columns and 3 rows,
  read left to right, top to bottom; the last cell stays empty"), every cell the same size,
  each thing centered with wide gaps. Our cut tools rely on the grid.
- **The things, numbered, in the order of `game_config.toml`.** One short line each, naming
  the one feature that makes it read at 32 pixels: "a glass of milk, white milk in a clear
  glass", "a dagger with a serrated, saw-toothed blade and a drop of blood".
- **Anything the style block doesn't cover:** for characters, who each one is (weapon,
  beard, main color); for a set that must match existing art, attach that art as a reference.

Put many things on one sheet rather than one request each: they come out in one consistent
style, and it costs one image. The 17 item icons were one request; its prompt is in
[`art/items-source.prompt.txt`](../../art/items-source.prompt.txt).

## 2. Generate it

### In the Gemini app (how we do it)

We use the Gemini app in the browser. It comes with the work account's Google Workspace
plan: no charge per image, only daily limits. Claude can do all of this in Chrome through
the Claude in Chrome extension; just ask for the art.

1. Open the "Roguelike Pixel Art" chat at gemini.google.com in Chrome (signed in on the
   work account, Pro plan). Staying in that chat helps: it has drawn every sheet in the
   current style, so "in the same style" means something to it.
2. Attach `art/style-reference.png` with the **+** button (rebuild it first with
   `python3 tools/style_reference.py` if a sheet changed), then paste your prompt. The
   chat already has the style block; in a new chat, paste it in front. Only ever attach
   our own art (see Rules).
3. Wait: a sheet takes two to five minutes.
4. Use the download button on the image ("Download full size"). It lands in `~/Downloads`
   as `Gemini_Generated_Image_….jpeg`. Move it to `art/<name>-source.jpeg`, and save your
   prompt next to it as `art/<name>-source.prompt.txt`.

### Through the API (not used: it costs money)

`tools/gen_art.py` does the same through the Gemini API in one command, with no clicking:
it puts the style block in front, saves a PNG and the prompt, and refuses any reference
file git doesn't track. We decided against it for now because the API charges per image
(its free tier has no image output): about $0.034 per image at 1K and $0.05 at 2K for
`gemini-nano-banana-2.1`, and about $0.13 for Nano Banana Pro (December 2026 prices, see
[the pricing page](https://aistudio.google.com/docs/pricing)). It hasn't made a live call yet.

To use it anyway: create a key at [aistudio.google.com](https://aistudio.google.com) on a
Google Cloud project with billing turned on, `export GEMINI_API_KEY=...` in `~/.zshrc`
(never commit it), then:

```bash
python3 tools/gen_art.py art/potions-source.png prompt.txt --aspect 2:1
```

`--ref` attaches our own art, `--aspect` should match the grid (6×3 cells → `2:1`),
`--thinking minimal` is faster, and `--dry-run` prints the request without sending it.

## 3. Check it at full size

Before cutting, look for:

- **an outline** around anything, characters included: a dark ring round the outside, lit
  side too (dark shading inside the shape is fine; the rule it breaks most)
- **pixels off the grid:** blocks of mixed sizes, soft or blended edges
- **the right count and order:** compare it with the numbered list
- **small symbols:** the ace of spades first came back with a club on it
- **dark sprites** that will vanish on the floor
- **things touching** each other or the edge of their cell

If one thing is wrong, ask for a fix in the same chat rather than starting over: "Redraw
the item icon sheet above exactly as it is, with one change: ...". Then compare the cut
result with the old sheet icon by icon (the rest should match to within JPEG noise) and
replace the source. Keep fix requests short: a long one errored twice in a row, and the
short version worked first time. Add the follow-up to the source's `.prompt.txt`.

## 4. Cut it into sprites

| Kind | Tool | Output |
|---|---|---|
| Characters or objects in one row | `tools/cut_sprites.py src out --grid COLSxROWS` | one row of 32×32 cells, feet on the bottom edge |
| Icons or animation frames in a grid | `tools/cut_items.py src out --count N --columns C` | one row of 32×32 cells, each icon centered (`--bottom`: standing on the edge) |
| Map tiles in one row, filled edge to edge | `tools/cut_tiles.py src out` | one row of 32×32 tiles that meet without a seam |
| Art in the new look (not generated) | `tools/draw_halls.py` | floor, fungus, walls and wall glow into `halls.png`, drawn pixel by pixel from `tools/pixel_art.py` |
| Art in the new look (not generated) | `tools/draw_flora.py` | the glowing trees and bushes into `flora.png`, drawn pixel by pixel from `tools/pixel_art.py`; `PINK` redraws a plant in the pink glow |
| Art in the new look (not generated) | `tools/draw_garden.py` | the King's Garden's hedges and paving into `garden.png`, drawn pixel by pixel from `tools/pixel_art.py` in the garden's own colours |
| Art in the new look (not generated) | `tools/draw_garden_attacks.py` | the marks under a corrupt tree's trunk and the spiky flower's brambles into `garden_attacks.png`, in the same colours |
| Decor that moves | `tools/lay_garden_decor.py` | the garden's decor, already cleaned up at true size, into `garden_decor.png` with the frames that float and spin, moved a whole art pixel at a time |
| Characters bigger than a square | `tools/lay_garden_monsters.py` | the garden's monsters, already cleaned up at true size, into pictures of two by two or three by two squares in `garden_monsters.png` |
| Art Gemini drew at its true size (one image pixel per art pixel) | `tools/scale_art.py src out` | the picture snapped to the palette and doubled, magenta see-through (the monuments) |

The exact command for every sheet we have is in the README's Sprites table. The floors and
walls are drawn by a script rather than generated because their pieces have to meet exactly: a face's top lines up with
the tops beside it, and every face look shares the same joints so neighbours join.

All three snap every pixel to `art/palette.txt`, and the first two read the art pixels back
off the grid instead of shrinking the image, so the pixels stay exactly as drawn and JPEG
noise washes out. Gemini draws its own pixel size, whatever the prompt says (48 art pixels
a cell is common), so measure it: `--grid` is the whole picture in art pixels (a
4992×832 image of 17.33-pixel blocks is `288x48`). A figure too big for 32 pixels loses the
rows and columns most like their neighbours, never blended. `--same-scale` shrinks every
figure by the same share, so sizes stay relative (a squire next to a warrior); `--fit
INDEX:WxH` sizes one figure by hand (the potion). `--cells N` cuts the picture into N equal columns, for
figures that touch with no empty column between them (the rat's tail under the troll's club). `cut_items.py` keeps one game pixel per
art pixel; for art drawn at half the game's size, which is all new art, `--scale 2` doubles it, reading each
quarter on its own so half-size detail stays crisp. `cut_sprites.py --scale 2` does the same
for a lineup: it fits each figure into 16 art pixels and draws each as a 2×2 block.
`cut_items.py` finds the block size by itself and prints it: if it says something odd (it said
12.61 for the flames' 12), pass `--block`. `cut_tiles.py` has no `--scale` yet; it needs one
before a 16-pixel tile sheet goes through it.

Then look at the result at 4× next to the existing sheets, on the dungeon floor (a quick
mock room of `dungeon.png` tiles shows sizes and contrast best). Never put 32rogues art in
these previews.

## 5. Wire it in

- Sheets go in `assets/`. Add each new sheet of our own to `.gitignore`'s allow-list
  (`!/assets/<name>.png`): other images in `assets/` are left over from the 32rogues pack,
  which can't be committed. Don't reuse its file names (`tiles.png`, `monsters.png`,
  `items.png`, `animated-tiles.png`).
- Once a sheet in the new look is one we're happy with, add it to `SHEETS` in
  `tools/style_reference.py` (the golden set) and rebuild the reference, so the next request
  sees it. The dwarves and orcs are in it.
- Point the objects in `game_config.toml` at it: `sprite_sheet = "<name>.png"`, with `x`
  the cell number and `y = 0`.
- The client loads any sheet the config names. Check it in the game (`cargo run`, then
  open localhost:3000).

## 6. Commit

Commit the source (`art/<name>-source.*`), its `.prompt.txt`, the cut sheet and the
config change together, so anyone can see where a sprite came from and make it again.

## Rules

- **Never send 32rogues art to an image model.** Its license forbids using it with
  generative AI. Only our own art goes in as a reference.
- One source image per sheet, kept in `art/`, never edited by hand: fix it by asking again
  and re-cutting, so the sheet can always be rebuilt.
- Keep the style in [style-guide.md](style-guide.md). If a new kind of art needs a new
  rule, add it to the prompt block there, not to one prompt.
