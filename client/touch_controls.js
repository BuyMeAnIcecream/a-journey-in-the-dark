// Playing by touch: the game view is the controller, and a thumb bar under it has the rest.
//
// - Touch the view above, below, left or right of your dwarf to step that way. Keep the finger
//   down to keep walking, as a held arrow key does, and slide it round your dwarf to turn. The
//   way is judged from where your dwarf stands in the view, not from the view's middle, so you
//   touch where you want to go. In a fight it's one step per touch, as it is one per key press.
// - Tap your own dwarf to wait, the way Space does. It counts only when the finger goes down
//   on the dwarf and lifts there: slide off and you walk instead, and holding it waits just
//   once, so a touch meant for the next square doesn't burn a fight move.
// - While a slam waits for a direction, the same touch picks it, and a touch on your dwarf
//   does nothing.
// - With a feature's menu open, touch a choice to pick it and touch it again to use it.
//   Touching anywhere else on the view leaves the menu.
// - The thumb bar: Wait, your skill (dimmed with the rounds left while it cools down; Cancel
//   while a slam waits), and the bag, which opens your sheet (phone_layout.js). With a
//   feature's menu open it has the menu's verb (Buy, Pull...) and Leave instead. In a fight
//   while it isn't your move, it says whom you're waiting for, with a button to stop waiting
//   once they've gone quiet (idle_partner.js).
//
// Every touch goes on as the key it stands for (an arrow, Space, Q, Escape), through the
// same handler as the keyboard, so the menus, the slam, the stairs and the rules for a held
// key work the same for both, with no second copy of any of them.
//
// When your move comes round after a wait, phones that can (Android) give a short buzz.
(function () {
    const ARROWS = { up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight' };
    const BUZZ_MS = 25;

    let held = null;               // the arrow key a finger on the view holds down
    let finger = null;             // that finger's pointerId
    let tapOnDwarf = false;        // that finger went down on our dwarf and hasn't left it
    let ownCentre = () => null;    // where our dwarf's middle is in the view, in game pixels
    let useFeature = () => {};     // (feature, slot): use a room feature
    let wasWaiting = false;

    function el(id) {
        return document.getElementById(id);
    }

    function isTouch() {
        return document.body.classList.contains('touch');
    }

    function key(type, k) {
        document.dispatchEvent(new KeyboardEvent(type, { key: k, bubbles: true }));
    }

    function press(k) {
        key('keydown', k);
        key('keyup', k);
    }

    // A point on the page as game pixels in the view (0 to VIEW_PX across), whatever its zoom
    function viewPoint(e) {
        const rect = el('gameContainer').getBoundingClientRect();
        const border = rect.width * 2 / (VIEW_PX + 4);
        const inside = rect.width - 2 * border;
        return {
            x: (e.clientX - rect.left - border) * VIEW_PX / inside,
            y: (e.clientY - rect.top - border) * VIEW_PX / inside,
        };
    }

    // The way from our dwarf to a point in the view, or null on the dwarf itself
    function wayTo(at) {
        const centre = ownCentre();
        if (!centre) return null;
        const dx = at.x - centre.x, dy = at.y - centre.y;
        if (Math.max(Math.abs(dx), Math.abs(dy)) < TILE_SIZE / 2) return null;
        if (Math.abs(dx) > Math.abs(dy)) return dx > 0 ? 'right' : 'left';
        return dy > 0 ? 'down' : 'up';
    }

    // Hold down the arrow for the way to `at`, letting go of the one held before
    function steer(at) {
        const way = wayTo(at);
        const arrow = way && ARROWS[way];
        if (arrow === held) return;
        letGo();
        if (arrow) {
            held = arrow;
            key('keydown', arrow);
        }
    }

    function letGo() {
        if (!held) return;
        key('keyup', held);
        held = null;
    }

    function fingerDown(e) {
        // A mouse on the desktop layout keeps the view for looking; buttons over the view
        // (the stairs, play again) take their own touches
        if (e.pointerType === 'mouse' && !window.PhoneLayout.isPhone()) return;
        if (e.target.closest('button') || finger !== null) return;
        e.preventDefault();
        const at = viewPoint(e);
        if (window.FeatureMenu.isOpen()) {
            if (!window.FeatureMenu.tap(at.x, at.y, gameState, myPlayerId, useFeature)) press('Escape');
            render();
            return;
        }
        finger = e.pointerId;
        el('viewWrap').setPointerCapture(finger);
        steer(at);
        tapOnDwarf = !held && ownCentre() !== null && !window.Skills.isAiming();
    }

    function fingerMove(e) {
        if (e.pointerId !== finger) return;
        steer(viewPoint(e));
        if (held) tapOnDwarf = false;
    }

    function fingerUp(e) {
        if (e.pointerId !== finger) return;
        finger = null;
        letGo();
        if (tapOnDwarf && e.type === 'pointerup') press(' ');
        tapOnDwarf = false;
    }

    // The thumb bar's buttons for this moment, as HTML; each says what it does in data-do
    function buttons(state, myId, turn) {
        const button = (does, label, note, kind) =>
            `<button data-do="${does}" class="${kind}">${label}${note ? `<small>${note}</small>` : ''}</button>`;
        const note = (text, wide) => `<div class="note${wide ? ' wide' : ''}">${text}</div>`;
        const menu = window.FeatureMenu.hint(state, myId);
        if (menu) {
            return button('use', menu.verb, menu.ok ? '' : menu.why, menu.ok ? 'act' : 'off')
                + button('leave', 'Leave', '', '');
        }
        if (window.Skills.isAiming()) {
            return note('Touch a way to slam') + button('skill', 'Cancel', '', 'aiming');
        }
        if (turn.kind === 'waiting') {
            const idle = window.IdlePartner.names(state, myId);
            if (idle.length) return note(`Waiting for ${idle.join(', ')}…`) + button('skipIdle', "Don't wait", '', 'act');
            const who = turn.waitingFor.length ? `Waiting for ${turn.waitingFor.join(', ')}` : "Monsters' move";
            return note(`${who}…`, true);
        }
        if (turn.kind === 'none') return note('', true);
        const dwarf = state.entities.find(e => e.id === myId && e.current_health > 0);
        const skill = dwarf && dwarf.skill;
        let skillButton;
        if (!skill) {
            skillButton = button('', 'No skill', 'dummies teach them', 'off');
        } else {
            const cooldown = window.Skills.cooldownOf(dwarf);
            const name = window.Skills.info(skill).name;
            skillButton = cooldown > 0
                ? button('skill', name, `in ${cooldown}`, 'off')
                : button('skill', name, '', 'act');
        }
        return button('wait', 'Wait', '', 'act') + skillButton;
    }

    // Redraw the thumb bar for the current state. Called whenever the key hint is, so a menu
    // opening or a slam getting ready shows at once.
    function update(state, myId) {
        const bar = el('thumbBar');
        if (!bar || !state) return;
        const turn = turnState();
        if (wasWaiting && turn.kind === 'mine' && isTouch() && navigator.vibrate) navigator.vibrate(BUZZ_MS);
        wasWaiting = turn.kind === 'waiting';
        bar.dataset.turn = turn.kind;
        const html = buttons(state, myId, turn);
        const acts = el('thumbActs');
        if (acts.dataset.html === html) return;  // redrawn 8 times a second; touch the page only on a change
        acts.dataset.html = html;
        acts.innerHTML = html;
    }

    const KEYS = { wait: ' ', use: ' ', skill: 'q', leave: 'Escape' };

    // `centre()`: where our dwarf's middle is in the view, in game pixels, or null.
    // `use(feature, slot)`: use a room feature.
    function init(centre, use) {
        ownCentre = centre;
        useFeature = use;
        if (matchMedia('(pointer: coarse)').matches) document.body.classList.add('touch');
        // A touch screen that says it has a fine pointer (a laptop's) shows its touch side once touched
        window.addEventListener('touchstart', () => {
            document.body.classList.add('touch');
            fitView();
        }, { once: true, passive: true });

        const view = el('viewWrap');
        view.addEventListener('pointerdown', fingerDown);
        view.addEventListener('pointermove', fingerMove);
        view.addEventListener('pointerup', fingerUp);
        view.addEventListener('pointercancel', fingerUp);

        el('thumbActs').addEventListener('click', e => {
            const button = e.target.closest('button');
            if (!button) return;
            button.blur();  // a clicked button keeps the keyboard's focus; Space would press it again
            if (button.dataset.do === 'skipIdle') window.IdlePartner.skip();
            else if (KEYS[button.dataset.do]) press(KEYS[button.dataset.do]);
        });
        el('touchSheet').addEventListener('click', e => {
            e.currentTarget.blur();
            window.PhoneLayout.toggle();
        });
    }

    window.TouchControls = { init, update };
})();
