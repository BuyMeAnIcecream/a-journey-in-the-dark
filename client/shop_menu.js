// The vending machine's menu. Bumping into an unsold shop opens it above the machine; while it
// is open it takes over the keys and the game waits for you:
//   A / D (or Left / Right)   move the selector between the items
//   W (or Up, Enter)          buy the selected item
//   S (or Down, Escape)       leave
// Items you can't afford are greyed out and can't be bought. Buying doesn't use up your turn.
// It is drawn on its own canvas above the lighting, so the dark never hides it.
(function () {
    const SLOT = 34;              // one item's box, in canvas pixels
    const GAP = 4;
    const PAD = 6;
    const HEADER = 12;
    const PRICE_ROW = 13;
    const HINT_ROW = 11;
    const ARROW = 5;              // the little pointer down to the machine
    const GOLD = '#ffd23f';
    const MUTED = '#6d6a75';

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
        ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
        if (!isOpen()) return;
        const shop = findShop(state);
        if (!shop) return;
        const gold = myGold(state, myId);
        const items = shop.items;

        const width = PAD * 2 + items.length * SLOT + (items.length - 1) * GAP;
        const height = HEADER + SLOT + PRICE_ROW + HINT_ROW + PAD;
        const at = toScreen(shop.x, shop.y);
        const centre = at.x + tile / 2;
        let left = Math.round(centre - width / 2);
        left = Math.max(2, Math.min(ctx.canvas.width - width - 2, left));
        // Above the machine if there's room, otherwise below it
        const above = at.y - ARROW - height >= 2;
        const top = above ? at.y - ARROW - height : at.y + tile + ARROW;

        ctx.save();
        ctx.imageSmoothingEnabled = false;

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

        ctx.font = '9px monospace';
        ctx.textBaseline = 'top';
        ctx.textAlign = 'left';
        ctx.fillStyle = '#c9c4d1';
        ctx.fillText('Pick one', left + PAD, top + 3);
        ctx.textAlign = 'right';
        ctx.fillStyle = GOLD;
        ctx.fillText(`${gold}g`, left + width - PAD, top + 3);

        items.forEach((item, i) => {
            const x = left + PAD + i * (SLOT + GAP);
            const y = top + HEADER;
            const affordable = gold >= item.price;
            const chosen = i === selected;

            ctx.fillStyle = chosen ? 'rgba(255, 210, 63, 0.12)' : 'rgba(255, 255, 255, 0.04)';
            ctx.fillRect(x, y, SLOT, SLOT);
            ctx.strokeStyle = chosen ? (affordable ? GOLD : MUTED) : '#2c2833';
            ctx.lineWidth = chosen ? 2 : 1;
            const inset = ctx.lineWidth / 2;
            ctx.strokeRect(x + inset, y + inset, SLOT - ctx.lineWidth, SLOT - ctx.lineWidth);

            const s = sprite(item.object_id);
            if (s && s.sheet && s.sheet.complete) {
                ctx.filter = affordable ? 'none' : 'grayscale(1) brightness(0.55)';
                ctx.drawImage(s.sheet, s.sx, s.sy, tile, tile, x + 1, y + 1, SLOT - 2, SLOT - 2);
                ctx.filter = 'none';
            }

            ctx.textAlign = 'center';
            ctx.fillStyle = affordable ? GOLD : MUTED;
            ctx.fillText(`${item.price}g`, x + SLOT / 2, y + SLOT + 2);
        });

        ctx.textAlign = 'center';
        ctx.fillStyle = '#8a8494';
        ctx.fillText('A/D pick  W buy  S leave', left + width / 2, top + HEADER + SLOT + PRICE_ROW + 1);
        ctx.restore();
    }

    window.ShopMenu = { isOpen, open, close, update, handleKey, draw };
})();
