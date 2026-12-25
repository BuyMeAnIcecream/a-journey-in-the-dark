"""Draw the King's Garden's hedges and paving, pixel by pixel, into assets/garden.png.

The garden (depths 4 to 6) is drawn the way the halls are (docs/art/style-guide.md): 16 art
pixels per square, each shown as a 2x2 block, flat colours, no outline. Its walls are thick,
leafy hedges in autumn gold. The top is nearly flat, so a room stays easy to read, and
the leaves are all in the edges.

    (0..3,0)  the top of a hedge, in four looks: flat old gold, three with a leaf or two
    (0..3,1)  a hedge's front face, where a room lies south of it: the top's leaves hang down
              over the dark inside, in four looks
    (0..7,2)  the ragged edge of a hedge's top, two looks for each side: north, south, west, east
    (0..1,3)  the same for the two ends of a face: west, east. Dark, like the face.
    (2,3)     the shadow a hedge casts on the floor at its foot, see-through
    (0..2,4)  a hollow bush, which a dwarf can cut through: a few dark gaps in the leaves, easy
              to miss. Then
    (3..5,4)  the same from above, where the leaves have only thinned

    (0..7,5..8)
              the paving: eight big slabs of four squares each (top left, top right, bottom
              left, bottom right). Four are plain; the others have a hairline crack, are worn
              pale by feet, have lawn creeping in from a corner, or have a chipped corner

A stone wall ends at its square's border, a hedge doesn't: its leaves stick out over the floor.
So an edge piece straddles the border, half on the hedge and half on the square beside it. It is
drawn half a square off the grid: the north edge of the hedge at (x, y) goes at (x, y - 0.5).

client/hedges.js lays the edges round the hedges.

Run from anywhere:
    python3 tools/draw_garden.py
"""
from pathlib import Path

from draw_halls import Flagstone
from pixel_art import ART, Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "garden.png"

PALETTE = {
    'n': '#2A1430',  # bark dark: gaps and twigs
    '1': '#6E3E1E',  # hedge dark: a face, and the shade under leaves
    '2': '#A8682A',  # hedge
    '3': '#CC8E40',  # hedge lit: leaves
    '4': '#E2B27C',  # hedge edge: the tip of a leaf, a pixel at a time
    # The paving's keys are the halls' own (Flagstone draws the joints and the lit edge with them)
    'd': '#3A1C3C',  # shadow: a chip in a slab
    'h': '#552C48',  # joint
    'f': '#6B4A58',  # paving
    'F': '#7E5A64',  # paving light: a worn slab
    'H': '#9C7678',  # paving high: a slab's lit edge, a pebble
    'M': '#4A4A22',  # lawn dark
    'm': '#6E6A2A',  # lawn: blades that catch the light
}
SHADES = {
    ':': ('#24122A', 150),  # deep shade
    ';': ('#24122A', 80),   # light shade
}

HALF = ART // 2  # where the border runs through an edge piece


# Leaves lying on a hedge's top, lit on one side with their shade under them. All lopsided: a
# neat, even tuft looks like a crown, and the eye finds it again on every square.
LEAF = ["43.",
        ".33",
        "..1"]
LEAF_BACK = [".34",
             "33.",
             "1.."]
PAIR = ["43...",
        ".33.4",
        "..133",
        "...11"]


def top(look):
    """A hedge seen from above. One look in four is bare, so the leaves never line up in rows."""
    hedge = Square('2')
    for leaves, x, y in [[(PAIR, 3, 5)],
                         [(LEAF_BACK, 10, 9), (LEAF, 3, 3)],
                         [(LEAF, 10, 5)],
                         []][look]:
        hedge.stamp(leaves, x, y)
    return hedge


# How far the top's leaves hang down over a face, column by column
HANGS = [
    [4, 5, 6, 4, 3, 3, 4, 6, 8, 7, 4, 3, 2, 3, 5, 4],
    [3, 2, 3, 5, 7, 5, 4, 3, 3, 4, 3, 5, 6, 5, 3, 3],
    [5, 7, 9, 6, 4, 3, 2, 3, 4, 3, 3, 4, 5, 7, 5, 4],
    [3, 4, 3, 3, 2, 4, 5, 4, 3, 3, 6, 11, 8, 5, 4, 3],
]


def face(look):
    """A hedge from the front: the dark inside, the top's leaves hanging over it"""
    hedge = Square('1')
    hangs = HANGS[look]
    for x, length in enumerate(hangs):
        hedge.line(x, 0, 1, length, '2')
        # The lowest leaf of each bunch catches the light
        if length >= 5 and length >= max(hangs[max(0, x - 1):x + 2]):
            hedge.put(x, length - 1, '3')
            hedge.put(x - 1, length - 3, '3')
    # A few leaves deeper in, and the ragged foot where the stems go into the ground
    hedge.dots([[(3, 10), (4, 11), (13, 9)], [(9, 9), (8, 10), (14, 11)],
                [(7, 8), (8, 9), (11, 11)], [(4, 9), (3, 10), (7, 12)]][look], '2')
    hedge.dots([[(1, 15), (2, 15), (6, 15), (6, 14), (11, 15)], [(4, 15), (9, 15), (10, 15), (10, 14)],
                [(0, 15), (5, 15), (5, 14), (12, 15), (13, 15)], [(2, 15), (7, 15), (8, 15), (14, 15)]][look], 'n')
    return hedge


# A top's ragged side, drawn as a north edge: the first four rows stick out over the square
# beside it, the rest lie on the hedge. Broad leaning leaves in bunches, with bare stretches
# between. Straight single spikes would look like the thorns of something that bites.
EDGES = [
    ["......4.........",
     "......33.....4..",
     ".43..2332...332.",
     "2233222232.22332",
     "..13....13...13.",
     "...1.....1......"],
    ["................",
     "..34.......4....",
     ".2332..34..33.2.",
     "22232.2332223322",
     "..31...31..13...",
     "..1.....1......."],
]
OUT = 4  # how many of those rows stick out

