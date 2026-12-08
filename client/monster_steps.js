// Monster steps: the monster phase played one action at a time, as pawn moves.
//
// The server sends `monster_steps` with the update that follows a monster phase: every
// move and attack, in order, with the monster's speed. Without them the client would snap
// each monster to where it ended, so a fast monster's two moves would look like one
// two-tile jump. Here each move is its own hop of one tile, and a monster's second action
// waits a short beat after its first.
//
// Pawns are never animated frame by frame; only their timing changes with speed. Fast
// monsters hop quickly and high, slow ones slide low, starting and stopping heavily.
// Monsters play at the same time as each other; a monster's own actions play in order.
// Attacks don't move the pawn here: game.js hands their start times to HitEffects, which
// plays the lunge.
(function () {
    const BASE_HOP_MS = 240;     // a speed 1.0 monster's hop
    const BASE_PAUSE_MS = 140;   // between a speed 1.0 monster's two actions
    const ATTACK_MS = 240;       // as long as the HitEffects lunge
    const BASE_LIFT_PX = 5;      // how high a speed 1.0 monster hops

    // entityId -> [{ kind, from, to, start, end, lift, heavy }], in the order they play
    let tracks = new Map();

    function now() {
        return performance.now();
    }

    function clamp(v, lo, hi) {
        return Math.min(hi, Math.max(lo, v));
    }

    // Timing for a speed in hundredths (110 = 1.1)
    function timing(speed) {
        const s = Math.max(speed || 100, 25) / 100;
        return {
            hop: clamp(BASE_HOP_MS / s, 150, 360),
            pause: clamp(BASE_PAUSE_MS / s, 90, 220),
            lift: clamp(BASE_LIFT_PX * s * s, 1.5, 8),
            heavy: s < 1,
        };
    }

    // Snappy for fast monsters (quick off the mark, eases into the landing); slow ones
    // take a moment to get going and to stop.
    function ease(u, heavy) {
        if (heavy) return u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2;
        return 1 - (1 - u) * (1 - u);
    }

    // Lay out this phase's steps from `startAt`. Replaces anything still playing: the new
    // steps start from where the last ones ended. With `withinMs`, each monster's actions are
    // sped up to end within that long, so they finish before the next phase arrives (exploring,
    // a phase comes with every step you take). Returns, for each attack step in order,
    // { step, start, from } so its blow can be played at the right moment.
    function play(steps, startAt = now(), withinMs = null) {
        tracks = new Map();
        const attacks = [];
        for (const step of steps || []) {
            const t = timing(step.speed);
            let track = tracks.get(step.entity_id);
            if (!track) {
                track = [];
                tracks.set(step.entity_id, track);
            }
            const prev = track[track.length - 1];
            const start = prev ? prev.end + t.pause : startAt;
            const end = start + (step.kind === 'move' ? t.hop : ATTACK_MS);
            const from = { x: step.from[0], y: step.from[1] };
            const to = { x: step.to[0], y: step.to[1] };
            track.push({ kind: step.kind, from, to, start, end, lift: t.lift, heavy: t.heavy, step });
        }
        for (const track of tracks.values()) {
            const length = track[track.length - 1].end - startAt;
            if (withinMs == null || length <= withinMs) continue;
            const k = withinMs / length;
            for (const s of track) {
                s.start = startAt + (s.start - startAt) * k;
                s.end = startAt + (s.end - startAt) * k;
            }
        }
        for (const track of tracks.values()) {
            for (const s of track) {
                if (s.kind === 'attack') attacks.push({ step: s.step, start: s.start, from: s.from });
            }
        }
        // In the order the server sent them, as the caller pairs them with blows
        const order = new Map((steps || []).map((s, i) => [s, i]));
        attacks.sort((a, b) => order.get(a.step) - order.get(b.step));
        return attacks;
    }

    function clear() {
        tracks = new Map();
    }

    // Where the pawn stands after a step: moved, or back where it lunged from
    function restingAt(s) {
        return s.kind === 'move' ? s.to : s.from;
    }

    // Where to draw an entity right now, in map squares (fractional mid-hop), how high it
    // is lifted in pixels and which way it faces. null when it has no steps left to play:
    // draw it where the server says it is.
    function pose(entityId, t = now()) {
        const track = tracks.get(entityId);
        if (!track || t >= track[track.length - 1].end) return null;
        let facingRight = null;
        let at = track[0].from;
        for (const s of track) {
            if (t < s.start) break;  // waiting for this step: stay where the last one left it
            const dx = s.to.x - s.from.x;
            if (dx !== 0) facingRight = dx > 0;
            if (t < s.end) {
                if (s.kind !== 'move') return { x: s.from.x, y: s.from.y, lift: 0, facingRight };
                const u = (t - s.start) / (s.end - s.start);
                const k = ease(u, s.heavy);
                return {
                    x: s.from.x + (s.to.x - s.from.x) * k,
                    y: s.from.y + (s.to.y - s.from.y) * k,
                    lift: Math.sin(Math.PI * u) * s.lift,
                    facingRight,
                };
            }
            at = restingAt(s);
        }
        return { x: at.x, y: at.y, lift: 0, facingRight };
    }

    // True while any step is still to play (and drops the finished ones)
    function active(t = now()) {
        for (const [id, track] of tracks) {
            if (t >= track[track.length - 1].end) tracks.delete(id);
        }
        return tracks.size > 0;
    }

    // Milliseconds until every step that touches a square where `visible(x, y)` is true has
    // played. Steps you can't see don't hold up your next move.
    function busyFor(visible, t = now()) {
        let until = t;
        for (const track of tracks.values()) {
            for (const s of track) {
                if (s.end > until && (visible(s.from.x, s.from.y) || visible(s.to.x, s.to.y))) {
                    until = s.end;
                }
            }
        }
        return until - t;
    }

    window.MonsterSteps = { play, clear, pose, active, busyFor, timing };
})();
