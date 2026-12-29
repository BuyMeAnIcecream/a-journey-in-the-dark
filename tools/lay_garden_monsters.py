"""Lay the King's Garden's monsters into assets/garden_monsters.png.

Gemini drew them (art/garden-*-sprite.prompt.txt); cleaned up, at one image pixel per art pixel,
they are the sixteen poses of art/garden-monsters-draft.png, in cells 40 wide and 32 tall. They are
bigger than a square, so each gets a picture several squares wide and two tall on the sheet: the
`width` and `height` of its object in game_config.toml. A monster stands in the middle of its
picture's bottom edge, so that is where its feet go: the tree's trunk trails off to one side.

    row 0  the tree (3 squares wide), the tree about to swing (3), the flower (2), the flower
           about to spit (2), the werewolf (2), the werewolf's attack (2)
    row 2  the hound: standing, bite, leap, growl (2 each), the pack leader, the pack leader's
           howl and attack (2 each)
    row 4  the brass gardener: standing, shears open, charging, jammed (3 each)

In the game each picture is a pose, in the order they're listed on the monster's object: standing,
attacking, and for the hound running off and cornered, for the brass gardener charging and
jammed (client/monster_attacks.js). The gardener's feet are given for every pose, so its body
stays put while its shears move.

Run from anywhere:
    python3 tools/lay_garden_monsters.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
DRAFT = ROOT / 'art' / 'garden-monsters-draft.png'
SHEET = ROOT / 'assets' / 'garden_monsters.png'

ART = 16    # art pixels a square
SCALE = 2   # each shows as a 2x2 block
CELL = (40, 32)
TALL = 2    # squares

# Each row of the sheet: the pose's place in the draft, its picture's width in squares, and how
# many art pixels from its left edge its feet are (None: its middle)
ROWS = [
    [(0, 3, 13), (1, 3, None), (2, 2, None), (3, 2, None), (4, 2, None), (5, 2, None)],
    [(6, 2, None), (7, 2, None), (8, 2, None), (9, 2, None), (14, 2, None), (15, 2, None)],
    [(10, 3, 13), (11, 3, 18), (12, 3, 19), (13, 3, 13)],
]


def main():
    draft = Image.open(DRAFT).convert('RGBA')
    across = max(sum(width for _, width, _ in row) for row in ROWS)
    sheet = Image.new('RGBA', (across * ART, len(ROWS) * TALL * ART))
    for r, row in enumerate(ROWS):
        left = 0
        for pose, width, feet in row:
            cell = draft.crop((pose * CELL[0], 0, (pose + 1) * CELL[0], CELL[1]))
            figure = cell.crop(cell.getbbox())
            x = width * ART // 2 - (figure.width // 2 if feet is None else feet)
            if x < 0 or x + figure.width > width * ART or figure.height > TALL * ART:
                raise SystemExit(f'pose {pose} does not fit its picture')
            sheet.paste(figure, (left * ART + x, (r + 1) * TALL * ART - figure.height))
            left += width
    sheet.resize((sheet.width * SCALE, sheet.height * SCALE), Image.NEAREST).save(SHEET)
    print(f'Wrote {SHEET.relative_to(ROOT)}: {sheet.width * SCALE}x{sheet.height * SCALE}')


if __name__ == '__main__':
    main()
