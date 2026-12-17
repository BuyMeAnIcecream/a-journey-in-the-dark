"""Make the pictures a shared link and a browser tab show: the 1200x630 card that Discord,
Reddit, iMessage and the rest put under a link to the game, and the dwarf in the tab.

The card is a capture of the game view on the left and the name on the right. Take the
capture from a running game, with the lighting, at the full 1280x1280 the view is backed by
on a big screen: in the browser's console, draw `gameContainer`, then `lightingOverlay`
(multiply), `lightLift` (color-dodge) and `uiOverlay` into one 1280x1280 canvas inside a
requestAnimationFrame, and save it as a PNG. Aim for a lit room with a fight in it.

    python3 tools/make_share_image.py capture.png [room_centre_x]

The card shows the bottom 1008 pixels of the capture, centred on `room_centre_x` (the middle,
640, if left out): move it to keep the room you want in the picture.

The text is set in Menlo, which every Mac has; the game's own pages use the same monospace.
"""
import sys

from PIL import Image, ImageDraw, ImageFont

CARD = (1200, 630)
PAGE = (17, 12, 26)          # --page in client/index.html
TITLE = (201, 180, 138)      # the h1 over the game
TEXT = (232, 226, 240)       # --text
MUTED = (143, 136, 163)      # --muted
TEAL = (95, 227, 207)        # --teal
FONT = '/System/Library/Fonts/Menlo.ttc'

# The capture is 8 screen pixels to an art pixel. 5/8 of it keeps every art pixel a whole
# 5x5 block, and 1008 of it fills the card's height.
VIEW_SCALE = 5 / 8
VIEW_CROP = 1008


def card(capture, room_centre_x):
    view = Image.open(capture).convert('RGB')
    if view.width < VIEW_CROP or view.height < VIEW_CROP:
        # A smaller capture has fewer screen pixels to an art pixel, so they wouldn't come out
        # whole, and the card would have black bands where the crop ran off the edge
        sys.exit(f'{capture} is {view.width}x{view.height}; take it on a big screen, where the view is 1280x1280')
    left = max(0, min(view.width - VIEW_CROP, room_centre_x - VIEW_CROP // 2))
    top = view.height - VIEW_CROP
    view = view.crop((left, top, left + VIEW_CROP, top + VIEW_CROP))
    side = round(VIEW_CROP * VIEW_SCALE)
    view = view.resize((side, side), Image.NEAREST)

    out = Image.new('RGB', CARD, PAGE)
    out.paste(view, (0, 0))
    draw = ImageDraw.Draw(out)
    x = side + 56
    spaced(draw, (x, 196), 'A JOURNEY', font(46), TITLE, 6)
    spaced(draw, (x, 256), 'IN THE DARK', font(46), TITLE, 6)
    draw.rectangle((x, 336, x + 64, 339), fill=TEAL)
    draw.text((x, 366), 'Turn-based co-op roguelike', font=font(24), fill=TEXT)
    draw.text((x, 402), 'for one dwarf or two.', font=font(24), fill=TEXT)
    draw.text((x, 462), 'Free in your browser.', font=font(22), fill=MUTED)
    return out


def spaced(draw, xy, text, face, fill, gap):
    """Letter-spaced, like the title over the game."""
    x, y = xy
    for ch in text:
        draw.text((x, y), ch, font=face, fill=fill)
        x += draw.textlength(ch, font=face) + gap


def font(size):
    return ImageFont.truetype(FONT, size)


def icons(sheet='assets/dwarves.png'):
    """The first dwarf, as drawn in the game, for the tab and for a phone's home screen."""
    dwarf = Image.open(sheet).convert('RGBA').crop((0, 0, 32, 32))
    dwarf.save('client/favicon.png')
    # A phone fills a see-through icon with black, so it gets the page behind it; 5x keeps
    # the pixels whole and leaves a margin round the edge
    touch = Image.new('RGBA', (180, 180), PAGE + (255,))
    big = dwarf.resize((160, 160), Image.NEAREST)
    touch.alpha_composite(big, (10, 10))
    touch.convert('RGB').save('client/apple-touch-icon.png')


if __name__ == '__main__':
    centre = int(sys.argv[2]) if len(sys.argv) > 2 else 640
    card(sys.argv[1], centre).save('client/share.png', optimize=True)
    icons()
    print('Wrote client/share.png, client/favicon.png, client/apple-touch-icon.png')
