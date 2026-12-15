"""Draw the alien plants that grow up through the halls' floor, pixel by pixel, into
assets/flora.png.

Odd land plants gone bioluminescent (docs/art/style-guide.md, "Alien plants"): the trees keep a
dark trunk under a glowing crown, the bushes glow nearly all over. No outlines, flat colours,
very few pixels, 16 art pixels a square, each shown as a 2x2 block.

    (0,0) (1,0)  tree ferns, a square across and three tall: a fountain of arching fronds that
                 spill down to the middle, on a short shaggy trunk
    (2,1) (3,1)  dragon's-blood trees, a square across and two tall: a crooked trunk forking
                 into bare limbs, each ending in a spiky glowing rosette
    (0..1,3)     lantern pitchers: glowing jugs hanging off curling tendrils
    (2..3,3)     sundews: a tuft of short tentacles, each tipped with a drop of light
    (4..5,3)     fiddleheads: young shoots, each coiled like a spring of light
    (6,0) (8,0)  giant lantern trees, two squares across and four tall: dark boughs arching out
                 like an umbrella's ribs, curtains of glowing strands hanging off them
    (10,0) (12,0) giant fiddleheads, two across and four tall: three towering stalks, each
                 tipped with a coil of light

A tree's picture stands on the bottom square of its column and rises over the squares behind,
like the monuments. A bush is on nothing: the game draws the floor, then the bush shifted off
the grid, like the fungus.

Every colour is a palette key (tools/pixel_art.py). The glow is drawn in the teal ramp's keys;
PINK swaps them for the pink ramp, so a plant changes glow with one argument. The ferns and
fiddleheads glow teal, the dragon's-blood and lantern trees, pitchers and sundews pink, so a room glows in
both (each plant's `light_color` in game_config.toml matches). Run from anywhere:
    python3 tools/draw_flora.py
"""
import math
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

    def curve(self, start, bend, end, key, steps=24):
        """A curve one pixel thick from `start` towards `bend` and on to `end`, each (x, y); the
        pixels it lands on, in order"""
        points = []
        for i in range(steps + 1):
            t = i / steps
            x = (1 - t) ** 2 * start[0] + 2 * (1 - t) * t * bend[0] + t ** 2 * end[0]
            y = (1 - t) ** 2 * start[1] + 2 * (1 - t) * t * bend[1] + t ** 2 * end[1]
            point = (round(x), round(y))
            if not points or points[-1] != point:
                points.append(point)
                self.put(*point, key)
        return points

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
    """A crooked trunk forking into a few bare limbs, each ending in its own spiky rosette of
    glowing leaves at a different height, so the top is a ragged cluster, never one smooth cap.
    The wood is dark, stem blue only where the light catches its left side."""
    p = Picture(1, 2)
    ground_shadow(p, 30, 3, 12)
    lean = (0, 1)[look]
    # The trunk, two pixels thick, its foot flaring into roots along the floor's cracks
    p.run(7, 29, 7 + lean, 21, 'B')
    p.run(8, 29, 8 + lean, 21, 'h')
    p.dots([(5, 29), (6, 29), (4, 30)], 'h')
    p.dots([(9, 29), (10, 30), (11, 30)], 'd')
    # Limbs: (tip x, tip y, rosette size), each a crooked line from the fork to its tip
    limbs = [
        [(2, 12, 2), (6, 6, 3), (11, 9, 2), (13, 15, 2)],
        [(3, 9, 3), (8, 5, 2), (13, 10, 3), (2, 17, 2)],
    ][look]
    fork = (7 + lean, 21)
    for tx, ty, _ in limbs:
        bend = ((fork[0] + tx) // 2, (fork[1] + ty) // 2 + 2)
        p.curve(fork, bend, (tx, ty), 'h')
    for tx, ty, size in limbs:
        rosette(p, tx, ty, size)
    return p.recolour(ramp)


def rosette(p, x, y, size):
    """A spiky tuft of leaves fanning up and out from (x, y), like a dragon's-blood tree's: glowing
    spikes with bright tips round a bright heart"""
    for dx, dy in ((-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0)):
        for i in range(1, size + 1):
            p.put(x + dx * i, y + dy * i, 'g')
        p.put(x + dx * (size + 1), y + dy * (size + 1) - (1 if dy == 0 else 0), 'G')
    p.dots([(x - 1, y + 1), (x + 1, y + 1)], 'n')
    p.put(x, y, 'c')


def tree_fern(look, ramp=TEAL):
    """A fountain of arching fronds that spill down to the middle of its height, their tips
    glowing, a curled young shoot at the top, on a short shaggy trunk wrapped in moss"""
    p = Picture(1, 3)
    ground_shadow(p, 46, 4, 11)
    lean = (1, -1)[look]
    cx, cy = 7 + (lean > 0), 18
    # The trunk: moss-dark and scaly with the stubs of old fronds, short under the crown
    for y in range(cy + 2, 46):
        p.put(cx - 1, y, 'm' if y % 5 == 0 else 'M')
        p.put(cx, y, 'M')
        p.put(cx + 1, y, 'h')
    p.dots([(cx - 2, 45), (cx + 2, 45), (cx - 3, 46), (cx + 3, 46)], 'M')
    # Fronds: (bend, end) from the crown's heart. They arch up and out, then droop, the long
    # ones spilling down past the heart; each is glow along its top over a line of moss, with
    # leaflets hanging off its outer half and a bright tip.
    fronds = [
        [((2, 4), (0, 13)), ((13, 4), (15, 12)), ((1, 12), (0, 27)), ((14, 13), (15, 28)),
         ((5, 14), (3, 33)), ((10, 15), (12, 34)), ((6, 6), (4, 7)), ((10, 5), (12, 8))],
        [((1, 6), (0, 16)), ((14, 5), (15, 14)), ((2, 13), (1, 30)), ((13, 12), (14, 26)),
         ((6, 15), (5, 34)), ((10, 15), (11, 32)), ((8, 4), (11, 6))],
    ][look]
    for bend, end in fronds:
        p.curve((cx, cy + 1), (bend[0], bend[1] + 1), (end[0], end[1] + 1), 'm')
        line = p.curve((cx, cy), bend, end, 'g')
        for i, (x, y) in enumerate(line[len(line) // 3:]):
            if i % 2 and p.px[y + 2][x] == '.' if y + 2 < p.h else False:
                p.put(x, y + 2, 'n')
        p.put(*line[len(line) // 2], 'G')
        p.put(*end, 'G')
        p.put(end[0], end[1] + 1, 'c')
    # The heart of the crown and a young shoot curled tight over it
    p.stamp([".gGg.", "gGcGg", ".nnn."], cx - 2, cy - 1)
    p.stamp([".gG", "G.c", "gG."], cx - 1, cy - 8)
    p.run(cx, cy - 5, cx, cy - 1, 'm')
    return p.recolour(ramp)


def lantern_tree(look, ramp=PINK):
    """A giant: dark boughs arch out from a swaying trunk like an umbrella's ribs, and from them
    hang curtains of glowing strands, each ending in a bead of light"""
    p = Picture(2, 4)
    ground_shadow(p, 62, 6, 26)
    sway = (1.5, -1.5)[look]
    top = 16
    for y in range(22, 62):
        t = (61 - y) / 39
        x = round(16 + sway * math.sin(t * math.pi * 1.5)) - 2
        p.stamp(["Bhhd"], x, y)
        top = x + 2 if y == 22 else top
    for dx, dy in ((-9, 1), (-5, 0), (6, 0), (10, 1)):
        p.run(16, 58, 16 + dx, 61 + dy, 'B' if dx < 0 else 'd')
    ribs = [((7, 4), (0, 17)), ((25, 4), (31, 17)), ((11, 9), (6, 13)), ((21, 9), (26, 13)),
            ((14, 6), (9, 9)), ((18, 6), (23, 9))]
    hang = {}
    for bend, end in ribs:
        p.curve((top, 23), (bend[0], bend[1] + 1), (end[0], end[1] + 1), 'h')
        line = p.curve((top, 22), bend, end, 'n')
        # Strands hang from every other column, each from the lowest rib above it
        for x, y in line[len(line) // 5:]:
            if x % 2 == look % 2 and y > hang.get(x, -1):
                hang[x] = y
    lengths = [14, 22, 9, 30, 12, 26, 18, 33, 10, 24, 16, 28, 11, 20]
    for i, (x, y) in enumerate(sorted(hang.items())):
        n = lengths[(i * 5 + look * 3) % len(lengths)]
        for k in range(1, n):
            p.put(x, y + k, 'n' if k < 3 else 'g')
        p.put(x, y + n, 'G')
        if i % 2 == 0:
            p.put(x, y + n + 1, 'c')
    return p.recolour(ramp)


def giant_fiddleheads(look, ramp=TEAL):
    """A giant: three fiddleheads taller than a dwarf could ever climb, each stalk tipped with a
    coil of light still waiting to unroll"""
    p = Picture(2, 4)
    ground_shadow(p, 62, 4, 28)
    # (x, top of the stalk, coil radius, which way it curls)
    stalks = [
        [(8, 28, 7, -1), (20, 10, 9, 1), (27, 42, 5, 1)],
        [(5, 44, 5, -1), (13, 12, 9, -1), (24, 26, 7, 1)],
    ][look]
    for x, top, r, turn in stalks:
        stalk = [(x + round(1.5 * math.sin((61 - y) / 9)), y) for y in range(top + r, 62)]
        for sx, sy in stalk:
            p.stamp(["mnM"], sx - 1, sy)
            # Pairs of young leaflets up the stalk, glowing
            if (sy + x) % 7 == 0:
                p.dots([(sx - 2, sy - 1), (sx - 3, sy - 2), (sx + 2, sy - 1), (sx + 3, sy - 2)], 'g')
        # The coil: a thick spiral, brightening towards its heart
        hx, hy = stalk[0]
        cx, cy = hx - turn * r, hy - r // 2
        steps = 200
        for i in range(steps):
            a = i / steps * 2.2 * math.pi
            rr = r * (1 - 0.6 * i / steps)
            for off, key in ((0.0, 'm'), (-1.0, 'g'), (-1.6, 'G' if i > steps / 2 else 'g')):
                q = max(rr + off, 0.5)
                p.put(round(cx + turn * q * math.cos(a)), round(cy - q * math.sin(a)), key)
        p.put(cx, cy, 'c')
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
    giants = [lantern_tree(0), lantern_tree(1), giant_fiddleheads(0), giant_fiddleheads(1)]
    grid = [[Square() for _ in range(14)] for _ in range(4)]
    for col, tree in enumerate(trees):
        squares = tree.squares()
        for row, square in enumerate(squares, start=3 - len(squares)):
            grid[row][col] = square[0]
    for col, bush in enumerate(bushes):
        grid[3][col] = bush.squares()[0][0]
    for i, giant in enumerate(giants):
        for row, squares in enumerate(giant.squares()):
            grid[row][6 + 2 * i:8 + 2 * i] = squares
    write_sheet(SHEET, grid)


if __name__ == '__main__':
    main()
