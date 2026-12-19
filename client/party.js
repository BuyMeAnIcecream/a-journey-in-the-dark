// The other dwarves, top right: each one's portrait, health and whether they've made their
// move this round. You aren't listed here; you have the whole left column. In a game for more
// than one with a seat still free, it asks you to send the invite link. A solo game has no
// party panel at all, only the "Invite a friend" button that turns it into a game for two.
//
// In the phone layout the panel lives in the sheet, and the others show at the top right as
// chips instead: a small portrait, gold while it's their move, over a sliver of health.
//
// Dead dwarves aren't sent, so each one's cloak is remembered from when they were last seen
// standing, and a fallen dwarf keeps their portrait, greyed.
(function () {
    const seen = new Map();  // player id -> their entity when last alive

    function update(gameState, myPlayerId) {
        const capacity = gameState.capacity;
        const panel = document.getElementById('party');
        panel.classList.toggle('shown', capacity > 1);
        document.getElementById('inviteFriend').style.display = capacity > 1 ? 'none' : '';
        const chips = document.getElementById('partyChips');
        if (capacity < 2) {
            chips.replaceChildren();
            return;
        }

        for (const e of gameState.entities) {
            if (e.controller === 'Player' && e.current_health > 0) seen.set(e.id, e);
        }
        const others = (gameState.players || []).filter(p => p.id !== myPlayerId);
        const seatsFree = (gameState.players || []).length < capacity;
        document.getElementById('copyInvite').style.display = seatsFree ? '' : 'none';

        const list = document.getElementById('playerList');
        const rows = others.map(p => row(gameState, p));
        // The chips' portraits are cropped for the size they're shown at, so a switch to or from
        // the phone layout draws them again
        const key = JSON.stringify([window.PhoneLayout.isPhone(), ...rows.map(r => r.key)]);
        if (list.dataset.key === key) return;  // redrawn on every update; touch the page only on a change
        chips.replaceChildren(...rows.map(r => r.chip()));
        list.dataset.key = key;
        list.innerHTML = '';
        if (others.length === 0) {
            list.innerHTML = '<div class="alone">Nobody yet. It\'s dark down here.'
                + '<div class="hint">Send a friend the link and they join this run.</div></div>';
            return;
        }
        for (const r of rows) list.appendChild(r.build());
    }

    // One dwarf's row, and a key that changes when anything in it does
    function row(gameState, player) {
        const entity = gameState.entities.find(e => e.id === player.id && e.current_health > 0);
        const last = seen.get(player.id);
        const health = entity ? entity.current_health / entity.max_health : 0;
        const tag = turnTag(gameState, player);
        const key = [player.name, tag.text, Math.round(health * 100), !!entity, last && last.variant];
        const build = () => {
            const div = document.createElement('div');
            div.className = 'member' + (entity ? '' : ' fallen');
            const portrait = document.createElement('div');
            portrait.className = 'portrait small' + (tag.toMove ? ' turn' : '') + (entity ? '' : ' fallen');
            div.appendChild(portrait);
            if (last) requestAnimationFrame(() => showPortrait(portrait, last));
            const text = document.createElement('div');
            text.className = 'who-text';
            text.innerHTML = `<span></span><span class="turn-tag${tag.toMove ? '' : ' waiting'}">${tag.text}</span>`
                + `<div class="bar hp"><div class="fill" style="width: ${health * 100}%"></div></div>`;
            text.firstChild.textContent = player.name;
            div.appendChild(text);
            return div;
        };
        const chip = () => {
            const button = document.createElement('button');
            button.className = 'chip';
            button.setAttribute('aria-label', `${player.name}${tag.text ? `, ${tag.text}` : ''}`);
            button.innerHTML = `<div class="portrait${tag.toMove ? ' turn' : ''}${entity ? '' : ' fallen'}"></div>`
                + `<div class="bar hp"><div class="fill" style="width: ${health * 100}%"></div></div>`;
            if (last) requestAnimationFrame(() => showPortrait(button.firstChild, last));
            return button;
        };
        return { key, build, chip };
    }

    // What they're doing: away, fallen, exploring, or in a fight whether they still have to move
    function turnTag(gameState, p) {
        if (p.away) return { text: 'away' };
        if (!p.is_alive) return { text: 'fallen' };
        if (!p.in_fight) return { text: 'exploring' };
        if (p.has_acted_this_turn) return { text: 'acted' };
        if (gameState.turn_phase === 'player') return { text: 'to move', toMove: true };
        return { text: '' };
    }

    window.Party = { update };
})();
