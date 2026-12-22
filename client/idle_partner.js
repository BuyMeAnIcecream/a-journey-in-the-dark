// When the dwarf a fight is waiting for has gone quiet, a button to go on without them. The
// server says who has been idle long enough (`idle` in the update's players) and takes them
// back the moment they do anything. On a touch screen the thumb bar has the button instead
// (touch_controls.js), where the thumb already is.
(function () {
    let send = () => {};

    // The names of the dwarves we could stop waiting for right now: none unless we've had our
    // own move this round. We needn't still be in the fight: a dwarf who stepped out of it can't
    // step back in until the round is over, so the idle one holds them up too.
    function names(gameState, myPlayerId) {
        const players = (gameState && gameState.players) || [];
        const me = players.find(p => p.id === myPlayerId);
        if (!me || !me.is_alive || !me.has_acted_this_turn) return [];
        return players.filter(p => p.idle && p.id !== myPlayerId).map(p => p.name);
    }

    function update(gameState, myPlayerId) {
        const button = document.getElementById('skipIdle');
        const idle = names(gameState, myPlayerId);
        button.classList.toggle('shown', idle.length > 0);
        if (idle.length) button.textContent = `Don't wait for ${idle.join(', ')}`;
    }

    function skip() {
        send({ action: 'skip_idle' });
    }

    function init(sendCommand) {
        send = sendCommand;
        document.getElementById('skipIdle').addEventListener('click', e => {
            e.currentTarget.blur();  // a clicked button keeps the keyboard's focus; Space would press it again
            skip();
        });
    }

    window.IdlePartner = { init, update, names, skip };
})();
