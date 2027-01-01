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
    // Filter: a cutoff in Hz, positive for high-pass, negative for low-pass.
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

        // Biquad high-pass (filter > 0) or low-pass (filter < 0), as in ZzFX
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

    // An 8-bit brass note: a saw wave, bit-crushed to an old console's grainy sample rate,
    // with the harshest buzz filtered off. It swells in, holds, then fades with an echo.
    function horn(freq, at, hold, fade = .5, volume = .5) {
        return { at, p: [volume, 0, freq, .03, hold, fade, 2, 1, 0, 0, 0, 0, 0, 0, 0, .05, .14, .8, .05, 0, -1200] };
    }

    // An 8-bit drum hit: crushed, low-passed noise with a long tail
    function drum(at, volume = 1.2) {
        return { at, p: [volume, .1, 60, .005, .05, .5, 4, 1, 0, 0, 0, 0, 0, 0, 0, .05, .1, 1, 0, 0, -150] };
    }

    // The slap of a stick on a drum's hide: a short grainy thump dropping fast. It goes over a
    // drum hit, whose deep part laptop and phone speakers can't play
    function slap(at, volume = .7) {
        return { at, p: [volume, .05, 200, 0, .02, .13, 2, 1, -6, 0, 0, 0, 0, .4, 0, .08, 0, 1, 0, 0, -1500] };
    }

    // A pebble skittering off: a tiny bright click
    function pebble(at, freq) {
        return { at, p: [.35, .2, freq, 0, 0, .03, 4, 1, 0, 0, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 800] };
    }

    // Leaves brushed aside: a soft swish of high noise
    function rustle(at, freq) {
        return { at, p: [.5, .3, freq, .03, .04, .12, 4, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, .6, .03, 0, 1800] };
    }

    // --- The sounds ------------------------------------------------------------------
    // Each is one ZzFX list, or a list of { at: ms, p: ZzFX list } notes.
    const SOUNDS = {
        // A dwarf's blow lands on a monster: a short crunchy thwack
        // (The noise-based ones get more pitch randomness: on noise a little barely shows.)
        hit:     [.6, .25, 200, 0, .02, .1, 4, 1.5, -3, 0, 0, 0, 0, 1, 0, .06],
        // A critical hit: brighter, harder, longer
        crit:    [.85, .15, 420, 0, .03, .18, 2, 1, -5, 0, 0, 0, 0, .5, 0, .08, 0, .8],
        // A dwarf takes a blow: lower and rougher, so you can tell it's you getting hurt
        hurt:    [.7, .15, 140, 0, .04, .15, 2, 2, -2, 0, 0, 0, 0, .8, 0, .1],
        // A monster dies: a crunchy falling burst
        kill:    [.9, .25, 300, 0, .05, .35, 4, 1, -4, 0, 0, 0, 0, 1, 0, .15, 0, .7, .05],
        // A dwarf falls: a long low moan sliding down, with an echo
        death:   [1.3, 0, 260, .02, .25, .8, 2, 1.2, -.4, 0, 0, 0, 0, .4, 0, .15, .1, .6, .1],
        // Picking up gold: the classic two-note coin
        coin:    [.5, .05, 1675, 0, .06, .24, 1, 1.82, 0, 0, 837, .06],
        // Spending gold: three quick falling clinks
        buy:     [.8, 0, 1200, 0, .04, .2, 1, 1.8, 0, 0, -400, .05, .1],
        // A chest opens: a low creak sliding up, then a bright glint
        chest:   [.6, .05, 90, .02, .12, .2, 2, 2, 1.5, 0, 500, .14, 0, .4, 0, .08],
        // A wall punched through, in layers like the footsteps, so laptop and phone speakers
        // (which can't play the deep part) still get a crunch:
        // - a crack: a sharp, bright burst of noise as the fist lands, high-passed so it's all edge
        // - a thunk: a grainy saw note dropping fast, the weight of the blow
        // - a rumble: low noise of the stone coming down, for headphones
        // - pebbles: a few small clicks as the chips land
        crumble: [
            { at: 0, p: [.8, .1, 600, 0, .015, .09, 4, 1, -4, 0, 0, 0, 0, 2, 0, .04, 0, 1, 0, 0, 300] },
            { at: 0, p: [.7, .05, 220, 0, .03, .18, 2, 1, -8, 0, 0, 0, 0, .5, 0, .1, 0, 1, 0, 0, -2500] },
            { at: 20, p: [1.1, .3, 90, 0, .1, .5, 4, 1, -1, 0, 0, 0, 0, 1, 0, .2, 0, .6, .05, 0, -900] },
            pebble(190, 2400),
            pebble(280, 1800),
            pebble(400, 2900),
        ],
        // A hollow bush cut through: the blade's two quick clicks, twigs snapping under it, then
        // leaves coming down
        snip: [
            { at: 0, p: [.5, .05, 2600, 0, .005, .03, 2, 1, -20, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1200] },
            { at: 70, p: [.6, .05, 3200, 0, .005, .04, 2, 1, -25, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1200] },
            { at: 75, p: [.7, .1, 500, 0, .01, .06, 4, 1, -4, 0, 0, 0, 0, 2, 0, .04, 0, 1, 0, 0, 300] },
            rustle(90, 900),
            rustle(230, 1200),
            rustle(390, 800),
        ],
        // A bramble hacked down: a blunt chop, then the canes springing apart
        hack: [
            { at: 0, p: [.7, .1, 260, 0, .015, .1, 2, 1, -9, 0, 0, 0, 0, .6, 0, .08, 0, 1, 0, 0, -2200] },
            { at: 30, p: [.6, .1, 700, 0, .01, .06, 4, 1, -4, 0, 0, 0, 0, 2, 0, .04, 0, 1, 0, 0, 300] },
            rustle(80, 700),
            rustle(210, 1000),
        ],
        // Brambles coming up out of the paving: three rustles climbing
        grow: [rustle(0, 500), rustle(90, 750), rustle(190, 1050)],
        // The corrupt tree heaving up its trunk: old wood under strain
        creak: [.6, .1, 70, .05, .25, .2, 2, 2, .8, 0, 0, 0, 0, .5, 0, .1, 0, .8, 0, 0, -1500],
        // ...and bringing it down across the paving: a rush of air, then stone breaking
        sweep: [
            { at: 0, p: [1, .1, 160, 0, .04, .25, 2, 1, -6, 0, 0, 0, 0, .5, 0, .1, 0, 1, 0, 0, -1800] },
            { at: 10, p: [1.2, .3, 80, 0, .1, .5, 4, 1, -1, 0, 0, 0, 0, 1, 0, .2, 0, .6, .05, 0, -900] },
            pebble(170, 1900),
            pebble(260, 2500),
        ],
        // The werewolf's howl: up, held, and falling away
        howl: [
            { at: 0, p: [.4, .03, 260, .08, .12, .1, 0, 1, 3] },
            { at: 220, p: [.45, .03, 420, .04, .35, .5, 0, 1, -.35, 0, 0, 0, .13, 0, 0, 0, .06, .8, 0, .12] },
        ],
        // The brass gardener's shears opening: old blades scraping apart, then ringing
        shears: [
            { at: 0, p: [.5, .05, 900, .03, .12, .1, 2, 1, 6, 0, 0, 0, 0, .8, 0, .05, 0, .8, 0, 0, 700] },
            { at: 170, p: [.3, 0, 1760, .003, .05, .35, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, .6, .02, 0, 900] },
        ],
        // ...snapping shut as it charges: a rush, then the snip
        cut: [
            { at: 0, p: [.8, .1, 220, .02, .16, .12, 4, 1, 4, 0, 0, 0, 0, 1, 0, 0, 0, .8, 0, 0, -2200] },
            { at: 60, p: [.7, .05, 1400, .002, .02, .09, 2, 1, -8, 0, 0, 0, 0, .6, 0, .05, 0, 1, 0, 0, 900] },
        ],
        // ...and sticking fast in the paving: a heavy clunk with a dull ring after it
        jam: [
            { at: 0, p: [1.1, .05, 120, 0, .03, .18, 2, 1, -3, 0, 0, 0, 0, 1, 0, .1, 0, .8, 0, 0, -1500] },
            { at: 20, p: [.3, 0, 520, .002, .06, .3, 1, 1, -.4, 0, 0, 0, 0, 0, 0, 0, 0, .6, .03] },
        ],
        // A tuning fork in the garden: one soft, long note, two sines a hair apart so it wavers
        fork: [
            { at: 0, p: [.16, 0, 440, .03, .25, 1.6, 0, 1] },
            { at: 0, p: [.12, 0, 442.5, .03, .25, 1.6, 0, 1] },
        ],
        // A wardrum beaten: two heavy strokes, a quick third, then a low horn answering from
        // somewhere in the dark
        wardrum: [
            drum(0, 1.5), drum(260, 1.5), drum(420, 1.8),
            slap(0), slap(260), slap(420, .8),
            horn(73, 640, .5, .6, .55),      // D2
            horn(110, 640, .5, .6, .4),      // A2
        ],
        // The Warchief lines up a charge: two stamps of a boot and a horn that means you
        charge: [
            slap(0), drum(0, 1.2), slap(170, .8), drum(170, 1.4),
            horn(98, 300, .22, .3, .55),     // G2
            horn(139, 300, .22, .3, .4),     // C#3, the sour note over it
        ],
        // Drinking a potion: a soft rising bubble
        heal:    [.7, 0, 500, .05, .15, .3, 0, 1, 2, 0, 0, 0, .06, 0, 0, 0, .1],
        // Your dwarf's footsteps, two layers at once:
        // - a scuff: a short noise burst through a low-pass filter (the last number,
        //   negative = low-pass), so it is a muffled "tuk" that laptop speakers can play
        // - a thud: a low sine under it, for some body on headphones
        // Two feet, a touch apart. Both stay well below the other sounds.
        step: [
            { at: 0, p: [1.2, .2, 150, .003, 0, .05, 4, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, -250] },
            { at: 0, p: [.25, .1, 130, .006, 0, .07, 0, 1, -1.3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, -400] },
        ],
        step2: [
            { at: 0, p: [1.1, .2, 150, .003, 0, .05, 4, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, -220] },
            { at: 0, p: [.22, .1, 115, .006, 0, .07, 0, 1, -1.3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, -400] },
        ],
        // Moving along a feature's menu, and trying to pick what you can't have
        blip:    [.4, 0, 900, 0, .01, .03, 1],
        deny:    [.5, 0, 110, 0, .06, .06, 5, 1, 0, 0, 0, 0, 0, 0, 0, .05],
        // Level up: a horn call climbing in fifths and octaves (D, A, D), then a held D major
        // chord over a low D, landing with a drum
        levelup: [
            horn(147, 0, .12, .15),          // D3
            horn(220, 220, .12, .15),        // A3
            horn(294, 440, .2, .2),          // D4
            drum(720),
            horn(73, 720, .7, .9, .45),      // D2, the floor under the chord
            horn(147, 720, .7, .9, .35),     // D3
            horn(220, 720, .7, .9, .3),      // A3
            horn(294, 720, .7, .9, .35),     // D4
            horn(370, 720, .7, .9, .25),     // F#4, the major third that makes it shine
        ],
        // Down the stairs to the next depth: four falling notes
        descend: jingle([.6, 0, 0, .01, .1, .25, 1, 1, 0, 0, 0, 0, 0, 0, 0, .03, .08], [392, 330, 262, 196], 140),
        // The boss is beaten: a drum roll and a horn fanfare up the D major chord (A D F# A),
        // then the cadence home (G over G, A over A) to a full D major chord ringing out
        victory: [
            drum(0, .8), drum(150, .9), drum(300, 1),
            horn(73, 0, .4, .3, .35),        // D2 under the climb
            horn(220, 0, .1, .1),            // A3
            horn(294, 180, .1, .1),          // D4
            horn(370, 360, .1, .1),          // F#4
            horn(440, 540, .3, .2),          // A4, held
            horn(147, 540, .3, .2, .3),      // D3 under it
            horn(392, 1000, .12, .1),        // G4
            horn(98, 1000, .12, .1, .35),    // G2
            horn(440, 1200, .12, .1),        // A4
            horn(110, 1200, .12, .1, .35),   // A2
            drum(1400, 1.3),
            horn(73, 1400, .9, 1.2, .4),     // D2
            horn(147, 1400, .9, 1.2, .3),    // D3
            horn(220, 1400, .9, 1.2, .25),   // A3
            horn(294, 1400, .9, 1.2, .3),    // D4
            horn(370, 1400, .9, 1.2, .25),   // F#4
            horn(587, 1400, .9, 1.2, .3),    // D5 on top
        ],
    };

    // Sounds heard over and over. On top of the pitch randomness in their lists (the second
    // number), each play is a little quieter or louder, so a long fight or walk doesn't sound
    // like a machine.
    const VARIED = new Set(['hit', 'crit', 'hurt', 'kill', 'step', 'step2', 'coin']);
    const VOLUME_VARIATION = .2;  // up to 20% quieter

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
            warmUp();
        }
        if (ctx.state === 'suspended') ctx.resume();
    }
    document.addEventListener('keydown', unlock, true);
    document.addEventListener('pointerdown', unlock, true);
    // A phone counts a touch as permission for sound only once the finger lifts
    document.addEventListener('pointerup', unlock, true);

    function toBuffer(samples) {
        if (!samples.length) return null;
        const buffer = ctx.createBuffer(1, samples.length, SAMPLE_RATE);
        buffer.getChannelData(0).set(samples);
        return buffer;
    }

    function playBuffer(buffer, delaySec) {
        if (!buffer) return;
        const source = ctx.createBufferSource();
        source.buffer = buffer;
        source.connect(out);
        source.start(ctx.currentTime + delaySec);
    }

    function notesOf(sound) {
        return typeof sound[0] === 'object' ? sound : [{ at: 0, p: sound }];
    }

    // A sound's notes as { at, buffer }, synthesized now (with `gain` on each note's volume)
    function render(sound, gain = 1) {
        return notesOf(sound).map(note => {
            const p = note.p.slice();
            p[0] = (p[0] ?? 1) * gain;
            return { at: note.at, buffer: toBuffer(generate(...p)) };
        });
    }

    // Sounds that play the same every time are synthesized once and kept: the level-up and
    // victory fanfares are seconds of audio, too much to compute in the middle of a frame.
    const rendered = new Map();  // name -> [{ at, buffer }]
    function renderedFor(name) {
        if (!rendered.has(name)) rendered.set(name, render(SOUNDS[name]));
        return rendered.get(name);
    }

    // Once audio is on, synthesize the fixed sounds while the browser is idle
    function warmUp() {
        const idle = window.requestIdleCallback || (fn => setTimeout(fn, 200));
        const names = Object.keys(SOUNDS).filter(n => !VARIED.has(n));
        const next = () => {
            const name = names.shift();
            if (!name) return;
            renderedFor(name);
            idle(next);
        };
        idle(next);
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
        const notes = VARIED.has(name)
            ? render(sound, 1 - Math.random() * VOLUME_VARIATION)
            : renderedFor(name);
        for (const note of notes) playBuffer(note.buffer, delay + note.at / 1000);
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
