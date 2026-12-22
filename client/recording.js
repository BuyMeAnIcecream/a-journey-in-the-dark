// The note in the page's corner that says runs are recorded, with a switch to stop it for
// this browser. The server keeps the recordings (see src/recorder.rs): a browser that
// switched it off says so when it connects (`record=0`), and the switch tells the server at
// once, which throws away the run in progress rather than keep part of it.
//
// While recording is on, the browser also sends a random ID it made for itself the first time
// (`visitor=`), so runs from the same browser can be told apart from a stranger's. It is only
// that random string, kept in this browser's storage; clearing the site's data makes a new one.
(function () {
    const KEY = 'ajitd:record';
    const VISITOR_KEY = 'ajitd:visitor';
    let on = true;
    try { on = localStorage.getItem(KEY) !== '0'; } catch (e) { /* storage blocked: recorded, as the note says */ }
    // A page that shows the game inside itself (Newgrounds) asks its players first and passes the
    // answer in the address, so a dwarf who said no is never recorded, not even for one turn
    const asked = new URLSearchParams(location.search).get('record');
    if (asked === '0' || asked === '1') {
        on = asked === '1';
        remember();
    }

    function remember() {
        try { localStorage.setItem(KEY, on ? '1' : '0'); } catch (e) { /* storage blocked: this page only */ }
    }

    function show() {
        const note = document.getElementById('recordingNote');
        note.textContent = on ? 'We record runs.' : "Your runs aren't recorded.";
        note.title = on
            ? 'Each run is kept with a random ID this browser made for itself, so we can tell a returning dwarf from a new one. No IP address, no account, no name.'
            : '';
        document.getElementById('recordingToggle').textContent = on ? "Don't record mine" : 'Record mine';
    }

    function setup(sendCommand) {
        show();
        document.getElementById('recordingToggle').onclick = () => {
            on = !on;
            remember();
            sendCommand(on ? { action: 'record', on, visitor: visitor() } : { action: 'record', on });
            show();
        };
    }

    // This browser's ID, made on first use; null when storage is blocked
    function visitor() {
        try {
            let id = localStorage.getItem(VISITOR_KEY);
            if (!id) {
                const bytes = crypto.getRandomValues(new Uint8Array(16));
                id = Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
                localStorage.setItem(VISITOR_KEY, id);
            }
            return id;
        } catch (e) {
            return null;
        }
    }

    window.Recording = { isOn: () => on, visitor, setup };
})();
