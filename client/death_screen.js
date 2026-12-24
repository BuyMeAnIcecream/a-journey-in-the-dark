// The "You died" screen. It sits over the game view (above the lighting) and is see-through,
// so behind it the camera keeps showing, live, the square where you fell.
//
// It says how deep you got, what killed you and how the run went (your kills and damage, the
// party's turns). While friends are still standing it says they fight on. Once everyone has
// fallen it says what was still to come and waits: Play again (or Enter) starts the next run,
// for the whole party.
// Kills and damage come from the combat messages the server already sends, and are counted
// from depth 1.
(function () {
    // A tap or key meant for the fight you just lost mustn't throw the screen away unread, so
    // the button only comes up after this long
    const BUTTON_AFTER_MS = 1000;

    const run = { mapVersion: null, kills: 0, damage: 0, killer: null, bledOut: false };
    let send = () => {};
    let everyoneFell = false;
    let buttonTimer = null;

    function el(id) {
        return document.getElementById(id);
    }

    // `sendCommand(obj)` sends a command to the server
    function init(sendCommand) {
        send = sendCommand;
        el('deathAgain').addEventListener('click', e => {
            e.currentTarget.blur();  // or Enter would press it again on the next run
            playAgain();
        });
    }

    function playAgain() {
        if (el('deathScreen').classList.contains('ready')) send({ action: 'play_again' });
    }

    // Count this update's blows toward the run's stats
    function track(state, myId) {
        if (state.map_version !== run.mapVersion) {
            run.mapVersion = state.map_version;
            run.killer = null;
            run.bledOut = false;
            if (state.level === 1) {
                run.kills = 0;
                run.damage = 0;
            }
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

    function howFar(state) {
        const depth = state.final_level > 1 ? `Depth ${state.level} of ${state.final_level}` : '';
        return [depth, state.level_name].filter(Boolean).join(' · ');
    }

    function causeOfDeath(name) {
        if (run.killer) return `${name} was slain by ${run.killer}.`;
        if (run.bledOut) return `${name} bled out. Should have packed bandages.`;
        return `${name} fell.`;
    }

    // The button is there only once everyone has fallen, and a moment after that
    function setEveryoneFell(fell) {
        if (fell === everyoneFell) return;
        everyoneFell = fell;
        clearTimeout(buttonTimer);
        const screen = el('deathScreen');
        screen.classList.toggle('over', fell);
        screen.classList.remove('ready');
        if (fell) buttonTimer = setTimeout(() => screen.classList.add('ready'), BUTTON_AFTER_MS);
    }

    // Show, update or hide the screen for this state
    function update(state, myId) {
        track(state, myId);
        const me = state.players && myId ? state.players.find(p => p.id === myId) : null;
        // A won run has the victory screen, for those who fell on the way too
        const dead = !!me && !me.is_alive && !state.victory;
        setEveryoneFell(dead && state.all_players_dead);
        el('deathScreen').classList.toggle('shown', dead);
        if (!dead) return;

        const turns = (state.run || {}).turns || 0;
        const stat = (n, one, many) => `<span><b>${n}</b> ${n === 1 ? one : many}</span>`;
        el('deathDepth').textContent = howFar(state);
        el('deathCause').textContent = causeOfDeath(me.name);
        el('deathStats').innerHTML =
            stat(run.kills, 'kill', 'kills') + stat(run.damage, 'damage', 'damage') + stat(turns, 'turn', 'turns');
        el('deathNext').textContent = everyoneFell ? state.beyond || '' : whoFightsOn(state);
    }

    function whoFightsOn(state) {
        const alive = state.players.filter(p => p.is_alive).length;
        return `${alive} ${alive === 1 ? 'dwarf still fights' : 'dwarves still fight'} on. You return when the party goes deeper.`;
    }

    // A key press. Returns true if it was ours (the game should do nothing else with it).
    function handleKey(e) {
        if (!everyoneFell || e.key !== 'Enter') return false;
        if (!e.repeat) playAgain();
        return true;
    }

    window.DeathScreen = { init, update, handleKey };
})();
