"""Draw the wall pieces, pixel by pixel, into assets/dungeon.png.

The map is seen from above and a little from the south, so a wall shows two things: its
flat top, and, where a room lies south of it, its front face of stone blocks. The client
picks the piece for each wall square from its neighbours:

    (0,0) (8,1) (9,1)  the top of a wall, in three looks: dark rock with hairline cracks.
                       Every wall square next to a room shows one.
    (0..3,1)           a front face, in four looks (two plain, one cracked, one mossy). The
                       top rows are the wall's top, so a face lines up with the tops beside it.
    (4,1)              a lit rim along the top edge, laid over a wall top whose north is a room
    (5,1) (6,1)        the same along the left and the right edge
    (7,1)              the shadow a face casts on the floor square below it

Solid rock away from every room is drawn as nothing at all (black), so the rooms stand out.
Every color comes from the game's palette (art/palette.txt). Run it after tools/cut_tiles.py,
which writes the floors and stairs into row 0 of the same sheet:
    python3 tools/draw_walls.py
"""
import random
from pathlib import Path

from PIL import Image

SHEET = Path(__file__).resolve().parent.parent / "assets" / "dungeon.png"
SIZE = 32


def hex_colour(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


VOID = hex_colour("#0E0C12")
SEAM = hex_colour("#26212D")         # floor light: the gaps between the slabs on top
TOP = hex_colour("#362C3A")          # plum shadow: the wall's top, and the deepest mortar
TOP_LIGHT = hex_colour("#4E4452")    # plum grey
STONE_DARK = hex_colour("#4A3E3A")
STONE = hex_colour("#6B5A50")
STONE_LIGHT = hex_colour("#8C7866")
MOSS_DARK = hex_colour("#3E4A2A")
MOSS = hex_colour("#5E7038")
MOSS_LIGHT = hex_colour("#889A52")

LIP = 7  # the row where the top meets the face: it catches the light
# The face's two courses of big blocks: their rows, and where the joints between blocks fall.
# Every face look shares these, so faces of different looks meet without a seam.
COURSES = [(range(9, 20), (6, 22)), (range(21, 31), (14, 29))]


def put(img, x, y, colour):
    img.putpixel((x % SIZE, y % SIZE), colour)


def wall_top(rng):
    """Rough dark rock with a few hairline cracks, each lit along its upper side. The cracks
    stop short of the edges, so tops side by side don't line up into a grid."""
    img = Image.new("RGBA", (SIZE, SIZE), TOP)
    for _ in range(3):
        x, y = rng.randrange(4, SIZE - 10), rng.randrange(4, SIZE - 6)
        for _ in range(rng.randrange(3, 7)):
            put(img, x, y, SEAM)
            put(img, x, y - 1, TOP_LIGHT)
            x, y = x + 1, y + rng.choice((0, 0, 1))
    for _ in range(12):
        x, y = rng.randrange(2, SIZE - 2), rng.randrange(2, SIZE - 2)
        if img.getpixel((x, y)) == TOP:
            put(img, x, y, rng.choice((SEAM, TOP_LIGHT)))
    return img


def stone_face(rng, top):
    """The wall's top over its lit lip, then two courses of big blocks, lit from above."""
    img = Image.new("RGBA", (SIZE, SIZE), TOP)
    img.paste(top.crop((0, 8, SIZE, 8 + LIP)), (0, 0))
    for x in range(SIZE):
        put(img, x, LIP, STONE_LIGHT)
        put(img, x, LIP + 1, STONE_DARK)
    for rows, joints in COURSES:
        first, last = rows[0], rows[-1]
        for x in range(SIZE):
            for y in rows:
                put(img, x, y, STONE)
            put(img, x, first, STONE_LIGHT)
            put(img, x, last, STONE_DARK)
        for j in joints:
            for y in rows:
                put(img, j, y, TOP)
                put(img, j - 1, y, STONE_DARK)
            for y in rows[:len(rows) // 2]:
                put(img, j + 1, y, STONE_LIGHT)
            # A chipped corner at the foot of each joint
            put(img, j + 1, last, TOP)
            put(img, j + 2, last, STONE_DARK)
        # A few worn spots, so no two blocks look stamped
        for _ in range(3):
            x, y = rng.randrange(SIZE), rng.choice(rows[2:-2])
            if img.getpixel((x, y)) == img.getpixel(((x + 1) % SIZE, y)) == STONE:
                put(img, x, y, STONE_DARK)
                put(img, x + 1, y, STONE_DARK)
    # The foot of the wall, where it meets the floor, is in shadow
    for x in range(SIZE):
        put(img, x, SIZE - 1, TOP)
    return img


def crack(img):
    """A crack from the lip down through two courses."""
    path = [(12, 9), (12, 10), (11, 11), (11, 12), (12, 13), (12, 14), (11, 15), (10, 16),
            (10, 17), (9, 18), (9, 19), (8, 21), (8, 22), (7, 23)]
    for x, y in path:
        put(img, x, y, TOP)
        if img.getpixel(((x + 1) % SIZE, y)) == STONE:
            put(img, x + 1, y, STONE_LIGHT)


def moss(img, rng):
    """Moss along the foot of the wall and in a few joints, a little hanging from the lip."""
    for x in range(SIZE):
        height = rng.choice((0, 1, 1, 2, 3))
        for dy in range(height):
            put(img, x, SIZE - 2 - dy, MOSS_DARK if dy == 0 else MOSS)
        if height >= 3 and rng.random() < .5:
            put(img, x, SIZE - 2 - height, MOSS_LIGHT)
    for x in (4, 5, 6, 21, 22, 27):
        put(img, x, LIP + 1, MOSS)
    for x, y in ((5, 9), (21, 9), (22, 10)):
        put(img, x, y, MOSS_DARK)
    for x in range(3, 12):
        if rng.random() < .6:
            put(img, x, 20, MOSS)


def rim(side):
    """A lit edge along one side of a wall top that a room lies beyond."""
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    for i in range(SIZE):
        edge, inner = {"north": ((i, 0), (i, 1)), "west": ((0, i), (1, i)),
                       "east": ((SIZE - 1, i), (SIZE - 2, i))}[side]
        img.putpixel(edge, STONE)
        img.putpixel(inner, TOP_LIGHT)
    return img


def shadow():
    """Solid at the foot of the wall, then dithered away over five rows."""
    img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    for y, keep in ((0, lambda x: True), (1, lambda x: True), (2, lambda x: x % 2 == 0),
                    (3, lambda x: x % 2 == 1), (4, lambda x: x % 4 == 0), (5, lambda x: x % 4 == 2)):
        for x in range(SIZE):
            if keep(x):
                img.putpixel((x, y), VOID)
    return img


def draw():
    rng = random.Random(7)
    tops = [wall_top(rng) for _ in range(3)]
    faces = [stone_face(rng, tops[0]) for _ in range(4)]
    crack(faces[2])
    moss(faces[3], rng)

    row0 = Image.open(SHEET).convert("RGBA").crop((0, 0, 10 * SIZE, SIZE))
    sheet = Image.new("RGBA", (10 * SIZE, 2 * SIZE), (0, 0, 0, 0))
    sheet.paste(row0, (0, 0))
    sheet.paste(tops[0], (0, 0))
    pieces = faces + [rim("north"), rim("west"), rim("east"), shadow()] + tops[1:]
    for i, piece in enumerate(pieces):
        sheet.paste(piece, (i * SIZE, SIZE))
    sheet.save(SHEET)
    print(f"{len(tops)} wall tops, {len(faces)} faces, 3 rims and a shadow -> {SHEET}")


if __name__ == "__main__":
    draw()
