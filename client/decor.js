// Decor that ignores the grid: a clump of glowing fungus spills off its square, sprigs grow on
// the floor around it and spores drift up out of it; a puddle's squares join into one pool;
// some wall faces glow with crystals or climbing fungus. Monuments (a statue, pillars) are laid
// out here too, one picture over all their squares. The server says which squares hold fungus,
// puddles and monuments; everything here
// is looks only. Where a thing sits, where sprigs grow and which walls glow come from the
// square's position, so every player sees the same room and it stays put as the view moves.
(function () {
    const ART_PX = 2;            // one art pixel in game pixels: every shift lands on the art's grid
    const FUNGUS_ID = 'fungus';
    const SPRIG_ID = 'fungus_sprig';
    const WALL_GLOW_ID = 'wall_glow';
    const SPRIG_CHANCE = 45;     // in percent, for each floor square touching fungus
    const WALL_GLOW_CHANCE = 18; // in percent, for each wall face
    // How far things may slide off their square, in art pixels, across and up or down
    const FUNGUS_SHIFT = { across: 5, down: 4 };
    const WALL_GLOW_SHIFT = 3;
    // Spores: how many rise from each clump, how high they get (game pixels), and how long one
    // rise takes
    const SPORES_PER_CLUMP = 2;
    const SPORE_RISE = 40;
    const SPORE_RISE_MS = 6000;
    const SPORE_COLOR = '#6FF2DF';

    let placed = [];
    let square = 32;  // a square's size in game pixels, from game.js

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

    // How far the thing on (x, y) slides, in game pixels. It never slides into a wall beside or
    // below it, which would put it on a wall's top; it may lean on the foot of a wall above.
    function offset(x, y, salt, reach, isRock) {
        let dx = shift(x, y, salt, reach.across);
        let dy = shift(x, y, salt + 1, reach.down);
        if (isRock(x - 1, y)) dx = Math.max(dx, 0);
        if (isRock(x + 1, y)) dx = Math.min(dx, 0);
        if (isRock(x, y + 1)) dy = Math.min(dy, 0);
        return { dx, dy };
    }

    function at(objectId, variant, x, y, d, kind) {
        return { objectId, variant, x: x + d.dx / square, y: y + d.dy / square, kind };
    }

    // Lay out the decor around the view. `view` is the squares in view (minX..maxY), `reach` how
    // many squares further to look (their light reaches in), `size` a square's size in game
    // pixels. `isDecor(tile)` says whether a floor square holds decor (fungus, a puddle),
    // `monument(id)` the { width, depth, height } of a monument object (undefined for others),
    // `isWall(x, y)` whether a square is wall, and `frames(id)` how many looks an object has.
    // `reach` must be at least a monument's height less its depth, so a monument whose picture
    // rises into the view is found.
    function update(view, reach, size, tileAt, isWall, isDecor, monument, frames) {
        placed = [];
        square = size;
        for (let y = view.minY - reach; y <= view.maxY + reach; y++) {
            for (let x = view.minX - reach; x <= view.maxX + reach; x++) {
                const tile = tileAt(x, y);
                if (!tile) continue;
                const shape = monument(tile.tile_id);
                if (shape) {
                    if (cornerOf(tile.tile_id, x, y, tileAt)) {
                        placed.push({ objectId: tile.tile_id, variant: tile.variant, x, y, kind: 'monument', ...shape });
                    }
                } else if (isWall(x, y)) {
                    if (!isWall(x, y + 1) && spot(x, y, 11) % 100 < WALL_GLOW_CHANCE) {
                        const d = { dx: shift(x, y, 12, WALL_GLOW_SHIFT), dy: 0 };
                        placed.push(at(WALL_GLOW_ID, spot(x, y, 13) % Math.max(1, frames(WALL_GLOW_ID)), x, y, d, 'glow'));
                    }
                } else if (tile.tile_id === FUNGUS_ID) {
                    placed.push(at(tile.tile_id, tile.variant, x, y, offset(x, y, 1, FUNGUS_SHIFT, isWall), 'clump'));
                } else if (isDecor(tile)) {
                    // On the grid, so a puddle's squares meet: each one's look is the piece that
                    // joins it to whichever neighbours are puddle too
                    placed.push(at(tile.tile_id, joins(tile.tile_id, x, y, tileAt), x, y, { dx: 0, dy: 0 }, 'flat'));
                } else if (besideFungus(x, y, tileAt) && spot(x, y, 7) % 100 < SPRIG_CHANCE) {
                    const d = offset(x, y, 3, FUNGUS_SHIFT, isWall);
                    placed.push(at(SPRIG_ID, spot(x, y, 9) % Math.max(1, frames(SPRIG_ID)), x, y, d, 'sprig'));
                }
            }
        }
        // Puddles lie under everything else, so fungus at a puddle's edge grows over it
        placed.sort((a, b) => (a.kind === 'flat' ? 0 : 1) - (b.kind === 'flat' ? 0 : 1));
    }

    // Which neighbours of (x, y) hold `id` too, as the number of the piece that joins them:
    // 1 above, 2 right, 4 below, 8 left, added up (the order of the pieces in halls.png)
    function joins(id, x, y, tileAt) {
        const same = (nx, ny) => { const t = tileAt(nx, ny); return t && t.tile_id === id; };
        return (same(x, y - 1) ? 1 : 0) + (same(x + 1, y) ? 2 : 0) + (same(x, y + 1) ? 4 : 0) + (same(x - 1, y) ? 8 : 0);
    }

    // Whether (x, y) is the top left square of the monument on it: monuments never touch, so
    // that's the one with none of it to the left or above
    function cornerOf(id, x, y, tileAt) {
        const left = tileAt(x - 1, y), above = tileAt(x, y - 1);
        return (!left || left.tile_id !== id) && (!above || above.tile_id !== id);
    }

    function besideFungus(x, y, tileAt) {
        for (let dy = -1; dy <= 1; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
                const tile = tileAt(x + dx, y + dy);
                if (tile && tile.tile_id === FUNGUS_ID) return true;
            }
        }
        return false;
    }

    // The decor laid out by update(): { objectId, variant, x, y, kind } with x and y in squares,
    // off the grid. `kind` is 'flat' (a puddle), 'clump' (fungus), 'sprig', 'glow' (on a wall's
    // face) or 'monument' (x and y its top left square, with its width, depth and height in
    // squares). game.js draws them and gives each its light.
    function all() {
        return placed;
    }

    // Spores drifting up from the clumps, on the UI canvas so the dark doesn't dim them: they
    // are light. Each rises, swaying, and fades out at the top.
    function draw(ctx, toScreen, now) {
        ctx.save();
        ctx.fillStyle = SPORE_COLOR;
        for (const d of placed) {
            if (d.kind !== 'clump') continue;
            const sx = Math.floor(d.x), sy = Math.floor(d.y);
            for (let i = 0; i < SPORES_PER_CLUMP; i++) {
                const seed = spot(sx, sy, 20 + i);
                const t = ((now + seed % SPORE_RISE_MS) % SPORE_RISE_MS) / SPORE_RISE_MS;
                const from = toScreen(d.x, d.y);
                const sway = Math.round(Math.sin(t * 6.28 + seed) * 2) * ART_PX;
                ctx.globalAlpha = 0.9 * (1 - t);
                ctx.fillRect(snap(from.x + 8 + (seed % 16) + sway), snap(from.y + 16 - t * SPORE_RISE), ART_PX, ART_PX);
            }
        }
        ctx.restore();
    }

    function snap(v) {
        return Math.round(v / ART_PX) * ART_PX;
    }

    window.Decor = { update, all, draw };
})();
