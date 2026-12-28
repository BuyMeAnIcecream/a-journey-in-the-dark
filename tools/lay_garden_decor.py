"""Lay what stands and lies in the King's Garden into assets/garden_decor.png, moving parts and all.

Gemini drew the designs (art/garden-decor-*-concept.png, prompts beside them). The ones we picked,
cut out of the floor and put in the garden's own colours at one image pixel per art pixel, are
art/garden-decor-draft.png. This script trims each to a whole number of squares and, for the ones
that float, spin or drift, draws every frame of the loop. The frames of a loop follow each other
on the sheet; `frame_ms` on the object says how long each shows.

It prints each picture's size and squares, for `picture_width`, `height` and `sprites` in
game_config.toml.

Run from anywhere:
    python3 tools/lay_garden_decor.py
"""
import math
import random
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
DRAFT = ROOT / 'art' / 'garden-decor-draft.png'
SHEET = ROOT / 'assets' / 'garden_decor.png'

ART = 16     # art pixels a square
SCALE = 2    # each shows as a 2x2 block
ACROSS = 64  # squares across the sheet
CELL = (72, 102)
CELLS = ['1A', '1D', 'fork', '2B', '3A', '4A', '4B', '4C', '4D',
         '5B', '5D', '6A', '7A', '7B', '8C', '9A', '9B', '9C',
         '10A', '12C', '13A', '13C', '14A', '14B', '15C']

HEDGE_DARK, HEDGE, LIT, EDGE = '#6E3E1E', '#A8682A', '#CC8E40', '#E2B27C'
RUSSET, STONE_DARK, STONE, STONE_LIGHT = '#A8402A', '#86727E', '#B4A0A4', '#DCCBC4'
BARK_DARK, BARK = '#2A1430', '#4A2238'
VOID, SHADOW, JOINT = '#24122A', '#3A1C3C', '#552C48'
PAVING_LIGHT, PAVING_HIGH = '#7E5A64', '#9C7678'
SHADE = (0x24, 0x12, 0x2A, 150)        # the shadow under something, see-through
SHADE_SOFT = (0x24, 0x12, 0x2A, 80)
TIPPED_UP, TIPPED_AWAY = (0xB4, 0xA0, 0xA4, 56), (0x24, 0x12, 0x2A, 48)  # a slab's face, over its own colour
CLEAR = (0, 0, 0, 0)

FLOAT_FRAMES = 8   # a slow bob up and down
SPIN_FRAMES = 16   # a turn, or the part of one after which it looks the same again


