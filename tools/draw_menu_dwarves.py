"""Lay the menu's dwarves into assets/dwarves_menu.png: the player's sprite drawn twice as fine,
32 art pixels a square, for the portraits in the side panels.

The sheet is laid out square for square like assets/dwarves.png (orange, crimson, azure, violet
cloak), so a dwarf's portrait is the same square on this sheet as their sprite on that one
(`menu_sprite_sheet` in game_config.toml). The figure is Gemini's up-res of the 16-pixel
dwarf, the first of the top row of art/menu-32-source.png (prompt in
art/menu-32-source.prompt.txt). Its cloak comes in two oranges; like the game's sprites, each
dwarf's cloak is one flat colour, so both become the cloak's colour. Run from anywhere:
    python3 tools/draw_menu_dwarves.py
"""
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "art" / "menu-32-source.png"
SHEET = ROOT / "assets" / "dwarves_menu.png"
CLOAK = {(0xE8, 0x76, 0x2E), (0xD2, 0x64, 0x2A)}  # orange and torch, Gemini's cloak and its fold
COLOURS = [(0xE8, 0x76, 0x2E), (0xE5, 0x48, 0x3A), (0x4F, 0xA3, 0xFF), (0xB5, 0x7C, 0xFF)]


def dwarf_in(cloak):
    im = Image.open(SOURCE).convert('RGBA').crop((0, 0, 32, 32))
    px = im.load()
    for y in range(32):
        for x in range(32):
            r, g, b, a = px[x, y]
            if a and (r, g, b) in CLOAK:
                px[x, y] = cloak + (255,)
    return im


def main():
    sheet = Image.new('RGBA', (32 * len(COLOURS), 32), (0, 0, 0, 0))
    for i, cloak in enumerate(COLOURS):
        sheet.alpha_composite(dwarf_in(cloak), (32 * i, 0))
    sheet.save(SHEET)


if __name__ == '__main__':
    main()
