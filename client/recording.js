// The note in the page's corner that says runs are recorded, with a switch to stop it for
// this browser. The server keeps the recordings (see src/recorder.rs): a browser that
// switched it off says so when it connects (`record=0`), and the switch tells the server at
// once, which throws away the run in progress rather than keep part of it.
(function () {
    const KEY = 'ajitd:record';
    let on = true;
    try { on = localStorage.getItem(KEY) !== '0'; } catch (e) { /* storage blocked: recorded, as the note says */ }

    function show() {
        document.getElementById('recordingNote').textContent = on
            ? 'We record runs.'
            : "Your runs aren't recorded.";
        document.getElementById('recordingToggle').textContent = on ? "Don't record mine" : 'Record mine';
    }

    function setup(sendCommand) {
        show();
        document.getElementById('recordingToggle').onclick = () => {
            on = !on;
            try { localStorage.setItem(KEY, on ? '1' : '0'); } catch (e) { /* storage blocked: this page only */ }
            sendCommand({ action: 'record', on });
            show();
        };
    }

    window.Recording = { isOn: () => on, setup };
})();