def rgba(colour):
    return colour if isinstance(colour, tuple) else tuple(int(colour[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


GOLDS = {rgba(c) for c in (HEDGE_DARK, HEDGE, LIT, EDGE, RUSSET)}
STONES = {rgba(c) for c in (STONE_DARK, STONE, STONE_LIGHT)}


# Pictures are {(x, y): colour}: parts are easy to lift out, move and put back that way

def design(name):
    at = CELLS.index(name)
    left, top = at % 9 * CELL[0], at // 9 * CELL[1]
    cell = Image.open(DRAFT).convert('RGBA').crop((left, top, left + CELL[0], top + CELL[1]))
    px = cell.load()
    return {(x, y): px[x, y] for y in range(CELL[1]) for x in range(CELL[0]) if px[x, y][3]}


def part(picture, wanted):
    return {p: c for p, c in picture.items() if wanted(p[0], p[1], c)}


def moved(picture, dx, dy):
    return {(x + dx, y + dy): c for (x, y), c in picture.items()}


def stack(*pictures):
    """Laid over each other, the last on top"""
    out = {}
    for picture in pictures:
        out.update(picture)
    return out


def without_rows(picture, rows):
    """Shorter by these rows, everything above them moved down: a trunk's rows, every other one"""
    rows = set(rows)
    return {(x, y + sum(r > y for r in rows)): c for (x, y), c in picture.items() if y not in rows}


def recoloured(picture, swaps):
    swaps = {rgba(a): rgba(b) for a, b in swaps.items()}
    return {p: swaps.get(c, c) for p, c in picture.items()}


def ellipse(cx, cy, rx, ry, colour):
    return {(x, y): rgba(colour) for y in range(int(cy - ry), int(cy + ry) + 2) for x in range(int(cx - rx), int(cx + rx) + 2)
            if ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1}


def bob(frame, reach, start=0.0):
    """How far down something floating is on this frame, in whole art pixels"""
    return round(reach * math.sin(2 * math.pi * (frame / FLOAT_FRAMES + start)))


def clumps(picture):
    """The picture's separate pieces, touching corners counting as one"""
    left, out = dict(picture), []
    while left:
        queue, piece = [next(iter(left))], {}
        while queue:
            p = queue.pop()
            if p in left:
                piece[p] = left.pop(p)
                queue += [(p[0] + i, p[1] + j) for i in (-1, 0, 1) for j in (-1, 0, 1)]
        out.append(piece)
    return out


def middle(piece):
    xs, ys = [x for x, _ in piece], [y for _, y in piece]
    return (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2


# What lies on the floor

def brass_ring():
    """A thin ring hanging a little off the floor, its shadow inside it"""
    ring = {}
    for y in range(32):
        for x in range(48):
            d = math.hypot((x - 23.5) / 22.5, (y - 14.5) / 12.5)
            if 0.93 <= d <= 1.02:
                ring[x, y] = rgba(EDGE if y > 24 and 14 < x < 24 else LIT)
    under = {(x, y + 1): rgba(HEDGE) for x, y in ring if (x, y + 1) not in ring}
    shadow = {(x, y + 3): SHADE for x, y in ring if y + 3 < 32}
    return stack(shadow, under, ring)


def layer_shade():
    """The soft shadow of leaves hanging in a flat ring; the client hangs the leaves"""
    hole = ellipse(31.5, 25.5, 11, 6, SHADE_SOFT)
    return {p: c for p, c in ellipse(31.5, 25.5, 26, 15, SHADE_SOFT).items() if p not in hole}


def tuning_fork():
    fork = part(design('fork'), lambda x, y, c: not (x in (3, 4) and y < 9))
    return stack(ellipse(23.5, 29, 4.5, 1.5, SHADE), moved(fork, 20, 11))


def circuit_roots():
    """Roots along the joints round one slab, which starts at (16, 16) in the picture"""
    roots = {(x - (x > 9) - (x > 7), y): c for (x, y), c in design('7A').items() if x not in (7, 9)}
    roots = moved(roots, 16 - 19, 16 - 19)
    return part(roots, lambda x, y, c: 0 <= x < 64 and 0 <= y < 64)  # the ends that run on


def inside(polygon, x, y):
    crossings = 0
    for (x0, y0), (x1, y1) in zip(polygon, polygon[1:] + polygon[:1]):
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            crossings += 1
    return crossings % 2 == 1


def filled(polygon):
    xs, ys = [x for x, _ in polygon], [y for _, y in polygon]
    return {(x, y) for y in range(int(min(ys)) - 1, int(max(ys)) + 2) for x in range(int(min(xs)) - 1, int(max(xs)) + 2)
            if inside(polygon, x + 0.01, y + 0.01)}


def broken_paving(seed):
    """Slabs a tree has come up through: a dark hole, cracks running out from it, and the roots
    under the slabs, seen only down the hole and in the cracks' open mouths. The pieces are the floor itself, showing through, so its joints
    run on across them; only their ends at the hole are lifted. Three squares by three, the
    trunk's own square in the middle; its foot is on that square's bottom edge."""
    dice = random.Random(seed)
    cx, cy, flat = 24, 29, 0.62
    spot = lambda turn, out: (cx + out * math.cos(turn), cy + out * flat * math.sin(turn))
    count = 7
    turns = [2 * math.pi * (i + dice.uniform(-0.25, 0.25)) / count for i in range(count)]
    # Each crack has a kink in it. The pieces either side share it, so they'd fit back together.
    cracks = [[spot(t, dice.uniform(7.5, 9.5)), spot(t + dice.uniform(-0.2, 0.2), dice.uniform(13.5, 16)),
               spot(t + dice.uniform(-0.12, 0.12), dice.uniform(17.5, 21))] for t in turns]
    picture = {}

    # Where a piece tore off the rest of its slab, level with it: a crack and nothing more
    torn = dice.sample(range(count), 2)
    for i in torn:
        (x0, y0), (x1, y1) = cracks[i][2], cracks[(i + 1) % count][1]
        bend = (x0 + x1) / 2 + dice.uniform(-2, 2), (y0 + y1) / 2 + dice.uniform(-1.5, 1.5)
        picture.update({(round(x), round(y)): rgba(JOINT) for x, y in line([(x0, y0), bend, (x1, y1)])})

    # The ends at the hole, tipped up: those in front towards us and the light, those behind away
    for i in range(count):
        (a, b), (d, c) = cracks[i][:2], cracks[(i + 1) % count][:2]
        towards_us = (a[1] + d[1]) / 2 > cy
        picture.update({p: TIPPED_UP if towards_us else TIPPED_AWAY for p in filled([a, b, c, d])})

    # The hole, and the broken ends round it: those behind show how thick the slab is, those in
    # front are lifted and catch the light along the break
    mouth = []
    for i in range(count):
        after = cracks[(i + 1) % count][0]
        a, b = cracks[i][0], after
        mouth += [a, ((a[0] + b[0]) / 2 + dice.uniform(-1.5, 1.5), (a[1] + b[1]) / 2 + dice.uniform(-1, 1))]
    hole = filled(mouth)
    picture.update({p: rgba(VOID) for p in hole})
    for x, y in hole:
        if (x, y - 1) not in hole:
            for down, colour in ((-1, PAVING_HIGH), (0, JOINT), (1, JOINT), (2, SHADOW)):
                picture[x, y + down] = rgba(colour)
        if (x, y + 1) not in hole:
            picture[x, y] = rgba(PAVING_HIGH)
            picture[x, y + 1] = rgba(PAVING_LIGHT)

    # The cracks: open and dark at the hole, a hairline like any joint further out
    gaps = set(hole)
    for crack in cracks:
        path = line(crack)
        for k, (x, y) in enumerate(path):
            x, y, wide = round(x), round(y), 1 - k / len(path)
            picture[x, y] = rgba(JOINT if wide < 0.75 else SHADOW)
            if wide > 0.9:
                picture[x, y + 1] = rgba(VOID)
                gaps |= {(x, y), (x, y + 1)}

    # The roots are under the slabs. They show only where the floor is open: down the hole, and
    # in the mouth of a crack, where each one dives under the paving it has lifted.
    for i in dice.sample(range(count), 5):
        path = line([spot(turns[i], 4), spot(turns[i] + dice.uniform(-0.3, 0.3), 8)] + cracks[i][:2])
        for x, y in path:
            x, y = round(x), round(y)
            if (x, y) in gaps and (x, y - 1) in gaps:   # a pixel down, in the dark under the edge
                picture[x, y] = rgba(BARK if (x, y) in hole else BARK_DARK)
    return part(picture, lambda x, y, c: 0 <= x < 48 and 0 <= y < 48)


def line(points):
    """Every half pixel along the points"""
    out = []
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        steps = max(1, int(2 * math.hypot(x1 - x0, y1 - y0)))
        out += [(x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps) for i in range(steps + 1)]
    return out


def leaves():
    """Single leaves for the client to hang in the air, each in the middle of its square"""
    singles = [(design('1A'), box) for box in ((8, 4, 15, 8), (22, 2, 31, 6), (16, 9, 23, 12), (29, 9, 35, 16))]
    singles += [(design('1D'), box) for box in ((8, 9, 13, 15), (48, 14, 52, 20), (30, 29, 36, 32), (51, 32, 56, 37))]
    out = []
    for picture, (x0, y0, x1, y1) in singles:
        leaf = part(picture, lambda x, y, c: x0 <= x < x1 and y0 <= y < y1 and c in GOLDS)
        cx, cy = middle(leaf)
        out.append(moved(leaf, round(7.5 - cx), round(7.5 - cy)))
    return out


# What stands and moves

def caged_light(frame):
    pod = design('5B')
    light = part(pod, lambda x, y, c: c == rgba(EDGE) and 11 < x < 18 and 11 < y < 19)
    cage = {p: c for p, c in pod.items() if p not in light}
    drift = round(math.sin(4 * math.pi * frame / FLOAT_FRAMES)), bob(frame, 4)
    return stack(ellipse(14.5, 30, 5, 1.5, SHADE), cage, moved(light, *drift))


def seed_ring(frame):
    """Seeds on their way round a tilted ring, big and small in turn"""
    plant = design('5D')
    seeds = [s for s in clumps(plant) if len(s) < 20]
    ring = {p: c for p, c in plant.items() if not any(p in s for s in seeds)}
    big, small = max(seeds, key=len), min(seeds, key=len)
    back, front = {}, {}
    for i in range(8):
        turn = 2 * math.pi * (i + 2 * frame / SPIN_FRAMES) / 8
        x, y = 17.5 * math.cos(turn), 7.5 * math.sin(turn)
        seed = big if i % 2 else small
        cx, cy = middle(seed)
        here = moved(seed, round(19 + x - cx), round(14 + y - 0.3 * x - cy))
        (front if y > 0 else back).update(here)
    return stack(ellipse(19, 31, 4, 1.2, SHADE), back, ring, front)


def hovering_slabs(frame):
    slabs = design('9A')
    stone = {p: c for p, c in slabs.items() if c in STONES}
    top, mid, low = (part(stone, lambda x, y, c: a <= y < b) for a, b in ((0, 21), (21, 37), (37, 60)))
    shadow = {p: SHADE for p, c in slabs.items() if c not in STONES and p[1] > 50}
    return stack(shadow, moved(low, 0, bob(frame, 1, .5) - 1), moved(mid, 0, bob(frame, 2, .25) - 1), moved(top, 0, bob(frame, 2)))


def drifted_column(frame):
    column = design('9B')
    dark = rgba(BARK_DARK)
    gold_mid = part(column, lambda x, y, c: c in GOLDS and y < 40)
    gold_low = part(column, lambda x, y, c: c in GOLDS and y >= 40)
    stone = {p: c for p, c in column.items() if c in STONES}
    top = part(stone, lambda x, y, c: y < 29)
    mid = part(stone, lambda x, y, c: 29 <= y < 50)
    base = part(stone, lambda x, y, c: y >= 50)
    shadow = {p: SHADE for p, c in column.items() if c == dark and p[1] > 60}
    lift = bob(frame, 1, .3)
    return stack(shadow, base, gold_low, moved(stack(mid, gold_mid), 0, lift), moved(top, 0, bob(frame, 2) - 1))


def orbiting_stones(frame):
    """Two crossed rings of stones round something dark, big and small in turn"""
    design_ = design('9C')
    stones = sorted((s for s in clumps(part(design_, lambda x, y, c: c in STONES)) if len(s) > 8), key=len)
    big, small = stones[-3], stones[len(stones) // 2 - 2]
    dark = {p: c for p, c in ellipse(20, 21, 7.5, 7.5, BARK_DARK).items()}
    shine = {p: rgba(BARK) for p in ellipse(17.5, 18, 2, 2, BARK) if p in dark}
    shadow = {p: SHADE for p in ellipse(20, 53, 10, 4.5, SHADE)}
    back, front = {}, {}
    lift = bob(frame / 2, 1)
    for tilt in (1, -1):
        lean = math.radians(40) * tilt
        spot = lambda turn: (19 * math.cos(turn), 7.5 * math.sin(turn))
        place = lambda x, y: (20 + x * math.cos(lean) - y * math.sin(lean), 21 + x * math.sin(lean) + y * math.cos(lean))
        for step in range(0, 120, 2):
            turn = 2 * math.pi * step / 120
            x, y = place(*spot(turn))
            (front if math.sin(turn) > 0 else back).setdefault((round(x), round(y)), rgba(HEDGE if step % 4 else LIT))
        for i in range(6):
            turn = 2 * math.pi * (i + 2 * frame / SPIN_FRAMES) / 6 * tilt
            x, y = place(*spot(turn))
            stone = big if i % 2 else small
            cx, cy = middle(stone)
            (front if math.sin(turn) > 0 else back).update(moved(stone, round(x - cx), round(y - cy)))
    return stack(shadow, moved(stack(back, dark, shine, front), 0, lift))


def ring_stone(frame):
    stone = design('10A')
    sun = part(stone, lambda x, y, c: c in GOLDS)
    rest = {p: c for p, c in stone.items() if c in STONES}
    shadow = {(x + 1, y + 2): SHADE for x, y in rest if (x + 1, y + 2) not in rest and y > 30}
    return stack(shadow, rest, moved(sun, 0, bob(frame, 2)))


# The leaves on the turning band: how far out each sits (1 is the band's middle), whether it points
# away from the trunk (1) or towards it (-1), and its two halves' colours
LEAVES_ON_THE_BAND = [
    (1.08, 1, (LIT, EDGE)), (0.90, -1, (RUSSET, LIT)), (1.10, 1, (RUSSET, LIT)), (1.00, 1, (HEDGE, EDGE)),
    (1.10, 1, (HEDGE, LIT)), (0.92, -1, (LIT, EDGE)), (1.06, 1, (LIT, EDGE)), (0.98, -1, (RUSSET, HEDGE)),
]


def single_leaf(x, y, way, length, shade, light):
    """A pointed leaf from its stem at (x, y), one half darker than the other"""
    leaf = {}
    for b in range(int(y) - length - 1, int(y) + length + 2):
        for a in range(int(x) - length - 1, int(x) + length + 2):
            along = (a - x) * math.cos(way) + (b - y) * math.sin(way)
            aside = (b - y) * math.cos(way) - (a - x) * math.sin(way)
            if 0 <= along <= length and abs(aside) <= 0.5 + 1.3 * math.sin(math.pi * min(1, along / length)):
                leaf[a, b] = rgba(shade if aside > 0.3 else light)
    return leaf


def planet_tree(frame):
    """A band of leaves turning round a bare trunk, behind it and in front of it, with single
    leaves sticking out of it all round"""
    tree = design('12C')
    band = {p: c for p, c in tree.items() if c in GOLDS}
    trunk = {p: c for p, c in tree.items() if c not in GOLDS}
    for y in range(44, 58):  # what the band covers of the trunk, from above it to below it
        left = 29 + round((y - 44) * 4 / 13)
        for x in range(left, left + 6):
            trunk.setdefault((x, y), rgba(BARK_DARK if x > left + 3 else BARK))

    cx, cy, lean = 30.5, 44.5, math.radians(-17)
    drawn, turning = (26.5, 7.6), (23, 7)  # drawn in from the picture's edge, so the leaves fit

    def round_the_band(x, y, rx, ry):
        """Where on the band (x, y) is: how far round it, and how far out"""
        dx, dy = x - cx, y - cy
        u, v = dx * math.cos(lean) + dy * math.sin(lean), dy * math.cos(lean) - dx * math.sin(lean)
        return math.atan2(v / ry, u / rx) % (2 * math.pi), math.hypot(u / rx, v / ry)

    # The stretch in front has nothing before it: that is the band's pattern, thrice round
    third = 2 * math.pi / 3
    pattern = {}
    for (x, y), colour in band.items():
        turn, out = round_the_band(x, y, *drawn)
        if math.pi / 6 <= turn < math.pi / 6 + third:
            pattern[int((turn - math.pi / 6) / third * 48), round((out - 1) * 9)] = colour
    near, far = {}, {}
    for y in range(28, 62):
        for x in range(0, 64):
            turn, out = round_the_band(x, y, *turning)
            thick = 1 if math.sin(turn) > 0 else 1.5  # further off, thinner
            across = round((out - 1) * 9 * thick)
            if abs(across) > 4:
                continue
            along = int(((turn - math.pi / 6) / third + frame / SPIN_FRAMES) % 1 * 48)
            nearby = (pattern.get((along + i, across)) for i in (0, 1, -1, 2, -2))
            colour = next(filter(None, nearby), rgba(LIT) if abs(across) < 2 else None)
            if colour:
                (near if math.sin(turn) > 0 else far)[x, y] = colour
    far = recoloured(far, {EDGE: LIT, LIT: HEDGE, HEDGE: RUSSET})

    # Eight leaves to each third: out from the rim, in from it, and curling up off its face
    for i in range(24):
        turn = (math.pi / 6 + third * (i / 8 - frame / SPIN_FRAMES)) % (2 * math.pi)
        out, points, colours = LEAVES_ON_THE_BAND[i % 8]
        x, y = turning[0] * out * math.cos(turn), turning[1] * out * math.sin(turn)
        # Away from the trunk or towards it, and trailing behind as the band turns
        way = math.atan2(math.sin(turn) * 0.6, math.cos(turn)) + (0 if points > 0 else math.pi)
        way += 1.15 * points
        x, y = cx + x * math.cos(lean) - y * math.sin(lean), cy + x * math.sin(lean) + y * math.cos(lean)
        is_near = math.sin(turn) > 0
        picture = near if is_near else far
        leaf = single_leaf(x, y, way + lean, 7 if is_near else 5, *(colours if is_near else (HEDGE, LIT)))
        if is_near:  # the shade it casts on the band sets it off from the rest
            picture.update({(a, b + 1): rgba(HEDGE_DARK) for a, b in leaf if (a, b + 1) in picture})
        picture.update(leaf)
    return without_rows(stack(far, trunk, near), range(62, 88, 2))


def windswept_tree(frame):
    """A bent tree whose leaves stream away downwind like weed in a current: waves run along the
    whole of them, from where they curl round the wood to the tips, growing on the way"""
    tree = design('13A')
    streaming = lambda x, y, c: y < 54 and (c in GOLDS or (x > 22 and not (y > 49 and x < 28)))
    crown = part(tree, streaming)
    wood = {p: c for p, c in tree.items() if p not in crown}
    # The trunk goes on behind the leaves, for when they swing off it
    behind = {}
    for x, y in line([(17, 9), (12, 15), (9, 21), (9, 29), (11, 36), (13, 41), (14, 46)]):
        behind.update({(round(x) + i, round(y)): rgba(BARK if i < 1 else BARK_DARK) for i in (-1, 0, 1)})

    def wave(x, y):
        """Which way the leaves at (x, y) swing just now (-1 to 1), and how far they can"""
        held = 25 if y > 43 and x > 23 else 13  # where this streamer is tied to the wood
        turn = 2 * math.pi * (x / 30 - frame / SPIN_FRAMES) + 0.07 * y  # it runs left to right
        # Even the leaves at the wood swing a pixel, or the thick end of a streamer looks frozen
        return math.sin(turn), 1.2 + 1.7 * min(1, max(0, (x - held) / 30)), math.cos(turn)

    # Light and shade run along the leaves with the waves: up round the curl at the wood, then
    # out to the tips. A thick streamer that only swings hardly shows it, as its middle is one colour.
    lighter = {rgba(HEDGE_DARK): rgba(HEDGE), rgba(HEDGE): rgba(LIT), rgba(LIT): rgba(EDGE)}
    darker = {rgba(EDGE): rgba(LIT), rgba(LIT): rgba(HEDGE), rgba(RUSSET): rgba(HEDGE_DARK)}

    def rippled(x, y, colour):
        along = x - 0.6 * y
        ripple = math.sin(2 * math.pi * (along / 15 - 2 * frame / SPIN_FRAMES))
        if ripple > 0.8:
            return lighter.get(colour, colour)
        return darker.get(colour, colour) if ripple < -0.65 else colour

    flowing = {}
    for y in range(-4, 60):
        for x in range(0, 52):
            swing, reach, pull = wave(x, y)
            leaf = x + round(reach * 0.3 * (1 + pull)), y - round(reach * swing)
            if leaf in crown:
                flowing[x, y] = rippled(*leaf, crown[leaf])
    # A steep wave tears a thin streamer: mend it where its next column is a step or two off
    for (x, y), colour in list(flowing.items()):
        if x > 24 and not any((x + 1, y + i) in flowing for i in (-1, 0, 1)):
            for i in (2, -2):
                if (x + 1, y + i) in flowing:
                    flowing[x + 1, y + i // 2] = colour
    for speck in clumps(flowing):
        if len(speck) < 5:
            flowing = {p: c for p, c in flowing.items() if p not in speck}
    # The top of a wave catches the light
    crest = {(x, y): lighter[c] for (x, y), c in flowing.items()
             if c in lighter and (x, y - 1) not in flowing and wave(x, y)[0] < -0.5 and wave(x, y)[1] > 0.8}
    return without_rows(stack(behind, wood, flowing, crest), range(57, 80, 2))


def parted_tree(frame):
    """A tree whose crown has come off its stump, with a ring in the gap"""
    tree = design('13C')
    crown = part(tree, lambda x, y, c: y < 60)
    ring = part(tree, lambda x, y, c: 60 <= y < 72)
    stump = part(tree, lambda x, y, c: y >= 72)
    cut = {(x, 75): rgba(HEDGE) for x in range(17, 21)}
    whole = stack(stump, cut, moved(ring, 0, bob(frame, 1, .5)), moved(crown, 0, bob(frame, 2) - 1))
    return without_rows(whole, [20, 24, 28, 30, 34, 38, 42, 71, 72] + list(range(76, 96, 2)))


def upside_down_tree(frame):
    tree = design('15C')
    floating = without_rows(part(tree, lambda x, y, c: y < 69), range(20, 32, 2))
    plate = part(tree, lambda x, y, c: 69 <= y < 84 and c in GOLDS)
    plate = recoloured(plate, {HEDGE: HEDGE_DARK, LIT: HEDGE, EDGE: LIT})
    groove = {p: rgba(BARK) for p in ellipse(31, 76, 9.5, 4, BARK)}
    groove = {p: c for p, c in groove.items() if p not in ellipse(31, 76, 8.4, 3, BARK)}
    shadow = ellipse(31, 77.5, 22, 7, SHADE_SOFT)
    return stack(shadow, plate, groove, moved(floating, 0, bob(frame, 2) - 1))


def still(name, rows=()):
    return without_rows(design(name), rows)


def standing(pictures, width, height, feet):
    """Pictures `width` by `height` squares, standing on the bottom edge with their feet, `feet`
    pixels from the design's left, in the middle. All frames share the lowest foot."""
    low = max(y for picture in pictures for _, y in picture)
    return [moved(p, width * ART // 2 - feet, height * ART - 1 - low) for p in pictures], width, height


def into_ground(pictures, feet, above=12):
    """A tree's trunk without the roots spread round its foot: they are under the paving, so the
    trunk goes down into its hole about as wide as it is `above` pixels up. Leaves are left alone."""
    out = []
    for picture in pictures:
        wood = {p for p, c in picture.items() if c not in GOLDS}
        low = max(y for _, y in wood)
        row = lambda y: sorted(x for x, wy in wood if wy == y)
        up = next(a for a in range(above, 0, -1) if all(row(low - b) for b in range(a + 1)))  # a short stump has less
        start = row(low - up)
        nearest = min(start, key=lambda x: abs(x - feet))
        left = right = nearest
        while left - 1 in start: left -= 1
        while right + 1 in start: right += 1
        most, kept = right - left + 3, dict(picture)
        for y in range(low - up + 1, low + 1):
            run = [x for x in row(y) if left - 1 <= x <= right + 1]
            if run:
                middle = (run[0] + run[-1]) // 2
                run = [x for x in run if abs(x - middle) <= most // 2]
                left, right = run[0], run[-1]
            for x in row(y):
                if x not in run:
                    del kept[x, y]
        out.append(kept)
    return out


def lying(picture, width, height, dx=0, dy=0):
    return [moved(picture, dx, dy)], width, height


def loop(draw, frames):
    return [draw(frame) for frame in range(frames)]


def pictures():
    """Every object: its id, its pictures and their size in squares"""
    yield 'hanging_leaf', leaves(), 1, 1
    yield 'leaf_ring', *lying(brass_ring(), 3, 2)
    yield 'leaf_layer', *lying(layer_shade(), 4, 3)
    yield 'leaf_fork', *lying(tuning_fork(), 3, 3)
    yield 'leaf_field', *lying(still('2B', [8, 45]), 4, 3, -2, -4)
    yield 'root_circuit', *lying(circuit_roots(), 4, 4)
    yield 'root_seam', *lying(design('7B'), 4, 4, 3, 2)
    yield 'root_stairs', *lying(design('8C'), 2, 2, 1, 0)
    yield 'combed_grass', *standing([still('3A')], 3, 2, 18)
    ferns = [standing([still(name)], 3, 3, feet)[0][0] for name, feet in (('4A', 20), ('4B', 15), ('4C', 11), ('4D', 20))]
    yield 'coil_fern', ferns, 3, 3
    yield 'caged_light', *standing(loop(caged_light, FLOAT_FRAMES), 2, 2, 15)
    yield 'seed_ring', *standing(loop(seed_ring, SPIN_FRAMES), 3, 3, 19)
    yield 'horn_flower', *standing([still('6A')], 3, 3, 15)
    yield 'hovering_slabs', *standing(loop(hovering_slabs, FLOAT_FRAMES), 3, 5, 20)
    yield 'drifted_column', *standing(loop(drifted_column, FLOAT_FRAMES), 2, 5, 15)
    yield 'orbiting_stones', *standing(loop(orbiting_stones, SPIN_FRAMES), 3, 4, 20)
    yield 'ring_stone', *standing(loop(ring_stone, FLOAT_FRAMES), 3, 3, 19)
    yield 'planet_tree', *standing(into_ground(loop(planet_tree, SPIN_FRAMES), 32), 4, 5, 32)
    yield 'windswept_tree', *standing(into_ground(loop(windswept_tree, SPIN_FRAMES), 19), 4, 5, 19)
    yield 'parted_tree', *standing(into_ground(loop(parted_tree, FLOAT_FRAMES), 18), 3, 5, 18)
    yield 'spiral_tree', *standing(into_ground([still('14A', range(56, 74, 2))], 30), 4, 5, 30)
    yield 'circuit_tree', *standing(into_ground([still('14B', range(58, 78, 2))], 29), 4, 5, 29)
    yield 'upside_down_tree', *standing(loop(upside_down_tree, FLOAT_FRAMES), 4, 5, 31)
    yield 'broken_paving', [broken_paving(seed) for seed in (1, 2, 4, 5)], 3, 3


def main():
    placed, x, y, tall = [], 0, 0, 0
    for name, frames, width, height in pictures():
        spots = []
        for picture in frames:
            if x + width > ACROSS:
                x, y, tall = 0, y + tall, 0
            out = [p for p in picture if not (0 <= p[0] < width * ART and 0 <= p[1] < height * ART)]
            if out:
                raise SystemExit(f'{name} does not fit {width}x{height}: {len(out)} pixels outside, like {out[:4]}')
            placed.append((picture, x, y))
            spots.append((x, y))
            x, tall = x + width, max(tall, height)
        print(f'{name}: {width}x{height}, sprites', ', '.join(f'{sx},{sy}' for sx, sy in spots))
    sheet = Image.new('RGBA', (ACROSS * ART, (y + tall) * ART), CLEAR)
    for picture, sx, sy in placed:
        for (px, py), colour in picture.items():
            sheet.putpixel((sx * ART + px, sy * ART + py), colour)
    sheet.resize((sheet.width * SCALE, sheet.height * SCALE), Image.NEAREST).save(SHEET, optimize=True)
    print(f'Wrote {SHEET.relative_to(ROOT)}: {sheet.width * SCALE}x{sheet.height * SCALE}')


if __name__ == '__main__':
    main()
