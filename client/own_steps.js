// Our own dwarf's steps, shown at an even pace.
//
// Holding a key, each step comes back from the server in its own update, and how long that
// takes varies: one slow answer holds up the ones behind it, and then they land together.
// Drawn the moment they land, the dwarf stumbles and then skips ahead. Here the dwarf (and
// the camera, and its light) goes through the squares the server has confirmed in order, no
// closer together than the gap game.js gives, a little under its send beat so a backlog
// after a slow answer is gone within a few steps. More than MAX_BEHIND squares behind (a long
// stall) and it catches up at once.
//
// Only where the dwarf is drawn waits. Every rule and check still uses where the server says
// we stand.
(function () {
    const MAX_BEHIND = 3;

    let gapMs = 0;
    let onStep = null;
    let shown = null;     // { x, y } drawn now
    let shownAt = 0;      // when it was first drawn there
    let waiting = [];     // { x, y, at }: confirmed squares not drawn yet, oldest first

    function now() {
        return performance.now();
    }

    // `gap`: the least time between two steps on screen. `step()` is called as each is shown.
    function init(gap, step) {
        gapMs = gap;
        onStep = step;
    }

    function update(gameState, myPlayerId) {
        const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
        if (!me) {
            clear();
            return;
        }
        const last = waiting.length ? waiting[waiting.length - 1] : shown;
        if (last && last.x === me.x && last.y === me.y) return;
        // A new depth or coming back to life isn't a walk: be there straight away
        if (!last || Math.abs(last.x - me.x) + Math.abs(last.y - me.y) !== 1) {
            shown = { x: me.x, y: me.y };
            shownAt = now();
            waiting = [];
            return;
        }
        waiting.push({ x: me.x, y: me.y, at: now() });
        while (waiting.length > MAX_BEHIND) show(waiting.shift(), now());
    }

    function show(square, at) {
        shown = { x: square.x, y: square.y };
        shownAt = at;
        if (onStep) onStep();
    }

    // Where to draw our dwarf now, or null if we aren't walking about (dead, not joined)
    function square(t = now()) {
        while (waiting.length) {
            const due = Math.max(waiting[0].at, shownAt + gapMs);
            if (t < due) break;
            show(waiting.shift(), due);
        }
        return shown;
    }

    // A new depth: nothing to walk through from the last one
    function clear() {
        shown = null;
        waiting = [];
    }

    // Whether a step is still to be shown (keep redrawing until it is)
    function active() {
        return waiting.length > 0;
    }

    window.OwnSteps = { init, update, clear, square, active };
})();
