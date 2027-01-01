// Hit effects, in the game's "figurine" style: characters are never animated frame by
// frame, they are moved and tipped like miniatures on a board.
//
// - The attacker lunges a few pixels toward the target and tips forward, then settles back.
// - The target flashes white, rocks back with a small shake and tilts away from the blow.
// - A spark bursts on the target's square, and the damage floats up from it.
//   Crits are gold and bigger. A kill leaves a puff of dust where the target stood.
//
// The server reports each blow as a combat message with attacker_id, target_id,
// target_pos, damage, is_crit and target_died. Several blows in one update (your swing,
// then the monster's reply) play one after another; a monster's blow can instead be given
// its own start time, to land in step with its moves (see monster_steps.js).
//
// Picking up gold (a Loot message) floats a gold "+N" and a coin up from the square.
//
// A level up (a LevelUp message) makes the dwarf hop like a lifted figurine, rings the
// square with light, and floats "LEVEL UP" up from it.
//
// What items do (a message with an `effect`, docs/design/items.md) floats its number or word
// in its own colour right after the blow that caused it: burns, bleeds, blasts, zaps, quills,
// frost, a canary's save, a tooth's heal, an item picked up. A glass of milk's spilled blow
// still lunges but lands as "Spilled!" with no flash.
//
// A dwarf punching through a cracked wall is a blow with nobody on the end of it: the dwarf
// lunges, and as the fist lands the wall bursts into flying chips and grit, "CRUNCH" pops up and
// the view gives a short jolt along the punch (shake()). Cutting through a hollow bush plays the
// same way, with leaves for chips and a "SNIP" (see WALL_BREAKS).
//
// Beating a wardrum pops "BOOM" over it and rolls two rings of sound out across the room.
//
// A goblin slinger's blow comes from afar: it leans into the throw, a stone arcs across to the
// dwarf, and the blow lands when the stone gets there (its flight time comes from MonsterSteps).
// A spiky flower's seed flies the same way, in its own colour and with a trail behind it.
//
// A corrupt tree's sweep is one swing over several squares (addSweep): the tree leans into it once,
// and every square it marked breaks up at the same moment, with anyone still on it taking a blow.
//
// A brass gardener's charge has no swing at all: each blow lands as it gets to that square.
(function () {
    const LUNGE_MS = 240;        // attacker out and back
    const STAGGER_MS = 280;      // gap between blows that arrive in the same update
    const CONTACT = 0.5;         // the blow lands halfway through the lunge
    const RECOIL_MS = 280;       // target flash, shake and tilt
    const SPARK_MS = 220;
    const NUMBER_MS = 900;
    const PUFF_MS = 450;
    const POP_MS = 1000;         // "+N" when gold is picked up
    const GOLD = '#ffd23f';
    const LEVEL_MS = 1500;       // the whole level-up celebration
    const LEVEL_HOP_MS = 420;    // the dwarf's hop at the start of it
    const LEVEL_HOP_PX = 9;
    const LEVEL_RING_MS = 650;
    const LEVEL_COLOR = '#b9a3ff';

    const EFFECT_MS = 900;       // an effect's number or word
    const EFFECT_GAP_MS = 130;   // between effects that follow one blow
    const BLAST_MS = 380;
    const BOLT_MS = 220;
    const FROST_MS = 500;
    const RUBBLE_MS = 700;
    const DRUM_MS = 900;         // a wardrum's two rings of sound rolling out
    const SHAKE_MS = 220;        // the view's jolt as a wall gives way
    // How each effect's words look. `plus`: a heal, shown as +N. `big`: a bigger word.
    const EFFECT_STYLE = {
        burn: { color: '#ff9a3c' },
        ignite: { color: '#ff9a3c' },
        bleed: { color: '#ff4d5e' },
        bleeding: { color: '#ff4d5e' },
        chop: { color: '#ff4d5e', big: true },
        blast: { color: '#ffb347' },
        explosion: { color: '#ffcf5c', big: true },
        zap: { color: '#9fd8ff' },
        thorns: { color: '#d8c27a' },
        frost: { color: '#bfe8ff' },
        canary: { color: '#ffe34d', big: true },
        heal: { color: '#7fe08a', plus: true },
        item: { color: '#ffd23f' },
        wake: { color: '#ffe680', big: true },
        aggro: { color: '#ffe680', big: true },
        stun: { color: '#ffe680', big: true },
        drum: { color: '#ff4a1c', big: true },
        sweep_warning: { color: '#a8e04a', big: true },
        howl: { color: '#a8e04a', big: true },
        shears_open: { color: '#a8e04a', big: true },
        jam: { color: '#ffe680', big: true },
        charge_warning: { color: '#ff4a1c', big: true },
    };
    // What the paving does where a trunk comes down on it
    const SWEEP_BREAK = { chips: ['#9c7678', '#7e5a64', '#552c48', '#a8e04a'], count: 9, cloud: '#7e5a64', shake: 1 };
    const FLURRY_APART_PX = 11;  // the numbers of blows in quick succession stand side by side

    // What a wall does when a dwarf breaks through it, by the blow's effect: the colour of its
    // word, what flies out of it (`flutter`: it drifts down like leaves rather than dropping
    // like stone), the cloud behind that, and how hard the view jolts, in game pixels
    const WALL_BREAKS = {
        crumble: { word: '#e6bdb4', chips: ['#e6bdb4', '#a6667e', '#a6667e'], count: 10, cloud: '#b8b0a0', shake: 2 },
        snip: { word: '#e2b27c', chips: ['#e2b27c', '#cc8e40', '#a8682a', '#cc8e40', '#6e3e1e'], count: 18, flutter: true, shake: 1 },
        hack: { word: '#d8c27a', chips: ['#6a3a58', '#4a2238', '#6a3a58', '#a8e04a'], count: 14, flutter: true, shake: 1 },
    };

    const STONE_LIFT_PX = 6;     // how high a thrown stone arcs
    const STONE = '#9a9388';
    const STONE_LIGHT = '#c9c2b4';
    const SEED_LIGHT = '#e4ff9a';

    const LUNGE_PX = 8;
    const LUNGE_TILT = 0.21;     // radians, about 12 degrees
    const RECOIL_PX = 3;
    const RECOIL_TILT = 0.16;

    // Each blow: { attackerId, targetId, dir: {x, y}, pos: {x, y}, damage, crit, died, start }
    let blows = [];
    // Each gold pickup: { pos: {x, y}, amount, start }
    let pops = [];
    // Each level up: { entityId, pos: {x, y}, level, start }
    let ups = [];
    // Each item effect: { kind, pos: {x, y}, targetId, text, color, big, hurt, died, start, row }
    // (row: how many other words were already rising from that square, to stack above them)
    let effects = [];
    // Called with (message, when it lands as a performance.now() time) for each blow queued,
    // so a sound can land with it
    let onBlow = null;
    // Nothing new starts before this: a skill's blows wait for the dwarf to land (holdUntil)
    let notBefore = 0;

    function now() {
        return performance.now();
    }

    function sign(n) {
        return n > 0 ? 1 : n < 0 ? -1 : 0;
    }

    // When the next unscheduled blow may start: after any blows still playing, so a fast
    // exchange doesn't overlap
    function queueEnd() {
        return Math.max(now(), notBefore, ...blows.map(b => b.start + STAGGER_MS), ...effects.map(e => e.start + EFFECT_GAP_MS));
    }

    // Start nothing queued from now on before `t`: a tossed dwarf's or a dashing one's blows
    // land when they get there
    function holdUntil(t) {
        notBefore = t;
    }

    // Queue the blows in this update's messages. Returns true if there is anything to play.
    // `scheduleFor(message)` may give a blow its own { start, from } (a monster's blow,
    // timed to its steps by MonsterSteps); the others play one after another from now.
    function add(messages, entities, scheduleFor = () => null) {
        if (!messages) return false;
        const byId = new Map((entities || []).map(e => [e.id, e]));
        let start = queueEnd();
        const landingAt = start;
        let added = false;
        for (const m of messages) {
            // A wall punched through has a place but nobody to hit
            if (!m.attacker_id || !m.target_pos) continue;
            const pos = { x: m.target_pos[0], y: m.target_pos[1] };
            const scheduled = scheduleFor(m);
            // A toss's landing or a slam's ram: no swing, the hit lands the moment the body
            // arrives (all of a landing's hits at once)
            const landing = m.effect === 'landing' || m.effect === 'ram';
            // A blow that's part of a bigger move has no swing of its own, only a moment it lands:
            // a sweep's all as the trunk does (its swing is addSweep's), a charge's as it gets there
            const landsWith = scheduled ? scheduled.landsWith : undefined;
            const swept = landsWith !== undefined;
            const attacker = scheduled ? scheduled.from : byId.get(m.attacker_id);
            const dir = attacker && !landing ? { x: sign(pos.x - attacker.x), y: sign(pos.y - attacker.y) } : { x: 0, y: 0 };
            const blow = {
                landing: landing || swept,
                shift: scheduled && scheduled.flurry ? (scheduled.flurry - 2) * FLURRY_APART_PX : 0,
                attackerId: m.attacker_id,
                targetId: m.target_id,
                dir,
                pos,
                damage: m.damage,
                crit: m.is_crit === true,
                died: m.target_died === true,
                spilled: m.effect === 'spilled',
                wall: WALL_BREAKS[m.effect] || null,
                floatText: m.float_text || null,
                start: swept ? landsWith : scheduled ? scheduled.start : landing ? landingAt : start,
                // A throw: where the stone flies from, and how long it's in the air
                stone: scheduled && scheduled.flight ? { from: scheduled.from, flight: scheduled.flight, color: scheduled.color } : null,
            };
            blows.push(blow);
            // When it lands, so what it set off can follow it (addEffects), and its sound with it
            m._contact = contactTime(blow);
            if (onBlow) onBlow(m, m._contact);
            added = true;
            if (!scheduled && !landing) start += STAGGER_MS;
        }
        return added;
    }

    // When a swing begun at `start` lands
    function landsAt(start) {
        return start + LUNGE_MS * CONTACT;
    }

    // Monster `attackerId`, standing at `from`, brings its trunk across `squares` ([x, y], the one
    // in front of it first), whoever is there
    function addSweep(attackerId, from, squares, start) {
        squares.forEach(([x, y], i) => blows.push({
            landing: i > 0,
            attackerId: i === 0 ? attackerId : null,
            targetId: null,
            dir: { x: sign(squares[0][0] - from.x), y: sign(squares[0][1] - from.y) },
            pos: { x, y },
            damage: null,
            wall: SWEEP_BREAK,
            start: i === 0 ? start : landsAt(start),
        }));
    }

    // Queue what items did, in message order: each right after the blow before it (or now),
    // a beat apart, and none before `from`. Call after add() has scheduled those blows.
    // Returns true if any.
    function addEffects(messages, from = 0) {
        let cursor = Math.max(now(), from, notBefore);
        let last = -Infinity;
        let added = false;
        for (const m of messages || []) {
            if (m._contact != null) {
                cursor = Math.max(cursor, m._contact);
                continue;
            }
            if (!m.effect || !m.target_pos || m.attacker_id) continue;
            if (m.float_text == null && m.damage == null) continue;  // only for the log (a toss)
            const style = EFFECT_STYLE[m.effect] || { color: '#ffffff' };
            const start = Math.max(cursor, last + EFFECT_GAP_MS);
            last = start;
            const number = m.damage != null ? (style.plus ? `+${m.damage}` : `${m.damage}`) : null;
            // Words that pop on one square close together stack upward instead of overlapping
            const row = Math.min(3, effects.filter(o => o.pos.x === m.target_pos[0] && o.pos.y === m.target_pos[1]
                && start - o.start < EFFECT_MS * 0.6).length);
            effects.push({
                row,
                kind: m.effect,
                pos: { x: m.target_pos[0], y: m.target_pos[1] },
                targetId: m.target_id,
                text: m.float_text || number,
                color: style.color,
                big: !!style.big,
                hurt: m.damage != null && !style.plus,
                died: m.target_died === true,
                start,
            });
            added = true;
        }
        return added;
    }

    // Queue a "+N" for each gold pickup in this update's messages. Returns true if any.
    function addLoot(messages) {
        let added = false;
        for (const m of messages || []) {
            if (m.message_type !== 'Loot' || !m.target_pos || !m.damage) continue;
            pops.push({ pos: { x: m.target_pos[0], y: m.target_pos[1] }, amount: m.damage, start: now() });
            added = true;
        }
        return added;
    }

    // Queue a celebration for each level up in this update's messages, starting at `start`
    // (after the blow that earned it). Several level ups at once for one dwarf play once.
    // Returns true if any.
    function addLevelUps(messages, start = now()) {
        let added = false;
        const seen = new Set();
        for (const m of messages || []) {
            if (m.message_type !== 'LevelUp' || !m.target_id || !m.target_pos) continue;
            if (seen.has(m.target_id)) {
                // Two levels in one go: just show the higher one
                const up = ups.find(u => u.entityId === m.target_id && u.start === start);
                if (up) up.level = Math.max(up.level, m.damage);
                continue;
            }
            seen.add(m.target_id);
            ups.push({ entityId: m.target_id, pos: { x: m.target_pos[0], y: m.target_pos[1] }, level: m.damage, start });
            added = true;
        }
        return added;
    }

    // When the blow lands: as a landing body arrives, halfway through a lunge, or as a thrown
    // stone (let go halfway through the lunge) gets there
    function contactTime(b) {
        if (b.landing) return b.start;
        return landsAt(b.start) + (b.stone ? b.stone.flight : 0);
    }

    // A thrown stone on its way: a small pebble arcing from the thrower to where it lands
    function drawStone(ctx, toScreen, tile, b, t) {
        const thrown = b.start + LUNGE_MS * CONTACT;
        const u = (t - thrown) / b.stone.flight;
        if (u < 0 || u >= 1) return;
        const a = toScreen(b.stone.from.x, b.stone.from.y);
        const z = toScreen(b.pos.x, b.pos.y);
        const x = Math.round(a.x + (z.x - a.x) * u + tile / 2);
        const y = Math.round(a.y + (z.y - a.y) * u + tile / 2 - Math.sin(Math.PI * u) * STONE_LIFT_PX);
        if (b.stone.color) {
            ctx.fillStyle = b.stone.color;
            ctx.save();
            for (const behind of [1, 2, 3]) {
                ctx.globalAlpha = 0.6 - behind * 0.15;
                ctx.fillRect(x - 1 - Math.round((z.x - a.x) * behind * 0.05), y - 1 - Math.round((z.y - a.y) * behind * 0.05), 2, 2);
            }
            ctx.restore();
        }
        ctx.fillStyle = b.stone.color || STONE;
        ctx.fillRect(x - 1, y - 1, 3, 3);
        ctx.fillStyle = b.stone.color ? SEED_LIGHT : STONE_LIGHT;
        ctx.fillRect(x - 1, y - 1, 1, 1);
    }

    function endTime(b) {
        return contactTime(b) + Math.max(NUMBER_MS, PUFF_MS, RECOIL_MS);
    }

    function active(t = now()) {
        blows = blows.filter(b => t < endTime(b));
        pops = pops.filter(p => t < p.start + POP_MS);
        ups = ups.filter(u => t < u.start + LEVEL_MS);
        effects = effects.filter(e => t < e.start + EFFECT_MS);
        return blows.length > 0 || pops.length > 0 || ups.length > 0 || effects.length > 0;
    }

    // How to draw one character right now: offset in pixels, how high it is lifted off the
    // floor (its shadow stays down), tilt in radians (around its feet) and how white it
    // flashes (0 to 1)
    function pose(entityId, t = now()) {
        const p = { dx: 0, dy: 0, lift: 0, angle: 0, flash: 0 };
        for (const b of blows) {
            if (b.attackerId === entityId && !b.landing) {
                const u = (t - b.start) / LUNGE_MS;
                if (u > 0 && u < 1) {
                    const out = Math.sin(Math.PI * u);  // 0 -> 1 -> 0
                    p.dx += b.dir.x * LUNGE_PX * out;
                    p.dy += b.dir.y * LUNGE_PX * out;
                    // Tip toward the target; straight up or down still leans a little forward
                    p.angle += (b.dir.x || (b.dir.y ? 0.5 : 0)) * LUNGE_TILT * out;
                }
            }
            if (b.targetId === entityId && !b.spilled) {
                const u = (t - contactTime(b)) / RECOIL_MS;
                if (u > 0 && u < 1) {
                    const fade = 1 - u;
                    const shake = Math.sin(u * Math.PI * 5) * 1.5 * fade;
                    p.dx += b.dir.x * RECOIL_PX * fade + shake;
                    p.dy += b.dir.y * RECOIL_PX * fade;
                    p.angle += (b.dir.x || 0.5) * RECOIL_TILT * fade;
                    p.flash = Math.max(p.flash, u < 0.4 ? 1 : fade);
                }
            }
        }
        // Item damage: a quick flash and shiver, no push (it doesn't come from a direction)
        for (const e of effects) {
            if (e.targetId !== entityId || !e.hurt) continue;
            const u = (t - e.start) / RECOIL_MS;
            if (u > 0 && u < 1) {
                const fade = 1 - u;
                p.dx += Math.sin(u * Math.PI * 5) * fade;
                p.flash = Math.max(p.flash, u < 0.3 ? 0.8 : 0.8 * fade);
            }
        }
        // A level up lifts the dwarf off the board like a figurine and sets it back down
        for (const up of ups) {
            if (up.entityId !== entityId) continue;
            const u = (t - up.start) / LEVEL_HOP_MS;
            if (u > 0 && u < 1) p.lift += LEVEL_HOP_PX * Math.sin(Math.PI * u);
        }
        return p;
    }

    // Sparks, dust and the level-up ring, drawn over the characters on the game canvas.
    // toScreen(x, y) gives a map square's top-left corner on the canvas.
    function drawOverlays(ctx, toScreen, tile, t = now()) {
        for (const b of blows) {
            if (b.stone) drawStone(ctx, toScreen, tile, b, t);
            const u0 = t - contactTime(b);
            if (u0 < 0) continue;
            const { x, y } = toScreen(b.pos.x, b.pos.y);
            const cx = x + tile / 2;
            const cy = y + tile / 2;
            ctx.save();

            // Spark: short lines bursting out from the point of impact
            if (u0 < SPARK_MS && !b.spilled) {
                const u = u0 / SPARK_MS;
                const rays = b.crit ? 8 : 5;
                const inner = 3 + u * (b.crit ? 10 : 7);
                const outer = inner + (b.crit ? 7 : 5) * (1 - u);
                ctx.strokeStyle = b.crit ? '#ffd23f' : '#ffffff';
                ctx.globalAlpha = 1 - u * 0.6;
                ctx.lineWidth = b.crit ? 2 : 1.5;
                ctx.beginPath();
                for (let i = 0; i < rays; i++) {
                    const a = (i / rays) * Math.PI * 2 + 0.4;
                    ctx.moveTo(cx + Math.cos(a) * inner, cy + Math.sin(a) * inner);
                    ctx.lineTo(cx + Math.cos(a) * outer, cy + Math.sin(a) * outer);
                }
                ctx.stroke();
            }

            if (b.wall && u0 < RUBBLE_MS) drawRubble(ctx, cx, cy, tile, u0 / RUBBLE_MS, b.wall);

            // Dust where a killed character stood
            if (b.died && u0 < PUFF_MS) {
                const u = u0 / PUFF_MS;
                ctx.globalAlpha = 0.8 * (1 - u);
                ctx.fillStyle = '#b8b0a0';
                for (let i = 0; i < 8; i++) {
                    const a = (i / 8) * Math.PI * 2;
                    const r = 4 + u * 12;
                    const s = 3 * (1 - u) + 1;
                    ctx.fillRect(Math.round(cx + Math.cos(a) * r - s / 2), Math.round(cy + 6 + Math.sin(a) * r * 0.5 - s / 2), s, s);
                }
            }

            ctx.restore();
        }
        drawLevelUps(ctx, toScreen, tile, t);
        drawEffects(ctx, toScreen, tile, t);
    }

    // Bits of a broken wall flying out of it and falling, stone chips in a cloud of grit or
    // leaves. `u` runs from 0 to 1 over the burst; `look` is one of WALL_BREAKS.
    function drawRubble(ctx, cx, cy, tile, u, look) {
        ctx.globalAlpha = 1 - u;
        for (let i = 0; i < look.count; i++) {
            const a = (i / look.count) * Math.PI * 2 + 0.3;
            const r = 3 + (look.flutter ? Math.sqrt(u) * (0.5 + (i % 3) * 0.2) : u * 0.7) * tile;
            const sway = look.flutter ? Math.sin(u * 9 + i) * 3 : 0;
            ctx.fillStyle = look.chips[i % look.chips.length];
            const s = i % 2 ? 3 : 2;
            ctx.fillRect(Math.round(cx + Math.cos(a) * r + sway), Math.round(cy + Math.sin(a) * r * 0.6 + u * u * 10), s, s);
        }
        if (!look.cloud) return;
        ctx.globalAlpha = 0.5 * (1 - u);
        ctx.fillStyle = look.cloud;
        ctx.beginPath();
        ctx.arc(cx, cy, 5 + u * tile * 0.5, 0, Math.PI * 2);
        ctx.fill();
    }

    // Whether message `m` is a dwarf breaking through a wall
    function breaksWall(m) {
        return m.effect in WALL_BREAKS;
    }

    // How far to jolt the whole view right now, in whole game pixels: a wall giving way under a
    // punch shakes it along the punch, fading fast. `seen(x, y)` says whether a square is on
    // screen; a wall broken out of sight shakes nothing.
    function shake(seen, t = now()) {
        const jolt = { dx: 0, dy: 0 };
        for (const b of blows) {
            if (!b.wall || !seen(b.pos.x, b.pos.y)) continue;
            const u = (t - contactTime(b)) / SHAKE_MS;
            if (u < 0 || u >= 1) continue;
            const swing = Math.sin(u * Math.PI * 7) * b.wall.shake * (1 - u);
            jolt.dx += Math.round(swing * (b.dir.x || 0.5));
            jolt.dy += Math.round(swing * (b.dir.y || 0.5));
        }
        return jolt;
    }

    // Whether the wall at (x, y) is still standing, waiting for the fist on its way to it
    function wallStanding(x, y, t = now()) {
        return blows.some(b => b.wall && b.pos.x === x && b.pos.y === y && t < contactTime(b));
    }

    // The pictures that go with item effects: a blast's ring, a lightning bolt, a ring of frost,
    // a drum's rings of sound, canary feathers, and dust where item damage killed
    function drawEffects(ctx, toScreen, tile, t) {
        for (const e of effects) {
            const u0 = t - e.start;
            if (u0 < 0) continue;
            const { x, y } = toScreen(e.pos.x, e.pos.y);
            const cx = x + tile / 2;
            const cy = y + tile / 2;
            ctx.save();
            if (e.kind === 'explosion' && u0 < BLAST_MS) {
                // A flash and a ring reaching the tiles around
                const u = u0 / BLAST_MS;
                ctx.globalAlpha = 1 - u;
                ctx.fillStyle = '#fff2b0';
                ctx.beginPath();
                ctx.arc(cx, cy, 6 + 10 * (1 - u), 0, Math.PI * 2);
                ctx.fill();
                ctx.strokeStyle = '#ff9a3c';
                ctx.lineWidth = 3 * (1 - u) + 1;
                ctx.beginPath();
                ctx.arc(cx, cy, 6 + u * tile * 1.4, 0, Math.PI * 2);
                ctx.stroke();
            } else if (e.kind === 'zap' && u0 < BOLT_MS) {
                // A bolt from above, jagged, striking the square
                const u = u0 / BOLT_MS;
                ctx.globalAlpha = 1 - u;
                ctx.strokeStyle = '#e6f6ff';
                ctx.lineWidth = 2;
                ctx.beginPath();
                ctx.moveTo(cx + 4, y - tile);
                ctx.lineTo(cx - 3, y - tile / 2);
                ctx.lineTo(cx + 3, y - 4);
                ctx.lineTo(cx - 2, y + 6);
                ctx.lineTo(cx, cy);
                ctx.stroke();
                ctx.strokeStyle = '#7cc8ff';
                ctx.lineWidth = 1;
                ctx.stroke();
            } else if (e.kind === 'frost' && u0 < FROST_MS) {
                const u = u0 / FROST_MS;
                ctx.globalAlpha = 1 - u;
                ctx.strokeStyle = '#bfe8ff';
                ctx.lineWidth = 1.5;
                ctx.beginPath();
                ctx.arc(cx, cy, 6 + u * tile * 1.3, 0, Math.PI * 2);
                ctx.stroke();
                ctx.fillStyle = '#ffffff';
                for (let i = 0; i < 8; i++) {
                    const a = (i / 8) * Math.PI * 2 + u;
                    const r = 6 + u * tile * 1.3;
                    ctx.fillRect(Math.round(cx + Math.cos(a) * r) - 1, Math.round(cy + Math.sin(a) * r) - 1, 2, 2);
                }
            } else if (e.kind === 'drum' && u0 < DRUM_MS) {
                // One ring a stroke, the second close behind, out to where the monsters come from
                ctx.strokeStyle = '#ffb54a';
                ctx.lineWidth = 2;
                for (const behind of [0, 0.3]) {
                    const u = (u0 / DRUM_MS - behind) / 0.7;
                    if (u < 0 || u > 1) continue;
                    ctx.globalAlpha = 1 - u;
                    ctx.beginPath();
                    ctx.arc(cx, cy, 8 + u * tile * 4, 0, Math.PI * 2);
                    ctx.stroke();
                }
            } else if (e.kind === 'canary' && u0 < LEVEL_MS) {
                // Yellow feathers drifting down
                const u = u0 / LEVEL_MS;
                ctx.globalAlpha = 1 - u;
                ctx.fillStyle = '#ffe34d';
                for (let i = 0; i < 7; i++) {
                    const side = Math.sin(u * 6 + i) * 6 + (i - 3) * 4;
                    ctx.fillRect(Math.round(cx + side), Math.round(y + 2 + u * 22 + (i % 3) * 3), 3, 2);
                }
            }
            if (e.died && u0 < PUFF_MS) {
                const u = u0 / PUFF_MS;
                ctx.globalAlpha = 0.8 * (1 - u);
                ctx.fillStyle = '#b8b0a0';
                for (let i = 0; i < 8; i++) {
                    const a = (i / 8) * Math.PI * 2;
                    const r = 4 + u * 12;
                    const s = 3 * (1 - u) + 1;
                    ctx.fillRect(Math.round(cx + Math.cos(a) * r - s / 2), Math.round(cy + 6 + Math.sin(a) * r * 0.5 - s / 2), s, s);
                }
            }
            ctx.restore();
        }
    }

    // Where an effect's word sits, `rise` above its square, or null to skip it. A word that
    // popped while another was still rising sits a row above it. A monster can start a fight
    // from one square past the view's edge, so its "!" (spotting you, or waking) is kept inside
    // the view, on its side, to show where the fight comes from; one further off is someone
    // else's fight, far away.
    function wordSpot(e, toScreen, tile, rise) {
        const { x, y } = toScreen(e.pos.x, e.pos.y);
        const spot = { x: x + tile / 2, y: y + 4 - rise - e.row * 12 };
        if (e.kind !== 'aggro' && e.kind !== 'wake') return spot;
        const nearView = x > -2 * tile && x < VIEW_PX + tile && y > -2 * tile && y < VIEW_PX + tile;
        if (!nearView) return null;
        return {
            x: Math.min(Math.max(spot.x, 8), VIEW_PX - 8),
            y: Math.min(Math.max(spot.y, 16), VIEW_PX - 2),
        };
    }

    // Damage numbers, "LEVEL UP" and gold pickups. Drawn on the UI canvas, which sits above
    // the lighting, so the dark never dims them. `headRise(id)` is how far a character's head is
    // above its square: what is about it starts from there.
    function drawText(ctx, toScreen, tile, headRise, t = now()) {
        const scale = ctx.getTransform().a || 1;
        const snap = v => Math.round(v * scale) / scale;  // whole screen pixels: no shimmer
        const outlined = (text, x, y, fill) => {
            ctx.lineJoin = 'round';  // no spikes on the outline's corners
            ctx.lineWidth = 3;
            ctx.strokeStyle = '#000000';
            ctx.strokeText(text, x, y);
            ctx.fillStyle = fill;
            ctx.fillText(text, x, y);
        };

        // Damage number rising from the top of the square
        for (const b of blows) {
            const u0 = t - contactTime(b);
            if (u0 < 0 || u0 >= NUMBER_MS || (b.damage == null && !b.floatText)) continue;
            const { x, y } = toScreen(b.pos.x, b.pos.y);
            const u = u0 / NUMBER_MS;
            const rise = 14 * Math.sin(u * Math.PI / 2);
            ctx.save();
            ctx.globalAlpha = u < 0.6 ? 1 : 1 - (u - 0.6) / 0.4;
            ctx.font = b.crit ? 'bold 14px monospace' : b.wall ? 'bold 13px monospace' : 'bold 11px monospace';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'bottom';
            const words = b.floatText || (b.crit ? `${b.damage}!` : `${b.damage}`);
            const color = b.spilled ? '#f4f8ff' : b.crit ? '#ffd23f' : b.wall ? b.wall.word : '#ffffff';
            outlined(words, snap(x + tile / 2 + (b.shift || 0)), snap(y + 4 - rise - headRise(b.targetId)), color);
            ctx.restore();
        }

        // What items did: their numbers and words rising from the square
        for (const e of effects) {
            const u0 = t - e.start;
            if (u0 < 0 || u0 >= EFFECT_MS || !e.text) continue;
            const u = u0 / EFFECT_MS;
            const rise = 14 * Math.sin(u * Math.PI / 2);
            const spot = wordSpot(e, toScreen, tile, rise + headRise(e.targetId));
            if (!spot) continue;
            ctx.save();
            ctx.globalAlpha = u < 0.6 ? 1 : 1 - (u - 0.6) / 0.4;
            ctx.font = e.big ? 'bold 13px monospace' : 'bold 11px monospace';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'bottom';
            outlined(e.text, snap(spot.x), snap(spot.y), e.color);
            ctx.restore();
        }

        // "LEVEL UP" rising from the top of the square (its ring and motes are in drawOverlays)
        for (const up of ups) {
            const u0 = t - up.start;
            if (u0 < 0 || u0 >= LEVEL_MS) continue;
            const { x, y } = toScreen(up.pos.x, up.pos.y);
            const u = u0 / LEVEL_MS;
            const rise = 18 * Math.sin(Math.min(1, u * 1.6) * Math.PI / 2);
            ctx.save();
            ctx.globalAlpha = u < 0.7 ? 1 : 1 - (u - 0.7) / 0.3;
            ctx.font = 'bold 12px monospace';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'bottom';
            outlined('LEVEL UP', snap(x + tile / 2), snap(y + 2 - rise), LEVEL_COLOR);
            ctx.restore();
        }

        // Gold picked up: a coin and "+N" drifting up from the square, then fading
        for (const p of pops) {
            const u = (t - p.start) / POP_MS;
            if (u < 0 || u >= 1) continue;
            const { x, y } = toScreen(p.pos.x, p.pos.y);
            const baseY = snap(y + 2 - 16 * Math.sin(u * Math.PI / 2));
            const text = `+${p.amount}`;
            ctx.save();
            ctx.globalAlpha = u < 0.6 ? 1 : 1 - (u - 0.6) / 0.4;
            ctx.font = 'bold 12px monospace';
            ctx.textBaseline = 'bottom';
            const width = ctx.measureText(text).width;
            const coinR = 3.5;
            const left = snap(x + tile / 2 - (width + coinR * 2 + 3) / 2);
            // Coin
            ctx.beginPath();
            ctx.arc(left + coinR, baseY - 6, coinR, 0, Math.PI * 2);
            ctx.fillStyle = GOLD;
            ctx.fill();
            ctx.lineWidth = 1.5;
            ctx.strokeStyle = '#7a4d00';
            ctx.stroke();
            // Amount
            ctx.textAlign = 'left';
            outlined(text, left + coinR * 2 + 3, baseY, GOLD);
            ctx.restore();
        }
    }

    // Level up: a ring of light spreading from the dwarf's feet and motes drifting up (the
    // "LEVEL UP" words are drawn by drawText)
    function drawLevelUps(ctx, toScreen, tile, t) {
        for (const up of ups) {
            const u0 = t - up.start;
            if (u0 < 0 || u0 >= LEVEL_MS) continue;
            const { x, y } = toScreen(up.pos.x, up.pos.y);
            const cx = x + tile / 2;
            const feet = y + tile - 3;
            ctx.save();

            if (u0 < LEVEL_RING_MS) {
                const u = u0 / LEVEL_RING_MS;
                ctx.globalAlpha = 1 - u;
                ctx.strokeStyle = LEVEL_COLOR;
                ctx.lineWidth = 2;
                ctx.beginPath();
                ctx.ellipse(cx, feet, 4 + u * 16, (4 + u * 16) * 0.4, 0, 0, Math.PI * 2);
                ctx.stroke();
            }

            // Motes: little squares rising around the dwarf
            const um = u0 / LEVEL_MS;
            ctx.globalAlpha = 1 - um;
            ctx.fillStyle = LEVEL_COLOR;
            for (let i = 0; i < 6; i++) {
                const side = (i % 2 ? 1 : -1) * (5 + (i * 7) % 9);
                const lift = (u0 / 1000) * (18 + i * 4) + i * 3;
                ctx.fillRect(Math.round(cx + side), Math.round(feet - 6 - lift), 2, 2);
            }

            ctx.restore();
        }
    }

    // A white copy of a sprite, for the hit flash (one small canvas, reused)
    const flashCanvas = document.createElement('canvas');
    function whiteSprite(sheet, sx, sy, w, h, alpha) {
        flashCanvas.width = w;
        flashCanvas.height = h;
        const f = flashCanvas.getContext('2d');
        f.imageSmoothingEnabled = false;
        f.clearRect(0, 0, w, h);
        f.drawImage(sheet, sx, sy, w, h, 0, 0, w, h);
        f.globalCompositeOperation = 'source-atop';
        f.fillStyle = `rgba(255, 255, 255, ${alpha})`;
        f.fillRect(0, 0, w, h);
        return flashCanvas;
    }

    function setOnBlow(fn) {
        onBlow = fn;
    }

    window.HitEffects = { holdUntil, add, addSweep, landsAt, addEffects, addLoot, addLevelUps, queueEnd, active, pose, shake, breaksWall, wallStanding, drawOverlays, drawText, whiteSprite, setOnBlow };
})();
