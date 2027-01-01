// What the King's Garden's monsters show as they fight (src/ai/special.rs): the marks under a
// corrupt tree's trunk and along a brass gardener's row, a spiky flower's brambles, a werewolf's
// rage, and the pose each of them strikes.
//
// The update says how things stand once the monsters' round is over: who has warned of what
// (`warning` on the monster), and where brambles are. MonsterSteps plays the round that led
// there, so this looks at both: a mark shows only once the tree has heaved up its trunk, stays
// until the trunk lands even though the server has already dropped it, and brambles come up as
// the flower grows them.
//
// A garden monster's sprites, in order, are its poses: standing, attacking (or about to), and
// for the hound running off and cornered, for the brass gardener charging and jammed.
(function () {
    const STANDING = 0, ATTACKING = 1, RUNNING = 2, STUCK = 3;
    const WILTING_ROUNDS = 1;  // brambles look it on their last round
    const RAGE_GLOW = 'rgba(168, 224, 74, 0.95)';

    // Brambles gone since the last update: one a dwarf is cutting stands until the axe lands
    let gone = [];

    function update(before, after) {
        const same = (a, b) => a.x === b.x && a.y === b.y;
        gone = before && before.map_version === after.map_version
            ? (before.brambles || []).filter(b => !(after.brambles || []).some(a => same(a, b))) : [];
    }

    const isPlaying = (s, t) => s.start <= t && t < s.end;

    // Whether `entity` shows its warning yet: not before the step in which it gives it
    function hasWarned(entity, t) {
        return !!entity.warning && !window.MonsterSteps.laid(entity.id).some(s => s.kind === 'warn' && t < s.start);
    }

    // The werewolf, from its howl until the last of its blows
    function isRaging(entity, t = performance.now()) {
        if (hasWarned(entity, t) && entity.warning.kind === 'rage') return true;
        return window.MonsterSteps.laid(entity.id).some(s => s.flurry && t < s.end);
    }

    // Which of its poses `entity` is in
    function pose(entity, t = performance.now()) {
        const laid = window.MonsterSteps.laid(entity.id);
        if (laid.some(s => (s.kind === 'run' || s.kind === 'cut') && isPlaying(s, t))) return RUNNING;
        const attacking = laid.some(s => ['attack', 'shoot', 'grow', 'warn'].includes(s.kind) && isPlaying(s, t));
        // The trunk stays up until the moment it lands
        const holding = laid.some(s => s.kind === 'sweep' && t < window.HitEffects.landsAt(s.start))
            // and the shears stay open until the charge
            || laid.some(s => s.kind === 'cut' && t < s.start);
        if (attacking || holding || hasWarned(entity, t) || isRaging(entity, t)) return ATTACKING;
        return entity.cornered || entity.jammed ? STUCK : STANDING;
    }

    // The squares a trunk or shears are about to hit, as [x, y]. Shears take them as they go. The
    // Warchief's row has marks of its own (charge_marks.js).
    function marks(gameState, t = performance.now()) {
        const squares = [];
        for (const entity of gameState.entities) {
            if (entity.warning && entity.warning.squares && entity.warning.kind !== 'charge' && hasWarned(entity, t)) squares.push(...entity.warning.squares);
            for (const s of window.MonsterSteps.laid(entity.id)) {
                if (s.kind === 'sweep' && t < window.HitEffects.landsAt(s.start)) squares.push(...s.step.squares);
                if (s.kind === 'cut') squares.push(...s.step.squares.filter(square => t < window.MonsterSteps.passesAt(s, square)));
            }
        }
        return squares;
    }

    const lookOf = bramble => (bramble.rounds <= WILTING_ROUNDS ? 'bramble_wilting' : 'bramble');

    // Every square of brambles to draw: { x, y, look }, where `look` is the object to draw and
    // `growth` how far up it has come (0 to 1) while it's still growing
    function brambles(gameState, t = performance.now()) {
        const growing = gameState.entities.flatMap(e => window.MonsterSteps.laid(e.id)).filter(s => s.kind === 'grow' && t < s.end);
        const standing = (gameState.brambles || []).map(b => {
            const step = growing.find(s => s.step.squares.some(([x, y]) => x === b.x && y === b.y));
            if (step) return { x: b.x, y: b.y, look: 'bramble_growing', growth: (t - step.start) / (step.end - step.start) };
            return { x: b.x, y: b.y, look: lookOf(b) };
        }).filter(b => !(b.growth < 0));
        const beingCut = gone.filter(b => window.HitEffects.wallStanding(b.x, b.y, t)).map(b => ({ x: b.x, y: b.y, look: lookOf(b) }));
        return [...standing, ...beingCut];
    }

    window.MonsterAttacks = { update, pose, isRaging, marks, brambles, RAGE_GLOW };
})();
