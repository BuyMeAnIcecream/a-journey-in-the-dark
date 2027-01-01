// The Warchief's charge, before it comes (`warning` on the monster, see `line_up` in src/ai.rs).
//
// A round ahead he picks a row of squares and stands there pawing at the floor. The row lights up
// red, with chevrons running the way he will, so you can see where not to be and which way is out:
// sideways. As he charges, the marks go out one by one under his feet.
//
// The update says how things stand once the monsters' round is over, and MonsterSteps plays the
// round that led there, so this looks at both: the row lights up only once he has lined up, and
// stays until he has run down it even though the server has already dropped the warning.
(function () {
    const COLOR = '#ff4a1c';               // the red of the orcs' hot armour
    const CHEVRON = '#ffe0c2';             // pale and hot, to stand out on it
    const FILL = 0.5;                      // how strongly a marked square is tinted...
    const PULSE = 0.1;                     // ...give or take this much as it pulses
    const PULSE_MS = 600;
    const RUN_MS = 900;                    // a chevron crosses its square in this long
    const CHEVRON_PX = 5;                  // half as wide as it is across
    const LIGHT = { color: [1, 0.29, 0.11], radius: 1.1, intensity: 1 };  // so the dark doesn't hide it
    const LEAN_PX = 3;                     // how far he leans back, away from where he's going
    const PAW_MS = 260;                    // ...rocking once in this long

    const steps = entity => window.MonsterSteps.laid(entity.id);

    // Whether `entity` shows its warning yet: not before the step in which it gives it
    function hasWarned(entity, t) {
        return !!entity.warning && entity.warning.kind === 'charge' && !steps(entity).some(s => s.kind === 'warn' && t < s.start);
    }

    // The way a row runs from the square it starts beside, as { dx, dy }
    function way(from, [x, y]) {
        return { dx: Math.sign(x - from.x), dy: Math.sign(y - from.y) };
    }

    // Every marked square to draw now: { x, y, dx, dy }, with the way he will run over it
    function marks(gameState, t = performance.now()) {
        const marked = [];
        const add = (squares, from) => {
            for (const square of squares) marked.push({ x: square[0], y: square[1], ...way(from, square) });
        };
        for (const entity of gameState.entities) {
            if (hasWarned(entity, t)) add(entity.warning.squares, entity);
            for (const s of steps(entity)) {
                if (s.kind === 'charge') add(s.step.squares.filter(square => t < window.MonsterSteps.passesAt(s, square)), s.from);
            }
        }
        return marked;
    }

    // On the floor, under everyone standing on it. In game pixels.
    function draw(ctx, gameState, toScreen, inView, tile) {
        const t = performance.now();
        ctx.save();
        ctx.fillStyle = COLOR;
        ctx.strokeStyle = CHEVRON;
        ctx.lineWidth = 2;
        for (const { x, y, dx, dy } of marks(gameState, t)) {
            if (!inView(x, y)) continue;
            const at = toScreen(x, y);
            ctx.globalAlpha = FILL + PULSE * Math.sin((t / PULSE_MS) * Math.PI * 2);
            ctx.fillRect(at.x, at.y, tile, tile);
            // Two to a square, half a square apart, so one is always in plain sight. Each fades in at
            // one edge and out at the other, so they seem to run on into the next square.
            for (const ahead of [0, 0.5]) {
                const u = (t / RUN_MS + ahead) % 1;
                ctx.globalAlpha = Math.sin(Math.PI * u);
                drawChevron(ctx, at.x + tile / 2 + dx * (u - 0.5) * tile, at.y + tile / 2 + dy * (u - 0.5) * tile, dx, dy);
            }
        }
        ctx.restore();
    }

    // A ">" with its point at (x, y), pointing along (dx, dy)
    function drawChevron(ctx, x, y, dx, dy) {
        const back = side => [x - dx * CHEVRON_PX - dy * side * CHEVRON_PX, y - dy * CHEVRON_PX + dx * side * CHEVRON_PX];
        ctx.beginPath();
        ctx.moveTo(...back(-1));
        ctx.lineTo(x, y);
        ctx.lineTo(...back(1));
        ctx.stroke();
    }

    // How far to shift someone winding up for a charge, in game pixels: back on their heels and
    // rocking, until they go
    function windUp(entity, t = performance.now()) {
        const run = steps(entity).find(s => s.kind === 'charge' && t < s.start);
        const row = run ? run.step.squares : hasWarned(entity, t) ? entity.warning.squares : [];
        if (row.length === 0) return { dx: 0, dy: 0 };
        const { dx, dy } = way(run ? run.from : entity, row[0]);
        const lean = LEAN_PX * (0.6 + 0.4 * Math.sin((t / PAW_MS) * Math.PI * 2));
        return { dx: -dx * lean, dy: -dy * lean };
    }

    window.ChargeMarks = { marks, draw, windUp, LIGHT };
})();
