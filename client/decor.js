// Decor that ignores the grid: clumps of glowing fungus and the sprigs around them spill off
// their squares, and spores drift up out of the fungus. The server says which squares grow
// what; everything here is looks only. Where each sits comes from its square's position, so
// every player sees the same room and it stays put as the view moves.
(function () {
    const ART_PX = BLOCK;        // one art pixel in game pixels (webgl_lighting.js): every shift lands on the art's grid
    // How far growth may slide off its square, in art pixels, across and up or down
    const SHIFT_ACROSS = 5;
    const SHIFT_DOWN = 4;
    // Spores: how many rise from each clump, how high they get (game pixels), and how long one
    // rise takes
    const SPORES_PER_CLUMP = 2;
    const SPORE_RISE = 40;
    const SPORE_RISE_MS = 6000;

    let placed = [];

    // A number from a square's position and a salt, the same on every client
    function spot(x, y, salt) {
        let h = Math.imul(x, 73856093) ^ Math.imul(y, 19349663) ^ Math.imul(salt, 83492791);
        h = Math.imul(h ^ (h >>> 13), 1274126177);
        return (h ^ (h >>> 16)) >>> 0;
    }

    // A shift from -reach to reach art pixels
    function shift(x, y, salt, reach) {
        return ((spot(x, y, salt) % (2 * reach + 1)) - reach) * ART_PX;
    }

    // How far the growth on (x, y) slides, in game pixels. It stays off every wall around it:
    // beside, above, below, or only at a corner (a doorway's), so fungus never lies on a wall's
    // top or climbs its face.
    function offset(x, y, isRock) {
        let dx = shift(x, y, 1, SHIFT_ACROSS);
        let dy = shift(x, y, 2, SHIFT_DOWN);
        if (isRock(x - 1, y)) dx = Math.max(dx, 0);
        if (isRock(x + 1, y)) dx = Math.min(dx, 0);
        if (isRock(x, y - 1)) dy = Math.max(dy, 0);
        if (isRock(x, y + 1)) dy = Math.min(dy, 0);
        if (dx !== 0 && dy !== 0 && isRock(x + Math.sign(dx), y + Math.sign(dy))) dy = 0;
        return { dx, dy };
    }

    // Lay out the decor around the view. `view` is the squares in view (minX..maxY), `reach` how
    // many squares further to look (their light reaches in), `square` a square's size in game
    // pixels, `isDecor(tile)` whether a square grows decor, and `sporeColor(id)` the colour of
    // the spores an object lets out (`spore_color` in game_config.toml), or nothing.
    function update(view, reach, square, tileAt, isRock, isDecor, sporeColor) {
        placed = [];
        for (let y = view.minY - reach; y <= view.maxY + reach; y++) {
            for (let x = view.minX - reach; x <= view.maxX + reach; x++) {
                const tile = tileAt(x, y);
                if (!tile || !tile.walkable || !isDecor(tile)) continue;
                const { dx, dy } = offset(x, y, isRock);
                placed.push({
                    objectId: tile.tile_id,
                    variant: tile.variant,
                    x: x + dx / square,
                    y: y + dy / square,
                    spores: sporeColor(tile.tile_id),
                    seed: spot(x, y, 20),
                });
            }
        }
    }

    // The decor laid out by update(): { objectId, variant, x, y, spores, seed } with x and y in
    // squares, off the grid. game.js draws it on the floor and gives each its light.
    function all() {
        return placed;
    }

    // Spores drifting up from the fungus, drawn on the floor under the characters so the light
    // falls on them like on anything else. Each rises, swaying, from the middle half of the
    // clump's square and fades out at the top. `square` is a square's size in game pixels.
    function draw(ctx, toScreen, square, now) {
        ctx.save();
        for (const d of placed) {
            if (!d.spores) continue;
            ctx.fillStyle = d.spores;
            const at = toScreen(d.x, d.y);
            for (let i = 0; i < SPORES_PER_CLUMP; i++) {
                const seed = spot(d.seed, i, 21);
                const t = ((now + seed % SPORE_RISE_MS) % SPORE_RISE_MS) / SPORE_RISE_MS;
                const sway = Math.round(Math.sin(t * 6.28 + seed) * 2) * ART_PX;
                const px = snap(at.x + square / 4 + (seed % (square / 2)) + sway);
                const py = snap(at.y + square / 2 - t * SPORE_RISE);
                ctx.globalAlpha = 0.9 * (1 - t);
                ctx.fillRect(px, py, ART_PX, ART_PX);
            }
        }
        ctx.restore();
    }

    function snap(v) {
        return Math.round(v / ART_PX) * ART_PX;
    }

    window.Decor = { update, all, draw };
})();
