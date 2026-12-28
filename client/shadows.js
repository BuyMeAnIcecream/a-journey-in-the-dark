// The shadow under whatever stands on the floor: chests, room features, dwarves, monsters and
// stone monuments. Without one they look pasted onto the floor. It is as wide as the thing's
// feet, read off its own sprite, so new art gets a fitting shadow by itself. The plants'
// shadows are painted into their sprites, and loot glows too brightly to have one.
(function () {
    const ART_PX = BLOCK;    // one art pixel in game pixels (webgl_lighting.js)
    const FEET_PX = 4;       // how much of a sprite's bottom counts as its feet, in its own pixels
    // The two see-through shades a wall's shadow is drawn in (halls.png)
    const DEEP = 150 / 255;
    const SOFT = 80 / 255;
    // How far a shadow reaches in front of the feet, in art pixels of each shade: a wall's reach
    // for what is wider than a square (a statue stands as tall as a wall), less for the rest
    const BIG_REACH = 2;
    const REACH = 1;

    // The shadow's rows from the back to the front, in art pixels: how far down from the feet's
    // bottom edge a row starts, how much further than the feet it goes on the left and on the
    // right (the side away from the light), and its shade. An oval, its back half mostly hidden
    // behind the feet.
    function rowsFor(reach) {
        const rows = [
            { down: -2, left: 0, right: reach, shade: SOFT },
            { down: -1, left: 1, right: reach + 1, shade: DEEP },
        ];
        for (let i = 0; i < 2 * reach; i++) {
            rows.push({ down: i, left: -i, right: reach - i, shade: i < reach ? DEEP : SOFT });
        }
        return rows;
    }

    const feet = new Map();  // sheet and spot on it -> { left, right }, or null if nothing is there

    // How far across its picture a sprite's feet reach, in sprite pixels. `src` is where the
    // picture is on its sheet and `w` and `h` its size there.
    function feetOf(src, w, h) {
        const key = `${src.sheet.src}|${src.sx},${src.sy},${w}`;
        if (!feet.has(key)) feet.set(key, readFeet(src, w, h));
        return feet.get(key);
    }

    function readFeet(src, w, h) {
        const canvas = document.createElement('canvas');
        canvas.width = w;
        canvas.height = FEET_PX;
        const c = canvas.getContext('2d');
        c.drawImage(src.sheet, src.sx, src.sy + h - FEET_PX, w, FEET_PX, 0, 0, w, FEET_PX);
        const { data } = c.getImageData(0, 0, w, FEET_PX);
        let left = w, right = 0;
        for (let i = 0; i < w * FEET_PX; i++) {
            if (data[i * 4 + 3] === 0) continue;
            left = Math.min(left, i % w);
            right = Math.max(right, i % w + 1);
        }
        return right > left ? { left, right } : null;
    }

    // Draw the shadow of a w×h picture whose bottom left corner stands on `at` (game pixels).
    // `flip` when the picture is drawn mirrored; the light still comes from the same side.
    function draw(ctx, color, { src, w, h, at, flip = false }) {
        const found = feetOf(src, w, h);
        if (!found) return;
        const left = flip ? w - found.right : found.left;
        const right = flip ? w - found.left : found.right;
        ctx.save();
        ctx.fillStyle = color;
        for (const row of rowsFor(w > SPRITE_SHEET_TILE_SIZE ? BIG_REACH : REACH)) {
            const x0 = left - row.left * ART_PX;
            const x1 = right + row.right * ART_PX;
            if (x1 <= x0) continue;
            ctx.globalAlpha = row.shade;
            ctx.fillRect(at.x + x0, at.y + row.down * ART_PX, x1 - x0, ART_PX);
        }
        ctx.restore();
    }

    window.Shadows = { draw };
})();
