"""Draw the wardrum into assets/wardrum.png.

A squat orc drum: an old tan hide with a worn patch where it gets hit, its ragged edge folded
over the rim, dark wood under it, pinned with bones and tied with a dark red band. The design is
Gemini's (art/wardrum-source.jpeg, the first and last of four; prompts in
art/wardrum-source.prompt.txt), who drew it at 32 art pixels a square, twice as fine as the rest.
Merged down to 16 the bones broke up, so it is set here pixel by pixel.

Flat colours, no outline, 16 art pixels a square (docs/art/style-guide.md). Every colour is a
palette key (tools/pixel_art.py). Run from anywhere:
    python3 tools/draw_wardrum.py
"""
from pathlib import Path

from pixel_art import Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "wardrum.png"


def wardrum():
    s = Square()
    s.stamp([
        "................",
        "................",
        "...aaaaaaaaaa...",
        ".aaaatttttaaaaa.",
        "aaaatttttttaaaaa",
        "taaaaatttaaaaaat",
        "tttaaaaaaaaaattt",
        ".tttttttttttttt.",
        ".1tt1ttt1tthtth.",
        ".b1b11t111hbhbh.",
        ".bbb1b1b11hbbbh.",
        ".1b11bbb11hhbhh.",
        ".rrrrrbrrrrrrrr.",
        ".1b111b111hhbhh.",
        ".1b111b111hhbhh.",
        "..1111b111hhhh..",
    ], 0, 0)
    return s


if __name__ == "__main__":
    write_sheet(SHEET, [[wardrum()]])
