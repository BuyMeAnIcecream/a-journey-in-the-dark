// Getting from one level to the next, and winning.
//
// - The stairs: standing on them shows a prompt; Enter takes the whole party down. Whoever
//   stands there decides for everyone; the others see who led them down.
// - Between levels (and when a run starts over) the view fades to black, the level's card
//   shows ("LEVEL 2 OF 3 / The Deep Mines / Bivor led the party down."), then the new level
//   fades in. The old picture stays on screen while it darkens, so the new map never flashes.
// - The boss's health bar, once he's in sight.
// - The victory screen, with the run's totals and a button to play again.
(function () {
    const FADE_TO_BLACK_MS = 450;   // #levelCard.dark's transition
    const CARD_MS = 2000;           // how long the card stays up once the screen is black
    const WORDS_DELAY_MS = 150;
    const BOSS_SIGHT = 6;           // squares from you at which the boss's bar appears
    const MY_COLOR = '#00ff00';     // as in game.js
    const TEAMMATE_COLOR = '#3d9bff';

    let send = () => {};
    let mapVersion = null;
    let level = null;
    let wasVictory = false;
    let phase = 'idle';             // 'fading': holding the old picture while it darkens; 'card'; 'idle'
    let timers = [];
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

    // `sendCommand(obj)` sends a command to the server
    function init(sendCommand) {
        send = sendCommand;
        el('playAgain').addEventListener('click', () => send({ action: 'play_again' }));
    }

    function myName(state, myId) {
        const me = (state.players || []).find(p => p.id === myId);
        return me ? me.name : null;
    }

    // The card's three lines for the level we just arrived on
    function cardText(state, myId, first, previousLevel) {
        const depth = state.final_level > 1 ? `LEVEL ${state.level} OF ${state.final_level}` : 'THE DUNGEON';
        const name = state.level_name || `Level ${state.level}`;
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

    // Black out the view, show the card, then let the new level fade in. `fromBlack` starts
    // already dark (the first level, when there's no old picture to fade from).
    function playCard(text, fromBlack) {
        timers.forEach(clearTimeout);
        timers = [];
        const card = el('levelCard');
        card.querySelector('.depth').textContent = text.depth;
        card.querySelector('.name').textContent = text.name;
        card.querySelector('.leader').textContent = text.leader;
        card.classList.remove('words');
        const words = () => card.classList.add('words');
        let blackAt;
        if (fromBlack) {
            card.classList.add('instant', 'dark');
            void card.offsetWidth;  // apply the instant black before turning transitions back on
            card.classList.remove('instant');
            phase = 'card';
            blackAt = 0;
        } else {
            phase = 'fading';
            card.classList.add('dark');
            blackAt = FADE_TO_BLACK_MS;
            after(blackAt, () => { phase = 'card'; });
        }
        after(blackAt + WORDS_DELAY_MS, words);
        after(blackAt + CARD_MS, () => {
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

    // Worked out here rather than taken from the update's on_stairs: one update goes to every
    // player, so that flag is about whoever moved last, not necessarily you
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
                ? `Stairs down to level ${state.level + 1}. The whole party goes.`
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
            .map(p => `<span style="color: ${p.id === myId ? MY_COLOR : TEAMMATE_COLOR}">${escapeHtml(p.name)}</span>`)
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
        if (busy()) return true;
        if (promptShown && !e.repeat) {
            if (e.key === 'Enter') {
                send({ action: '', confirm_stairs: true });
                return true;
            }
            if (e.key === 'Escape') {
                stairsDismissed = true;
                el('stairsPrompt').classList.remove('shown');
                promptShown = false;
                return true;
            }
        }
        return false;
    }

    window.LevelFlow = { init, update, handleKey, holdingFrame, busy };
})();
