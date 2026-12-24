// The dwarves' skills on the keyboard: a dwarf has one skill at a time, learned at a training
// dummy, and Q uses it, whichever it is: Q tosses, or gets a shoulder slam ready and the next
// direction key charges that way. Q does nothing for a dwarf who hasn't learned one. One key
// for every skill, so learning a new one never means learning a new key. See
// docs/design/skills.md.
//
// The slot under the game view shows your skill: its icon and key, the rounds left while it
// cools down, a gold edge while a slam waits for a direction, and on hover what it does.
//
// The server decides who flies, where they land and what a slam hits; the client only picks
// the slam's direction. While a slam waits for one, four arrows pulse round our dwarf and
// the key hint says how to cancel (Q again, or Esc). The arrows don't guess where the charge
// would end: what's walkable is the server's call.
//
// Stunned monsters get little stars circling their heads, on the UI canvas like the sleep
// marks, so the dark doesn't hide them. The stars stay up until the monster's turn comes round
// and it loses it: it stands still while the others act, then the stars fly apart and fade,
// so you see the stun end.
//
// A monster with its chop ready (the Orc butcher, `chop_ready` from the server) has a glint
// twinkling on its cleaver: its next blow will leave a dwarf bleeding.
(function () {
    const SKILL_KEY = 'q';
    const DIRECTIONS = {
        ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
        w: 'up', s: 'down', a: 'left', d: 'right',
    };
    const ARROW_COLOR = '#ffd23f';
    const PULSE_MS = 700;
    const STAR_COLOR = '#ffe680';
    const STAR_MS = 1100;   // one turn of the stars round a stunned head
    const STARS_HOLD = 0.4; // how much of the skipped turn the stars keep circling before they fly off
    const GLINT_COLOR = '#fff6d8';
    const GLINT_EVERY_MS = 1100;  // a ready cleaver twinkles this often...
    const GLINT_MS = 380;         // ...for this long
    // Where the cleaver's edge is on the butcher's sprite, in game pixels from its square's
    // top-left, with the sprite facing left as drawn (it's mirrored when facing right)
    const BLADE = { x: 4, y: 20 };

    let aiming = false;
    let shownDwarf = null;     // the dwarf the skill slot last showed, to redraw it on a key press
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
        if (dwarf) showSlot(dwarf);
    }

    function cooldownOf(dwarf) {
        return (dwarf.skill === 'toss' ? dwarf.toss_cooldown : dwarf.slam_cooldown) || 0;
    }

    // The skill slot under the view. Rebuilt only when what it shows changes.
    function showSlot(dwarf) {
        shownDwarf = dwarf;
        const el = document.getElementById('skillSlot');
        if (!el) return;
        const skill = dwarf.skill || '';
        const cooldown = skill ? cooldownOf(dwarf) : 0;
        const key = `${skill}|${cooldown}|${aiming}`;
        if (el.dataset.key === key) return;
        el.dataset.key = key;
        el.classList.toggle('learned', !!skill);
        el.classList.toggle('aiming', aiming);
        el.classList.toggle('cooling', cooldown > 0);
        el.replaceChildren();
        el.style.backgroundImage = '';
        const about = document.createElement('div');
        about.className = 'skill-about';
        if (!skill) {
            el.append('No skill', about);
            about.textContent = 'Training dummies teach them, for a little gold.';
            return;
        }
        // Drawn half as big again as in the game, like the items
        showSprite(el, getSpriteInfo(skill), MENU_ICON_ZOOM, 6, 6);
        const badge = document.createElement('kbd');
        badge.textContent = SKILL_KEY.toUpperCase();
        const name = document.createElement('b');
        name.textContent = info(skill).name;
        about.append(name, info(skill).description);
        el.append(badge, about);
        if (cooldown > 0) {
            const wait = document.createElement('span');
            wait.className = 'skill-wait';
            wait.textContent = cooldown;
            el.append(wait);
        }
    }

    function isAiming() {
        return aiming;
    }

    // A key for the skills. `canAct`: it's our move. `use(command)` sends a skill. Returns true
    // if the key was the skills' to handle. A held key never fires a skill: only a fresh press
    // does, so a dwarf walking with a held arrow can't slam by accident.
    function handleKey(e, gameState, myPlayerId, canAct, use) {
        const wasAiming = aiming;
        const handled = skillKey(e, gameState, myPlayerId, canAct, use);
        if (aiming !== wasAiming && shownDwarf) showSlot(shownDwarf);
        return handled;
    }

    function skillKey(e, gameState, myPlayerId, canAct, use) {
        const key = gameKey(e);
        const dwarf = me(gameState, myPlayerId);
        if (aiming) {
            const direction = DIRECTIONS[key];
            if (key === SKILL_KEY || key === 'Escape') {
                if (!e.repeat) aiming = false;
            } else if (direction && !e.repeat) {
                aiming = false;
                if (canAct) use({ action: 'slam', direction });
            }
            return true;  // nothing else happens while the slam waits for a way to go
        }
        if (key !== SKILL_KEY || !dwarf || !dwarf.skill) return false;
        if (dwarf.skill === 'toss' && !e.repeat && canAct && !dwarf.toss_cooldown) use({ action: 'toss' });
        if (dwarf.skill === 'slam' && !e.repeat && canAct && !dwarf.slam_cooldown) aiming = true;
        return true;
    }

    // What the key hint says about the skill: while aiming, how to pick a way or cancel;
    // otherwise our skill's key, greyed with the rounds left while it cools down.
    // Each part: { keys: [...], label, unavailable, note }
    function hint(gameState, myPlayerId) {
        if (aiming) {
            return [
                { keys: ['W', 'A', 'S', 'D'], label: 'or arrows: Shoulder slam that way' },
                { keys: [SKILL_KEY.toUpperCase(), 'Esc'], label: 'Cancel' },
            ];
        }
        const dwarf = me(gameState, myPlayerId);
        if (!dwarf || !dwarf.skill) return [];
        const cooldown = cooldownOf(dwarf);
        return [{
            keys: [SKILL_KEY.toUpperCase()],
            label: info(dwarf.skill).name,
            unavailable: cooldown > 0,
            note: cooldown > 0 ? `in ${cooldown}` : null,
        }];
    }

    // The arrows round our dwarf at `square` while the slam waits, the stars over every
    // stunned monster in view and the glint on every ready cleaver. On the UI canvas, in game pixels.
    // `headRise(id)` is how far a monster's head is above its square.
    function draw(ctx, gameState, toScreen, inView, tile, square, headRise) {
        const t = performance.now();
        ctx.save();
        if (aiming && square) drawArrows(ctx, toScreen(square.x, square.y), tile, t);
        for (const entity of gameState.entities) {
            // The server ends a stun in the round the monster loses its turn, so the update can
            // arrive with it over: the stars stay until that skipped turn has played
            const skipped = window.MonsterSteps.skippedTurn(entity.id, t);
            if (!entity.stunned && !skipped && !entity.chop_ready) continue;
            const pose = window.MonsterSteps.pose(entity.id, t);
            const at = pose || entity;
            if (!inView(Math.round(at.x), Math.round(at.y))) continue;
            if (entity.chop_ready) {
                const facingRight = pose && pose.facingRight !== null ? pose.facingRight : entity.facing_right;
                drawGlint(ctx, toScreen(at.x, at.y), tile, t + entity.id.length * 97, facingRight);
            }
            if (!entity.stunned && !skipped) continue;
            const u = skipped && t >= skipped.start ? (t - skipped.start) / (skipped.end - skipped.start) : 0;
            const spot = toScreen(at.x, at.y);
            const head = { x: spot.x, y: spot.y - headRise(entity.id) };
            drawStars(ctx, head, tile, t, Math.max(0, (u - STARS_HOLD) / (1 - STARS_HOLD)));
        }
        ctx.restore();
    }

    const ALL_WAYS = [[0, -1], [0, 1], [-1, 0], [1, 0]];

    // Pulsing arrows round the dwarf whose square's top-left is `at`, one for each [dx, dy] in
    // `ways`, starting `from` game pixels from the dwarf's middle
    function drawArrows(ctx, at, tile, t, ways = ALL_WAYS, from = tile * 0.62) {
        const cx = at.x + tile / 2;
        const cy = at.y + tile / 2;
        const pulse = (Math.sin((t / PULSE_MS) * Math.PI * 2) + 1) / 2;
        const reach = from + pulse * 2;
        ctx.fillStyle = ARROW_COLOR;
        ctx.strokeStyle = '#000000';
        ctx.lineWidth = 1.5;
        ctx.lineJoin = 'round';
        const alpha = ctx.globalAlpha;
        ctx.globalAlpha = alpha * (0.65 + 0.35 * pulse);
        for (const [dx, dy] of ways) {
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
        ctx.globalAlpha = alpha;
    }

    // Three little stars going round above the head. `off` runs 0 to 1 as the stun wears off:
    // the circle widens, rises and fades until the stars are gone.
    function drawStars(ctx, at, tile, t, off = 0) {
        const cx = at.x + tile / 2;
        const cy = at.y + 3 - off * 6;
        ctx.fillStyle = STAR_COLOR;
        for (let i = 0; i < 3; i++) {
            const angle = (t / STAR_MS) * Math.PI * 2 + (i * Math.PI * 2) / 3;
            const x = Math.round(cx + Math.cos(angle) * (7 + off * 9));
            const y = Math.round(cy + Math.sin(angle) * (2.5 + off * 4));
            const far = Math.sin(angle) > 0 ? 1 : 0.55;  // the far side of the circle is dimmer
            ctx.globalAlpha = far * (1 - off);
            ctx.fillRect(x - 1, y, 3, 1);
            ctx.fillRect(x, y - 1, 1, 3);
        }
        ctx.globalAlpha = 1;
    }

    // A twinkle on the cleaver's edge: a little four-pointed star that grows and shrinks, now and again
    function drawGlint(ctx, at, tile, t, facingRight) {
        const u = (t % GLINT_EVERY_MS) / GLINT_MS;
        if (u >= 1) return;
        const size = Math.round(Math.sin(Math.PI * u) * 4);
        const x = Math.round(at.x + (facingRight ? tile - BLADE.x : BLADE.x));
        const y = Math.round(at.y + BLADE.y);
        ctx.fillStyle = GLINT_COLOR;
        ctx.globalAlpha = 0.95;
        ctx.fillRect(x - size, y, size * 2 + 1, 1);
        ctx.fillRect(x, y - size, 1, size * 2 + 1);
        ctx.fillRect(x - 1, y - 1, 3, 3);
        ctx.globalAlpha = 1;
    }

    window.Skills = { setObjects, info, update, handleKey, hint, draw, drawArrows, isAiming, cooldownOf };
})();
