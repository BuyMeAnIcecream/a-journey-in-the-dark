// The vending machine's menu: the items and their prices, nothing else. Bumping into an unsold
// shop opens it above the machine; while it is open it takes over the keys and the game waits
// for you:
//   A / D (or Left / Right)   move the selector between the items
//   W (or Up, Enter)          buy the selected item
//   S (or Down, Escape)       leave
// Items you can't afford are greyed out and can't be bought. Buying doesn't use up your turn.
// It is drawn on its own canvas above the lighting, so the dark never hides it.
(function () {
    const SLOT = 34;              // one item's box, in canvas pixels
    const GAP = 4;
    const PAD = 6;
    const PRICE_ROW = 13;
    const ARROW = 5;              // the little pointer down to the machine
    const GOLD = '#ffd23f';
    const MUTED = '#6d6a75';
    const CHOSEN_GLOW = 'rgba(255, 215, 130, 0.9)';      // the picked item, like loot on the floor
    const CHOSEN_GLOW_MUTED = 'rgba(180, 175, 190, 0.6)'; // ... when you can't afford it
    const LIFT = 2;                                        // pixels the picked item rises
    const DIM = 'rgba(0, 0, 0, 0.6)';  // over the rest of the game while the menu is open

    let shopId = null;            // the open shop, or null when closed
    let selected = 0;
    let pendingSlot = null;       // a purchase sent, waiting for the server to confirm it

    function isOpen() {
        return shopId !== null;
    }

    function open(shop) {
        shopId = shop.id;
        selected = 0;
        pendingSlot = null;
    }

    function close() {
        shopId = null;
        pendingSlot = null;
    }

    function findShop(state) {
        return (state && state.shops || []).find(s => s.id === shopId) || null;
    }

    function myGold(state, myId) {
        const me = state && state.entities && state.entities.find(e => e.id === myId);
        return me ? (me.gold || 0) : 0;
    }

    // Called with every new game state: the menu closes once the shop is spent (by you or
    // anyone else), or if you died or are no longer next to it.
    function update(state, myId) {
        if (!isOpen()) return;
        const shop = findShop(state);
        const me = state.entities && state.entities.find(e => e.id === myId);
        const nextTo = me && shop && Math.abs(me.x - shop.x) + Math.abs(me.y - shop.y) === 1;
        if (!shop || shop.sold || !me || me.current_health <= 0 || !nextTo) close();
    }

    // Handles a key while the menu is open. Returns true if the key was the menu's.
    // `send(slot)` asks the server to buy.
    function handleKey(e, state, myId, send) {
        if (!isOpen()) return false;
        const shop = findShop(state);
        if (!shop) { close(); return false; }
        // A held key repeats: ignore that, or holding the key you bumped the machine with
        // would spin the selector
        if (e.repeat) return true;
        const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
        const count = shop.items.length;
        if (key === 'a' || key === 'ArrowLeft') {
            selected = (selected + count - 1) % count;
        } else if (key === 'd' || key === 'ArrowRight') {
            selected = (selected + 1) % count;
        } else if (key === 'w' || key === 'ArrowUp' || key === 'Enter') {
            const item = shop.items[selected];
            if (pendingSlot === null && item && myGold(state, myId) >= item.price) {
                pendingSlot = selected;
                send(selected);
            }
        } else if (key === 's' || key === 'ArrowDown' || key === 'Escape') {
            close();
        }
        // Every other key is swallowed too: the menu has the controls while it's open
        return true;
    }

    // Draw the menu (or clear it) on the overlay canvas. `toScreen(x, y)` gives a map square's
    // top-left corner in canvas pixels; `sprite(objectId)` gives { sheet, sx, sy } or null.
    function draw(ctx, state, myId, toScreen, tile, sprite) {
        // The canvas may be drawn at 2x for sharp text; work in game pixels
        const scale = ctx.getTransform().a || 1;
        const W = ctx.canvas.width / scale;
        const H = ctx.canvas.height / scale;
        ctx.clearRect(0, 0, W, H);
        if (!isOpen()) return;
        const shop = findShop(state);
        if (!shop) return;
        const gold = myGold(state, myId);
        const items = shop.items;

        const width = PAD * 2 + items.length * SLOT + (items.length - 1) * GAP;
        const height = PAD + SLOT + PRICE_ROW;
        const at = toScreen(shop.x, shop.y);
        const centre = at.x + tile / 2;
        let left = Math.round(centre - width / 2);
        left = Math.max(2, Math.min(W - width - 2, left));
        // Above the machine, unless you're standing above it (the menu would cover you) or
        // there's no room; then below it
        const me = state.entities && state.entities.find(e => e.id === myId);
        const fitsAbove = at.y - ARROW - height >= 2;
        const fitsBelow = at.y + tile + ARROW + height <= H - 2;
        const above = fitsAbove && !(me && me.y < shop.y && fitsBelow);
        const top = above ? at.y - ARROW - height : at.y + tile + ARROW;

        ctx.save();
        ctx.imageSmoothingEnabled = false;

        // Dim the rest of the game while the menu is up; the machine and you stay lit
        ctx.beginPath();
        ctx.rect(0, 0, W, H);
        ctx.rect(at.x, at.y, tile, tile);
        if (me) {
            const mine = toScreen(me.x, me.y);
            ctx.rect(mine.x, mine.y, tile, tile);
        }
        ctx.fillStyle = DIM;
        ctx.fill('evenodd');

        // Panel and pointer
        ctx.fillStyle = 'rgba(18, 15, 24, 0.94)';
        ctx.strokeStyle = '#3a3542';
        ctx.lineWidth = 1;
        ctx.fillRect(left, top, width, height);
        ctx.strokeRect(left + 0.5, top + 0.5, width - 1, height - 1);
        ctx.beginPath();
        if (above) {
            ctx.moveTo(centre - ARROW, top + height);
            ctx.lineTo(centre + ARROW, top + height);
            ctx.lineTo(centre, top + height + ARROW);
        } else {
            ctx.moveTo(centre - ARROW, top);
            ctx.lineTo(centre + ARROW, top);
            ctx.lineTo(centre, top - ARROW);
        }
        ctx.closePath();
        ctx.fillStyle = 'rgba(18, 15, 24, 0.94)';
        ctx.fill();

        ctx.font = 'bold 10px monospace';
        ctx.textBaseline = 'top';

        items.forEach((item, i) => {
            const x = left + PAD + i * (SLOT + GAP);
            const y = top + PAD;
            const affordable = gold >= item.price;
            const chosen = i === selected;

            // No frames: the picked item glows and sits a little higher
            const s = sprite(item.object_id);
            if (s && s.sheet && s.sheet.complete) {
                ctx.filter = affordable ? 'none' : 'grayscale(1) brightness(0.55)';
                const passes = chosen ? 2 : 1;
                for (let pass = 0; pass < passes; pass++) {
                    if (chosen) {
                        ctx.shadowColor = affordable ? CHOSEN_GLOW : CHOSEN_GLOW_MUTED;
                        ctx.shadowBlur = 8;
                    }
                    ctx.drawImage(s.sheet, s.sx, s.sy, tile, tile, x + 1, y + 1 - (chosen ? LIFT : 0), SLOT - 2, SLOT - 2);
                }
                ctx.shadowColor = 'transparent';
                ctx.shadowBlur = 0;
                ctx.filter = 'none';
            }

            ctx.textAlign = 'center';
            ctx.fillStyle = affordable ? GOLD : MUTED;
            ctx.fillText(`${item.price}g`, x + SLOT / 2, y + SLOT + 2);
        });

        ctx.restore();
    }

    window.ShopMenu = { isOpen, open, close, update, handleKey, draw };
})();
