// The other dwarves, top right: each one's portrait, health and whether they've made their
// move this round. You aren't listed here; you have the whole left column. In a game for more
// than one with a seat still free, it asks you to send the invite link. A solo game has no
// party panel at all, only the "Invite a friend" button that turns it into a game for two.
//
// In the phone layout the panel lives in the sheet, and the others show at the top right as
// chips instead: a small portrait, gold while it's their move, over a sliver of health. While
// a seat is free (or the game is solo) a "+" chip beside them sends the invite in one tap.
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
        const seatsFree = (gameState.players || []).length < capacity;
        document.getElementById('copyInvite').style.display = seatsFree ? '' : 'none';
        const chips = document.getElementById('partyChips');
        if (capacity < 2) {
            showChips(chips, 'solo', () => [inviteChip(true)]);
            return;
        }

        for (const e of gameState.entities) {
            if (e.controller === 'Player' && e.current_health > 0) seen.set(e.id, e);
        }
        const others = (gameState.players || []).filter(p => p.id !== myPlayerId);

        const list = document.getElementById('playerList');
        const rows = others.map(p => row(gameState, p));
        // The chips' portraits are cropped for the size they're shown at, so a switch to or from
        // the phone layout draws them again
        const key = JSON.stringify([window.PhoneLayout.isPhone(), seatsFree, ...rows.map(r => r.key)]);
        if (list.dataset.key === key) return;  // redrawn on every update; touch the page only on a change
        list.dataset.key = key;
        showChips(chips, key, () => [...rows.map(r => r.chip()), ...(seatsFree ? [inviteChip(false)] : [])]);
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

    // The chips are swapped only when what they show changes, so a tap isn't lost to a redraw
    function showChips(chips, key, make) {
        if (chips.dataset.key === key) return;
        chips.dataset.key = key;
        chips.replaceChildren(...make());
    }

    // The empty seat beside the others: one tap sends the invite. In a solo game it's the
    // same as Invite a friend, and makes the game one for two.
    function inviteChip(solo) {
        const button = document.createElement('button');
        button.className = 'chip invite';
        button.setAttribute('aria-label', 'Invite a friend');
        button.innerHTML = '<div class="portrait">+</div>';
        button.addEventListener('click', e => {
            e.stopPropagation();  // a tap on the others' chips opens the party sheet; this one doesn't
            if (solo) window.Session.inviteFriend();
            else window.Session.sendInvite();
        });
        return button;
    }

    // What they're doing: away, fallen, gone quiet, exploring, or in a fight whether they still have to move
    function turnTag(gameState, p) {
        if (p.away) return { text: 'away' };
        if (!p.is_alive) return { text: 'fallen' };
        if (p.skipped) return { text: 'miles away' };
        if (!p.in_fight) return { text: 'exploring' };
        if (p.has_acted_this_turn) return { text: 'acted' };
        if (gameState.turn_phase === 'player') return { text: 'to move', toMove: true };
        return { text: '' };
    }

    window.Party = { update };
})();
