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
    // Called with (message, when it lands as a performance.now() time) for each blow queued,
    // so a sound can land with it
    let onBlow = null;

    function now() {
        return performance.now();
    }

    function sign(n) {
        return n > 0 ? 1 : n < 0 ? -1 : 0;
    }

    // When the next unscheduled blow may start: after any blows still playing, so a fast
    // exchange doesn't overlap
    function queueEnd() {
        return Math.max(now(), ...blows.map(b => b.start + STAGGER_MS));
    }

    // Queue the blows in this update's messages. Returns true if there is anything to play.
    // `scheduleFor(message)` may give a blow its own { start, from } (a monster's blow,
    // timed to its steps by MonsterSteps); the others play one after another from now.
    function add(messages, entities, scheduleFor = () => null) {
        if (!messages) return false;
        const byId = new Map((entities || []).map(e => [e.id, e]));
        let start = queueEnd();
        let added = false;
        for (const m of messages) {
            if (!m.attacker_id || !m.target_id || !m.target_pos) continue;
            const pos = { x: m.target_pos[0], y: m.target_pos[1] };
            const scheduled = scheduleFor(m);
            const attacker = scheduled ? scheduled.from : byId.get(m.attacker_id);
            const dir = attacker ? { x: sign(pos.x - attacker.x), y: sign(pos.y - attacker.y) } : { x: 0, y: 0 };
            const blow = {
                attackerId: m.attacker_id,
                targetId: m.target_id,
                dir,
                pos,
                damage: m.damage,
                crit: m.is_crit === true,
                died: m.target_died === true,
                start: scheduled ? scheduled.start : start,
            };
            blows.push(blow);
            if (onBlow) onBlow(m, contactTime(blow));
            added = true;
            if (!scheduled) start += STAGGER_MS;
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

    function contactTime(b) {
        return b.start + LUNGE_MS * CONTACT;
    }

    function endTime(b) {
        return contactTime(b) + Math.max(NUMBER_MS, PUFF_MS, RECOIL_MS);
    }

    function active(t = now()) {
        blows = blows.filter(b => t < endTime(b));
        pops = pops.filter(p => t < p.start + POP_MS);
        ups = ups.filter(u => t < u.start + LEVEL_MS);
        return blows.length > 0 || pops.length > 0 || ups.length > 0;
    }

    // How to draw one character right now: offset in pixels, tilt in radians (around its
    // feet) and how white it flashes (0 to 1)
    function pose(entityId, t = now()) {
        const p = { dx: 0, dy: 0, angle: 0, flash: 0 };
        for (const b of blows) {
            if (b.attackerId === entityId) {
                const u = (t - b.start) / LUNGE_MS;
                if (u > 0 && u < 1) {
                    const out = Math.sin(Math.PI * u);  // 0 -> 1 -> 0
                    p.dx += b.dir.x * LUNGE_PX * out;
                    p.dy += b.dir.y * LUNGE_PX * out;
                    // Tip toward the target; straight up or down still leans a little forward
                    p.angle += (b.dir.x || (b.dir.y ? 0.5 : 0)) * LUNGE_TILT * out;
                }
            }
            if (b.targetId === entityId) {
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
        // A level up lifts the dwarf off the board like a figurine and sets it back down
        for (const up of ups) {
            if (up.entityId !== entityId) continue;
            const u = (t - up.start) / LEVEL_HOP_MS;
            if (u > 0 && u < 1) p.dy -= LEVEL_HOP_PX * Math.sin(Math.PI * u);
        }
        return p;
    }

    // Sparks, dust and the level-up ring, drawn over the characters on the game canvas.
    // toScreen(x, y) gives a map square's top-left corner on the canvas.
    function drawOverlays(ctx, toScreen, tile, t = now()) {
        for (const b of blows) {
            const u0 = t - contactTime(b);
            if (u0 < 0) continue;
            const { x, y } = toScreen(b.pos.x, b.pos.y);
            const cx = x + tile / 2;
            const cy = y + tile / 2;
            ctx.save();

            // Spark: short lines bursting out from the point of impact
            if (u0 < SPARK_MS) {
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
    }

    // Damage numbers, "LEVEL UP" and gold pickups. Drawn on the UI canvas, which sits above
    // the lighting, so the dark never dims them.
    function drawText(ctx, toScreen, tile, t = now()) {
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
            if (u0 < 0 || u0 >= NUMBER_MS || b.damage == null) continue;
            const { x, y } = toScreen(b.pos.x, b.pos.y);
            const u = u0 / NUMBER_MS;
            const rise = 14 * Math.sin(u * Math.PI / 2);
            ctx.save();
            ctx.globalAlpha = u < 0.6 ? 1 : 1 - (u - 0.6) / 0.4;
            ctx.font = b.crit ? 'bold 14px monospace' : 'bold 11px monospace';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'bottom';
            outlined(b.crit ? `${b.damage}!` : `${b.damage}`, snap(x + tile / 2), snap(y + 4 - rise),
                b.crit ? '#ffd23f' : '#ffffff');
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
    function whiteSprite(sheet, sx, sy, size, alpha) {
        flashCanvas.width = flashCanvas.height = size;
        const f = flashCanvas.getContext('2d');
        f.imageSmoothingEnabled = false;
        f.clearRect(0, 0, size, size);
        f.drawImage(sheet, sx, sy, size, size, 0, 0, size, size);
        f.globalCompositeOperation = 'source-atop';
        f.fillStyle = `rgba(255, 255, 255, ${alpha})`;
        f.fillRect(0, 0, size, size);
        return flashCanvas;
    }

    function setOnBlow(fn) {
        onBlow = fn;
    }

    window.HitEffects = { add, addLoot, addLevelUps, queueEnd, active, pose, drawOverlays, drawText, whiteSprite, setOnBlow };
})();
