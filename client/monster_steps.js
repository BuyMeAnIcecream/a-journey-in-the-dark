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
//
// A skill's moves come the same way, ahead of the monster phase (docs/design/skills.md):
// someone tossed flies in one high arc, a slamming dwarf dashes low and fast, and the monster
// it hits slides on as the blow lands, the dwarf running right behind it (a ram). `lead()` lays those out first, and the monster phase
// plays after them. A stunned monster's lost action is a step too: it stands still for it,
// and `skippedTurn()` tells skills.js when, so the stars over its head can come off then.
//
// Some monsters do more than hop and swing. The Warchief's charge is a low, fast run down the row
// he marked a round before (then an attack step, as usual, if someone was in the way), and
// `passesAt()` says when he gets to each square of it. The warning holds him still for a beat, so
// you see it happen. `laid()` says what is still to play, for charge_marks.js to draw by. A goblin slinger's throw is an attack step from afar:
// it leans into the throw like a lunge, and `flightMs` says how long the stone takes to get
// there, so HitEffects can draw it flying and land the blow when it arrives.
//
// The King's Garden's monsters add a few more. A warning and growing brambles hold the monster
// still for a beat, so you see it happen; a sweep is one attack step for every square it hits; a
// werewolf's three blows come with no pause between them; and the hound runs off low and flat,
// like a charge. The brass gardener's cut is a charge too, down the row it marked, and
// `passesAt()` says when it gets to each square, for its blows. `laid()` says what is still to play, for monster_attacks.js to draw by.
(function () {
    const BASE_HOP_MS = 240;     // a speed 1.0 monster's hop
    const BASE_PAUSE_MS = 140;   // between a speed 1.0 monster's two actions
    const ATTACK_MS = 240;       // as long as the HitEffects lunge
    const WARN_MS = 520;         // a tree heaving up its trunk, a werewolf's howl, the Warchief lining up
    const GROW_MS = 360;         // brambles coming up
    const STUNNED_MS = 900;      // a stunned monster's lost action: the stars spin, then fly off
    const BASE_LIFT_PX = 5;      // how high a speed 1.0 monster hops
    // A skill's moves: how long they take (a base plus so much a square) and how high they go
    const SKILL_MOVES = {
        fly: { baseMs: 220, perSquareMs: 70, lift: squares => 10 + 3 * squares },
        dash: { baseMs: 60, perSquareMs: 45, lift: () => 0 },
        slide: { baseMs: 60, perSquareMs: 70, lift: () => 0 },
        ram: { baseMs: 60, perSquareMs: 70, lift: () => 0 },  // in step with the slide it pushes
    };
    // A monster's charge runs like a dwarf's dash
    const CHARGE = SKILL_MOVES.dash;
    const STONE_BASE_MS = 80;       // a slinger's stone in the air: a base plus so much a square
    const STONE_PER_SQUARE_MS = 35;

    function squaresBetween(from, to) {
        return Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y));
    }

    // How long a stone thrown from `from` takes to reach `to`
    function flightMs(from, to) {
        return STONE_BASE_MS + STONE_PER_SQUARE_MS * squaresBetween(from, to);
    }

    // Steps run low and straight rather than hopped
    function isRun(kind) {
        return kind === 'charge' || kind === 'run' || kind === 'cut';
    }

    // Steps that carry the pawn to `to`; the others (an attack, a throw, a lost turn) leave it put
    function moves(s) {
        return s.kind === 'move' || isRun(s.kind);
    }

    // How long a phase step lasts: a throw lasts until its stone lands
    function stepMs(kind, from, to, t) {
        if (kind === 'move') return t.hop;
        if (isRun(kind)) return CHARGE.baseMs + CHARGE.perSquareMs * squaresBetween(from, to);
        if (kind === 'stunned') return STUNNED_MS;
        if (kind === 'warn') return WARN_MS;
        if (kind === 'grow') return GROW_MS;
        if (kind === 'shoot') return ATTACK_MS / 2 + flightMs(from, to);
        return ATTACK_MS;
    }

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

    // When a run laid out as `s` gets to [x, y]: as it comes up against whoever stands there, half
    // a square short of it. A square past the end of the run is reached as it stops.
    function passesAt(s, [x, y]) {
        const k = (squaresBetween(s.from, { x, y }) - 0.5) / squaresBetween(s.from, s.to);
        // ease() backwards: a run is never heavy
        return s.start + (s.end - s.start) * (k < 1 ? 1 - Math.sqrt(1 - k) : 1);
    }

    function trackFor(entityId) {
        let track = tracks.get(entityId);
        if (!track) {
            track = [];
            tracks.set(entityId, track);
        }
        return track;
    }

    function isSkillMove(step) {
        return step.kind in SKILL_MOVES;
    }

    // Lay out a skill's moves from `startAt`, after what's on the tracks already: a toss's flight
    // or a slam's dash, then the slide of whatever it hit the moment the dash arrives, with the
    // dwarf's ram behind it. Returns { hitAt, end }: when the skill's blows land (as the flight
    // or dash ends) and when its last move is over.
    function lead(steps, startAt = now()) {
        tracks = new Map();
        let hitAt = startAt;
        let end = startAt;
        for (const step of steps) {
            const shape = SKILL_MOVES[step.kind];
            const from = { x: step.from[0], y: step.from[1] };
            const to = { x: step.to[0], y: step.to[1] };
            const squares = Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y));
            const pushed = step.kind === 'slide' || step.kind === 'ram';
            const start = pushed ? hitAt : end;
            const stop = start + shape.baseMs + shape.perSquareMs * squares;
            trackFor(step.entity_id).push({ kind: 'move', from, to, start, end: stop, lift: shape.lift(squares), heavy: false, step });
            if (!pushed) hitAt = stop;
            end = Math.max(end, stop);
        }
        return { hitAt, end };
    }

    // Lay out this phase's steps from `startAt`. Replaces anything still playing, unless
    // `afterLead` (a skill's moves were just laid out with `lead()`): the new steps start from
    // where the last ones ended. With `withinMs`, each monster's actions are sped up to end
    // within that long, so they finish before the next phase arrives (exploring, a phase comes
    // with every step you take). Returns, for each attack or throw step in order,
    // { step, start, from } (and a throw's `flight`, which blow of a `flurry` it is, from 1, or for
    // a cut `reaches(square)`, when it gets to a square of its row)
    // so its blow can be played at the right moment.
    function play(steps, startAt = now(), withinMs = null, afterLead = false) {
        if (!afterLead) tracks = new Map();
        const added = new Map();  // entityId -> the steps laid out here
        const attacks = [];
        for (const step of steps || []) {
            const t = timing(step.speed);
            const track = trackFor(step.entity_id);
            const prev = track[track.length - 1];
            // Blows of one action follow each other at once: a flurry
            const flurry = !!prev && step.kind === 'attack' && prev.kind === 'attack' && prev.step.action_index === step.action_index
                && added.has(step.entity_id);
            if (flurry) prev.flurry = prev.flurry || 1;
            const start = prev ? Math.max(prev.end + (flurry ? 0 : t.pause), startAt) : startAt;
            const from = { x: step.from[0], y: step.from[1] };
            const to = { x: step.to[0], y: step.to[1] };
            const end = start + stepMs(step.kind, from, to, t);
            const run = isRun(step.kind);
            const laid = { kind: step.kind, from, to, start, end, lift: run ? 0 : t.lift, heavy: t.heavy && !run, step, flurry: flurry ? prev.flurry + 1 : 0 };
            track.push(laid);
            if (!added.has(step.entity_id)) added.set(step.entity_id, []);
            added.get(step.entity_id).push(laid);
        }
        for (const laid of added.values()) {
            const length = laid[laid.length - 1].end - startAt;
            if (withinMs == null || length <= withinMs) continue;
            const k = withinMs / length;
            for (const s of laid) {
                s.start = startAt + (s.start - startAt) * k;
                s.end = startAt + (s.end - startAt) * k;
            }
        }
        for (const laid of added.values()) {
            for (const s of laid) {
                if (s.kind === 'attack' || s.kind === 'sweep') attacks.push({ step: s.step, start: s.start, from: s.from, flurry: s.flurry });
                if (s.kind === 'cut') attacks.push({ step: s.step, start: s.start, from: s.from, reaches: square => passesAt(s, square) });
                if (s.kind === 'shoot') attacks.push({ step: s.step, start: s.start, from: s.from, flight: flightMs(s.from, s.to) });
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
        return moves(s) ? s.to : s.from;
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
                if (!moves(s)) return { x: s.from.x, y: s.from.y, lift: 0, facingRight };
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

    // The turn `entityId` loses to a stun, { start, end }, while it is still to play or playing;
    // null once it's over or if it has none
    function skippedTurn(entityId, t = now()) {
        const track = tracks.get(entityId);
        // A round that starts with a skill keeps the tracks before it, so skip stuns already over
        const s = track && track.find(s => s.kind === 'stunned' && t < s.end);
        return s ? { start: s.start, end: s.end } : null;
    }

    // The steps laid out for this character that haven't been dropped yet, each { kind, start, end,
    // step, flurry }
    function laid(entityId) {
        return tracks.get(entityId) || [];
    }

    // True while any step is still to play (and drops the finished ones)
    function active(t = now()) {
        for (const [id, track] of tracks) {
            if (t >= track[track.length - 1].end) tracks.delete(id);
        }
        return tracks.size > 0;
    }

    // When the steps laid out for this character end, or null if it has none
    function arrivesAt(entityId) {
        const track = tracks.get(entityId);
        return track && track.length > 0 ? track[track.length - 1].end : null;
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

    window.MonsterSteps = { play, lead, isSkillMove, clear, pose, active, busyFor, arrivesAt, passesAt, timing, skippedTurn, laid };
})();
