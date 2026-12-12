"""Draw the alien plants that grow up through the halls' floor, pixel by pixel, into
assets/flora.png.

Odd land plants gone bioluminescent (docs/art/style-guide.md, "Alien plants"): the trees keep a
dark trunk under a glowing crown, the bushes glow nearly all over. No outlines, flat colours,
very few pixels, 16 art pixels a square, each shown as a 2x2 block.

    (0,0) (1,0)  tree ferns, a square across and three tall: a thin shaggy trunk, arching
                 fronds with glowing tips, a curled shoot or two at the top
    (2,1) (3,1)  dragon's-blood trees, a square across and two tall: a stout trunk forking into
                 limbs that hold up a flat umbrella of glowing leaves, light dripping off it
    (0..1,3)     lantern pitchers: glowing jugs hanging off curling tendrils
    (2..3,3)     sundews: a tuft of short tentacles, each tipped with a drop of light
    (4..5,3)     fiddleheads: young shoots, each coiled like a spring of light

A tree's picture stands on the bottom square of its column and rises over the squares behind,
like the monuments. A bush is on nothing: the game draws the floor, then the bush shifted off
the grid, like the fungus.

Every colour is a palette key (tools/pixel_art.py). The glow is drawn in the teal ramp's keys;
PINK swaps them for the pink ramp, so a plant changes glow with one argument. The ferns and
fiddleheads glow teal, the dragon's-blood trees, pitchers and sundews pink, so a room glows in
both (each plant's `light_color` in game_config.toml matches). Run from anywhere:
    python3 tools/draw_flora.py
"""
from pathlib import Path

from pixel_art import ART, Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "flora.png"

# The glow ramp a plant is drawn in: teal as drawn, or swapped key for key
TEAL = {}
PINK = {'g': 'p', 'G': 'P', 'c': 'w', 'n': 'u'}


class Picture:
    """A picture some squares across and down, drawn on with palette keys like a Square"""

    def __init__(self, across, down):
        self.w, self.h = across * ART, down * ART
        self.px = [['.'] * self.w for _ in range(self.h)]

    def put(self, x, y, key):
        if 0 <= x < self.w and 0 <= y < self.h:
            self.px[y][x] = key

    def dots(self, points, key):
        for x, y in points:
            self.put(x, y, key)

    def run(self, x0, y0, x1, y1, key):
        """A line one pixel thick from (x0, y0) to (x1, y1), every pixel touching the last"""
        steps = max(abs(x1 - x0), abs(y1 - y0), 1)
        for i in range(steps + 1):
            self.put(round(x0 + (x1 - x0) * i / steps), round(y0 + (y1 - y0) * i / steps), key)

    def stamp(self, rows, x, y):
        """Draw rows of keys with their top left at (x, y); '.' leaves what's there"""
        for j, row in enumerate(rows):
            for i, key in enumerate(row):
                if key != '.':
                    self.put(x + i, y + j, key)

    def recolour(self, swap):
        self.px = [[swap.get(key, key) for key in row] for row in self.px]
        return self

    def squares(self):
        """Its squares, row by row"""
        out = []
        for top in range(0, self.h, ART):
            row = []
            for left in range(0, self.w, ART):
                square = Square()
                square.px = [r[left:left + ART] for r in self.px[top:top + ART]]
                row.append(square)
            out.append(row)
        return out


def ground_shadow(p, y, x0, x1):
    """A soft shade on the floor where the plant meets it"""
    for x in range(x0, x1 + 1):
        p.put(x, y, ';')
    for x in range(x0 + 1, x1):
        p.put(x, y - 1, ':' if p.px[y - 1][x] == '.' else p.px[y - 1][x])


def dragon_tree(look, ramp=TEAL):
    """A short stout trunk forking into limbs that hold up a flat umbrella of glowing leaves,
    light dripping off its underside. The wood is stem blue lit from the left, shadow on the
    right."""
    p = Picture(1, 2)
    ground_shadow(p, 30, 3, 12)
    # The trunk, three pixels thick, its foot flaring into roots
    for x, key in ((6, 'B'), (7, 'B'), (8, 'h')):
        p.run(x, 29, x + look, 21, key)
    p.dots([(5, 29), (4, 30)], 'B')
    p.dots([(9, 29), (10, 30)], 'h')
    p.put(7, 25, 'h')  # a knot where an old limb broke off
    # The limbs fork out of the trunk's top and spread up under the crown
    top = 6 + look
    for x, y in [(2, 13), (5, 12)]:
        p.run(top, 21, x, y, 'B')
    for x, y in [(10, 12), (13, 13)]:
        p.run(top + 2, 21, x, y, 'h')
    crowns = [
        [
            "....gGGg.gGg....",
            "..ggGcGGgGGGgg..",
            ".gGGgggggggGGgg.",
            "gGgggGggggGggGgg",
            "gggGggggGggggGgg",
            "nggggGggggggGggn",
            ".nnnnnnnnnnnnnn.",
            "..hhhhhhhhhhhh..",
        ],
        [
            "......gGGg......",
            "..gggGGcGGGgg...",
            ".gGGggggggGGgg..",
            "gGgggGggggGggGg.",
            "ggGggggGggggGggg",
            "ngggGggggggggggn",
            ".nnnnnnnnnnnnnn.",
            "..hhhhhhhhhhhh..",
        ],
    ]
    p.stamp(crowns[look], 0, 5)
    drips = [[(2, 13, 'G'), (2, 14, 'c'), (7, 13, 'g'), (12, 13, 'G'), (12, 14, 'c'), (12, 15, 'g')],
             [(3, 13, 'G'), (3, 14, 'c'), (11, 13, 'G'), (11, 14, 'g'), (14, 12, 'g')]][look]
    for x, y, key in drips:
        p.put(x, y, key)
    return p.recolour(ramp)


