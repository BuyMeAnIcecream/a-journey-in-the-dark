// How to move, for a touch player who hasn't yet: the open squares beside your dwarf light up
// with an arrow, where a touch would walk, and one line says so. Nothing else on a phone's
// screen tells you, as the thumb bar has no arrows.
//
// Nobody is asked whether they're new. The hint waits a moment, so whoever knows how is off
// before it shows, and the first step puts it away for good (in this browser). It never takes
// a touch: touching an arrow is a touch on its square, and walks there.
(function () {
    const WALKED_KEY = 'journey.touchWalked';
    const WAIT_MS = 2000;   // standing still this long, free to move, means you may not know how
    const FADE_MS = 400;
    const TEXT = 'Touch where you want to go';

    let walked = false;     // has moved in this browser before
    try { walked = localStorage.getItem(WALKED_KEY) === '1'; } catch (e) { /* storage blocked: shown once a visit */ }
    let last = null;        // { x, y, map }: where our dwarf stood in the last update
    let freeSince = null;   // since when we could have moved and haven't

    // Called with every new game state: notices our first step
    function update(gameState, myPlayerId) {
        if (walked || !document.body.classList.contains('touch')) return;
        const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
        const now = me && { x: me.x, y: me.y, map: gameState.map_version };
        const stepped = last && now && last.map === now.map
            && Math.abs(last.x - now.x) + Math.abs(last.y - now.y) === 1;
        last = now;
        if (!stepped) return;
        walked = true;
        try { localStorage.setItem(WALKED_KEY, '1'); } catch (e) { /* storage blocked */ }
    }

    // On the UI canvas, in game pixels. `at` is the top-left of our dwarf's square, and `ways`
    // the [dx, dy] we could step now: none while something else has the controls.
    function draw(ctx, at, ways, tile) {
        if (walked || !at || !ways.length || !document.body.classList.contains('touch')) {
            freeSince = null;
            return;
        }
        const t = performance.now();
        if (freeSince === null) freeSince = t;
        const shown = Math.min(1, (t - freeSince - WAIT_MS) / FADE_MS);
        if (shown <= 0) return;
        ctx.save();
        ctx.globalAlpha = shown;
        // Each open square softly lit, with its arrow in the middle: the whole square is the button
        ctx.fillStyle = 'rgba(255, 210, 63, 0.18)';
        for (const [dx, dy] of ways) {
            ctx.beginPath();
            const square = [at.x + dx * tile + 2, at.y + dy * tile + 2, tile - 4, tile - 4];
            if (ctx.roundRect) ctx.roundRect(...square, 5);
            else ctx.rect(...square);  // iOS 15 has no roundRect
            ctx.fill();
        }
        window.Skills.drawArrows(ctx, at, tile, t, ways, tile - 3);
        ctx.font = 'bold 13px monospace';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.lineJoin = 'round';
        ctx.lineWidth = 3;
        ctx.strokeStyle = '#000000';
        ctx.fillStyle = '#ffffff';
        // Under the square below the dwarf, clear of its arrow
        const x = at.x + tile / 2, y = at.y + tile * 2.4;
        ctx.strokeText(TEXT, x, y);
        ctx.fillText(TEXT, x, y);
        ctx.restore();
    }

    window.MoveHint = { update, draw };
})();
