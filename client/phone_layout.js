// The phone layout: one column, for a window too narrow for the side panels (a phone held
// upright) or a touch screen too short for them (a phone on its side). From the top: you
// (portrait, health, XP, level, gold) with the other dwarves as small chips at the right; the
// game view, as big as it fits; whose move it is; your items as a strip of icons; the log's
// last two lines; the thumb bar (touch_controls.js). On its side, the view takes the left and
// the rest the right.
//
// Your stats, what each item does, the whole log and the party live in a sheet that slides
// up from the bottom: the bag on the thumb bar opens it, and so does a tap on an item, the
// log or a dwarf's chip. The game doesn't pause under it (the server runs the turns), so its
// top edge takes the turn's colour: gold means your move came round while you were reading.
//
// It's the same page either way. The pieces that change place (the stats, the item bar, the
// log, the party panel, the game buttons) are moved between their desktop spots and the
// phone's, so each is still drawn by the one bit of code that draws it.
(function () {
    const PHONE_WIDTH = 700;    // narrower than this: the phone layout
    const PHONE_HEIGHT = 520;   // or a touch screen shorter than this (a phone on its side)
    const SWIPE_CLOSE_PX = 40;  // how far down a drag on the sheet's top closes it

    const homes = new Map();    // element -> { parent, next }: its place in the desktop layout
    let phone = false;
    let tab = null;             // the sheet's open tab ('dwarf', 'log', 'party'), or null when it's down
    let shownKey = null;        // what your stats and items were, to notice a change
    let dragFrom = null;        // where a drag on the sheet's top started

    function el(id) {
        return document.getElementById(id);
    }

    // A touch screen is one touch_controls.js has marked as one: it said so, or it was touched.
    // The size is asked of CSS, not read from innerWidth: the page starts as the desktop layout,
    // which is wider than a phone, and Chrome on a phone then zooms out and counts that whole
    // width, so the game would stay in the desktop layout. The page's clientWidth won't do
    // either: it leaves out a scrollbar only the desktop layout has, and the two would take turns.
    function wanted() {
        const touch = document.body.classList.contains('touch');
        return matchMedia(`(max-width: ${PHONE_WIDTH - 0.02}px)`).matches
            || (touch && matchMedia(`(max-height: ${PHONE_HEIGHT - 0.02}px)`).matches);
    }

    // Each piece that moves, and where it goes on a phone. The log has two phone spots: the
    // ticker under the view, or the sheet's Log tab while that's open (see placeLog).
    function pieces() {
        return [
            [el('itemBar'), el('phoneStrip')],
            [document.querySelector('.stats'), el('sheetStats')],
            [el('console'), el('logTicker')],
            [el('party'), el('sheetParty')],
            [el('gameButtons'), el('sheetButtons')],
        ];
    }

    // Lay the page out for the window as it is now. Called by fitView() in game.js, before it
    // measures how big the view can be. Returns whether it's the phone layout.
    function apply() {
        const now = wanted();
        document.body.classList.toggle('phone', now);
        document.body.classList.toggle('sideways', now && matchMedia('(orientation: landscape)').matches);
        if (now !== phone) {
            phone = now;
            if (!phone) tab = null;
            for (const [piece, spot] of pieces()) {
                if (!homes.has(piece)) homes.set(piece, { parent: piece.parentNode, next: piece.nextSibling });
                const home = homes.get(piece);
                if (phone) spot.appendChild(piece);
                else home.parent.insertBefore(piece, home.next);
            }
            showSheet();
        }
        return phone;
    }

    function isPhone() {
        return phone;
    }

    // The log reads in the sheet while its tab is open, and as two lines under the view otherwise
    function placeLog() {
        if (!phone) return;
        const log = el('console');
        const spot = tab === 'log' ? el('sheetLog') : el('logTicker');
        if (log.parentNode !== spot) spot.appendChild(log);
        log.scrollTop = log.scrollHeight;
        if (tab === 'log') el('sheet').querySelector('.sheet-body').scrollTop = log.scrollHeight;
    }

    function showSheet() {
        el('sheet').classList.toggle('open', !!tab);
        document.body.classList.toggle('sheet-open', !!tab);
        for (const name of ['dwarf', 'log', 'party']) {
            const chosen = (tab || 'dwarf') === name;
            el(`sheet${name[0].toUpperCase()}${name.slice(1)}`).classList.toggle('chosen', chosen);
            el('sheetHead').querySelector(`[data-tab="${name}"]`).classList.toggle('chosen', chosen);
        }
        showSound();
        placeLog();
    }

    function open(which) {
        if (!phone) return;
        tab = which;
        showSheet();
    }

    function close() {
        tab = null;
        showSheet();
    }

    // The bag: opens the sheet at your dwarf, or closes it
    function toggle() {
        if (tab) close();
        else open('dwarf');
    }

    // A tap on an item in the strip: the sheet, scrolled to what it does
    function showItem(itemId) {
        if (!phone) return;
        open('dwarf');
        const row = [...el('itemList').children].find(r => r.dataset.item === itemId);
        if (!row) return;
        row.scrollIntoView({ block: 'nearest' });
        row.classList.remove('picked');
        void row.offsetWidth;  // start the highlight over if it was already playing
        row.classList.add('picked');
    }

    function showSound() {
        el('soundButton').textContent = window.Sound.isMuted() ? 'Sound on' : 'Mute';
    }

    // Called with every new game state: when your stats or items change, the bag glows once,
    // so you know there's something new in the sheet without opening it
    function update(gameState, myPlayerId) {
        const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
        if (!me) return;
        const key = JSON.stringify([me.attack, me.defense, me.speed, me.crit_chance_percent,
            me.crit_damage_percent, me.max_health, me.items, me.broken_items]);
        if (shownKey !== null && key !== shownKey) {
            const bag = el('touchSheet');
            bag.classList.remove('nudge');
            void bag.offsetWidth;
            bag.classList.add('nudge');
        }
        shownKey = key;
    }

    function init() {
        el('sheetHead').querySelectorAll('[data-tab]').forEach(button => {
            button.addEventListener('click', () => open(button.dataset.tab));
        });
        el('sheetShade').addEventListener('pointerdown', close);
        el('logTicker').addEventListener('click', () => open('log'));
        // The ticker gets shorter when the view grows (a toolbar slides away, the phone turns):
        // keep its newest line in sight rather than the ones it showed before
        new ResizeObserver(() => { if (phone && tab !== 'log') placeLog(); }).observe(el('logTicker'));
        el('partyChips').addEventListener('click', () => open('party'));
        el('soundButton').addEventListener('click', () => {
            window.Sound.toggleMuted();
            showSound();
        });
        // Drag the sheet's top down to put it away; a tap on the handle does too
        const head = el('sheetHead');
        head.addEventListener('pointerdown', e => { dragFrom = e.clientY; });
        // Followed on the whole window: the finger leaves the sheet's top as it drags
        window.addEventListener('pointermove', e => {
            if (dragFrom !== null && e.clientY - dragFrom > SWIPE_CLOSE_PX) {
                dragFrom = null;
                close();
            }
        });
        window.addEventListener('pointerup', () => { dragFrom = null; });
        window.addEventListener('pointercancel', () => { dragFrom = null; });
        head.querySelector('.grab').addEventListener('click', close);
    }

    window.PhoneLayout = { init, apply, isPhone, open, close, toggle, showItem, update };
})();
