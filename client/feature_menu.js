// The menu of a room feature: bump into a vending machine, a gambling machine, a shrine, an
// anvil or a training dummy and it opens above it. A dummy's menu also shows the skill it
// teaches: its name and what it does, beside its icon. While it is open it takes over the keys
// and the game waits for you:
//   A / D (or Left / Right)   move the selector (a vending machine's items)
//   Space (or Enter)          buy / pull / pray / trade / learn
//   Escape                    leave
// What you can't do right now (too little gold, nothing to trade) is greyed out. Using a
// feature doesn't use up your turn. With the menu closed, Space is Wait again (in a fight,
// your action for the round). The server decides what happens; the menu only shows the
// choices and sends the one you pick. It is drawn on its own canvas above the lighting, so the
// dark never hides it.
(function () {
    const SLOT = 34;              // one choice's box, in canvas pixels
    const GAP = 4;
    const PAD = 6;
    const LABEL_ROW = 13;
    const ARROW = 5;              // space between the feature and the choices
    const GOLD = '#ffd23f';
    const BLOOD = '#e0605a';
    const MUTED = '#6d6a75';
    const FRAME = '#5a5464';      // the edge of the squares you haven't picked
    const SQUARE = '#120f18';     // inside each square
    const DIM = 'rgba(0, 0, 0, 0.6)';  // over the rest of the game while the menu is open
    const CARD_W = 150;           // the dummy's skill card: its name and what it does
    const CARD_PAD = 5;
    const NAME_ROW = 13;
    const LINE = 10;
    const TEXT = '#d8d4e0';

    let featureIndex = null;      // the open feature's index in state.features, or null
    let selected = 0;
    let pending = false;          // a choice sent, waiting for the server's next update

    function isOpen() {
        return featureIndex !== null;
    }

    function open(index) {
        featureIndex = index;
        selected = 0;
        pending = false;
    }

    function close() {
        featureIndex = null;
        pending = false;
    }

    function findFeature(state) {
        return isOpen() && state && state.features ? state.features[featureIndex] || null : null;
    }

    function findMe(state, myId) {
        return state && state.entities && state.entities.find(e => e.id === myId) || null;
    }

    // The choices the open feature offers right now, each { objectId, text, colour, ok }:
    // what's in the square (an item's sprite, or a "?"), the line under it, and whether you can
    // pick it. `why` says what's missing when you can't.
    function choices(feature, me) {
        const gold = me ? me.gold || 0 : 0;
        switch (feature.kind) {
            case 'shop':
                return feature.items.map(item => ({
                    objectId: item.object_id, text: `${item.price}g`, colour: GOLD,
                    ok: gold >= item.price, why: `need ${item.price - gold} more gold`,
                }));
            case 'anvil': {
                const held = me ? Object.keys(me.items || {}) : [];
                return feature.items.map(item => ({
                    objectId: item.object_id, text: 'swap', colour: GOLD,
                    ok: held.some(id => id !== item.object_id), why: 'no item to give',
                }));
            }
            case 'dummy':
                return feature.items.map(item => {
                    const known = !!me && me.skill === item.object_id;
                    return {
                        objectId: item.object_id, text: `${item.price}g`, colour: GOLD,
                        ok: !known && gold >= item.price,
                        why: known ? 'you know it already' : `need ${item.price - gold} more gold`,
                    };
                });
            case 'gamble':
                return [{
                    text: `${feature.price}g`, colour: GOLD,
                    ok: gold >= feature.price, why: `need ${feature.price - gold} more gold`,
                }];
            case 'shrine':
                return [{
                    text: `-${feature.price}%`, colour: BLOOD,
                    ok: !!me && me.current_health > 1, why: 'too weak',
                }];
            default:
                return [];
        }
    }

    const VERBS = { shop: 'Buy', gamble: 'Pull', shrine: 'Pray', anvil: 'Trade', dummy: 'Learn' };

    // Called with every new game state: the menu closes once the feature is spent (by you or
    // anyone else), or if you died or are no longer next to it. Whatever we sent has been
    // answered by now.
    function update(state, myId) {
        pending = false;
        if (!isOpen()) return;
        const feature = findFeature(state);
        const me = findMe(state, myId);
        const nextTo = me && feature && Math.abs(me.x - feature.x) + Math.abs(me.y - feature.y) === 1;
        if (!feature || feature.spent || !me || me.current_health <= 0 || !nextTo) close();
    }

    // Handles a key while the menu is open. Returns true if the key was the menu's.
    // `send(feature, slot)` asks the server to use it.
    function handleKey(e, state, myId, send) {
        if (!isOpen()) return false;
        const feature = findFeature(state);
        if (!feature) { close(); return false; }
        // A held key repeats: ignore that, or holding the key you bumped the feature with
        // would spin the selector or pull the machine again and again
        if (e.repeat) return true;
        const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
        const options = choices(feature, findMe(state, myId));
        const count = options.length;
        if ((key === 'a' || key === 'ArrowLeft') && count > 1) {
            selected = (selected + count - 1) % count;
            window.Sound.play('blip');
        } else if ((key === 'd' || key === 'ArrowRight') && count > 1) {
            selected = (selected + 1) % count;
            window.Sound.play('blip');
        } else if (key === ' ' || key === 'Enter') {
            const choice = options[selected];
            if (!pending && choice && choice.ok) {
                pending = true;
                send(featureIndex, selected);  // the server's answer brings the sound
            } else if (!pending && choice) {
                window.Sound.play('deny');
            }
        } else if (key === 'Escape') {
            close();
        }
        // Every other key is swallowed too: the menu has the controls while it's open
        return true;
    }

    // Draw the menu, if one is open, on the overlay canvas, over what's already there.
    // `toScreen(x, y)` gives a map square's top-left corner in canvas pixels; `sprite(objectId)`
    // gives { sheet, sx, sy } or null.
    function draw(ctx, state, myId, toScreen, tile, sprite) {
        // The canvas may be drawn at 2x for sharp text; work in game pixels
        const scale = ctx.getTransform().a || 1;
        const W = ctx.canvas.width / scale;
        const H = ctx.canvas.height / scale;
        const feature = findFeature(state);
        if (!feature) return;
        const me = findMe(state, myId);
        const options = choices(feature, me);

        // A dummy's skill gets a card beside its icon: the skill's name, then what it does
        const skill = feature.kind === 'dummy' && options[0] ? window.Skills.info(options[0].objectId) : null;
        ctx.font = '8px monospace';
        const lines = skill ? wrap(ctx, skill.description, CARD_W - CARD_PAD * 2) : [];
        const cardHeight = skill ? CARD_PAD * 2 + NAME_ROW + lines.length * LINE : 0;

        const width = PAD * 2 + options.length * SLOT + (options.length - 1) * GAP + (skill ? GAP + CARD_W : 0);
        const height = PAD + Math.max(SLOT + LABEL_ROW, cardHeight);
        const at = toScreen(feature.x, feature.y);
        const centre = at.x + tile / 2;
        let left = Math.round(centre - width / 2);
        left = Math.max(2, Math.min(W - width - 2, left));
        // Above the feature, unless you're standing above it or there's no room; then below it.
        // Either way it clears both the feature and you, so it never covers your dwarf.
        const mine = me ? toScreen(me.x, me.y) : at;
        const aboveTop = Math.min(at.y, mine.y) - ARROW - height;
        const belowTop = Math.max(at.y, mine.y) + tile + ARROW;
        const fitsAbove = aboveTop >= 2;
        const fitsBelow = belowTop + height <= H - 2;
        const above = fitsAbove && !(me && me.y < feature.y && fitsBelow);
        const top = above ? aboveTop : belowTop;

        ctx.save();
        ctx.imageSmoothingEnabled = false;

        // Dim the rest of the game while the menu is up; the feature and you stay lit
        ctx.beginPath();
        ctx.rect(0, 0, W, H);
        ctx.rect(at.x, at.y, tile, tile);
        if (me) {
            const mine = toScreen(me.x, me.y);
            ctx.rect(mine.x, mine.y, tile, tile);
        }
        ctx.fillStyle = DIM;
        ctx.fill('evenodd');

        ctx.textBaseline = 'top';
        ctx.textAlign = 'center';

        options.forEach((choice, i) => {
            const x = left + PAD + i * (SLOT + GAP);
            const y = top + PAD;
            const chosen = i === selected;

            // A solid square behind each choice (the game doesn't show through); the picked one is gold
            ctx.fillStyle = SQUARE;
            ctx.fillRect(x, y, SLOT, SLOT);
            ctx.strokeStyle = chosen ? (choice.ok ? GOLD : MUTED) : FRAME;
            ctx.lineWidth = chosen ? 2 : 1;
            const inset = ctx.lineWidth / 2;
            ctx.strokeRect(x + inset, y + inset, SLOT - ctx.lineWidth, SLOT - ctx.lineWidth);

            const s = choice.objectId && sprite(choice.objectId);
            if (s && s.sheet && s.sheet.complete) {
                ctx.filter = choice.ok ? 'none' : 'grayscale(1) brightness(0.55)';
                ctx.drawImage(s.sheet, s.sx, s.sy, tile, tile, x + 1, y + 1, SLOT - 2, SLOT - 2);
                ctx.filter = 'none';
            } else if (!choice.objectId) {
                // A gamble or a blessing: you don't know what you'll get
                ctx.font = 'bold 20px monospace';
                ctx.fillStyle = choice.ok ? choice.colour : MUTED;
                ctx.fillText('?', x + SLOT / 2, y + 8);
            }

            ctx.font = 'bold 10px monospace';
            ctx.fillStyle = choice.ok ? choice.colour : MUTED;
            ctx.fillText(choice.text, x + SLOT / 2, y + SLOT + 2);
        });

        if (skill) drawCard(ctx, skill, lines, left + PAD + options.length * (SLOT + GAP), top + PAD, cardHeight);

        ctx.restore();
    }

    function drawCard(ctx, skill, lines, x, y, height) {
        ctx.fillStyle = SQUARE;
        ctx.fillRect(x, y, CARD_W, height);
        ctx.strokeStyle = FRAME;
        ctx.lineWidth = 1;
        ctx.strokeRect(x + 0.5, y + 0.5, CARD_W - 1, height - 1);
        ctx.textAlign = 'left';
        ctx.font = 'bold 10px monospace';
        ctx.fillStyle = GOLD;
        ctx.fillText(skill.name, x + CARD_PAD, y + CARD_PAD);
        ctx.font = '8px monospace';
        ctx.fillStyle = TEXT;
        lines.forEach((line, i) => ctx.fillText(line, x + CARD_PAD, y + CARD_PAD + NAME_ROW + i * LINE));
    }

    // `text` broken into lines no wider than `width` at the context's font
    function wrap(ctx, text, width) {
        const lines = [];
        let line = '';
        for (const word of text.split(' ')) {
            const next = line ? `${line} ${word}` : word;
            if (line && ctx.measureText(next).width > width) {
                lines.push(line);
                line = word;
            } else {
                line = next;
            }
        }
        if (line) lines.push(line);
        return lines;
    }

    // What the key hint under the game should say: null while the menu is closed, otherwise
    // { verb, choose, ok, why, note }: the Space key's word, whether there's more than one choice,
    // whether the picked one can be taken, what's missing if not, and what using it does.
    function hint(state, myId) {
        const feature = findFeature(state);
        if (!feature) return null;
        const me = findMe(state, myId);
        const options = choices(feature, me);
        const choice = options[selected];
        if (!choice) return null;
        const notes = {
            gamble: `a chance of an item (${feature.prizes_left} left); the price doubles`,
            shrine: `give ${feature.price}% of your max health for a random blessing`,
            anvil: 'takes a random item of yours',
            dummy: me && me.skill ? `in place of ${window.Skills.info(me.skill).name}` : 'your first skill',
        };
        return {
            verb: VERBS[feature.kind] || 'Use',
            choose: options.length > 1,
            ok: choice.ok,
            why: choice.why,
            note: notes[feature.kind] || null,
        };
    }

    window.FeatureMenu = { isOpen, open, close, update, handleKey, draw, hint };
})();
