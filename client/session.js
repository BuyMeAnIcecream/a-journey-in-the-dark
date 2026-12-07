// Which game this page plays (the room), who this browser is in it (the rejoin token),
// and the start screen for choosing solo or playing with a friend.
//
// - A game is identified by a short room code in the URL: /?room=K7MQX. Sharing that
//   link invites someone into the same dungeon.
// - The browser keeps a random token per room. Reconnecting with it gives you your own
//   character back, after a reload, a dropped connection or closing and reopening the tab.
// - Two tabs in the same browser get different tokens (a Web Lock marks a token as in use),
//   so they play as two players rather than fighting over one character.
(function () {
    // No 0/O, 1/I/L: codes are easy to read out loud
    const CODE_ALPHABET = 'ABCDEFGHJKMNPQRSTUVWXYZ23456789';

    const session = { room: null, token: null, players: null, capacity: null };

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

    async function claimToken(room) {
        const key = `ajitd:token:${room}`;
        // This tab's own token first (survives reloads), then the browser's (survives closing the tab)
        const candidates = [sessionStorage.getItem(key), localStorage.getItem(key)].filter(Boolean);
        let token = null;
        for (const t of candidates) {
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

    // Ask how to play; resolves with the room to join once the player chooses
    function chooseGame(message) {
        showLobby(message);
        return new Promise(resolve => {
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
        history.replaceState(null, '', `?room=${room}`);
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
        session.capacity = msg.capacity;
        el('roomCode').textContent = msg.room;
        el('roomBar').style.display = msg.capacity > 1 ? 'flex' : 'none';
    }

    // After every state update: nudge to invite while seats are free
    function onPlayers(players) {
        if (!session.capacity || session.capacity < 2) return;
        const waiting = players.length < session.capacity;
        el('roomHint').textContent = waiting ? 'Waiting for your friend. Send them the link.' : '';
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

    function setupInvite() {
        el('copyInvite').onclick = async () => {
            const link = inviteLink();
            try {
                await navigator.clipboard.writeText(link);
                el('copyInvite').textContent = 'Link copied!';
            } catch {
                // No clipboard access (plain http): show the link so it can be copied by hand
                window.prompt('Copy this link and send it to your friend:', link);
            }
            setTimeout(() => { el('copyInvite').textContent = 'Copy invite link'; }, 2000);
        };
    }

    window.Session = { session, begin, onWelcome, onPlayers, onError, onReplaced, setupInvite };
})();
