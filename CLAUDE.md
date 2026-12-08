# Notes for Claude

## Client canvases: always at screen resolution

The game view is 320×320 game pixels, but every 2D canvas is backed at the screen's own
resolution (2× on Retina) so text, lines and glows stay sharp.

- Get a 2D canvas's context from `sharpContext(canvas)` in `client/game.js`. It sizes the
  bitmap, sets the scale and turns off smoothing; draw in game pixels after that. Never set a
  2D canvas's `width`/`height` to 320 yourself: its text would come out blurry.
- Use `VIEW_PX` for the view's size, not `canvas.width` (that is in screen pixels).
- `shadowBlur` ignores the scale: multiply it by `screenScale()`.
- Text that must not be dimmed by the lighting goes on the `uiOverlay` canvas (see
  `HitEffects.drawText`, `ShopMenu.draw`). The WebGL lighting canvas stays at 320px; it draws
  no text.
