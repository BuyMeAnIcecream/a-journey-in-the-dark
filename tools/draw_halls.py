"""Draw the halls' floor, the glowing fungus and the walls, pixel by pixel, into assets/halls.png.

This is the art in the new look (docs/art/style-guide.md): 16 art pixels per square,
each shown as a 2x2 block, flat colours, no outline, and very few pixels.

    (0..7,0)  the floor: big navy flagstones, two squares by two, each as its four squares
    (0..3,4)  (top left, top right, bottom left, bottom right). (0..3,0) is cracked with
              pebbles, (4..7,0) lighter and worn by feet, (0..3,4) has moss creeping in. The
              game lays them staggered like bricks and picks a stone per slab, so the floor
              doesn't show the grid.
    (0..3,1)  glowing fungus, four clumps on nothing: the game draws a fungus square's floor,
              then the clump over it, shifted off the grid so it spills into the next square.
              It gives teal light (`light_color` on the fungus in game_config.toml).
    (4..6,1)  fungus sprigs: a lone cap, a pair, a few specks of spore light. The game scatters
              them on the floor around the fungus.
    (0..2,2)  the top of a wall, in three looks: dark slabs seen from above. Every wall
              square next to a room shows one.
    (3,2)     a lit rim along a wall top's north edge, laid over it where a room lies north;
    (4,2)     (5,2) the same along the west and the east edge
    (6,2)     the shadow a wall's face casts on the floor at its foot, see-through
    (0..3,3)  a wall's front face, where a room lies south of it: a strip of wall top, a lit
              lip, then big sandstone blocks. Two plain, one cracked, one with moss hanging
              from the lip.

    (4..6,4)  a puddle, three looks, on nothing: still water lying in a dip of the floor
    (0..2,5)  glow on a wall's face, laid over it: crystals, climbing fungus, a lit vein

The map is seen from above and a little from the south; game.js picks each wall square's piece
from its neighbours. The colours are the new palette's, in tools/pixel_art.py. Run from anywhere:
    python3 tools/draw_halls.py
"""
from pathlib import Path

from pixel_art import ART, Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "halls.png"


class Flagstone:
    """One big floor stone, two squares by two, with a dark joint along its top and down its
    left (the stones beside and below give the other two). The game lays them staggered like
    bricks, so joints fall every two squares and never line up with the grid. Drawn whole, then
    cut into its four squares, so a crack or moss can run across them."""

    SIZE = 2 * ART

    def __init__(self, base='f'):
        self.px = [[base] * self.SIZE for _ in range(self.SIZE)]
        self.line(0, 0, self.SIZE, 1, 'h')
        self.line(0, 0, 1, self.SIZE, 'h')

    def line(self, x, y, w, h, key):
        for j in range(y, y + h):
            for i in range(x, x + w):
                if 0 <= i < self.SIZE and 0 <= j < self.SIZE:
                    self.px[j][i] = key

    def dots(self, points, key):
        for x, y in points:
            self.line(x, y, 1, 1, key)

    def squares(self):
        """Its four squares: top left, top right, bottom left, bottom right"""
        out = []
        for qy in (0, 1):
            for qx in (0, 1):
                square = Square()
                square.px = [row[qx * ART:(qx + 1) * ART] for row in self.px[qy * ART:(qy + 1) * ART]]
                out.append(square)
        return out


class Clump(Square):
    """Fungus on nothing: the game lays it over the floor, shifted off the square's grid"""

    def cap(self, x, y, big=True):
        """One fungus: a teal dome on a short stem, brightest on top. (x, y) is the dome's
        bottom-left corner."""
        if big:
            self.line(x + 2, y + 1, 2, 2, 'm')
            self.line(x, y, 6, 1, 'g')
            self.line(x + 1, y - 1, 4, 1, 'g')
            self.line(x + 2, y - 1, 2, 1, 'G')
            self.line(x + 2, y - 2, 2, 1, 'G')
            self.put(x + 2, y - 2, 'c')
        else:
            self.line(x + 1, y + 1, 1, 1, 'm')
            self.line(x, y, 4, 1, 'g')
            self.line(x + 1, y - 1, 2, 1, 'G')
            self.put(x + 1, y - 1, 'c')

    def tuft(self, x, y, w):
        """The moss a cap grows from, just under it"""
        self.line(x, y, w, 1, 'M')


