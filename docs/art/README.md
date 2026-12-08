# Making the game's art

The game's own art is drawn by Gemini's image model, nano banana, and cut into sprite sheets
by our tools. This is how we do it. The look itself is in [style-guide.md](style-guide.md);
its prompt block goes in front of every request.

## The short version

1. Write what you want: the things to draw, numbered, and how to lay them out.
2. Generate it in the Gemini app in Chrome, with the style block in front.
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

### In the Gemini app (how we do it)

We use the Gemini app in the browser. It comes with the work account's Google Workspace
plan: no charge per image, only daily limits. Claude can do all of this in Chrome through
the Claude in Chrome extension; just ask for the art.

1. Open the "Dwarf Sprite Sheet" chat at gemini.google.com in Chrome (signed in on the
   work account, Pro plan). Staying in that chat helps: it has seen the dwarves and the
   item icons, so "in the same style" means something to it.
2. Paste the style block from the style guide, then your prompt, as one message. To attach
   a reference, use the **+** button, and only ever attach our own art (see Rules).
3. Wait: the 17-icon sheet took about two and a half minutes.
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

- **an outline** around anything (the rule it breaks most)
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
| Characters in one row | `tools/cut_sprites.py src out --grid COLSxROWS` | one row of 32×32 cells, feet on the bottom edge |
| Icons in a grid | `tools/cut_items.py src out --count N --columns C` | one row of 32×32 cells, each icon doubled and centered |

Both read the art pixels back off the grid instead of shrinking the image, so the pixels
stay exactly as drawn and JPEG noise washes out. `cut_items.py` reads one game pixel at a time (half
an art pixel), so detail Gemini draws at half the pixel size, like the spade on the ace,
stays crisp instead of turning into a grey smudge. `cut_items.py` finds the block size by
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
