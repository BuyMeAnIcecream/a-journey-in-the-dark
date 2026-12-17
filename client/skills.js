// The dwarves' skills on the keyboard: Q tosses, E gets a shoulder slam ready and the next
// direction key charges that way. See docs/design/skills.md.
//
// The server decides who flies, where they land and what a slam hits; the client only picks
// the slam's direction. While a slam waits for one, four arrows pulse round our dwarf and
// the key hint says how to cancel (E again, or Esc). The arrows don't guess where the charge
// would end: what's walkable is the server's call.
//
// Stunned monsters get little stars circling their heads, on the UI canvas like the sleep
// marks, so the dark doesn't hide them.
(function () {
    const TOSS_KEY = 'q';
    const SLAM_KEY = 'e';
    const DIRECTIONS = {
        ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
        w: 'up', s: 'down', a: 'left', d: 'right',
    };
    const ARROW_COLOR = '#ffd23f';
    const PULSE_MS = 700;
    const STAR_COLOR = '#ffe680';
    const STAR_MS = 1100;   // one turn of the stars round a stunned head

    let aiming = false;

    function me(gameState, myPlayerId) {
        return gameState && gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    }

    // A slam waiting for a direction is dropped once we've fallen or the depth changed
    function update(gameState, myPlayerId) {
        if (aiming && !me(gameState, myPlayerId)) aiming = false;
    }

    function isAiming() {
        return aiming;
    }

    // A key for the skills. `canAct`: it's our move. `use(command)` sends a skill. Returns true
    // if the key was the skills' to handle. A held key never fires a skill: only a fresh press
    // does, so a dwarf walking with a held arrow can't slam by accident.
    function handleKey(e, gameState, myPlayerId, canAct, use) {
        const key = (e.key || '').toLowerCase();
        const dwarf = me(gameState, myPlayerId);
        if (aiming) {
            const direction = DIRECTIONS[e.key] || DIRECTIONS[key];
            if (key === SLAM_KEY || e.key === 'Escape') {
                if (!e.repeat) aiming = false;
            } else if (direction && !e.repeat) {
                aiming = false;
                if (canAct) use({ action: 'slam', direction });
            } else if (key === TOSS_KEY && !e.repeat) {
                aiming = false;
                return handleKey(e, gameState, myPlayerId, canAct, use);
            }
            return true;  // nothing else happens while the slam waits for a way to go
        }
        if (key === TOSS_KEY) {
            if (!e.repeat && dwarf && canAct && !dwarf.toss_cooldown) use({ action: 'toss' });
            return true;
        }
        if (key === SLAM_KEY) {
            if (!e.repeat && dwarf && canAct && !dwarf.slam_cooldown) aiming = true;
            return true;
        }
        return false;
    }

    // What the key hint says about the skills: while aiming, how to pick a way or cancel;
    // otherwise each skill's key, greyed with the rounds left while it cools down.
    // Each part: { keys: [...], label, unavailable, note }
    function hint(gameState, myPlayerId) {
        if (aiming) {
            return [
                { keys: ['W', 'A', 'S', 'D'], label: 'or arrows: Shoulder slam that way' },
                { keys: ['E', 'Esc'], label: 'Cancel' },
            ];
        }
        const dwarf = me(gameState, myPlayerId);
        if (!dwarf) return [];
        const part = (key, label, cooldown) => ({
            keys: [key],
            label,
            unavailable: cooldown > 0,
            note: cooldown > 0 ? `in ${cooldown}` : null,
        });
        return [
            part('Q', 'Toss', dwarf.toss_cooldown || 0),
            part('E', 'Slam', dwarf.slam_cooldown || 0),
        ];
    }

    // The arrows round our dwarf at `square` while the slam waits, and the stars over every
    // stunned monster in view. On the UI canvas, in game pixels.
    function draw(ctx, gameState, toScreen, inView, tile, square) {
        const t = performance.now();
        ctx.save();
        if (aiming && square) drawArrows(ctx, toScreen(square.x, square.y), tile, t);
        for (const entity of gameState.entities) {
            if (entity.stunned && inView(entity.x, entity.y)) drawStars(ctx, toScreen(entity.x, entity.y), tile, t);
        }
        ctx.restore();
    }

    function drawArrows(ctx, at, tile, t) {
        const cx = at.x + tile / 2;
        const cy = at.y + tile / 2;
        const pulse = (Math.sin((t / PULSE_MS) * Math.PI * 2) + 1) / 2;
        const reach = tile * 0.62 + pulse * 2;
        ctx.fillStyle = ARROW_COLOR;
        ctx.strokeStyle = '#000000';
        ctx.lineWidth = 1.5;
        ctx.lineJoin = 'round';
        ctx.globalAlpha = 0.65 + 0.35 * pulse;
        for (const [dx, dy] of [[0, -1], [0, 1], [-1, 0], [1, 0]]) {
            const tipX = cx + dx * (reach + 5);
            const tipY = cy + dy * (reach + 5);
            const baseX = cx + dx * reach;
            const baseY = cy + dy * reach;
            ctx.beginPath();
            ctx.moveTo(tipX, tipY);
            ctx.lineTo(baseX - dy * 5, baseY + dx * 5);
            ctx.lineTo(baseX + dy * 5, baseY - dx * 5);
            ctx.closePath();
            ctx.stroke();
            ctx.fill();
        }
        ctx.globalAlpha = 1;
    }

    // Three little stars going round above the head
    function drawStars(ctx, at, tile, t) {
        const cx = at.x + tile / 2;
        const cy = at.y + 3;
        ctx.fillStyle = STAR_COLOR;
        for (let i = 0; i < 3; i++) {
            const angle = (t / STAR_MS) * Math.PI * 2 + (i * Math.PI * 2) / 3;
            const x = Math.round(cx + Math.cos(angle) * 7);
            const y = Math.round(cy + Math.sin(angle) * 2.5);
            ctx.globalAlpha = Math.sin(angle) > 0 ? 1 : 0.55;  // the far side of the circle is dimmer
            ctx.fillRect(x - 1, y, 3, 1);
            ctx.fillRect(x, y - 1, 1, 3);
        }
        ctx.globalAlpha = 1;
    }

    window.Skills = { update, handleKey, hint, draw, isAiming };
})();
