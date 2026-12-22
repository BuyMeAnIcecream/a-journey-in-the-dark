// Getting from one level to the next, and winning.
//
// - The stairs: standing on them shows a prompt; Enter (or its Descend button) takes the whole
//   party down, Escape (or Stay) hides it until you step off. Whoever
//   stands there decides for everyone; the others see who led them down.
// - Between levels (and when a run starts over) the view fades to black, the level's card
//   shows ("DEPTH 2 OF 3 / The Deep Mines / Bivor led the party down."), then the new level
//   fades in. The old picture stays on screen while it darkens, so the new map never flashes.
//   When you join, the card also covers the wait for the game and its art, and says so.
// - The boss's health bar, once he's in sight.
// - The victory screen, with the run's totals and a button to play again.
(function () {
    const FADE_TO_BLACK_MS = 450;   // #levelCard.dark's transition
    const CARD_MS = 2000;           // how long the card stays up once the screen is black
    const WORDS_DELAY_MS = 150;
    const ART_WAIT_MS = 5000;       // the longest a card waits for late art; then you play, and it pops in when it lands
    const BOSS_SIGHT = 6;           // squares from you at which the boss's bar appears

    let send = () => {};
    let artLoaded = Promise.resolve();  // done once every sprite sheet has loaded (or failed)
    let mapVersion = null;
    let level = null;
    let wasVictory = false;
    let phase = 'idle';             // 'fading': holding the old picture while it darkens; 'card'; 'idle'
    let timers = [];
    let cards = 0;                  // cards shown so far, so one that waited for art can't lift a newer one
    let stairsDismissed = false;    // Escape on the stairs hides the prompt until you step off
    let bossSeen = false;
    let promptShown = false;
    let victoryShown = false;
    let last = null;                // the last state and our ID, to redraw the prompts once the card is gone

    function el(id) {
        return document.getElementById(id);
    }

    function after(ms, fn) {
        timers.push(setTimeout(fn, ms));
    }

    function escapeHtml(text) {
        const div = document.createElement('div');
        div.textContent = text;
        return div.innerHTML;
    }

    // `sendCommand(obj)` sends a command to the server; `art` is a promise for the sprite sheets
    function init(sendCommand, art) {
        send = sendCommand;
        artLoaded = art;
        el('playAgain').addEventListener('click', () => send({ action: 'play_again' }));
        const prompt = el('stairsPrompt');
        prompt.querySelector('.go').addEventListener('click', e => { e.currentTarget.blur(); descend(); });
        prompt.querySelector('.stay').addEventListener('click', e => { e.currentTarget.blur(); stay(); });
    }

    function descend() {
        if (promptShown && !busy()) send({ action: 'confirm_stairs' });
    }

    function stay() {
        stairsDismissed = true;
        el('stairsPrompt').classList.remove('shown');
        promptShown = false;
    }

    function myName(state, myId) {
        const me = (state.players || []).find(p => p.id === myId);
        return me ? me.name : null;
    }

    // The card's three lines for the level we just arrived on
    function cardText(state, myId, first, previousLevel) {
        const depth = state.final_level > 1 ? `DEPTH ${state.level} OF ${state.final_level}` : 'THE DUNGEON';
        const name = state.level_name || `Depth ${state.level}`;
        let leader = '';
        if (first) {
            leader = state.level === 1 ? 'Your journey into the dark begins.' : '';
        } else if (state.level > previousLevel) {
            leader = state.descended_by && state.descended_by === myName(state, myId)
                ? 'You led the party down.'
                : `${state.descended_by || 'Someone'} led the party down.`;
        } else if (wasVictory) {
            leader = 'A new journey into the dark begins.';
        } else {
            leader = 'Everyone fell. The journey starts over.';
        }
        return { depth, name, leader };
    }

    // Before a game's first update there's nothing to draw: a dark card that says it's loading.
    // It may not be this page's first game (your seat was taken while you were away), so forget
    // the last one: the new game's first update has to play its own card, which lifts this one.
    function showLoading() {
        timers.forEach(clearTimeout);
        timers = [];
        cards++;
        phase = 'idle';
        mapVersion = null;
        wasVictory = false;
        el('levelCard').classList.remove('words');
        el('levelCard').classList.add('instant', 'dark', 'loading');
    }

    // Black out the view, show the card, then let the new level fade in once its art is here
    // (or ART_WAIT_MS is up).
    // `fromBlack` starts already dark with the words up (the first level, when there's no old
    // picture to fade from), so joining never shows a black view with nothing on it.
    function playCard(text, fromBlack) {
        timers.forEach(clearTimeout);
        timers = [];
        const thisCard = ++cards;
        const card = el('levelCard');
        card.querySelector('.depth').textContent = text.depth;
        card.querySelector('.name').textContent = text.name;
        card.querySelector('.leader').textContent = text.leader;
        card.classList.remove('words');
        card.classList.add('loading');
        const artWaited = Promise.race([artLoaded, new Promise(resolve => after(ART_WAIT_MS, resolve))]);
        artWaited.then(() => { if (thisCard === cards) card.classList.remove('loading'); });
        let blackAt;
        if (fromBlack) {
            card.classList.add('instant', 'dark', 'words');
            void card.offsetWidth;  // apply them at once, before turning transitions back on
            card.classList.remove('instant');
            phase = 'card';
            blackAt = 0;
        } else {
            phase = 'fading';
            card.classList.add('dark');
            blackAt = FADE_TO_BLACK_MS;
            after(blackAt, () => { phase = 'card'; });
            after(blackAt + WORDS_DELAY_MS, () => card.classList.add('words'));
        }
        const cardRead = new Promise(resolve => after(blackAt + CARD_MS, resolve));
        Promise.all([cardRead, artWaited]).then(() => {
            if (thisCard !== cards) return;
            card.classList.remove('dark', 'words');
            phase = 'idle';
            if (last) updateOverlays(last.state, last.myId);  // the stairs prompt, the boss bar
        });
    }

    // While the view is darkening, the old picture stays: the game skips drawing
    function holdingFrame() {
        return phase === 'fading';
    }

    // While the card is up, moving waits
    function busy() {
        return phase !== 'idle';
    }

    // Worked out here: one update goes to every player, so it can't say who is on the stairs
    function standingOnStairs(state, myId) {
        const me = (state.entities || []).find(e => e.id === myId);
        const stairs = state.stairs_position;
        return !!me && !!stairs && me.x === stairs[0] && me.y === stairs[1];
    }

    function updateStairs(state, myId) {
        const onStairs = standingOnStairs(state, myId);
        if (!onStairs) stairsDismissed = false;
        const show = onStairs && !state.victory && !stairsDismissed && !busy();
        if (show) {
            el('stairsPrompt').querySelector('.where').textContent = state.level < state.final_level
                ? `Stairs down to depth ${state.level + 1}. The whole party goes.`
                : 'The way out of the dark. The whole party goes.';
        }
        el('stairsPrompt').classList.toggle('shown', show);
        promptShown = show;
    }

    function updateBoss(state, myId) {
        const boss = (state.entities || []).find(e => e.id === 'boss');
        const me = (state.entities || []).find(e => e.id === myId);
        if (boss && me && Math.abs(boss.x - me.x) <= BOSS_SIGHT && Math.abs(boss.y - me.y) <= BOSS_SIGHT) {
            bossSeen = true;
        }
        const show = !!boss && bossSeen && !state.victory && !busy();
        const bar = el('bossBar');
        if (boss) {
            bar.querySelector('.name').textContent = (state.boss_name || 'Boss').toUpperCase();
            bar.querySelector('.fill').style.width = `${Math.max(0, 100 * boss.current_health / boss.max_health)}%`;
        }
        bar.classList.toggle('shown', show);
    }

    function updateVictory(state, myId) {
        const screen = el('victoryScreen');
        victoryShown = !!state.victory;
        if (!victoryShown) {
            screen.classList.remove('shown');
            return;
        }
        el('victoryCause').textContent = state.boss_name
            ? `The ${state.boss_name} has fallen.`
            : 'You found the way out of the dark.';
        el('victoryParty').innerHTML = (state.players || [])
            .map(p => `<span style="color: ${playerColor(p.id)}">${escapeHtml(p.name)}</span>`)
            .join(' · ');
        const run = state.run || {};
        const gold = (state.entities || [])
            .filter(e => e.controller === 'Player')
            .reduce((sum, e) => sum + (e.gold || 0), 0);
        const stat = (n, one, many) => `<span><b>${n}</b> ${n === 1 ? one : many}</span>`;
        el('victoryStats').innerHTML =
            stat(run.turns || 0, 'turn', 'turns') +
            stat(run.kills || 0, 'kill', 'kills') +
            stat(gold, 'gold', 'gold') +
            stat(run.falls || 0, 'fall', 'falls');
        screen.classList.add('shown');
    }

    // Called with every new game state
    function update(state, myId) {
        const first = mapVersion === null;
        if (first || state.map_version !== mapVersion) {
            playCard(cardText(state, myId, first, level), first);
            mapVersion = state.map_version;
            level = state.level;
            bossSeen = false;
            stairsDismissed = false;
        }
        wasVictory = !!state.victory;
        last = { state, myId };
        updateOverlays(state, myId);
    }

    function updateOverlays(state, myId) {
        updateStairs(state, myId);
        updateBoss(state, myId);
        updateVictory(state, myId);
    }

    // A key press. Returns true if it was ours (the game should do nothing else with it).
    function handleKey(e) {
        if (victoryShown) {
            if (e.key === 'Enter' && !e.repeat) send({ action: 'play_again' });
            return true;  // the game is over until someone plays again
        }
        // Except the browser's own shortcuts: reloading is what you'd try when it's slow to load
        if (busy()) return !(e.metaKey || e.ctrlKey || e.altKey || /^F\d+$/.test(e.key));
        if (promptShown && !e.repeat) {
            if (e.key === 'Enter') {
                descend();
                return true;
            }
            if (e.key === 'Escape') {
                stay();
                return true;
            }
        }
        return false;
    }

    window.LevelFlow = { init, showLoading, update, handleKey, holdingFrame, busy };
})();
