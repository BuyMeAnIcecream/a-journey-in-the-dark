// Decor that ignores the grid: clumps of glowing fungus and the sprigs around them spill off
// their squares, spores drift up out of the fungus, and some wall faces glow with crystals or
// climbing fungus. Monuments (a statue, pillars) are laid out here too, one picture over all
// their squares. The server says which squares hold fungus, sprigs and monuments; everything
// here is looks only. Walls glow only above fungus. Where each sits and which walls glow come
// from the square's position, so every player sees the same room and it stays put as the view
// moves.
(function () {
    const ART_PX = BLOCK;        // one art pixel in game pixels (webgl_lighting.js): every shift lands on the art's grid
    // How far growth may slide off its square, in art pixels, across and up or down, and how
    // far a wall's glow slides along its face
    const SHIFT_ACROSS = 5;
    const SHIFT_DOWN = 4;
    const WALL_GLOW_SHIFT = 3;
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

    // How far the growth on (x, y) slides, in game pixels. It stays off every solid square
    // around it (a wall, a monument): beside, above, below, or only at a corner (a doorway's),
    // so fungus never lies on a wall's top, climbs its face or hides under a pillar.
    function offset(x, y, tileAt) {
        const solid = (x, y) => { const tile = tileAt(x, y); return !tile || !tile.walkable; };
        let dx = shift(x, y, 1, SHIFT_ACROSS);
        let dy = shift(x, y, 2, SHIFT_DOWN);
        if (solid(x - 1, y)) dx = Math.max(dx, 0);
        if (solid(x + 1, y)) dx = Math.min(dx, 0);
        if (solid(x, y - 1)) dy = Math.max(dy, 0);
        if (solid(x, y + 1)) dy = Math.min(dy, 0);
        if (dx !== 0 && dy !== 0 && solid(x + Math.sign(dx), y + Math.sign(dy))) dy = 0;
        return { dx, dy };
    }

    // Lay out the decor around the view. `view` is the squares in view (minX..maxY), `reach` how
    // many squares further to look (their light reaches in; at least a monument's height less
    // its depth, so a monument whose picture rises into the view is found), `square` a square's
    // size in game pixels, `isWall(x, y)` whether a square is wall, `isDecor(tile)` whether a
    // floor square grows decor (fungus, sprigs), `glowId` the location's wall glow (none if
    // it has none), and `object(id)` what an object needs here:
    // { frames, scatterPercent, sporeColor, shape, pattern } (`shape` a monument's { width, depth,
    // height, pictureWidth, castsShadow }, `pattern` { width, depth, motion, count } for one that
    // lies across several squares, with its hanging leaves if any; `scatterPercent` for the wall
    // glow, the share of wall faces with fungus at their foot that glow).
    function update(view, reach, square, tileAt, isWall, isDecor, glowId, object) {
        placed = [];
        const glow = object(glowId);
        for (let y = view.minY - reach; y <= view.maxY + reach; y++) {
            for (let x = view.minX - reach; x <= view.maxX + reach; x++) {
                const tile = tileAt(x, y);
                if (!tile) continue;
                const shape = object(tile.tile_id).shape;
                if (shape) {
                    if (cornerOf(tile.tile_id, x, y, tileAt)) {
                        placed.push({ objectId: tile.tile_id, variant: tile.variant, x, y, kind: 'monument', ...shape });
                    }
                } else if (isWall(x, y)) {
                    if (glowId && !isWall(x, y + 1) && fungusBelow(x, y, tileAt, isDecor) && spot(x, y, 11) % 100 < glow.scatterPercent) {
                        placed.push({
                            objectId: glowId,
                            variant: spot(x, y, 13) % Math.max(1, glow.frames),
                            x: x + shift(x, y, 12, WALL_GLOW_SHIFT) / square,
                            y,
                            kind: 'glow',
                        });
                    }
                } else if (tile.walkable && object(tile.tile_id).pattern) {
                    if (cornerOf(tile.tile_id, x, y, tileAt)) {
                        placed.push({ objectId: tile.tile_id, variant: tile.variant, x, y, kind: 'pattern', ...object(tile.tile_id).pattern });
                    }
                } else if (tile.walkable && isDecor(tile)) {
                    const { dx, dy } = offset(x, y, tileAt);
                    placed.push({
                        objectId: tile.tile_id,
                        variant: tile.variant,
                        x: x + dx / square,
                        y: y + dy / square,
                        kind: 'growth',
                        spores: object(tile.tile_id).sporeColor,
                        seed: spot(x, y, 20),
                    });
                }
            }
        }
    }

    // Whether fungus grows on the floor at the foot of the wall on (x, y), right below it or
    // beside that: a wall glows only where the fungus has climbed it
    function fungusBelow(x, y, tileAt, isDecor) {
        for (let dx = -1; dx <= 1; dx++) {
            const tile = tileAt(x + dx, y + 1);
            if (tile && tile.walkable && isDecor(tile)) return true;
        }
        return false;
    }

    // Whether (x, y) is the top left square of the monument or pattern on it: two of the same never touch, so
    // that's the one with none of it to the left or above
    function cornerOf(id, x, y, tileAt) {
        const left = tileAt(x - 1, y), above = tileAt(x, y - 1);
        return (!left || left.tile_id !== id) && (!above || above.tile_id !== id);
    }

    // The decor laid out by update(): { objectId, variant, x, y, kind } with x and y in squares,
    // off the grid. `kind` is 'growth' (fungus or a sprig, with `spores` its spore colour if
    // any), 'glow' (on a wall's face), 'pattern' (flat on the floor) or 'monument' (x and y the top
    // left square of these two, with their width, depth and the rest in squares, and whether a
    // monument `castsShadow`). game.js draws them and gives each its light.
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

    // A number from 0 to 1 for a square, the same on every client
    function chance(x, y, salt) {
        return spot(x, y, salt) / 2 ** 32;
    }

    window.Decor = { update, all, draw, chance };
})();