def tree_fern(look, ramp=TEAL):
    """A tall thin shaggy trunk under a crown of arching fronds, their tips glowing, with a young
    shoot or two curled up at the top"""
    p = Picture(1, 3)
    ground_shadow(p, 46, 5, 10)
    # The trunk: dark, a little crooked, rough with the stubs of old fronds
    lean = (1, -1)[look]
    p.run(7, 45, 7 + lean, 18, 'h')
    p.run(8, 45, 8 + lean, 18, 'd')
    p.dots([(6, 41), (6, 34), (9 + lean, 30), (6 + lean, 25), (9 + lean, 21)], 'h')
    p.dots([(6, 45), (9, 45)], 'd')
    # Fronds: (end x, end y, how high they arch) from the crown's middle. Each arches up then
    # droops, two pixels of glow over a line of moss, brightest at its arch and its tip.
    fronds = [
        [(1, 22, 4), (14, 21, 4), (3, 14, 2), (12, 14, 2)],
        [(0, 20, 4), (15, 23, 3), (4, 13, 2), (11, 15, 1)],
    ][look]
    cx, cy = 7 + lean, 18
    for ex, ey, rise in fronds:
        mx, my = (cx + ex) // 2, min(cy, ey) - rise
        for dy, key in ((2, 'm'), (1, 'g'), (0, 'g')):
            p.run(cx, cy + dy, mx, my + dy, key)
            p.run(mx, my + dy, ex, ey + dy, key)
        # Leaflets hang off the outer half, every other pixel, so the frond reads as feathery
        steps = max(abs(ex - mx), abs(ey - my), 1)
        for i in range(1, steps, 2):
            x, y = round(mx + (ex - mx) * i / steps), round(my + (ey - my) * i / steps)
            if p.px[y + 3][x] == '.':
                p.put(x, y + 3, 'n')
        p.dots([(mx, my), (mx + (1 if ex > cx else -1), my)], 'G')
        p.put(ex, ey + 1, 'G')
        p.put(ex, ey + 2, 'c')
    p.stamp([".gGGg.", "gGnnGg", "gnnnng", ".mmmm."], cx - 2, cy - 1)
    # The young shoots, curled tight, glowing brightest
    for x, y in [(6, 11), (10, 12)][:look + 1]:
        p.run(x, y + 2, cx, cy, 'm')
        p.stamp([".gG", "G.c", "gG."], x - 1, y - 1)
    p.put(cx, cy, 'G')
    return p.recolour(ramp)


def pitchers(look, ramp=TEAL):
    """Glowing jugs hanging off curling tendrils, a tuft of leaves at their root"""
    p = Picture(1, 1)
    jug = [
        "nn..",
        "gGg.",
        "gcGg",
        "gGGg",
        ".gg.",
    ]
    if look == 0:
        p.run(7, 12, 4, 6, 'm')
        p.run(4, 6, 2, 5, 'm')
        p.run(8, 12, 11, 4, 'm')
        p.run(11, 4, 13, 4, 'n')
        p.stamp(jug, 1, 6)
        p.stamp(jug, 11, 5)
        p.stamp(["gG", "cg", "g."], 7, 7)
    else:
        p.run(8, 12, 5, 4, 'm')
        p.run(5, 4, 3, 3, 'n')
        p.run(8, 12, 12, 8, 'm')
        p.stamp(jug, 2, 4)
        p.stamp(jug, 11, 8)
    p.stamp(["MnnM", "MMMM"], 6, 12)
    return p.recolour(ramp)


def sundew(look, ramp=TEAL):
    """A tuft of short tentacles fanning out from the floor, each tipped with a drop of light"""
    p = Picture(1, 1)
    tips = [
        [(3, 7), (5, 4), (8, 3), (11, 4), (13, 7), (4, 10), (12, 10)],
        [(4, 6), (7, 4), (10, 5), (12, 8), (3, 10)],
    ][look]
    for x, y in tips:
        p.run(8, 12, x, y + 1, 'n')
    for x, y in tips:
        p.put(x, y, 'G')
        p.put(x, y - 1, 'c' if (x + y) % 2 else 'g')
    p.stamp([".MmM.", "MMMMM"], 6, 12)
    return p.recolour(ramp)


def fiddleheads(look, ramp=TEAL):
    """Young fern shoots, each coiled like a spring of light on a moss stem"""
    p = Picture(1, 1)
    coil = [".gG", "G.c", "gG."]
    shoots = [[(4, 5, 12), (8, 3, 12), (11, 6, 12)], [(5, 4, 12), (10, 5, 12)]][look]
    for x, y, foot in shoots:
        p.run(x + 1, y + 3, x + 1 + (1 if x > 7 else -1 if x < 7 else 0), foot, 'm')
        p.stamp(coil, x, y)
    p.stamp([".MnnM.", "MMMMMM"], 5, 12)
    return p.recolour(ramp)


def main():
    # Two glows in one forest: the ferns and fiddleheads teal like the fungus, the rest pink
    trees = [tree_fern(0), tree_fern(1), dragon_tree(0, PINK), dragon_tree(1, PINK)]
    bushes = [pitchers(0, PINK), pitchers(1, PINK), sundew(0, PINK), sundew(1, PINK), fiddleheads(0), fiddleheads(1)]
    grid = [[Square() for _ in range(6)] for _ in range(4)]
    for col, tree in enumerate(trees):
        squares = tree.squares()
        for row, square in enumerate(squares, start=3 - len(squares)):
            grid[row][col] = square[0]
    for col, bush in enumerate(bushes):
        grid[3][col] = bush.squares()[0][0]
    write_sheet(SHEET, grid)


if __name__ == '__main__':
    main()
