// The garden's leaves that never land: single leaves in the air over some of the patterns on its
// floor (`leaf_motion` and `leaf_count` on the object). They circle over a brass ring, float in a
// flat layer that parts round whoever walks in, or hang round a tuning fork that rings when
// someone steps up to it, a ripple running out through them. Only looks: walking through
// them costs nothing. Where each hangs comes from its square and its number, so every player
// sees the same ones.
(function () {
    const ART_PER_SQUARE = 16;
    const TURN_MS = 14000;       // a leaf's way once round the brass ring
    const BOB_MS = 2600;         // up and down once in the flat layer
    const PART_REACH = 0.95;     // how near a character a leaf moves aside, in squares
    const PART_SHARE = 0.8;      // and how much of that way it goes
    const FLAT = 0.65;           // we look down at a slant: a ring on the floor is this much flatter than wide
    const RIPPLE_EVERY_MS = 6000;  // the fork rings by itself this often
    const RIPPLE_SPEED = 1.3;    // squares a second
    const SHADOW = 'rgba(36, 18, 42, 0.45)';

    const rung = new Map();  // a fork's square "x,y" -> { by: whether someone stands there, at: when it last rang }

    const wave = (period, start) => Math.sin((performance.now() / period + start) * 2 * Math.PI);

    // Where a pattern's leaf `i` of `n` hangs: its spot on the floor, how high over it, and
    // whether it's on the near side of someone in the middle. All in squares.
    const MOTIONS = {
        circle(d, i, n, chance) {
            const turn = 2 * Math.PI * (i / n + performance.now() / TURN_MS);
            const out = 0.7 + 0.35 * chance(1);
            return {
                x: d.x + 1.5 + 1.25 * out * Math.cos(turn),
                y: d.y + 0.95 + 0.7 * out * Math.sin(turn),
                up: 0.3 + 0.9 * chance(2) + 0.07 * wave(BOB_MS, chance(3)),
                near: Math.sin(turn) > 0,
            };
        },
        float(d, i, n, chance) {
            const turn = 2 * Math.PI * (i + 0.6 * chance(1)) / n * 5;  // five times round, so neighbours aren't in a row
            const out = 0.5 + 0.5 * ((i + chance(2)) / n);
            return {
                x: d.x + 2 + 1.65 * out * Math.cos(turn),
                y: d.y + 1.6 + 1.65 * FLAT * out * Math.sin(turn),
                up: 0.45 + 0.07 * wave(BOB_MS, chance(3)),
            };
        },
        ripple(d, i, n) {
            // Three rings, more leaves in the outer ones
            const inner = Math.round(n * 0.2), middle = Math.round(n * 0.33);
            const [ring, k, count] = i < inner ? [0, i, inner]
                : i < inner + middle ? [1, i - inner, middle] : [2, i - inner - middle, n - inner - middle];
            const turn = 2 * Math.PI * (k + ring * 0.4) / count;
            const out = 0.55 + 0.42 * ring;
            const since = Math.min(performance.now() % RIPPLE_EVERY_MS, performance.now() - (rung.get(`${d.x},${d.y}`)?.at ?? -1e9));
            const lift = Math.exp(-(((out - since / 1000 * RIPPLE_SPEED) / 0.22) ** 2));
            const reach = out + 0.12 * lift;
            return {
                x: d.x + 1.5 + reach * Math.cos(turn),
                y: d.y + 1.85 + reach * FLAT * Math.sin(turn),
                up: 0.25 + 0.35 * lift,
            };
        },
    };

    // A leaf near a character moves aside, and back once they've gone by
    function parted(leaf, people) {
        for (const p of people) {
            const dx = leaf.x - (p.x + 0.5), dy = (leaf.y - (p.y + 0.85)) / FLAT;
            const dist = Math.hypot(dx, dy) || 0.01;
            if (dist >= PART_REACH) continue;
            const further = (PART_REACH - dist) * PART_SHARE / dist;
            leaf.x += dx * further;
            leaf.y += dy * further * FLAT;
        }
        return leaf;
    }

    // Stepping up to a tuning fork rings it
    function listenForSteps(forks, people) {
        for (const d of forks) {
            const key = `${d.x},${d.y}`;
            const inside = people.filter(p => p.x > d.x - 0.5 && p.x < d.x + d.width - 0.5 && p.y > d.y - 0.5 && p.y < d.y + d.depth - 0.5);
            const before = rung.get(key);
            const by = inside.length > 0;
            const rings = by && before && !before.by;
            rung.set(key, { by, at: rings ? performance.now() : before?.at ?? -1e9 });
            if (rings && inside.some(p => p.isDwarf)) window.Sound.play('fork');
        }
    }

    const onGrid = squares => Math.round(squares * ART_PER_SQUARE) / ART_PER_SQUARE;

    // The leaves over `patterns` ({ x, y, width, depth, motion, count }, from decor.js), in two
    // goes: those further off than whoever stands among them, before the characters are drawn,
    // then with `near` those nearer to us. `people` is where everyone is, { x, y, isDwarf };
    // `chance(x, y, salt)` a number from 0 to 1 for a square; `drawLeaf(look, x, y)` draws a leaf
    // with its middle on (x, y).
    function draw(ctx, near, patterns, people, chance, toScreen, square, drawLeaf) {
        if (!near) listenForSteps(patterns.filter(d => d.motion === 'ripple'), people);
        ctx.save();
        ctx.fillStyle = SHADOW;
        const art = square / ART_PER_SQUARE;
        for (const d of patterns) {
            const motion = MOTIONS[d.motion];
            if (!motion) continue;
            for (let i = 0; i < d.count; i++) {
                const own = salt => chance(d.x * 64 + i, d.y, salt);
                const leaf = motion(d, i, d.count, own);
                if (!!leaf.near !== near) continue;
                if (d.motion !== 'circle') parted(leaf, people);
                const x = onGrid(leaf.x);
                const shadow = toScreen(x, onGrid(leaf.y));
                ctx.fillRect(shadow.x - 2 * art, shadow.y, 4 * art, art);
                drawLeaf(Math.floor(own(9) * 1000), x, onGrid(leaf.y - leaf.up));
            }
        }
        ctx.restore();
    }

    window.HangingLeaves = { draw };
})();
