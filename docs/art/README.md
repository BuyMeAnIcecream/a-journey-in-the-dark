# Making the game's art

The game's own art is drawn by Gemini's image model, nano banana, and cut into sprite sheets
by our tools. This is how we do it. The look itself is in [style-guide.md](style-guide.md);
its prompt block goes in front of every request.

## The short version

1. Write what you want: the things to draw, numbered, and how to lay them out.
2. Generate it, with the style block in front, through the API (`tools/gen_art.py`) or the
   Gemini app.
3. Check it at full size.
4. Cut it into 32×32 sprites with our tools.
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

### Through the API (the default once a key is set up)

```bash
python3 tools/gen_art.py art/potions-source.png prompts.txt --aspect 2:1
```

- The prompt is a file or the text itself. The style block from the style guide goes in
  front of it automatically (`--no-style` to leave it off).
- `--ref assets/dwarves.png` attaches our own art as a reference ("in the style of the
  attached dwarves"). The script refuses any file git doesn't track, so 32rogues art can
  never be sent.
- It saves a PNG, and the full prompt next to it as `.prompt.txt`.
- `--aspect` should match the grid (6×3 cells → `2:1`, one row of 4 → `4:1`). `--size 2K`
  is the default; it leaves room for a clean grid.
- `--thinking minimal` makes it faster; the default plans more first.
- `--dry-run` prints the request without sending it.

**Setup:** create an API key at [aistudio.google.com](https://aistudio.google.com) on a
Google Cloud project with billing turned on (the API's free tier has no image output), then
add it to `~/.zshrc`:

```bash
export GEMINI_API_KEY=your-key-here
```

Which Google account and project pays for it is your call. Never commit the key.

**Cost:** the default model, `gemini-nano-banana-2.1`, costs about $0.034 per image at 1K
and $0.05 at 2K (December 2026 prices; half that through the Batch API). Nano Banana Pro
(`--model gemini-3-pro-image`) is about $0.13. Check
[the pricing page](https://aistudio.google.com/docs/pricing) before big batches.

### Through the Gemini app

The app is covered by the Google Workspace plan, with no charge per image, only daily
limits. It works well and was used for everything so far, but it takes clicks: no script,
and it downloads JPEGs.

1. Open the "Dwarf Sprite Sheet" chat at gemini.google.com in Chrome (signed in on the
   work account, Pro plan). Staying in that chat helps: it has seen the dwarves and the
   item icons, so "in the same style" means something to it.
2. Paste the style block from the style guide, then your prompt, as one message.
3. Wait: the 17-icon sheet took about two and a half minutes.
4. Use the download button on the image ("Download full size"). It lands in `~/Downloads`
   as `Gemini_Generated_Image_….jpeg`. Move it to `art/<name>-source.jpeg`, and save your
   prompt next to it as `art/<name>-source.prompt.txt`.

## 3. Check it at full size

Before cutting, look for:

- **an outline** around anything (the rule it breaks most)
- **pixels off the grid:** blocks of mixed sizes, soft or blended edges
- **the right count and order:** compare it with the numbered list
- **small symbols:** the ace of spades came back with a club on it
- **dark sprites** that will vanish on the floor
- **things touching** each other or the edge of their cell

If one thing is wrong, ask for a fix in the same chat ("redraw only icon 13 with a spade")
rather than starting over: the rest stays as it is. Then cut the corrected sheet.

## 4. Cut it into sprites

| Kind | Tool | Output |
|---|---|---|
| Characters in one row | `tools/cut_sprites.py src out --grid COLSxROWS` | one row of 32×32 cells, feet on the bottom edge |
| Icons in a grid | `tools/cut_items.py src out --count N --columns C` | one row of 32×32 cells, each icon doubled and centered |

Both read the art pixels back off the grid instead of shrinking the image, so the pixels
stay exactly as drawn and JPEG noise washes out. `cut_items.py` finds the block size by
itself and prints it: if it says something odd, pass `--block`.

Then look at the result at 4× next to the existing sheets, on the dungeon floor's color.

## 5. Wire it in

- Sheets go in `assets/`. Add each new sheet of our own to `.gitignore`'s allow-list
  (`!/assets/<name>.png`): everything else in `assets/` is the 32rogues pack, which can't
  be committed.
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
