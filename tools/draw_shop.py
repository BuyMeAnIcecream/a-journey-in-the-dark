"""Draw the shop's vending machine sprite, pixel by pixel, to assets/shop.png (32x32).

Every color comes from the game's palette (art/palette.txt), so the machine sits with the
generated art: a rust-red cabinet shaded in its own darker reds rather than a black line.
Re-run after changing it:
    python3 tools/draw_shop.py
"""
from pathlib import Path

from PIL import Image

OUT = Path(__file__).resolve().parent.parent / "assets" / "shop.png"


def hex_colour(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


OUTLINE = hex_colour("#5A1A24")      # burgundy: the cabinet's darkest red
BODY = hex_colour("#B0482A")         # rust red
BODY_LIGHT = hex_colour("#C8423A")   # accent red
BODY_DARK = hex_colour("#8E2A2E")    # blood red
HEADER = hex_colour("#4A2A22")       # dark leather
GOLD = hex_colour("#E0B84A")
GLASS = hex_colour("#2E3A58")        # navy
GLASS_SHINE = hex_colour("#7A9CB8")  # pale blue
SHELF = hex_colour("#6E6A80")        # dark steel
METAL = hex_colour("#9C9AB2")        # steel
SLOT = hex_colour("#1A1620")
CORK = hex_colour("#9C5A36")
ITEM_COLOURS = [hex_colour(h) for h in ("#D07A3A", "#889A52", "#CBCADB")]  # one per shelf


def rect(img, x0, y0, x1, y1, colour):
    """Fill the box from (x0, y0) to (x1, y1), both corners included."""
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            img.putpixel((x, y), colour + (255,))


def outline(img, x0, y0, x1, y1, fill):
    rect(img, x0, y0, x1, y1, OUTLINE)
    rect(img, x0 + 1, y0 + 1, x1 - 1, y1 - 1, fill)


def draw():
    img = Image.new("RGBA", (32, 32), (0, 0, 0, 0))

    # Cabinet, lit from the left
    outline(img, 6, 1, 25, 29, BODY)
    rect(img, 7, 2, 7, 28, BODY_LIGHT)
    rect(img, 24, 2, 24, 28, BODY_DARK)

    # Sign across the top: a row of gold lights
    rect(img, 7, 2, 24, 5, HEADER)
    for x in range(9, 23, 2):
        img.putpixel((x, 3), GOLD + (255,))
        img.putpixel((x + 1, 4), GOLD + (255,))

    # Window with three shelves, three bottles on each
    outline(img, 8, 7, 18, 21, GLASS)
    for shelf, colour in zip((11, 15, 19), ITEM_COLOURS):
        rect(img, 9, shelf, 17, shelf, SHELF)
        for x in (10, 13, 16):  # each bottle is 2 wide, with a gap between
            img.putpixel((x, shelf - 3), CORK + (255,))
            rect(img, x, shelf - 2, x + 1, shelf - 1, colour)
    for x, y in ((9, 8), (10, 8), (9, 9)):
        img.putpixel((x, y), GLASS_SHINE + (255,))

    # Coin slot and buttons
    outline(img, 20, 7, 23, 21, METAL)
    rect(img, 21, 9, 22, 9, GOLD)
    for y, colour in ((12, GOLD), (14, BODY_LIGHT), (16, GOLD), (18, BODY_LIGHT)):
        rect(img, 21, y, 22, y, colour)

    # Where the bought item drops out
    outline(img, 8, 23, 18, 27, SLOT)
    rect(img, 9, 23, 17, 23, METAL)

    # Feet
    rect(img, 7, 30, 9, 31, OUTLINE)
    rect(img, 22, 30, 24, 31, OUTLINE)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    img.save(OUT)
    print(f"wrote {OUT}")


if __name__ == "__main__":
    draw()
