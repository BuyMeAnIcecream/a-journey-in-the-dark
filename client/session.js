// Which game this page plays (the room), who this browser is in it (the rejoin token),
// and the start screen for choosing solo or playing with a friend.
//
// - A game is identified by a short room code in the URL: /?room=K7MQX. Sharing that
//   link invites someone into the same dungeon.
// - The browser keeps a random token per room. Reconnecting with it gives you your own
//   character back, after a reload, a dropped connection or closing and reopening the tab.
// - The browser also remembers which room it was last in, so the start screen can offer to
//   go on with that run while the server still keeps it.
// - Two tabs in the same browser get different tokens (a Web Lock marks a token as in use),
//   so they play as two players rather than fighting over one character.
(function () {
    // No 0/O, 1/I/L: codes are easy to read out loud
    const CODE_ALPHABET = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';

    const session = { room: null, token: null, players: null };

    function newRoomCode() {
        const bytes = crypto.getRandomValues(new Uint8Array(5));
        return Array.from(bytes, b => CODE_ALPHABET[b % CODE_ALPHABET.length]).join('');
    }

    function normalizeCode(code) {
        const c = (code || '').trim().toUpperCase();
        return /^[A-Z0-9-]{3,16}$/.test(c) ? c : null;
    }

    function newToken() {
        const bytes = crypto.getRandomValues(new Uint8Array(16));
        return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
    }

    // Hold a Web Lock on this token for as long as the page is open. Returns false if another
    // tab holds it. Without Web Locks (plain http on a LAN address) every token is "free";
    // the server then hands the character to the newest tab and tells the other one.
    function tryClaim(room, token) {
        if (!navigator.locks) return Promise.resolve(true);
        return new Promise(resolve => {
            navigator.locks.request(`ajitd:${room}:${token}`, { ifAvailable: true }, lock => {
                if (!lock) { resolve(false); return; }
                resolve(true);
                return new Promise(() => {}); // released when the page goes away
            });
        });
    }

    const LAST_ROOM = 'ajitd:last-room';

    // The tokens this page may use for a room: this tab's own first (survives reloads), then
    // the browser's (survives closing the tab)
    function savedTokens(room) {
        const key = `ajitd:token:${room}`;
        return [sessionStorage.getItem(key), localStorage.getItem(key)].filter(Boolean);
    }

    async function claimToken(room) {
        const key = `ajitd:token:${room}`;
        let token = null;
        for (const t of savedTokens(room)) {
            if (await tryClaim(room, t)) { token = t; break; }
        }
        if (!token) {
            token = newToken();
            await tryClaim(room, token);
        }
        sessionStorage.setItem(key, token);
        localStorage.setItem(key, token);
        return token;
    }

    // The run this browser has in a room (the last one it played, unless told which), if the
    // server still keeps it and no other tab is in it: { room, name, depth, fallen }; null if
    // not, undefined if we couldn't find out (no answer, storage blocked)
    async function waitingRun(inRoom) {
        try {
            const room = inRoom || normalizeCode(localStorage.getItem(LAST_ROOM));
            if (!room) return null;
            const locks = navigator.locks ? (await navigator.locks.query()).held : [];
            const token = savedTokens(room).find(t => !locks.some(l => l.name === `ajitd:${room}:${t}`));
            if (!token) return null;
            const answer = await fetch('api/waiting-run', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ room, token }),
                signal: AbortSignal.timeout(2000),  // the start screen waits for this
            });
            const run = await answer.json();
            return run && { room, ...run };
        } catch {
            return undefined;
        }
    }

    function inviteLink() {
        return `${location.origin}${location.pathname}?room=${session.room}`;
    }

    // ---- Start screen ----

    function el(id) { return document.getElementById(id); }

    function showLobby(message) {
        el('lobby').style.display = 'flex';
        el('lobbyMessage').textContent = message || '';
        el('lobbyMessage').style.display = message ? 'block' : 'none';
        el('lobbyReplaced').style.display = 'none';
        el('lobbyChoices').style.display = 'block';
    }

    function hideLobby() {
        el('lobby').style.display = 'none';
    }

    // Offer to go on with `run`, or nothing if it's null
    function offerRun(run) {
        el('continueRun').classList.toggle('waiting', !!run);
        if (!run) return;
        el('continueHint').textContent = run.fallen
            ? `${run.name} fell on depth ${run.depth}, but the party fights on`
            : `${run.name} is on depth ${run.depth}, pretending not to have noticed you left`;
    }

    // Ask how to play; resolves with the room to join once the player chooses
    async function chooseGame(message) {
        const offered = await waitingRun();
        offerRun(offered);
        showLobby(message);
        return new Promise(resolve => {
            el('continueRun').onclick = async () => {
                // The page may have sat here longer than the dungeon waits. Joining then would
                // quietly start a new one, so ask again first, about the run on the button:
                // another tab may have started a newer one since
                const run = await waitingRun(offered.room);
                if (run) return resolve({ room: run.room, players: null });
                if (run === undefined) return showLobby('No answer from the dungeon. Try again in a moment.');
                offerRun(null);
                showLobby('That run is gone. The dungeon got tired of waiting.');
            };
            el('playSolo').onclick = () => resolve({ room: newRoomCode(), players: 1 });
            el('playFriend').onclick = () => resolve({ room: newRoomCode(), players: 2 });
            const join = () => {
                const code = normalizeCode(el('joinCode').value);
                if (code) resolve({ room: code, players: null });
                else el('joinCode').classList.add('invalid');
            };
            el('joinButton').onclick = join;
            el('joinCode').onkeydown = e => { el('joinCode').classList.remove('invalid'); if (e.key === 'Enter') join(); };
        });
    }

    async function enter(room, players) {
        session.room = room;
        session.players = players;
        session.token = await claimToken(room);
        history.replaceState(null, '', `${location.pathname}?room=${room}`);
        hideLobby();
    }

    // Decide which game to play: the one in the URL, or the player's choice
    async function begin() {
        const fromUrl = normalizeCode(new URLSearchParams(location.search).get('room'));
        if (fromUrl) {
            await enter(fromUrl, null);
        } else {
            const choice = await chooseGame();
            await enter(choice.room, choice.players);
        }
        return session;
    }

    // ---- Messages from the server about the session ----

    function onWelcome(msg) {
        el('roomCode').textContent = msg.room;
        localStorage.setItem(LAST_ROOM, msg.room);
    }

    // The server refused the game (full, bad code): back to the start screen
    async function onError(msg, reconnect) {
        history.replaceState(null, '', location.pathname);
        const choice = await chooseGame(msg.message || 'Could not join that game.');
        await enter(choice.room, choice.players);
        reconnect();
    }

    // Another tab of this browser took over this character
    function onReplaced(msg, reconnect) {
        el('lobby').style.display = 'flex';
        el('lobbyChoices').style.display = 'none';
        el('lobbyMessage').style.display = 'none';
        el('lobbyReplaced').style.display = 'block';
        el('replacedText').textContent = msg.message || "You're playing this game somewhere else.";
        el('playHere').onclick = () => { hideLobby(); reconnect(); };
    }

    // On a phone the invite goes out through the phone's own share sheet (Messages, WhatsApp...),
    // because that's how people send a link from one. A computer copies it, and so does a phone
    // without a share sheet. The share has to start from the tap itself, so nothing waits before it.
    function sendInvite() {
        const link = inviteLink();
        const touch = window.PhoneLayout.isPhone() || document.body.classList.contains('touch');
        if (touch && navigator.share) {
            navigator.share({
                title: 'A Journey in the Dark',
                text: "I'm in a dungeon and it's very dark. Bring an axe, and maybe a snack.",
                url: link,
            }).catch(err => {
                // Closing the share sheet without picking anyone is fine; a sheet that wouldn't
                // open at all still has to get the link out somehow
                if (err.name !== 'AbortError') copyInvite(link);
            });
            return;
        }
        copyInvite(link);
    }

    // The "Link copied!" shows on the party panel's button, which a solo game's invite also
    // opens. A phone's sheet may be down, so there it's said in the log under the view as well.
    async function copyInvite(link) {
        try {
            await navigator.clipboard.writeText(link);
            el('copyInvite').textContent = 'Link copied!';
            if (window.PhoneLayout.isPhone()) {
                window.GameConsole.addMessage({ text: 'Invite link copied. Paste it to a friend.', message_type: 'LevelEvent' });
            }
        } catch {
            // No clipboard access (plain http): show the link so it can be copied by hand
            window.prompt('Copy this link and send it to your friend:', link);
        }
        setTimeout(() => { el('copyInvite').textContent = 'Share invite link'; }, 2000);
    }

    // A solo game becomes one for two, and the link goes out
    let inviteFriend = () => {};

    // Leaving takes two clicks, so a stray one doesn't end a solo run
    function confirmLeave(button, leaveGame) {
        const label = button.textContent;
        let armed = null;
        button.onclick = () => {
            if (armed) { clearTimeout(armed); leaveGame(); return; }
            button.textContent = 'Really leave?';
            button.classList.add('confirm');
            armed = setTimeout(() => {
                armed = null;
                button.textContent = label;
                button.classList.remove('confirm');
            }, 3000);
        };
    }

    // Share invite link, Invite a friend (a solo game becomes one for two) and Leave game
    function setupButtons(send, leaveGame) {
        inviteFriend = () => {
            send({ action: 'invite_friend' });
            sendInvite();
        };
        el('copyInvite').onclick = sendInvite;
        el('inviteFriend').onclick = () => inviteFriend();
        confirmLeave(el('leaveGame'), leaveGame);
        // A clicked button keeps the keyboard's focus; Enter or Space would press it again
        for (const id of ['copyInvite', 'inviteFriend', 'leaveGame']) {
            el(id).addEventListener('click', e => e.currentTarget.blur());
        }
    }

    // Back to the start screen. This room's token is forgotten: the dwarf it belonged to is gone.
    function leave() {
        const key = `ajitd:token:${session.room}`;
        sessionStorage.removeItem(key);
        localStorage.removeItem(key);
        if (localStorage.getItem(LAST_ROOM) === session.room) localStorage.removeItem(LAST_ROOM);
        location.href = location.pathname;
    }

    window.Session = { session, begin, onWelcome, onError, onReplaced, setupButtons, leave, sendInvite, inviteFriend: () => inviteFriend() };
})();
