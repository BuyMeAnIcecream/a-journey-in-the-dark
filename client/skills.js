// The dwarves' skills on the keyboard: a dwarf has one skill at a time, learned at a training
// dummy. Q tosses, E gets a shoulder slam ready and the next direction key charges that way;
// each key does nothing for a dwarf who hasn't learned its skill. See docs/design/skills.md.
//
// The status panel's "Skill" row says which skill you have, and what it does.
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
    const KEY_OF = { toss: 'Q', slam: 'E' };
    const DIRECTIONS = {
        ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
        w: 'up', s: 'down', a: 'left', d: 'right',
    };
    const ARROW_COLOR = '#ffd23f';
    const PULSE_MS = 700;
    const STAR_COLOR = '#ffe680';
    const STAR_MS = 1100;   // one turn of the stars round a stunned head

    let aiming = false;
    const skills = new Map();  // skill id -> { name, description }, from game_config.toml

    // The config's game objects: the skills among them give each skill its name and description
    function setObjects(objects) {
        for (const o of objects || []) {
            if (o.object_type === 'skill') skills.set(o.id, { name: o.name, description: o.description || '' });
        }
    }

    function info(id) {
        return skills.get(id) || { name: id, description: '' };
    }

    function me(gameState, myPlayerId) {
        return gameState && gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    }

    // A slam waiting for a direction is dropped once we've fallen, or the dwarf no longer has it
    function update(gameState, myPlayerId) {
        const dwarf = me(gameState, myPlayerId);
        if (aiming && (!dwarf || dwarf.skill !== 'slam')) aiming = false;
        if (dwarf) updatePanel(dwarf);
    }

    // The status panel's "Skill" row. Rebuilt only when the skill changes.
    function updatePanel(dwarf) {
        const el = document.getElementById('skillValue');
        if (!el) return;
        const skill = dwarf.skill || '';
        if (el.dataset.skill === skill) return;
        el.dataset.skill = skill;
        el.innerHTML = '';
        const about = document.createElement('div');
        about.className = 'item-empty';
        if (!skill) {
            about.textContent = 'None yet. Training dummies teach them.';
            el.append(about);
            return;
        }
        const name = document.createElement('div');
        name.textContent = `${info(skill).name} (${KEY_OF[skill]})`;
        about.textContent = info(skill).description;
        el.append(name, about);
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
            }
            return true;  // nothing else happens while the slam waits for a way to go
        }
        if (key === TOSS_KEY && dwarf && dwarf.skill === 'toss') {
            if (!e.repeat && canAct && !dwarf.toss_cooldown) use({ action: 'toss' });
            return true;
        }
        if (key === SLAM_KEY && dwarf && dwarf.skill === 'slam') {
            if (!e.repeat && canAct && !dwarf.slam_cooldown) aiming = true;
            return true;
        }
        return false;
    }

    // What the key hint says about the skill: while aiming, how to pick a way or cancel;
    // otherwise our skill's key, greyed with the rounds left while it cools down.
    // Each part: { keys: [...], label, unavailable, note }
    function hint(gameState, myPlayerId) {
        if (aiming) {
            return [
                { keys: ['W', 'A', 'S', 'D'], label: 'or arrows: Shoulder slam that way' },
                { keys: ['E', 'Esc'], label: 'Cancel' },
            ];
        }
        const dwarf = me(gameState, myPlayerId);
        if (!dwarf || !dwarf.skill) return [];
        const cooldown = (dwarf.skill === 'toss' ? dwarf.toss_cooldown : dwarf.slam_cooldown) || 0;
        return [{
            keys: [KEY_OF[dwarf.skill]],
            label: info(dwarf.skill).name,
            unavailable: cooldown > 0,
            note: cooldown > 0 ? `in ${cooldown}` : null,
        }];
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

    window.Skills = { setObjects, info, update, handleKey, hint, draw, isAiming };
})();