def floors():
    """Three big stones, each as its four squares: a cracked one with pebbles, a lighter one
    worn by feet, and one with moss creeping in from its corner"""
    cracked = Flagstone()
    cracked.dots([(19, 5), (20, 6), (20, 7), (21, 8), (22, 9), (22, 10), (23, 11), (24, 12),
                  (24, 13), (25, 14), (26, 15), (26, 16), (27, 17)], 'h')
    cracked.dots([(6, 22), (7, 22), (12, 27), (25, 26)], 'F')
    worn = Flagstone('F')
    worn.line(10, 14, 8, 1, 'f')
    worn.line(12, 16, 10, 1, 'f')
    worn.line(16, 18, 5, 1, 'f')
    worn.line(27, 26, 3, 2, 'd')
    worn.line(28, 25, 2, 1, 'd')
    mossy = Flagstone()
    mossy.line(1, 23, 5, 8, 'M')
    mossy.line(1, 20, 3, 3, 'M')
    mossy.line(6, 27, 4, 4, 'M')
    mossy.line(10, 30, 3, 1, 'M')
    mossy.dots([(20, 6), (21, 6), (9, 12)], 'F')
    return [cracked.squares(), worn.squares(), mossy.squares()]


def fungus():
    # Each cap: x, y, and whether it's a big one. The clumps sit in the middle of their square
    # so the game can shift them half a square any way and they still don't leave it by much.
    clusters = [
        [(3, 9, True), (9, 7, True), (9, 11, False), (6, 12, False)],
        [(4, 10, True), (10, 8, False), (3, 6, False)],
        [(3, 7, True), (8, 10, True), (5, 12, False), (11, 5, False)],
        [(5, 8, True), (3, 11, False)],
    ]
    return [clump(caps) for caps in clusters]


def sprigs():
    """Smaller growth the game scatters on the floor around the fungus: a lone cap, a pair, a
    few specks of spore light"""
    return [clump([(6, 9, False)]), clump([(4, 8, False), (8, 10, False)]), specks()]


def clump(caps):
    square = Clump()
    for x, y, big in caps:
        square.tuft(x - 1, y + (3 if big else 2), 8 if big else 6)
    for x, y, big in caps:
        square.cap(x, y, big)
    return square


def specks():
    square = Clump()
    square.dots([(4, 5), (11, 7), (7, 12)], 'G')
    square.dots([(9, 3), (3, 10)], 'g')
    return square


def wall_top(look):
    """Dark slabs seen from above, a little lighter than the black around the rooms"""
    top = Square('d')
    top.line(0, 7, ART, 1, 'k')
    top.line(9, 0, 1, 7, 'k')
    top.line(4, 8, 1, 8, 'k')
    if look == 1:
        top.dots([(11, 2), (12, 3), (12, 4), (13, 5)], 'k')
    if look == 2:
        top.line(1, 9, 2, 2, 'M')
        top.dots([(11, 12), (12, 12), (12, 13)], 'M')
    return top


def rim(side):
    """The edge of a wall top that faces a room, catching the room's light"""
    edge = Square()
    if side == 'north':
        edge.line(0, 0, ART, 1, '3')
    if side == 'west':
        edge.line(0, 0, 1, ART, '3')
    if side == 'east':
        edge.line(ART - 1, 0, 1, ART, '3')
    return edge


def shadow():
    """Two steps of shade at the foot of a wall, over whatever floor is there"""
    shade = Square()
    shade.line(0, 0, ART, 2, ':')
    shade.line(0, 2, ART, 2, ';')
    return shade


