// The "You died" screen. It sits over the game view (above the lighting) and is see-through,
// so behind it the camera keeps showing, live, the square where you fell.
//
// It says what killed you and how the run went (kills, damage dealt, turns survived), then
// either counts down to the run starting over from level 1 (everyone fell) or says the party
// fights on.
// The stats come from the combat messages the server already sends, and reset with each
// new map.
(function () {
    // How long the server waits after a party wipe before starting over (RESTART_DELAY)
    const RESTART_DELAY_MS = 5000;

    const run = { mapVersion: null, kills: 0, damage: 0, killer: null, bledOut: false };
    let wipedAt = null;
    let countdown = null;

    function el(id) {
        return document.getElementById(id);
    }

    // Count this update's blows toward the run's stats
    function track(state, myId) {
        if (state.map_version !== run.mapVersion) {
            run.mapVersion = state.map_version;
            run.kills = 0;
            run.damage = 0;
            run.killer = null;
            run.bledOut = false;
        }
        for (const m of state.messages || []) {
            // Bleeding (a butcher's chop) has no attacker: the last tick just does it
            if (m.effect === 'bleed' && m.target_id === myId && m.target_died) {
                run.killer = null;
                run.bledOut = true;
            }
            if (!m.attacker_id || !m.target_id) continue;
            if (m.attacker_id === myId) {
                run.damage += m.damage || 0;
                if (m.target_died) run.kills += 1;
            }
            if (m.target_id === myId && m.target_died) {
                run.killer = m.attacker;  // display name, e.g. "Orc butcher"
                run.bledOut = false;
            }
        }
    }

    function setCountdown() {
        const left = Math.ceil((RESTART_DELAY_MS - (Date.now() - wipedAt)) / 1000);
        el('deathNext').textContent = left > 0
            ? `Back to depth 1 in ${left}…`
            : 'Starting over…';
    }

    // Show, update or hide the screen for this state
    function update(state, myId) {
        track(state, myId);
        const me = state.players && myId ? state.players.find(p => p.id === myId) : null;
        const dead = !!me && !me.is_alive;
        const screen = el('deathScreen');

        if (!dead) {
            screen.classList.remove('shown');
            wipedAt = null;
            clearInterval(countdown);
            countdown = null;
            return;
        }

        el('deathCause').textContent = run.killer
            ? `${me.name} was slain by ${run.killer} on turn ${state.current_turn}.`
            : run.bledOut
                ? `${me.name} bled out on turn ${state.current_turn}. Should have packed bandages.`
                : `${me.name} fell on turn ${state.current_turn}.`;
        el('deathStats').innerHTML =
            `<span><b>${run.kills}</b> ${run.kills === 1 ? 'kill' : 'kills'}</span>` +
            `<span><b>${run.damage}</b> damage</span>` +
            `<span><b>${state.current_turn}</b> ${state.current_turn === 1 ? 'turn' : 'turns'}</span>`;

        if (state.all_players_dead) {
            if (wipedAt === null) wipedAt = Date.now();
            setCountdown();
            if (!countdown) countdown = setInterval(setCountdown, 250);
        } else {
            wipedAt = null;
            clearInterval(countdown);
            countdown = null;
            const alive = (state.players || []).filter(p => p.is_alive).length;
            el('deathNext').textContent =
                `${alive} ${alive === 1 ? 'dwarf still fights' : 'dwarves still fight'} on. You return when the party goes deeper.`;
        }
        screen.classList.add('shown');
    }

    window.DeathScreen = { update };
})();
