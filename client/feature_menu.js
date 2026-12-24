// The menu of a room feature: bump into a vending machine, a gambling machine, a shrine, an
// anvil, a training dummy or a wardrum and it opens above it. A dummy's menu also shows the skill it
// teaches: its name and what it does, beside its icon. While it is open it takes over the keys
// and the game waits for you:
//   A / D (or Left / Right)   move the selector (a vending machine's items)
//   Space (or Enter)          buy / pull / pray / trade / learn / beat the drum
//   Escape                    leave
// What you can't do right now (too little gold, nothing to trade) is greyed out. Using a
// feature doesn't use up your turn. With the menu closed, Space is Wait again (in a fight,
// your action for the round). The server decides what happens; the menu only shows the
// choices and sends the one you pick. On a touch screen, touch a choice to pick it and again
// to use it (touch_controls.js). It is drawn on its own canvas above the lighting, so the
// dark never hides it.
(function () {
    const SLOT = 34;              // one choice's box, in canvas pixels
    const GAP = 6;
    const PAD = 6;
    const HEADER = 14;            // the name of what's picked, over the choices
    const LABEL_ROW = 13;
    const ARROW = 5;              // space between the feature and the menu, for its pointer
    const FONT = 'ui-monospace, Menlo, monospace';
    // The side panels' colours (index.html), so the menu looks like part of the same screen
    const PANEL_TOP = '#201828';
    const PANEL = '#18121f';
    const EDGE = '#3b3150';
    const TEAL = 'rgba(95, 227, 207, 0.55)';
    const GOLD = '#ffd23f';
    const BLOOD = '#e0605a';
    const MUTED = '#6d6a75';
    const TITLE = '#c9b48a';      // a feature's own name
    const SQUARE = '#0f0b15';     // inside each square
    const RARITY = {              // each square's edge, and the name over it
        common: { edge: '#4a4058', name: '#eeeeee' },
        uncommon: { edge: '#5fbf6a', name: '#7fdc8a' },
        rare: { edge: '#e0533d', name: '#ff7a5c' },
    };
    const DIM = 'rgba(0, 0, 0, 0.6)';  // over the rest of the game while the menu is open
    const CARD_W = 150;           // the dummy's skill card: its name and what it does
    const CARD_PAD = 5;
    const NAME_ROW = 13;
    const LINE = 10;
    const TEXT = '#d8d4e0';

    let featureIndex = null;      // the open feature's index in state.features, or null
    let selected = 0;
    let pending = false;          // a choice sent, waiting for the server's next update
    let drawn = null;             // where the open menu was last drawn: { panel, choices }, in game pixels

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
        drawn = null;
    }

    function findFeature(state) {
        return isOpen() && state && state.features ? state.features[featureIndex] || null : null;
    }

    function findMe(state, myId) {
        return state && state.entities && state.entities.find(e => e.id === myId) || null;
    }

    // The choices the open feature offers right now, each { objectId, text, colour, ok }:
    // what's in the square (an item's sprite, or its `mark`: a "?" unless it says otherwise), the line under it, and whether you can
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
            case 'wardrum':
                return [{ mark: '!', text: 'fight', colour: BLOOD, ok: !!me }];
            default:
                return [];
        }
    }

    const VERBS = { shop: 'Buy', gamble: 'Pull', shrine: 'Pray', anvil: 'Trade', dummy: 'Learn', wardrum: 'Beat it' };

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
        const key = gameKey(e);
        const options = choices(feature, findMe(state, myId));
        const count = options.length;
        if ((key === 'a' || key === 'ArrowLeft') && count > 1) {
            selected = (selected + count - 1) % count;
            window.Sound.play('blip');
        } else if ((key === 'd' || key === 'ArrowRight') && count > 1) {
            selected = (selected + 1) % count;
            window.Sound.play('blip');
        } else if (key === ' ' || key === 'Enter') {
            useSelected(options, send);
        } else if (key === 'Escape') {
            close();
        }
        // Every other key is swallowed too: the menu has the controls while it's open
        return true;
    }

    // Use the picked choice, or say no if it can't be taken
    function useSelected(options, send) {
        const choice = options[selected];
        if (!pending && choice && choice.ok) {
            pending = true;
            send(featureIndex, selected);  // the server's answer brings the sound
        } else if (!pending && choice) {
            window.Sound.play('deny');
        }
    }

    // A touch on the view at (x, y), in game pixels, while the menu is open: on a choice it
    // picks it, or uses it if it was already picked. Returns false if the touch missed the
    // menu altogether (the player is done with it).
    function tap(x, y, state, myId, send) {
        const feature = findFeature(state);
        if (!feature || !drawn) return false;
        const inside = r => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        const options = choices(feature, findMe(state, myId));
        const i = drawn.choices.findIndex(inside);
        if (i < 0) return inside(drawn.panel);
        if (i === selected) {
            useSelected(options, send);
        } else {
            selected = i;
            window.Sound.play('blip');
        }
        return true;
    }

    // Draw the menu, if one is open, on the overlay canvas, over what's already there: a panel
    // pointing at the feature, the name of what's picked on top (the feature's own name at a
    // dummy, whose card names the skill), the choices under it.
    // `toScreen(x, y)` gives a map square's top-left corner in canvas pixels; `sprite(objectId)`
    // gives { sheet, sx, sy } or null; `about(objectId)` gives { name, rarity } (rarity only
    // for items).
    function draw(ctx, state, myId, toScreen, tile, sprite, about) {
        // The canvas may be drawn at 2x for sharp text; work in game pixels
        const scale = ctx.getTransform().a || 1;
        const W = ctx.canvas.width / scale;
        const H = ctx.canvas.height / scale;
        const feature = findFeature(state);
        if (!feature) return;
        const me = findMe(state, myId);
        const options = choices(feature, me);
        const choice = options[selected];
        const namesItem = choice && choice.objectId && feature.kind !== 'dummy';
        const title = namesItem ? about(choice.objectId) : about(feature.object_id);
        const titleColour = namesItem ? rarity(title).name : TITLE;

        ctx.save();
        ctx.imageSmoothingEnabled = false;
        // A dummy's skill gets a card beside its icon: the skill's name, then what it does
        const skill = feature.kind === 'dummy' && options[0] ? window.Skills.info(options[0].objectId) : null;
        ctx.font = `8px ${FONT}`;
        const lines = skill ? wrap(ctx, skill.description, CARD_W - CARD_PAD * 2) : [];
        const cardHeight = skill ? CARD_PAD * 2 + NAME_ROW + lines.length * LINE : 0;

        ctx.font = `bold 9px ${FONT}`;
        const slotsWidth = options.length * SLOT + (options.length - 1) * GAP + (skill ? GAP + CARD_W : 0);
        const width = PAD * 2 + Math.max(slotsWidth, Math.ceil(ctx.measureText(title.name).width));
        const height = PAD + HEADER + Math.max(SLOT + LABEL_ROW, cardHeight + PAD);
        const at = toScreen(feature.x, feature.y);
        const centre = at.x + tile / 2;
        const left = Math.max(2, Math.min(W - width - 2, Math.round(centre - width / 2)));
        // Above the feature, unless you're standing above it or there's no room; then below it.
        // Either way it clears both the feature and you, so it never covers your dwarf.
        const mine = me ? toScreen(me.x, me.y) : at;
        const aboveTop = Math.min(at.y, mine.y) - ARROW - height;
        const belowTop = Math.max(at.y, mine.y) + tile + ARROW;
        const fitsAbove = aboveTop >= 2;
        const fitsBelow = belowTop + height <= H - 2;
        const above = fitsAbove && !(me && me.y < feature.y && fitsBelow);
        const top = above ? aboveTop : belowTop;

        dimAround(ctx, W, H, at, tile, me && mine);
        // The point only reaches the feature when the menu sits right against it; with you in
        // between, it would point at you
        const againstFeature = above ? mine.y >= at.y : mine.y <= at.y;
        drawPanel(ctx, left, top, width, height, againstFeature ? centre : null, above);

        ctx.textBaseline = 'top';
        ctx.textAlign = 'center';
        ctx.fillStyle = titleColour;
        ctx.fillText(title.name, left + width / 2, top + PAD);

        const first = left + Math.round((width - slotsWidth) / 2);
        drawn = {
            panel: { x: left, y: top, w: width, h: height },
            choices: options.map((option, i) => ({ x: first + i * (SLOT + GAP), y: top + PAD + HEADER, w: SLOT, h: SLOT + LABEL_ROW })),
        };
        options.forEach((option, i) => {
            drawChoice(ctx, option, i === selected, first + i * (SLOT + GAP), top + PAD + HEADER, tile, sprite, about);
        });
        if (skill) drawCard(ctx, skill, lines, first + options.length * (SLOT + GAP), top + PAD + HEADER, cardHeight);
        ctx.restore();
    }

    // The skill a dummy teaches, on a card in the same dark as the squares
    function drawCard(ctx, skill, lines, x, y, height) {
        ctx.fillStyle = SQUARE;
        ctx.fillRect(x, y, CARD_W, height);
        ctx.strokeStyle = EDGE;
        ctx.lineWidth = 1;
        ctx.strokeRect(x + 0.5, y + 0.5, CARD_W - 1, height - 1);
        ctx.textAlign = 'left';
        ctx.font = `bold 10px ${FONT}`;
        ctx.fillStyle = GOLD;
        ctx.fillText(skill.name, x + CARD_PAD, y + CARD_PAD);
        ctx.font = `8px ${FONT}`;
        ctx.fillStyle = TEXT;
        lines.forEach((line, i) => ctx.fillText(line, x + CARD_PAD, y + CARD_PAD + NAME_ROW + i * LINE));
        ctx.textAlign = 'center';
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

    function rarity(info) {
        return RARITY[info && info.rarity] || RARITY.common;
    }

    // Dim the rest of the game while the menu is up; the feature and you stay lit
    function dimAround(ctx, W, H, at, tile, mine) {
        ctx.beginPath();
        ctx.rect(0, 0, W, H);
        ctx.rect(at.x, at.y, tile, tile);
        if (mine) ctx.rect(mine.x, mine.y, tile, tile);
        ctx.fillStyle = DIM;
        ctx.fill('evenodd');
    }

    // The menu's panel, like the side panels: violet stone with a teal rune line along the
    // top, and a little point toward the feature it belongs to (`pointX` null: no point)
    function drawPanel(ctx, left, top, width, height, pointX, above) {
        if (pointX !== null) {
            const x = Math.max(left + 6, Math.min(left + width - 6, pointX));
            const tipY = above ? top + height + ARROW - 1 : top - ARROW + 1;
            const baseY = above ? top + height : top;
            ctx.fillStyle = EDGE;
            ctx.beginPath();
            ctx.moveTo(x - 4, baseY);
            ctx.lineTo(x, tipY);
            ctx.lineTo(x + 4, baseY);
            ctx.fill();
        }

        const gradient = ctx.createLinearGradient(0, top, 0, top + height);
        gradient.addColorStop(0, PANEL_TOP);
        gradient.addColorStop(1, PANEL);
        ctx.fillStyle = gradient;
        ctx.fillRect(left, top, width, height);
        ctx.strokeStyle = EDGE;
        ctx.lineWidth = 1;
        ctx.strokeRect(left + 0.5, top + 0.5, width - 1, height - 1);
        ctx.fillStyle = TEAL;
        ctx.fillRect(left + 6, top, width - 12, 1);
    }

    // One choice: its square (edged in the item's rarity, gold when picked), what's in it, and
    // its price under it. What you can't take is greyed.
    function drawChoice(ctx, choice, chosen, x, y, tile, sprite, about) {
        const info = choice.objectId ? about(choice.objectId) : null;
        ctx.fillStyle = SQUARE;
        ctx.fillRect(x, y, SLOT, SLOT);
        ctx.strokeStyle = choice.ok ? rarity(info).edge : EDGE;
        ctx.lineWidth = 1;
        ctx.strokeRect(x + 0.5, y + 0.5, SLOT - 1, SLOT - 1);
        if (chosen) {
            ctx.strokeStyle = choice.ok ? GOLD : MUTED;
            ctx.strokeRect(x - 1.5, y - 1.5, SLOT + 3, SLOT + 3);
        }

        const s = choice.objectId && sprite(choice.objectId, !choice.ok);
        if (s) {
            ctx.drawImage(s.sheet, s.sx, s.sy, tile, tile, x + 1, y + 1, SLOT - 2, SLOT - 2);
        } else if (!choice.objectId) {
            // A gamble or a blessing: you don't know what you'll get. The drum's "!" is a warning
            ctx.font = `bold 20px ${FONT}`;
            ctx.fillStyle = choice.ok ? choice.colour : MUTED;
            ctx.fillText(choice.mark || '?', x + SLOT / 2, y + 7);
        }

        ctx.font = `bold 10px ${FONT}`;
        ctx.fillStyle = choice.ok ? choice.colour : MUTED;
        ctx.fillText(choice.text, x + SLOT / 2, y + SLOT + 3);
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
            wardrum: 'calls a group of monsters; what they carry is yours if you win',
        };
        return {
            verb: VERBS[feature.kind] || 'Use',
            choose: options.length > 1,
            ok: choice.ok,
            why: choice.why,
            note: notes[feature.kind] || null,
        };
    }

    window.FeatureMenu = { isOpen, open, close, update, handleKey, tap, draw, hint };
})();