def wall_face(look):
    """A strip of wall top, a lit lip, then two courses of big sandstone blocks"""
    face = Square('2')
    face.line(0, 0, ART, 3, 'd')
    face.line(0, 3, ART, 1, '4')
    joints = [(5, 11), (10, 3), (5, 11), (10, 3)][look]
    for y, x in ((4, joints[0]), (10, joints[1])):
        face.line(0, y, ART, 1, '3')      # the lit top of each course
        face.line(0, y + 5, ART, 1, '1')  # the joint under it
        face.line(x, y, 1, 5, '1')
    if look == 2:
        face.dots([(8, 5), (8, 6), (7, 7), (7, 8), (12, 11), (13, 12), (13, 13)], '1')
        face.line(0, 12, 2, 3, '1')
    if look == 3:
        for x, length in ((1, 3), (2, 6), (3, 2), (8, 4), (9, 7), (10, 3), (14, 2)):
            face.line(x, 4, 1, length, 'M')
        face.dots([(2, 9), (9, 10), (1, 6)], 'n')
        face.put(9, 11, 'g')
    return face


def walls():
    return [wall_top(0), wall_top(1), wall_top(2), rim('north'), rim('west'), rim('east'), shadow()]


def wall_glow(look):
    """Something glowing on a wall's face, laid over it: teal crystals breaking out of the lower
    course, fungus climbing it, or a vein of light in a crack"""
    glow = Square()
    if look == 0:
        glow.stamp([
            "....c.....",
            "...gG..c..",
            "...gG.gG..",
            ".c.gGmgGc.",
            "gG.gGmgGgG",
            "gGmmmmmmgG",
        ], 3, 10)
    if look == 1:
        glow.stamp([
            ".gg.......",
            "gGGg..gg..",
            ".mm..gGGg.",
            ".m....mm..",
            "Mm.gg..m..",
            "MmgGGgMm..",
            "MMMmmMMMM.",
        ], 4, 9)
    if look == 2:
        glow.dots([(11, 5), (10, 6), (10, 7), (9, 8), (8, 9), (8, 10), (7, 11), (6, 12), (6, 13)], 'g')
        glow.dots([(10, 6), (8, 9), (6, 12)], 'G')
        glow.dots([(9, 8)], 'c')
    return glow


def puddle(look):
    """Still water lying in a dip of the floor, seen from above. It is see-through: a dark tint
    over the stone, so the floor's joints and cracks carry on under it, darker under the far bank
    where the floor's lip overhangs it. On top, the room's teal light caught in a few flat
    streaks and a glint. No rim and no shadow below, which would lift it off the floor like a rug.
    It fills most of its square, so a puddle over several squares runs together."""
    shapes = [
        ["....::::::::....",
         "..::;;;;;;;;::..",
         ".:;;;;;;;;;;;;:.",
         ":;;;nnnn;;;;;;;:",
         ";;;;;;;;;;;;G;;;",
         ";;;;;;;;;;;;;;;;",
         ";;;;;;;;;mmmmm;;",
         ";;;;;;;;;;;;;;;;",
         ";mmm;;;;;;;;;;;.",
         ".;;;;;;;;;;;;;;.",
         "..;;;;;;;;;;;...",
         "....;;;;;;......"],
        ["......::::::....",
         "...:::;;;;;;::..",
         "..:;;;;;;;;;;;;:",
         ".:;;;;;;;nnnn;;;",
         ":;;G;;;;;;;;;;;;",
         ";;;;;;;;;;;;;;;;",
         ";;;;mmmmm;;;;;;;",
         ";;;;;;;;;;;;;;;;",
         ".;;;;;;;;;;mmm;;",
         ".;;;;;;;;;;;;;;.",
         "...;;;;;;;;;;...",
         ".....;;;;;;....."],
        ["..:::::::.......",
         ".:;;;;;;;::::...",
         ":;;;;;;;;;;;;::.",
         ";;;;nnn;;;;;;;;.",
         ";;;;;;;;;;;G;;;.",
         ";;;;;;;;;;;;;;;.",
         ";;;;;;;mmmmm;;;.",
         ";;;;;;;;;;;;;;;.",
         ".;;;;;;;;;;;;;;.",
         "..;;;;;mmm;;;;;.",
         "....;;;;;;;;;...",
         "......;;;;;....."],
    ]
    water = Square()
    water.stamp(shapes[look], 0, 2)
    return water


def main():
    cracked, worn, mossy = floors()
    write_sheet(SHEET, [cracked + worn, fungus() + sprigs(), walls(), [wall_face(look) for look in range(4)],
                        mossy + [puddle(look) for look in range(3)],
                        [wall_glow(look) for look in range(3)]])


if __name__ == '__main__':
    main()
