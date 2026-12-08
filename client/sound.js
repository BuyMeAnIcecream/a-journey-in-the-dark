// Sound effects, synthesized on the spot: no audio files, every sound is a short list of
// numbers in the ZzFX format. To change one, paste its list into the ZzFX sound designer
// (search "ZzFX"), tweak it by ear, and paste the new list back into SOUNDS below.
//
//   Sound.play('coin')            play now
//   Sound.play('hit', atMs)       play at a performance.now() time (to land with an animation)
//   Sound.toggleMuted()           M in the game; remembered in this browser
//
// Browsers keep audio off until the player presses a key or clicks, so nothing sounds
// before that; sounds asked for earlier are skipped.
(function () {
    const VOLUME = 0.3;
    const SAMPLE_RATE = 44100;

    // --- ZzFX synth -------------------------------------------------------------------
    // A port of ZzFX by Frank Force (MIT licence, github.com/KilledByAPixel/ZzFX), so lists
    // made in its designer sound the same here. Parameters, in order (blank = default):
    //   volume, randomness, frequency, attack, sustain, release, shape, shapeCurve, slide,
    //   deltaSlide, pitchJump, pitchJumpTime, repeatTime, noise, modulation, bitCrush,
    //   delay, sustainVolume, decay, tremolo, filter
    // Shapes: 0 sine, 1 triangle, 2 saw, 3 tan, 4 noise, 5 square.
    function generate(
        volume = 1, randomness = .05, frequency = 220, attack = 0, sustain = 0,
        release = .1, shape = 0, shapeCurve = 1, slide = 0, deltaSlide = 0,
        pitchJump = 0, pitchJumpTime = 0, repeatTime = 0, noise = 0, modulation = 0,
        bitCrush = 0, delay = 0, sustainVolume = 1, decay = 0, tremolo = 0, filter = 0
    ) {
        const PI2 = Math.PI * 2;
        const sr = SAMPLE_RATE;
        const sign = v => v < 0 ? -1 : 1;
        let startSlide = slide *= 500 * PI2 / sr / sr;
        let startFrequency = frequency *= (1 + randomness * 2 * Math.random() - randomness) * PI2 / sr;
        const b = [];
        let t = 0, tm = 0, i = 0, j = 1, r = 0, c = 0, s = 0, f;

        // Biquad low-pass (filter > 0) or high-pass (filter < 0)
        const quality = 2, w = PI2 * Math.abs(filter) * 2 / sr;
        const cos = Math.cos(w), alpha = Math.sin(w) / 2 / quality;
        const a0 = 1 + alpha, a1 = -2 * cos / a0, a2 = (1 - alpha) / a0;
        const b0 = (1 + sign(filter) * cos) / 2 / a0, b1 = -(sign(filter) + cos) / a0, b2 = b0;
        let x2 = 0, x1 = 0, y2 = 0, y1 = 0;

        attack = attack * sr + 9;  // a minimum attack, so the sound doesn't click on
        decay *= sr;
        sustain *= sr;
        release *= sr;
        delay *= sr;
        deltaSlide *= 500 * PI2 / sr ** 3;
        modulation *= PI2 / sr;
        pitchJump *= PI2 / sr;
        pitchJumpTime *= sr;
        repeatTime = repeatTime * sr | 0;

        const length = attack + decay + sustain + release + delay | 0;
        for (; i < length; b[i++] = s * volume) {
            if (!(++c % (bitCrush * 100 | 0))) {
                s = shape > 4 ? (t / PI2 % 1 < .5 ? 1 : -1)                    // square
                  : shape > 3 ? Math.sin(t ** 3)                                 // noise
                  : shape > 2 ? Math.max(Math.min(Math.tan(t), 1), -1)           // tan
                  : shape > 1 ? 1 - (2 * t / PI2 % 2 + 2) % 2                    // saw
                  : shape > 0 ? 1 - 4 * Math.abs(Math.round(t / PI2) - t / PI2)  // triangle
                  : Math.sin(t);                                                 // sine

                s = (repeatTime ? 1 - tremolo + tremolo * Math.sin(PI2 * i / repeatTime) : 1) *
                    sign(s) * (Math.abs(s) ** shapeCurve) *
                    (i < attack ? i / attack
                     : i < attack + decay ? 1 - ((i - attack) / decay) * (1 - sustainVolume)
                     : i < attack + decay + sustain ? sustainVolume
                     : i < length - delay ? (length - i - delay) / release * sustainVolume
                     : 0);

                s = delay ? s / 2 + (delay > i ? 0 :
                    (i < length - delay ? 1 : (length - i) / delay) * b[i - delay | 0] / 2 / volume) : s;

                if (filter) s = y1 = b2 * x2 + b1 * (x2 = x1) + b0 * (x1 = s) - a2 * y2 - a1 * (y2 = y1);
            }

            f = (frequency += slide += deltaSlide) * Math.cos(modulation * tm++);
            t += f + f * noise * Math.sin(i ** 5);

            if (j && ++j > pitchJumpTime) {
                frequency += pitchJump;
                startFrequency += pitchJump;
                j = 0;
            }
            if (repeatTime && !(++r % repeatTime)) {
                frequency = startFrequency;
                slide = startSlide;
                j = j || 1;
            }
        }
        return b;
    }

    // A little tune: the same note shape played at each frequency, `stepMs` apart
    function jingle(note, freqs, stepMs) {
        return freqs.map((freq, n) => {
            const p = note.slice();
            p[2] = freq;
            return { at: n * stepMs, p };
        });
    }

    // --- The sounds ------------------------------------------------------------------
    // Each is one ZzFX list, or a list of { at: ms, p: ZzFX list } notes.
    const NOTE = [.5, 0, 0, 0, .06, .14, 5, 1, 0, 0, 0, 0, 0, 0, 0, .02];  // short square blip
    const SOUNDS = {
        // A dwarf's blow lands on a monster: a short crunchy thwack
        hit:     [1, .1, 200, 0, .02, .1, 4, 1.5, -3, 0, 0, 0, 0, 1, 0, .06],
        // A critical hit: brighter, harder, longer
        crit:    [1.2, .1, 420, 0, .03, .18, 2, 1, -5, 0, 0, 0, 0, .5, 0, .08, 0, .8],
        // A dwarf takes a blow: lower and rougher, so you can tell it's you getting hurt
        hurt:    [1, .1, 140, 0, .04, .15, 2, 2, -2, 0, 0, 0, 0, .8, 0, .1],
        // A monster dies: a crunchy falling burst
        kill:    [1.2, .1, 300, 0, .05, .35, 4, 1, -4, 0, 0, 0, 0, 1, 0, .15, 0, .7, .05],
        // A dwarf falls: a long low moan sliding down, with an echo
        death:   [1.3, 0, 260, .02, .25, .8, 2, 1.2, -.4, 0, 0, 0, 0, .4, 0, .15, .1, .6, .1],
        // Picking up gold: the classic two-note coin
        coin:    [.8, .05, 1675, 0, .06, .24, 1, 1.82, 0, 0, 837, .06],
        // Spending gold: three quick falling clinks
        buy:     [.8, 0, 1200, 0, .04, .2, 1, 1.8, 0, 0, -400, .05, .1],
        // A chest opens: a low creak sliding up, then a bright glint
        chest:   [1, .05, 90, .02, .12, .2, 2, 2, 1.5, 0, 500, .14, 0, .4, 0, .08],
        // Drinking a potion: a soft rising bubble
        heal:    [.7, 0, 500, .05, .15, .3, 0, 1, 2, 0, 0, 0, .06, 0, 0, 0, .1],
        // Your dwarf's footsteps: a soft, low, muffled tap, far quieter than everything else.
        // Two feet, a touch apart in pitch, and the randomness keeps a long walk from droning.
        step:    [.12, .25, 70, 0, 0, .035, 4, 1, 0, 0, 0, 0, 0, .3, 0, 0, 0, 1, 0, 0, 350],
        step2:   [.1, .25, 60, 0, 0, .035, 4, 1, 0, 0, 0, 0, 0, .3, 0, 0, 0, 1, 0, 0, 300],
        // Moving along the shop menu, and trying to buy what you can't afford
        blip:    [.4, 0, 900, 0, .01, .03, 1],
        deny:    [.5, 0, 110, 0, .06, .06, 5, 1, 0, 0, 0, 0, 0, 0, 0, .05],
        // Level up: a quick rising arpeggio (C E G C)
        levelup: jingle(NOTE, [523, 659, 784, 1047], 70),
        // Down the stairs to the next depth: four falling notes
        descend: jingle([.6, 0, 0, .01, .1, .25, 1, 1, 0, 0, 0, 0, 0, 0, 0, .03, .08], [392, 330, 262, 196], 140),
        // The boss is beaten
        victory: jingle([.6, 0, 0, 0, .1, .3, 5, 1, 0, 0, 0, 0, 0, 0, 0, .02], [523, 659, 784, 1047, 784, 1047], 120),
    };

    // --- Playback --------------------------------------------------------------------
    const MUTE_KEY = 'journey.soundMuted';
    let muted = false;
    try { muted = localStorage.getItem(MUTE_KEY) === '1'; } catch (e) { /* storage blocked */ }

    let ctx = null;
    let out = null;
    const recent = new Map();  // name -> when it last started, so a pile of coins clinks once

    // Start audio on the player's first key or click (browsers allow it only then)
    function unlock() {
        if (!ctx) {
            const AC = window.AudioContext || window.webkitAudioContext;
            if (!AC) return;
            ctx = new AC();
            out = ctx.createGain();
            out.gain.value = VOLUME;
            out.connect(ctx.destination);
        }
        if (ctx.state === 'suspended') ctx.resume();
    }
    document.addEventListener('keydown', unlock, true);
    document.addEventListener('pointerdown', unlock, true);

    function playSamples(samples, delaySec) {
        if (!samples.length) return;
        const buffer = ctx.createBuffer(1, samples.length, SAMPLE_RATE);
        buffer.getChannelData(0).set(samples);
        const source = ctx.createBufferSource();
        source.buffer = buffer;
        source.connect(out);
        source.start(ctx.currentTime + delaySec);
    }

    // Play a sound by name, now or at `at` (a performance.now() time)
    function play(name, at) {
        if (muted || !ctx || ctx.state !== 'running') return;
        const sound = SOUNDS[name];
        if (!sound) return;
        const when = Math.max(performance.now(), at || 0);
        // The same sound twice at almost the same moment is just louder: play it once
        if (Math.abs((recent.get(name) ?? -1e9) - when) < 40) return;
        recent.set(name, when);
        const delay = (when - performance.now()) / 1000;
        const notes = typeof sound[0] === 'object' ? sound : [{ at: 0, p: sound }];
        for (const note of notes) playSamples(generate(...note.p), delay + note.at / 1000);
    }

    function isMuted() {
        return muted;
    }

    function toggleMuted() {
        muted = !muted;
        try { localStorage.setItem(MUTE_KEY, muted ? '1' : '0'); } catch (e) { /* storage blocked */ }
        if (!muted) play('blip');
        return muted;
    }

    window.Sound = { play, isMuted, toggleMuted, SOUNDS };
})();
