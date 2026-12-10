// Decor that ignores the grid: a clump of glowing fungus spills off its square, sprigs grow on
// the floor around it, and spores drift up out of it. The server says which squares grow fungus;
// everything here is looks only. Where a clump sits and where sprigs grow come from the square's
// position, so every player sees the same room and it stays put as the view moves.
(function () {
    const ART_PX = 2;            // one art pixel in game pixels: every shift lands on the art's grid
    const SPRIG_ID = 'fungus_sprig';
    const SPRIG_CHANCE = 45;     // in percent, for each floor square touching fungus
    // How far a clump may slide off its square, in art pixels, across and up or down
    const SHIFT_ACROSS = 5;
    const SHIFT_DOWN = 4;
    // Spores: how many rise from each clump, how high they get (game pixels), and how long one
    // rise takes
    const SPORES_PER_CLUMP = 2;
    const SPORE_RISE = 40;
    const SPORE_RISE_MS = 6000;
    const SPORE_COLOR = '#6FF2DF';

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

    // How far the growth on (x, y) slides, in game pixels. It never slides into a wall beside or
    // below it, which would put fungus on a wall's top; it may lean on the foot of a wall above.
    function offset(x, y, salt, isRock) {
        let dx = shift(x, y, salt, SHIFT_ACROSS);
        let dy = shift(x, y, salt + 1, SHIFT_DOWN);
        if (isRock(x - 1, y)) dx = Math.max(dx, 0);
        if (isRock(x + 1, y)) dx = Math.min(dx, 0);
        if (isRock(x, y + 1)) dy = Math.min(dy, 0);
        return { dx, dy };
    }

    // Lay out the decor around the view. `view` is the squares in view (minX..maxY), `reach` how
    // many squares further to look (their light reaches in), `square` a square's size in game
    // pixels, `growsOn(tile)` whether a square is decor, and `frames(id)` how many looks an
    // object has.
    function update(view, reach, square, tileAt, isRock, growsOn, frames) {
        placed = [];
        for (let y = view.minY - reach; y <= view.maxY + reach; y++) {
            for (let x = view.minX - reach; x <= view.maxX + reach; x++) {
                const tile = tileAt(x, y);
                if (!tile || !tile.walkable) continue;
                if (growsOn(tile)) {
                    const { dx, dy } = offset(x, y, 1, isRock);
                    placed.push({ objectId: tile.tile_id, variant: tile.variant, x: x + dx / square, y: y + dy / square, clump: true });
                } else if (besideGrowth(x, y, tileAt, growsOn) && spot(x, y, 7) % 100 < SPRIG_CHANCE) {
                    const { dx, dy } = offset(x, y, 3, isRock);
                    const looks = Math.max(1, frames(SPRIG_ID));
                    placed.push({ objectId: SPRIG_ID, variant: spot(x, y, 9) % looks, x: x + dx / square, y: y + dy / square, clump: false });
                }
            }
        }
    }

    function besideGrowth(x, y, tileAt, growsOn) {
        for (let dy = -1; dy <= 1; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
                const tile = tileAt(x + dx, y + dy);
                if (tile && tile.walkable && growsOn(tile)) return true;
            }
        }
        return false;
    }

    // The decor laid out by update(): { objectId, variant, x, y } with x and y in squares, off
    // the grid. game.js draws it on the floor and gives each its light.
    function all() {
        return placed;
    }

    // Spores drifting up from the clumps, on the UI canvas so the dark doesn't dim them: they
    // are light. Each rises, swaying, and fades out at the top.
    function draw(ctx, toScreen, now) {
        ctx.save();
        ctx.fillStyle = SPORE_COLOR;
        for (const d of placed) {
            if (!d.clump) continue;
            const sx = Math.floor(d.x), sy = Math.floor(d.y);
            for (let i = 0; i < SPORES_PER_CLUMP; i++) {
                const seed = spot(sx, sy, 20 + i);
                const t = ((now + seed % SPORE_RISE_MS) % SPORE_RISE_MS) / SPORE_RISE_MS;
                const at = toScreen(d.x, d.y);
                const sway = Math.round(Math.sin(t * 6.28 + seed) * 2) * ART_PX;
                const px = snap(at.x + 8 + (seed % 16) + sway);
                const py = snap(at.y + 16 - t * SPORE_RISE);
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
