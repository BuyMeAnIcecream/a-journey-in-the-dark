// A "z" drifting up from each monster asleep in an alcove, so a glance down the pocket shows
// something waiting there. Drawn on the UI canvas, so the dark doesn't hide it. `headRise(id)` is
// how far a monster's head is above its square.
(function () {
    const Z_MS = 1800;  // how long one "z" takes to drift up and fade

    function draw(ctx, state, toScreen, inView, tile, headRise) {
        ctx.save();
        ctx.font = 'bold 9px monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'bottom';
        ctx.lineWidth = 2;
        ctx.strokeStyle = '#000000';
        ctx.fillStyle = '#cfe3ff';
        for (const entity of state.entities) {
            if (!entity.asleep || !inView(entity.x, entity.y)) continue;
            const at = toScreen(entity.x, entity.y);
            for (const offset of [0, 0.5]) {
                const u = (performance.now() / Z_MS + offset) % 1;
                const x = Math.round(at.x + tile * 0.7 + u * 5);
                const y = Math.round(at.y + 8 - headRise(entity.id) - u * 12);
                ctx.globalAlpha = u < 0.7 ? 1 : 1 - (u - 0.7) / 0.3;
                ctx.strokeText('z', x, y);
                ctx.fillText('z', x, y);
            }
        }
        ctx.restore();
    }

    window.SleepMarks = { draw };
})();
