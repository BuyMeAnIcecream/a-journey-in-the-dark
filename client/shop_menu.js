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
    const ARROW = 5;              // space between the machine and the items
    const GOLD = '#ffd23f';
    const MUTED = '#6d6a75';
    const FRAME = '#5a5464';      // the edge of the squares you haven't picked
    const SQUARE = '#120f18';     // inside each square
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
            window.Sound.play('blip');
        } else if (key === 'd' || key === 'ArrowRight') {
            selected = (selected + 1) % count;
            window.Sound.play('blip');
        } else if (key === 'w' || key === 'ArrowUp' || key === 'Enter') {
            const item = shop.items[selected];
            if (pendingSlot === null && item && myGold(state, myId) >= item.price) {
                pendingSlot = selected;
                send(selected);  // the "buy" sound plays when the gold goes
            } else if (pendingSlot === null && item) {
                window.Sound.play('deny');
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

        ctx.font = 'bold 10px monospace';
        ctx.textBaseline = 'top';

        items.forEach((item, i) => {
            const x = left + PAD + i * (SLOT + GAP);
            const y = top + PAD;
            const affordable = gold >= item.price;
            const chosen = i === selected;

            // A solid square behind each item (the game doesn't show through); the picked one is gold
            ctx.fillStyle = SQUARE;
            ctx.fillRect(x, y, SLOT, SLOT);
            ctx.strokeStyle = chosen ? (affordable ? GOLD : MUTED) : FRAME;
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

        ctx.restore();
    }

    // What the key hint under the game should say: null while the menu is closed, otherwise
    // whether the picked item can be bought and, if not, how much gold is missing.
    function hint(state, myId) {
        if (!isOpen()) return null;
        const shop = findShop(state);
        const item = shop && shop.items[selected];
        if (!item) return null;
        const gold = myGold(state, myId);
        return { canBuy: gold >= item.price, missing: Math.max(0, item.price - gold) };
    }

    window.ShopMenu = { isOpen, open, close, update, handleKey, draw, hint };
})();