# The side away from the light has no lit leaves, and a face's ends are as dark as the face
IN_SHADE = {'2': '2', '3': '2', '4': '1', '1': '1'}
ON_FACE = {'2': '1', '3': '1', '4': '2', '1': 'n'}


def edge(side, look, keys=None):
    """A hedge's ragged side, straddling the border: one drawing, turned to face `side`"""
    piece = Square()
    for row, line in enumerate(EDGES[look]):
        for along, key in enumerate(line):
            if key == '.':
                continue
            out = OUT - 1 - row  # how far past the border; below 0 lies on the hedge
            spot = {'north': (along, HALF - 1 - out), 'south': (along, HALF + out),
                    'west': (HALF - 1 - out, along), 'east': (HALF + out, along)}[side]
            piece.put(*spot, keys[key] if keys else key)
    if side == 'south':
        underline(piece)
    return piece


def underline(piece):
    """The shade under the leaves on the side away from the light"""
    for x in range(ART):
        leaves = [y for y in range(HALF, ART - 1) if piece.px[y][x] != '.']
        piece.put(x, max(leaves) + 1 if leaves else HALF, '1')


def shadow():
    """Two steps of shade at a hedge's foot, over whatever floor is there"""
    shade = Square()
    shade.line(0, 0, ART, 2, ':')
    shade.line(0, 2, ART, 2, ';')
    return shade


# A hollow in a hedge's face: a few dark gaps where the leaves are gone, along a bare twig. As
# faint as the cracks in the halls' walls, so finding one is a reward for looking.
HOLLOW_FACES = [
    ["..n...",
     ".n.n..",
     "..n...",
     "...n.n",
     "..n..."],
    ["...n..",
     "n.n...",
     ".n....",
     "..nn..",
     "....n."],
    [".n..n.",
     "..nn..",
     "..n...",
     ".n....",
     "..n..."],
]
# From above the leaves have only thinned: their shade shows, and a dark gap or two
HOLLOW_TOPS = [
    ["..1...",
     ".1n1..",
     "..1.1.",
     "...1n.",
     ".1..1."],
    ["...1..",
     ".1.n1.",
     "1n1...",
     ".1..1.",
     "...1.."],
    [".1....",
     "1n..1.",
     ".1.1n.",
     "..1.1.",
     ".1...."],
]


def hollow_face(look):
    """A hedge with a hollow in it, which a dwarf can cut through"""
    hedge = face(look)
    hedge.stamp(HOLLOW_FACES[look], 5, 8)
    return hedge


def hollow_top(look):
    """The same hollow seen from above"""
    hedge = top(3)
    hedge.stamp(HOLLOW_TOPS[look], 5, 5)
    return hedge


def paving():
    """The floor: the halls' big flagstones in the garden's colours, older and quieter. It has to
    be the calmest thing on screen, so a slab has one thing wrong with it at most and every other
    one has nothing but a pebble. The count matters: with eight, the way the game picks a slab
    (flagstone() in game.js) shows each once in every eight along a row, never two together, and
    the plain ones at the even places fall between the others."""
    def plain(*pebbles):
        slab = Flagstone()
        slab.dots(pebbles, 'H')
        return slab

    cracked = plain((24, 9), (19, 25))
    cracked.dots([(1, 12), (2, 12), (3, 13), (4, 13), (5, 14), (6, 14), (7, 14), (8, 15), (9, 16),
                  (10, 16), (11, 17), (9, 13), (10, 12)], 'h')

    worn = Flagstone('F')
    worn.line(11, 12, 9, 1, 'f')
    worn.line(8, 14, 7, 1, 'f')
    worn.line(18, 21, 6, 1, 'f')

    # Lawn climbs out of the joints in steps, like the halls' moss, with a few lit blades on top
    lawn = plain((22, 10))
    for x, y, w, h in [(1, 24, 3, 8), (4, 26, 3, 6), (7, 28, 4, 4), (11, 30, 4, 2)]:
        lawn.line(x, y, w, h, 'M')
    lawn.dots([(1, 23), (3, 23), (5, 25), (8, 27), (10, 27), (13, 29)], 'M')
    lawn.dots([(1, 24), (3, 25), (5, 26), (8, 28), (10, 29), (13, 30), (2, 28), (6, 30)], 'm')

    chipped = plain((26, 5), (8, 21))
    chipped.line(28, 1, 4, 2, 'd')
    chipped.line(30, 3, 2, 2, 'd')
    chipped.dots([(27, 1), (29, 3)], 'h')
    chipped.dots([(30, 2), (31, 3), (31, 1)], 'M')
    chipped.dots([(31, 2)], 'm')

    slabs = [plain((9, 11), (22, 20), (23, 20)), cracked, plain((26, 14)), worn,
             plain((6, 24), (17, 8)), lawn, plain((12, 17), (13, 17)), chipped]
    return [square for slab in slabs for square in slab.squares()]


def main():
    floor = paving()
    edges = [edge(side, look, IN_SHADE if side == 'south' else None)
             for side in ('north', 'south', 'west', 'east') for look in (0, 1)]
    ends = [edge(side, 1, ON_FACE) for side in ('west', 'east')]
    write_sheet(SHEET, [
        [top(look) for look in range(4)],
        [face(look) for look in range(4)],
        edges,
        ends + [shadow()],
        [hollow_face(look) for look in range(3)] + [hollow_top(look) for look in range(3)],
        floor[:8], floor[8:16], floor[16:24], floor[24:],
    ], PALETTE, SHADES)


if __name__ == '__main__':
    main()
