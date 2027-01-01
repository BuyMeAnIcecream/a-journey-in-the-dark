// The game client: the connection to the server, input, the HUD and drawing the game view.
// Feature-sized parts live in their own files (level_flow.js, feature_menu.js, ...), loaded first.

const TILE_SIZE = 32;
const SPRITE_SHEET_TILE_SIZE = 32;
const DEFAULT_SPRITE_SHEET = 'dungeon.png';
const VIEWPORT_SIZE = 10;  // the view is 10x10 squares
const VIEW_PX = VIEWPORT_SIZE * TILE_SIZE;  // ...which is 320x320 game pixels

// The view is drawn at 320 game pixels and shown zoomed by a whole number, the biggest that
// fits the window beside the two columns, so the game is the biggest thing on screen and every
// art pixel stays the same size. See fitView().
let viewZoom = 1;

// Every 2D canvas runs at the screen's own resolution (2x on Retina) times the view's zoom,
// and is drawn in game pixels through a scale, so text, lines and glows are sharp. Pixel art is
// scaled nearest-neighbour. Give any new 2D canvas its context from here: a canvas left at
// 320px would show blurry, stretched text.
// Note: shadowBlur ignores the scale, so multiply it by screenScale().
function screenScale() {
    return (window.devicePixelRatio || 1) * viewZoom;
}
function sharpContext(canvas) {
    const scale = screenScale();
    canvas.width = Math.round(VIEW_PX * scale);   // also clears the canvas
    canvas.height = Math.round(VIEW_PX * scale);
    const ctx = canvas.getContext('2d', { alpha: true });
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    ctx.imageSmoothingEnabled = false;
    return ctx;
}

let gameState = null;
let ws = null;
let spriteSheets = {};
let statusDiv = null;
let myPlayerId = null;  // Store this client's own player ID
let lastOwnPosition = null;  // Where our character last stood alive (the camera stays there after we fall)
let lastViewport = null;  // The squares the last frame showed, and where: see viewAround()

// Colors that tell you apart from your teammates, in the player list and the level card
// (level_flow.js uses playerColor)
const MY_COLOR = '#00ff00';
const TEAMMATE_COLOR = '#3d9bff';
const MONSTER_COLOR = '#ff0000';

// How far a glow spreads around a sprite's shape (loot, fire, a burning or chilled monster)
const GLOW_BLUR = 8;
// Loot glows warm gold (a colour no character uses), and an opened chest is dimmed so
// it reads as emptied and doesn't compete with the potion sitting on it.
const ITEM_GLOW = 'rgba(255, 215, 130, 0.9)';
const ITEM_GLOW_PASSES = 2;
const OPEN_CHEST_BRIGHTNESS = 0.45;
// A choice in a feature's menu you can't take right now is grey and this much darker
const GREYED_BRIGHTNESS = 0.55;

// Idle bop: every living character rises 1 pixel and settles back, each on its own
// timing so they don't move in lockstep. The redraw timer below keeps it going between
// server updates.
const BOP_PERIOD_MS = 1000;
const BOP_PIXELS = 1;
const REDRAW_MS = 125;

function bopOffset(entity) {
    if (entity.current_health === 0 || entity.asleep) return 0;
    // Similar ids (player_0, player_1) must still get very different timings, so mix the hash
    let hash = 0;
    for (const ch of entity.id) hash = Math.imul(hash ^ ch.charCodeAt(0), 2654435761) >>> 0;
    const phase = (Date.now() + (hash % BOP_PERIOD_MS)) % BOP_PERIOD_MS;
    return phase < BOP_PERIOD_MS / 2 ? -BOP_PIXELS : 0;
}

// Redraw every frame while hit effects, monster steps or our own steps play (the 125 ms redraw timer is
// too coarse for them)
let animating = false;
function startAnimationLoop() {
    if (animating) return;
    animating = true;
    const step = () => {
        if (gameState) render();
        // Both, not ||: each drops its finished animations as it checks
        const hits = window.HitEffects.active();
        const steps = window.MonsterSteps.active();
        const own = window.OwnSteps.active();
        if (hits || steps || own) {
            requestAnimationFrame(step);
        } else {
            animating = false;
        }
    };
    requestAnimationFrame(step);
}

// A burning monster glows like its flames, a chilled one like ice (docs/design/items.md).
// Otherwise characters have no glow: their own light (a dwarf's torch, an orc's red-hot
// armour) makes them stand out.
const BURNING_GLOW = 'rgba(255, 140, 40, 0.95)';
const CHILLED_GLOW = 'rgba(140, 210, 255, 0.95)';
const BLEED_COLOR = '#c8102e';

function glowFor(entity) {
    if (entity.burning) return { color: BURNING_GLOW, passes: 2 };
    if (entity.chilled) return { color: CHILLED_GLOW, passes: 2 };
    if (window.MonsterAttacks.isRaging(entity)) return { color: window.MonsterAttacks.RAGE_GLOW, passes: 2 };
    return { color: 'transparent', passes: 1 };
}

// Which frame of an animated object (a burning tile, flames) to show now. `seed` staggers
// neighbours so a row of fire doesn't flicker in step.
const FLAME_FRAME_MS = 110;
function flameFrame(objectId, seed = 0) {
    const frames = spriteFrames.get(objectId) || 1;
    return (Math.floor(performance.now() / FLAME_FRAME_MS) + seed) % frames;
}

function playerColor(entityId) {
    return entityId === myPlayerId ? MY_COLOR : TEAMMATE_COLOR;
}

let gameConfig = null;  // Game config for sprite lookups
let spriteLookup = new Map();  // object_id -> { sprite_x, sprite_y, sprite_sheet, size }
let spriteFrames = new Map();  // object_id -> how many sprites it has (frames, for animated ones)
let itemInfo = new Map();  // item object_id -> { name, description, brokenDescription, rarity, effect }
// How far outside the view to look for squares that give light (fungus), so their light
// doesn't pop in at the edge
const LIGHT_REACH_SQUARES = 4;
// A monument is see-through only in a round window around whatever stands behind it: how
// solid it stays in the middle of the window, and the window's radius in art pixels (a square
// is 16), the last few of which fade back to solid stone
const MONUMENT_SEE_THROUGH = 0;
const MONUMENT_WINDOW_RADIUS = 13;
const MONUMENT_WINDOW_FADE = 4;
let monumentCanvas = null;  // a monument with a window is drawn here first, then the window cut out
let monsterShots = new Map();  // object_id -> the colour of what this monster throws, if not a stone
let objectLights = new Map();  // object_id -> the light it carries: { color: [r, g, b], radius in squares, intensity, rise in squares }
let decorIds = new Set();  // objects that only dress the floor (fungus), drawn off the grid by decor.js
// Monuments (a statue, pillars, trees): object id -> { width, depth, height, pictureWidth } in
// squares, and whether it `castsShadow`. Solid but not wall; drawn as one picture by drawMonuments()
const monuments = new Map();
// Decor that lies flat across several squares (roots, a ring of leaves), walked over: object id ->
// { width, depth, motion, count }, the last two for the leaves hanging over it
const floorPatterns = new Map();
const brokenGround = new Map();  // object_id -> the broken floor drawn round its foot (`breaks_ground`)
let frameTimes = new Map();  // object_id -> ms each of its sprites shows, for one that moves (`frame_ms`)
let sporeColors = new Map();  // object_id -> the colour of the spores that drift up out of it
let scatterPercents = new Map();  // object_id -> how much of what it grows on it grows on (`scatter_percent`)
let webglLighting = null;  // WebGL lighting overlay

// Load a sprite sheet, once: everyone who asks while it's on its way waits for the same
// request. One that failed is asked for again the next time something needs it.
const sheetRequests = new Map();
function loadSpriteSheet(name) {
    if (!sheetRequests.has(name)) {
        sheetRequests.set(name, new Promise((resolve, reject) => {
            const img = new Image();
            img.onload = () => {
                spriteSheets[name] = img;
                resolve(img);
            };
            img.onerror = (e) => {
                console.error(`Failed to load sprite sheet "${name}":`, e);
                sheetRequests.delete(name);
                reject(e);
            };
            img.src = `assets/${name}`;
        }));
    }
    return sheetRequests.get(name);
}

// Get sprite sheet by name, with fallback
function getSpriteSheet(name) {
    if (name && spriteSheets[name]) {
        return spriteSheets[name];
    }
    // Fallback to default
    return spriteSheets[DEFAULT_SPRITE_SHEET] || null;
}

// Load game config for sprite lookups
async function loadGameConfig() {
    try {
        const response = await fetch('api/config');
        gameConfig = await response.json();
        
        window.Skills.setObjects(gameConfig.game_objects);
        // Build sprite lookup map
        if (gameConfig.game_objects) {
            for (const obj of gameConfig.game_objects) {
                const sprites = obj.sprites || [];
                spriteFrames.set(obj.id, sprites.length);
                if (obj.object_type === 'decor' && obj.walkable) decorIds.add(obj.id);
                const [width, depth] = [obj.width || 1, obj.depth || 1];
                if (obj.height && !obj.walkable) {
                    monuments.set(obj.id, {
                        width, depth, height: obj.height, pictureWidth: obj.picture_width || width, castsShadow: !!obj.casts_shadow,
                    });
                }
                if (obj.object_type === 'decor' && obj.walkable && obj.width) {
                    floorPatterns.set(obj.id, { width, depth, motion: obj.leaf_motion, count: obj.leaf_count || 0 });
                }
                if (obj.breaks_ground) brokenGround.set(obj.id, obj.breaks_ground);
                if (obj.frame_ms) frameTimes.set(obj.id, obj.frame_ms);
                if (obj.shot_color) monsterShots.set(obj.id, obj.shot_color);
                if (obj.spore_color) sporeColors.set(obj.id, obj.spore_color);
                if (obj.scatter_percent) scatterPercents.set(obj.id, obj.scatter_percent);
                if (obj.light_color) {
                    objectLights.set(obj.id, {
                        color: hexToRgb(obj.light_color),
                        radius: obj.light_radius ?? 2,
                        intensity: obj.light_intensity ?? 1,
                        rise: obj.light_rise ?? 0,
                    });
                }
                if (obj.object_type === 'item' && obj.item) {
                    itemInfo.set(obj.id, {
                        name: obj.name,
                        description: obj.item.description || '',
                        brokenDescription: obj.item.broken_description || obj.item.description || '',
                        rarity: obj.item.rarity || 'common',
                        effect: obj.item.effect,
                    });
                }
                if (sprites.length > 0) {
                    // For interactable objects (chests included), store both states:
                    // sprites[0] is closed/before, sprites[1] is open/after
                    if (obj.interactable || obj.object_type === 'chest') {
                        // Before state (sprites[0])
                        if (sprites[0]) {
                            spriteLookup.set(`${obj.id}_before`, spriteInfo(obj, sprites[0]));
                        }
                        // After state (sprites[1])
                        if (sprites[1]) {
                            spriteLookup.set(`${obj.id}_after`, spriteInfo(obj, sprites[1]));
                        }
                    }
                    // Default state (first sprite)
                    spriteLookup.set(obj.id, spriteInfo(obj, sprites[0]));
                    // Tiles with several sprites (floor stones) say which one they show
                    sprites.forEach((s, i) => {
                        spriteLookup.set(`${obj.id}#${i}`, spriteInfo(obj, s));
                    });
                }
            }
        }
        
    } catch (error) {
        console.error('[Client] Failed to load game config:', error);
    }
}

// Where one of an object's sprites is, and how many squares across and down its picture is
// (more than one for a monument or a big monster)
function spriteInfo(obj, { x, y }) {
    return {
        sprite_x: x,
        sprite_y: y,
        sprite_sheet: obj.sprite_sheet || DEFAULT_SPRITE_SHEET,
        size: [obj.picture_width || obj.width || 1, obj.height || 1],
    };
}

// Sprite for a map tile or character: the variant the server picked for it
// (a floor stone, a player's dwarf), or the object's first sprite
function getVariantSpriteInfo(objectId, variant) {
    return spriteLookup.get(`${objectId}#${variant || 0}`) || getSpriteInfo(objectId);
}

function getTileSpriteInfo(tile) {
    return getVariantSpriteInfo(tile.tile_id, tile.variant);
}

// Get sprite info from lookup
function getSpriteInfo(objectId, isOpen = false) {
    if (!objectId) {
        console.warn('[CLIENT] getSpriteInfo called with undefined objectId');
        return { sprite_x: 0, sprite_y: 0, sprite_sheet: DEFAULT_SPRITE_SHEET, size: [1, 1] };
    }
    
    // For interactable objects, use state-specific lookup
    if (isOpen !== undefined) {
        const key = isOpen ? `${objectId}_after` : `${objectId}_before`;
        if (spriteLookup.has(key)) {
            return spriteLookup.get(key);
        }
    }
    // Fallback to default
    const result = spriteLookup.get(objectId);
    if (result) {
        return result;
    }
    console.warn('[CLIENT] Sprite not found for objectId:', objectId, 'isOpen:', isOpen);
    return { sprite_x: 0, sprite_y: 0, sprite_sheet: DEFAULT_SPRITE_SHEET, size: [1, 1] };
}

// Load the config and every sprite sheet it names, so they're here by the time you've picked a
// game on the start screen. Finishes even if a sheet fails: its sprites come off the
// default sheet, which looks wrong but plays.
async function loadArt() {
    await loadGameConfig();
    const names = new Set([DEFAULT_SPRITE_SHEET]);
    for (const obj of gameConfig?.game_objects || []) {
        for (const name of [obj.sprite_sheet, obj.menu_sprite_sheet]) if (name) names.add(name);
    }
    await Promise.allSettled([...names].map(loadSpriteSheet));
    render();
}

// ---- Drawing ----
//
// render() draws one frame: the map, then what lies on the floor, then the characters, then
// the lighting and the UI on top. Each layer has its own function below; they all place
// things with toScreen(), from the view render() worked out for this frame.

// The square the camera centres on: your dwarf while you're alive. Once you fall it stays,
// live, on the square where you fell (the death screen is see-through, so you watch your
// party fight on). If you joined while dead, a living teammate. Null with nobody to watch.
function cameraSquare() {
    const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    if (me) {
        lastOwnPosition = characterSquare(me);
        return lastOwnPosition;
    }
    if (lastOwnPosition) return lastOwnPosition;
    const someone = gameState.entities.find(e => e.controller === 'Player' && e.current_health > 0);
    return someone ? { x: someone.x, y: someone.y } : null;
}

// The squares in view around `center`, kept inside the map. Near an edge the view stops at
// the edge and the offsets keep `center` where it would have been on the canvas.
function viewAround(center) {
    const half = Math.floor(VIEWPORT_SIZE / 2);
    const idealMinX = center.x - half;
    const idealMinY = center.y - half;
    const minX = Math.max(0, idealMinX);
    const minY = Math.max(0, idealMinY);
    return {
        minX,
        minY,
        maxX: Math.min(gameState.width - 1, center.x + half),
        maxY: Math.min(gameState.height - 1, center.y + half),
        offsetX: (minX - idealMinX) * TILE_SIZE,
        offsetY: (minY - idealMinY) * TILE_SIZE,
    };
}

// Where map square (x, y) is drawn this frame, in game pixels (fractions work, for hops)
function toScreen(x, y) {
    return {
        x: (x - lastViewport.minX) * TILE_SIZE + lastViewport.offsetX,
        y: (y - lastViewport.minY) * TILE_SIZE + lastViewport.offsetY,
    };
}

// Whether square (x, y) is on screen, and not still sealed in an alcove being punched open
function inView(x, y) {
    if (sealedTile(x, y)) return false;
    return x >= lastViewport.minX && x <= lastViewport.maxX && y >= lastViewport.minY && y <= lastViewport.maxY;
}

// The sheet and the spot on it for a sprite, or null if its sheet hasn't loaded
function spriteSource(info) {
    const sheet = getSpriteSheet(info.sprite_sheet);
    if (!sheet || !sheet.complete) return null;
    return { sheet, sx: info.sprite_x * SPRITE_SHEET_TILE_SIZE, sy: info.sprite_y * SPRITE_SHEET_TILE_SIZE };
}

// Draw a sprite on map square (x, y). If its sheet hasn't loaded, fill the square with
// `fallback` instead (or draw nothing without one). `brightness` dims it; `glow` puts a soft
// halo of that colour around its shape, stronger with more `passes`. `size` is how many squares
// across and down the picture is (a monument's), `alpha` how solid it is.
function drawSprite(ctx, info, x, y, { fallback = null, brightness = 1, glow = null, passes = 1, size = [1, 1], alpha = 1 } = {}) {
    const at = toScreen(x, y);
    const src = spriteSource(info);
    if (!src) {
        if (fallback) {
            ctx.fillStyle = fallback;
            ctx.fillRect(at.x, at.y, TILE_SIZE, TILE_SIZE);
        }
        return;
    }
    const w = SPRITE_SHEET_TILE_SIZE * size[0];
    const h = SPRITE_SHEET_TILE_SIZE * size[1];
    const pic = brightness === 1 ? src : shadedSprite(src, w, h, { brightness });
    ctx.save();
    ctx.globalAlpha = alpha;
    if (glow) {
        ctx.shadowColor = glow;
        ctx.shadowBlur = GLOW_BLUR * screenScale();
    }
    for (let pass = 0; pass < passes; pass++) {
        ctx.drawImage(pic.sheet, pic.sx, pic.sy, w, h, at.x, at.y, TILE_SIZE * size[0], TILE_SIZE * size[1]);
    }
    ctx.restore();
}

// A darkened (and, with `grey`, colourless) copy of a w×h sprite, on one small canvas that is
// reused, so draw it straight away. Done by painting over the copy rather than with
// `ctx.filter`, which Safari on iPhones and iPads ignores: there a spent shrine looked unused.
const shadeCanvas = document.createElement('canvas');
function shadedSprite(src, w, h, { brightness = 1, grey = false } = {}) {
    shadeCanvas.width = w;
    shadeCanvas.height = h;
    const c = shadeCanvas.getContext('2d');
    c.imageSmoothingEnabled = false;
    c.drawImage(src.sheet, src.sx, src.sy, w, h, 0, 0, w, h);
    if (grey) {
        // Take the colour out, then cut the result back to the sprite's own shape
        c.globalCompositeOperation = 'saturation';
        c.fillStyle = '#808080';
        c.fillRect(0, 0, w, h);
        c.globalCompositeOperation = 'destination-in';
        c.drawImage(src.sheet, src.sx, src.sy, w, h, 0, 0, w, h);
    }
    if (brightness < 1) {
        c.globalCompositeOperation = 'source-atop';
        c.fillStyle = `rgba(0, 0, 0, ${1 - brightness})`;
        c.fillRect(0, 0, w, h);
    }
    return { sheet: shadeCanvas, sx: 0, sy: 0 };
}

function render() {
    // Fading to black between levels: keep the old picture until the screen is dark
    if (window.LevelFlow.holdingFrame()) return;
    const ctx = sharpContext(document.getElementById('gameContainer'));
    ctx.fillStyle = currentLocation().void_color || '#000000';
    ctx.fillRect(0, 0, VIEW_PX, VIEW_PX);
    if (!gameState) return;

    const camera = cameraSquare();
    lastViewport = viewAround(camera || { x: 0, y: 0 });
    const jolt = window.HitEffects.shake(inView);
    lastViewport.offsetX += jolt.dx;
    lastViewport.offsetY += jolt.dy;

    drawTiles(ctx);
    drawDecor(ctx);
    drawWallShadows(ctx);
    drawMarks(ctx);
    window.ChargeMarks.draw(ctx, gameState, toScreen, inView, TILE_SIZE);
    const standing = standingCharacters();
    drawShadows(ctx, standing);
    window.Hedges.draw(ctx, currentLocation(), lastViewport, wallSide, drawPiece);
    drawFloorThings(ctx, inView);
    drawBrambles(ctx);
    window.Decor.draw(ctx, toScreen, TILE_SIZE, performance.now());
    drawHangingLeaves(ctx, standing, false);
    drawCharacters(ctx, standing);
    drawHangingLeaves(ctx, standing, true);
    drawMonuments(ctx, standing);
    // Sparks and dust from hits, over the characters (their numbers go on the UI canvas below)
    window.HitEffects.drawOverlays(ctx, toScreen, TILE_SIZE);

    drawLighting();
    updateControlsHint();
    drawUi();
}

// The map's squares. Without the tile sheet, floor and wall show as grey squares.
function drawTiles(ctx) {
    const v = lastViewport;
    for (let y = v.minY; y <= v.maxY; y++) {
        for (let x = v.minX; x <= v.maxX; x++) {
            const tile = tileAt(x, y);
            if (!tile) continue;
            if (!spriteSource(getTileSpriteInfo(tile))) drawPlainTile(ctx, tile, x, y);
            else if (tile.walkable || monuments.has(tile.tile_id)) drawFloor(ctx, tile, x, y);
            else drawWall(ctx, tile, x, y);
        }
    }
}

// The square as it looks right now: an alcove being punched open still shows its rock until
// the fist lands
function tileAt(x, y) {
    return sealedTile(x, y) || (gameState.map[y] && gameState.map[y][x]);
}

// An alcove a dwarf is punching open: the squares that were rock, as they were, while its
// cracked wall waits for the fist. The server opens it at once; we show it opening on contact.
let sealedAlcove = null;  // { wall: [x, y], squares: Map "x,y" -> old tile }

function noticeWallPunched(previousState) {
    const punch = gameState.messages.find(m => window.HitEffects.breaksWall(m) && m.target_pos);
    if (!punch || !previousState || !previousState.map || previousState.map_version !== gameState.map_version) return;
    const squares = new Map();
    gameState.map.forEach((row, y) => row.forEach((tile, x) => {
        const was = previousState.map[y] && previousState.map[y][x];
        if (was && !was.walkable && tile.walkable) squares.set(`${x},${y}`, was);
    }));
    sealedAlcove = { wall: punch.target_pos, squares };
}

function sealedTile(x, y) {
    if (!sealedAlcove) return null;
    if (!window.HitEffects.wallStanding(sealedAlcove.wall[0], sealedAlcove.wall[1])) {
        sealedAlcove = null;
        return null;
    }
    return sealedAlcove.squares.get(`${x},${y}`) || null;
}

// Wall, for drawing: off the map counts too. A monument is solid but stands on the floor, so it
// isn't.
function isRock(x, y) {
    const tile = tileAt(x, y);
    return !tile || (!tile.walkable && !monuments.has(tile.tile_id));
}

function drawPlainTile(ctx, tile, x, y) {
    const at = toScreen(x, y);
    ctx.fillStyle = tile.walkable ? '#555555' : '#222222';
    ctx.fillRect(at.x, at.y, TILE_SIZE, TILE_SIZE);
    ctx.strokeStyle = tile.walkable ? '#777777' : '#444444';
    ctx.lineWidth = 1;
    ctx.strokeRect(at.x, at.y, TILE_SIZE, TILE_SIZE);
}

// Where the party is: the location this depth is in (`locations` in game_config.toml), whose
// walls, growth and light are drawn. Each piece is an object id; one it leaves out isn't drawn.
function currentLocation() {
    const locations = (gameConfig && gameConfig.locations) || [];
    return locations.find(l => gameState && l.id === gameState.location) || locations[0] || {};
}

// A square of decor (fungus, a monument) shows the location's floor under it; the decor is laid
// over it
function drawFloor(ctx, tile, x, y) {
    const underDecor = decorIds.has(tile.tile_id) || monuments.has(tile.tile_id);
    const floors = currentLocation().floors || [];
    const floorId = underDecor ? floors[0] : tile.tile_id;
    if (floors.includes(floorId)) drawSprite(ctx, flagstone(floorId, x, y), x, y);
    else if (!underDecor) drawSprite(ctx, getTileSpriteInfo(tile), x, y);
}

// One of the location's wall pieces, if it has that piece
function drawPiece(ctx, pieceId, x, y) {
    if (pieceId) drawSprite(ctx, lookAt(pieceId, x, y), x, y);
}

// A wall's face casts a shadow on the floor at its foot, over the fungus growing there too
function drawWallShadows(ctx) {
    const v = lastViewport;
    const shadow = currentLocation().wall_shadow;
    for (let y = v.minY; y <= v.maxY; y++) {
        for (let x = v.minX; x <= v.maxX; x++) {
            const tile = tileAt(x, y);
            if (tile && tile.walkable && isRock(x, y - 1) && spriteSource(getTileSpriteInfo(tile))) {
                drawPiece(ctx, shadow, x, y);
            }
        }
    }
}

// What shows of the wall on (x, y). We look at the map from above and a little from the south:
// a wall with a room south of it shows its 'face'; any other wall beside a room shows its 'top'.
// Solid rock away from the rooms stays black (null, like floor), so the rooms stand out. A hedge
// is a bush, not a cliff, so its top shows behind its face too.
function wallSide(x, y) {
    if (!isRock(x, y)) return null;
    if (!isRock(x, y + 1)) return 'face';
    if (besideRoom(x, y)) return 'top';
    const behindFace = window.Hedges.has(currentLocation()) && [-1, 0, 1].some(dx => !isRock(x + dx, y + 2));
    return behindFace ? 'top' : null;
}

// A cracked wall is drawn whole, crack and all, so its crack follows its own joints.
function drawWall(ctx, tile, x, y) {
    const cracked = isCracked(x, y) || (sealedAlcove && sealedAlcove.wall[0] === x && sealedAlcove.wall[1] === y);
    const place = currentLocation();
    const side = wallSide(x, y);
    if (!side) return;
    if (side === 'face') drawPiece(ctx, cracked ? place.crack_face : place.wall_face, x, y);
    else drawPiece(ctx, cracked ? place.crack_top : tile.tile_id, x, y);
    drawWallRims(ctx, place, x, y);
}

// A wall with a sealed alcove behind it, which a dwarf can punch through
function isCracked(x, y) {
    return (gameState.cracked_walls || []).some(([cx, cy]) => cx === x && cy === y);
}

// A lit rim runs along every side of a wall that meets the floor. A face gets one too: a wall
// one square thick, or the steps of a diagonal wall, would otherwise float as loose bricks
// with no edge where the floor meets them.
function drawWallRims(ctx, place, x, y) {
    if (!isRock(x, y - 1)) drawPiece(ctx, place.wall_rim_north, x, y);
    if (!isRock(x - 1, y)) drawPiece(ctx, place.wall_rim_west, x, y);
    if (!isRock(x + 1, y)) drawPiece(ctx, place.wall_rim_east, x, y);
}

function besideRoom(x, y) {
    for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
            if (!isRock(x + dx, y + dy)) return true;
        }
    }
    return false;
}

// A location's floor is big flagstones, two squares by two, laid staggered like bricks: every other row
// of stones is shifted by a square, so joints fall every two squares and never line up with
// the grid. The floor object's sprites come four to a stone (top left, top right, bottom left,
// bottom right); each stone picks its look from where it lies.
function flagstone(floorId, x, y) {
    const row = Math.floor(y / 2);
    const across = x + (row & 1);
    const col = Math.floor(across / 2);
    const looks = Math.max(1, Math.floor((spriteFrames.get(floorId) || 0) / 4));
    const spot = Math.imul(col, 73856093) ^ Math.imul(row, 19349663);
    const look = (spot >>> 0) % looks;
    return getVariantSpriteInfo(floorId, look * 4 + (y & 1) * 2 + (across & 1));
}

// A wall's or floor's look (cracked, mossy...) comes from where it stands, so neighbours differ
// and it keeps its look as the view moves
function lookAt(objectId, x, y) {
    const looks = spriteFrames.get(objectId) || 1;
    const spot = Math.imul(x, 73856093) ^ Math.imul(y, 19349663);
    return getVariantSpriteInfo(objectId, (spot >>> 0) % looks);
}

// Fungus and the sprigs around it, and glow on the walls, shifted off the grid so they
// spill across the squares' edges (decor.js lays them out, and the monuments too). Under the
// walls' shadows and everything else on the floor.
function drawDecor(ctx) {
    window.Decor.update(lastViewport, LIGHT_REACH_SQUARES, TILE_SIZE, tileAt, isRock,
        tile => decorIds.has(tile.tile_id), currentLocation().wall_glow, id => ({
            frames: spriteFrames.get(id) || 0,
            scatterPercent: scatterPercents.get(id) || 0,
            sporeColor: sporeColors.get(id),
            shape: monuments.get(id),
            pattern: floorPatterns.get(id),
        }));
    for (const d of window.Decor.all().filter(d => brokenGround.has(d.objectId))) {
        // As far to every side of its foot, which is on its footprint's bottom edge
        const info = lookAt(brokenGround.get(d.objectId), d.x, d.y);
        const [width, height] = info.size;
        drawSprite(ctx, info, d.x - (width - d.width) / 2, d.y + d.depth - (height + 1) / 2, { size: info.size });
    }
    // Patterns lie flat, so what grows beside one leans over it
    const onFloor = window.Decor.all().filter(d => d.kind !== 'monument');
    for (const d of onFloor.filter(d => d.kind === 'pattern')) drawSprite(ctx, decorSprite(d), d.x, d.y, { size: [d.width, d.depth] });
    for (const d of onFloor.filter(d => d.kind !== 'pattern')) {
        // A tall plant stands in the middle of its picture's bottom edge
        const info = decorSprite(d);
        const [width, height] = info.size;
        drawSprite(ctx, info, d.x - (width - 1) / 2, d.y - (height - 1), { size: info.size });
    }
}

// The look the server gave a piece of decor, or for one that moves, the frame it's on now. Its
// look is where it starts, so two of the same don't move in step.
function decorSprite(d) {
    const frameMs = frameTimes.get(d.objectId);
    const frame = frameMs ? (Math.floor(performance.now() / frameMs) + d.variant) % spriteFrames.get(d.objectId) : d.variant;
    return getVariantSpriteInfo(d.objectId, frame);
}

// The leaves in the air over the garden's patterns: the far ones before the characters, then the
// `near` ones (see hanging_leaves.js)
function drawHangingLeaves(ctx, standing, near) {
    const leaf = currentLocation().leaf;
    if (!leaf) return;
    const people = standing.map(({ x, y, entity }) => ({ x, y, isDwarf: entity.controller === 'Player' }));
    window.HangingLeaves.draw(ctx, near, window.Decor.all().filter(d => d.motion), people, window.Decor.chance, toScreen, TILE_SIZE,
        (look, x, y) => drawSprite(ctx, getVariantSpriteInfo(leaf, look % (spriteFrames.get(leaf) || 1)), x - 0.5, y - 0.5));
}

// Monuments, over the characters: a statue rises over the squares behind it, nearer to us than
// whoever stands there. Around anyone or anything it would hide, a window opens in the stone,
// so a monument never hides an orc, a chest or the stairs, and the rest of it stays solid. A big
// monster in front of one rises over it in turn.
function drawMonuments(ctx, standing) {
    for (const d of window.Decor.all()) {
        if (d.kind !== 'monument') continue;
        const top = monumentTop(d);
        const picture = [decorSprite(d), top.x, top.y, { size: [d.pictureWidth, d.height] }];
        const behind = thingsBehind(d, top);
        if (behind.length === 0) {
            drawSprite(ctx, ...picture);
        } else {
            monumentCanvas = monumentCanvas || document.createElement('canvas');
            const stone = sharpContext(monumentCanvas);
            drawSprite(stone, ...picture);
            cutWindows(stone, top, behind);
            ctx.drawImage(monumentCanvas, 0, 0, VIEW_PX, VIEW_PX);
        }
        drawInFrontOf(ctx, d, top, standing);
    }
}

// Everyone no further back than monument `d`'s front row, again, where its picture has just
// covered them. Only a big monster's picture reaches that far up.
function drawInFrontOf(ctx, d, top, standing) {
    const frontRow = d.y + d.depth - 1;
    const middle = d.x + (d.width - 1) / 2;
    const inFront = standing.filter(c => c.y >= frontRow);
    const covered = inFront.some(({ x, y, info: { size: [width, height] } }) =>
        width * height > 1 && Math.abs(x - middle) < (width + d.pictureWidth) / 2 && y - height < frontRow);
    if (!covered) return;
    const at = toScreen(top.x, top.y);
    ctx.save();
    ctx.beginPath();
    ctx.rect(at.x, at.y, d.pictureWidth * TILE_SIZE, d.height * TILE_SIZE);
    ctx.clip();
    drawCharacters(ctx, inFront);
    ctx.restore();
}

// The square at the top left of a monument's picture: its picture stands on its footprint's
// bottom row, in the middle, and rises from there
function monumentTop(d) {
    return { x: d.x - (d.pictureWidth - d.width) / 2, y: d.y + d.depth - d.height };
}

// What stands on the squares a monument's picture rises over, mid-step included
function thingsBehind(d, top) {
    return thingSquares().filter(t => t.x > top.x - 1 && t.x < top.x + d.pictureWidth && t.y > top.y - 1 && t.y < d.y);
}

// Cut a round window, on the art's own pixel grid, around each thing in `behind`. Where two
// windows meet the stone is cut once, as much as the nearer one cuts it.
function cutWindows(stone, top, behind) {
    const origin = toScreen(top.x, top.y);
    const cut = new Map();  // art pixel "i,j" from the picture's corner -> how much of the stone goes
    const r = MONUMENT_WINDOW_RADIUS;
    for (const t of behind) {
        const ci = Math.round(((t.x - top.x) * TILE_SIZE + TILE_SIZE / 2) / BLOCK);
        const cj = Math.round(((t.y - top.y) * TILE_SIZE + TILE_SIZE / 2) / BLOCK);
        for (let j = -r; j < r; j++) {
            for (let i = -r; i < r; i++) {
                const dist = Math.hypot(i + 0.5, j + 0.5);
                if (dist > r) continue;
                const fade = Math.min(1, (r - dist) / MONUMENT_WINDOW_FADE);
                const amount = (1 - MONUMENT_SEE_THROUGH) * Math.ceil(fade * MONUMENT_WINDOW_FADE) / MONUMENT_WINDOW_FADE;
                const key = `${ci + i},${cj + j}`;
                cut.set(key, Math.max(cut.get(key) || 0, amount));
            }
        }
    }
    stone.globalCompositeOperation = 'destination-out';
    for (const [key, amount] of cut) {
        const [i, j] = key.split(',').map(Number);
        stone.fillStyle = `rgba(0, 0, 0, ${amount})`;
        stone.fillRect(origin.x + i * BLOCK, origin.y + j * BLOCK, BLOCK, BLOCK);
    }
}

// The squares of everything drawn on the floor that a monument mustn't hide: the living,
// chests, items, features, fires, brambles, the marks of a monster's next move and the stairs
function thingSquares() {
    const things = [
        ...gameState.entities.filter(e => e.current_health > 0).map(e => characterSquare(e)),
        ...gameState.chests, ...gameState.consumables, ...(gameState.features || []), ...(gameState.fires || []),
        ...window.MonsterAttacks.brambles(gameState),
        ...window.MonsterAttacks.marks(gameState).map(([x, y]) => ({ x, y })),
        ...window.ChargeMarks.marks(gameState),
    ];
    if (gameState.stairs_position) things.push({ x: gameState.stairs_position[0], y: gameState.stairs_position[1] });
    return things;
}

// What lies or stands on the floor, on the squares where `shows(x, y)`, from the bottom up:
// chests, room features (a vending machine under the item a purchase drops onto it), the stairs
// (a boss can fall on an opened chest, and the way down mustn't be under it), fires, then items
// (a chest's potion shows on the chest)
function drawFloorThings(ctx, shows) {
    drawChests(ctx, shows);
    drawFeatures(ctx, shows);
    if (gameState.stairs_position) {
        const [x, y] = gameState.stairs_position;
        // The garden's are wider than their square, which is in the middle of them
        const info = getSpriteInfo(stairsObject());
        const [width, height] = info.size;
        if (shows(x, y)) drawSprite(ctx, info, x - (width - 1) / 2, y - (height - 1) / 2, { fallback: '#ffff00', size: info.size });
    }
    drawFires(ctx, shows);
    drawItems(ctx, shows);
}

// The way down looks like the location's own, if it has one
function stairsObject() {
    return currentLocation().stairs || 'stairs';
}

// The shadows of what stands on the floor (shadows.js), under all of it, in the darkest colour
// of the place. They fall on floor only: a wall in front of someone's feet is higher than the floor.
function drawShadows(ctx, standing) {
    ctx.save();
    clipToFloor(ctx);
    const color = currentLocation().void_color || '#000000';
    const cast = (info, x, y, { width = 1, height = 1, flip = false } = {}) => {
        const src = spriteSource(info);
        if (!src) return;
        const w = SPRITE_SHEET_TILE_SIZE * width, h = SPRITE_SHEET_TILE_SIZE * height;
        window.Shadows.draw(ctx, color, { src, w, h, at: toScreen(x, y + 1), flip });
    };
    for (const d of window.Decor.all()) {
        if (!d.castsShadow) continue;
        cast(decorSprite(d), monumentTop(d).x, d.y + d.depth - 1, { width: d.pictureWidth, height: d.height });
    }
    for (const c of gameState.chests) {
        if (inView(c.x, c.y)) cast(getSpriteInfo(c.object_id, c.is_open), c.x, c.y);
    }
    for (const f of gameState.features || []) {
        if (inView(f.x, f.y)) cast(getSpriteInfo(f.object_id), f.x, f.y);
    }
    for (const { entity, step, info, x, y } of standing) {
        // It slides along with a lunge or a recoil, but stays on the floor when a hop lifts the body.
        // A picture wider than its square stands in the middle of it.
        const pose = window.HitEffects.pose(entity.id);
        const [width, height] = info.size;
        cast(info, x - (width - 1) / 2 + pose.dx / TILE_SIZE, y + pose.dy / TILE_SIZE,
            { width, height, flip: facesRight(entity, step) });
    }
    ctx.restore();
}

// Draw only on the floor in view (the ground under a monument is floor too)
function clipToFloor(ctx) {
    const v = lastViewport;
    ctx.beginPath();
    for (let y = v.minY; y <= v.maxY; y++) {
        for (let x = v.minX; x <= v.maxX; x++) {
            if (isRock(x, y) || sealedTile(x, y)) continue;
            const at = toScreen(x, y);
            ctx.rect(at.x, at.y, TILE_SIZE, TILE_SIZE);
        }
    }
    ctx.clip();
}

// An opened chest is dimmed, so it reads as emptied and doesn't compete with its potion
function drawChests(ctx, shows) {
    for (const chest of gameState.chests) {
        if (!shows(chest.x, chest.y)) continue;
        drawSprite(ctx, getSpriteInfo(chest.object_id, chest.is_open), chest.x, chest.y, chest.is_open
            ? { fallback: '#8b4513', brightness: OPEN_CHEST_BRIGHTNESS }
            : { fallback: '#654321' });
    }
}

// Burning tiles (smoking sleepers): animated flames on the floor, fainter on their last round
function drawFires(ctx, shows) {
    for (const fire of gameState.fires || []) {
        if (!shows(fire.x, fire.y)) continue;
        const info = getVariantSpriteInfo('fire_tile', flameFrame('fire_tile', fire.x * 3 + fire.y * 5));
        ctx.save();
        ctx.globalAlpha = fire.rounds <= 1 ? 0.55 : 0.95;
        drawSprite(ctx, info, fire.x, fire.y, { glow: BURNING_GLOW });
        ctx.restore();
    }
}

// The squares a corrupt tree's trunk is about to come down on, or a brass gardener to charge
// down, cracked and glowing
function drawMarks(ctx) {
    const frame = Math.floor(performance.now() / (frameTimes.get('sweep_mark') || 1)) % (spriteFrames.get('sweep_mark') || 1);
    for (const [x, y] of window.MonsterAttacks.marks(gameState)) {
        if (inView(x, y)) drawSprite(ctx, getVariantSpriteInfo('sweep_mark', frame), x, y);
    }
}

// The brambles a spiky flower put in the way, each growing, standing or on its last round
function drawBrambles(ctx) {
    for (const { x, y, look, growth } of window.MonsterAttacks.brambles(gameState)) {
        if (!inView(x, y)) continue;
        const info = growth === undefined ? lookAt(look, x, y)
            : getVariantSpriteInfo(look, Math.min(Math.floor(growth * spriteFrames.get(look)), spriteFrames.get(look) - 1));
        drawSprite(ctx, info, x, y);
    }
}

// Vending machines, gambling machines, shrines, anvils, training dummies and wardrums. A spent one (a
// vending machine that sold its item, a shrine that gave its blessing, a dummy that taught its
// skill) is dimmed like an opened chest.
function drawFeatures(ctx, shows) {
    for (const feature of gameState.features || []) {
        if (!shows(feature.x, feature.y)) continue;
        drawSprite(ctx, getSpriteInfo(feature.object_id), feature.x, feature.y,
            { brightness: feature.spent ? OPEN_CHEST_BRIGHTNESS : 1 });
    }
}

// Potions and gold, with a warm glow. Gold piles pick their sprite by size: a coin, a small
// stack, a big stack.
function drawItems(ctx, shows) {
    for (const item of gameState.consumables) {
        if (!shows(item.x, item.y)) continue;
        drawSprite(ctx, getVariantSpriteInfo(item.object_id, item.variant), item.x, item.y,
            { fallback: '#00ffff', glow: ITEM_GLOW, passes: ITEM_GLOW_PASSES });
    }
}

// Every living player and monster, on top of everything on the floor. Each stands on its
// feet, so a hit can tip it like a figurine.
// A monster still playing its steps is drawn where its steps have got to, not where the server
// says it ended up (MonsterSteps), and its light goes with it. So is our own dwarf, which
// walks at an even pace (OwnSteps).
function characterSquare(entity, step = window.MonsterSteps.pose(entity.id)) {
    if (step) return { x: step.x, y: step.y };
    const own = entity.id === myPlayerId && window.OwnSteps.square();
    return own ? { x: own.x, y: own.y } : { x: entity.x, y: entity.y };
}

// Which way a character faces: mid-step the way it steps, else as the server says
function facesRight(entity, step) {
    return step && step.facingRight !== null ? step.facingRight : entity.facing_right;
}

// A monster's picture can be bigger than the one square it stands on (`width` and `height` in
// the config): it stands in the middle of its bottom edge and rises over the squares behind.
// It never hides anyone or anything there: the big ones are drawn first, then the smaller ones
// over them, and among the same size whoever stands nearer to us is on top.
function standingCharacters() {
    return gameState.entities.map(standingCharacter).filter(characterInView)
        .sort((a, b) => pictureArea(b) - pictureArea(a) || a.y - b.y);
}

function drawCharacters(ctx, standing) {
    standing.forEach((character, i) => {
        drawCharacter(ctx, character);
        if (pictureArea(character) > 1) drawThingsBehind(ctx, character, standing.slice(0, i + 1));
    });
}

// The chests, potions, stairs and the rest on the squares a big monster's picture has just
// covered, again, over it. Not what's under the feet of anyone in `drawn` so far.
function drawThingsBehind(ctx, { x, y, info }, drawn) {
    const [width, height] = info.size;
    drawFloorThings(ctx, (tx, ty) => inView(tx, ty)
        && Math.abs(tx - x) < (width + 1) / 2 && ty <= y && ty > y - height
        && !drawn.some(c => Math.hypot(tx - c.x, ty - c.y) < 1));
}

// A character with its sprite and the square it is drawn on, which mid-step is between two
function standingCharacter(entity) {
    const step = window.MonsterSteps.pose(entity.id);
    // A monster with more than one sprite has a pose for each (see monster_attacks.js)
    const posed = entity.controller !== 'Player' && spriteFrames.get(entity.object_id) > 1;
    const info = getVariantSpriteInfo(entity.object_id, posed ? window.MonsterAttacks.pose(entity) : entity.variant);
    return { entity, step, info, ...characterSquare(entity, step) };
}

function pictureArea({ info }) {
    return info.size[0] * info.size[1];
}

// Whether any of its picture is in the view. Mid-hop it may be partly in.
function characterInView({ x, y, info }) {
    if (sealedTile(x, y)) return false;
    const v = lastViewport;
    const [width, height] = info.size;
    const side = (width - 1) / 2;
    return x + side > v.minX - 1 && x - side < v.maxX + 1 && y > v.minY - 1 && y - (height - 1) < v.maxY + 1;
}

function drawCharacter(ctx, { entity, step, info, x: ex, y: ey }) {
    const at = toScreen(ex, ey);
    const src = spriteSource(info);
    if (!src) {
        ctx.fillStyle = entity.controller === 'Player' ? playerColor(entity.id) : MONSTER_COLOR;
        ctx.fillRect(at.x, at.y, TILE_SIZE, TILE_SIZE);
        return;
    }

    ctx.save();
    // Lunges and recoils (HitEffects) shift and tilt it; a hop or the idle bop lifts it
    const pose = window.HitEffects.pose(entity.id);
    const lean = window.ChargeMarks.windUp(entity);
    const lift = (step ? step.lift : bopOffset(entity)) + pose.lift;
    ctx.translate(at.x + TILE_SIZE / 2 + pose.dx + lean.dx, at.y + TILE_SIZE - lift + pose.dy + lean.dy);
    ctx.rotate(pose.angle);
    // Sprites face left, so flip the ones facing right
    if (facesRight(entity, step)) ctx.scale(-1, 1);
    const [w, h] = info.size.map(squares => squares * TILE_SIZE);
    const drawPicture = (sheet, sx, sy) => ctx.drawImage(sheet, sx, sy, w, h, -w / 2, -h, w, h);

    // The canvas shadow follows the sprite's shape, which gives the glow. Each pass with
    // the shadow on adds to it; the sprite itself is the same every time.
    const glow = glowFor(entity);
    ctx.shadowColor = glow.color;
    ctx.shadowBlur = GLOW_BLUR * screenScale();
    for (let pass = 0; pass < glow.passes; pass++) drawPicture(src.sheet, src.sx, src.sy);
    ctx.shadowBlur = 0;
    ctx.shadowColor = 'transparent';
    drawStatuses(ctx, entity, -TILE_SIZE / 2, -TILE_SIZE, headRise(entity.id));
    // Flash white when hit
    if (pose.flash > 0) {
        drawPicture(window.HitEffects.whiteSprite(src.sheet, src.sx, src.sy, w, h, 0.85 * pose.flash), 0, 0);
    }
    ctx.restore();
}

// How far a character's head is above its square, in game pixels, for what floats over it
// (damage numbers, stun stars, a sleeper's z). 0 for anyone no taller than the square. Kept by
// id, so a blow that kills still knows how tall its target was.
const headRises = new Map();
function headRise(entityId) {
    const entity = gameState.entities.find(e => e.id === entityId);
    if (entity) headRises.set(entityId, spriteRise(getVariantSpriteInfo(entity.object_id, entity.variant)));
    return headRises.get(entityId) || 0;
}

// The same for a sprite: its picture's height less the empty rows at its top, less a square
function spriteRise(info) {
    if (info.size[1] === 1) return 0;
    if (info.rise !== undefined) return info.rise;
    const src = spriteSource(info);
    if (!src) return 0;
    const [w, h] = info.size.map(squares => squares * SPRITE_SHEET_TILE_SIZE);
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const c = canvas.getContext('2d', { willReadFrequently: true });
    c.drawImage(src.sheet, src.sx, src.sy, w, h, 0, 0, w, h);
    const alpha = c.getImageData(0, 0, w, h).data.filter((_, i) => i % 4 === 3);
    const top = Math.floor(Math.max(0, alpha.findIndex(a => a > 0)) / w);
    info.rise = Math.max(0, h - top - SPRITE_SHEET_TILE_SIZE);
    return info.rise;
}

// Flames licking up a burning character, drops falling from a bleeding one. Drawn in the
// character's own frame, so they tip and flip with it. One whose head is well above its square,
// by `rise`, burns up there too.
function drawStatuses(ctx, entity, x, y, rise) {
    if (entity.burning) {
        const src = spriteSource(getVariantSpriteInfo('burning', flameFrame('burning', entity.id.length)));
        if (src) {
            ctx.globalAlpha = 0.9;
            for (const up of rise >= TILE_SIZE / 4 ? [rise, 0] : [0]) {
                ctx.drawImage(src.sheet, src.sx, src.sy, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                    x + 4, y + 8 - up, TILE_SIZE - 8, TILE_SIZE - 8);
            }
            ctx.globalAlpha = 1;
        }
    }
    if (entity.bleeding) {
        ctx.fillStyle = BLEED_COLOR;
        const drops = Math.min(4, 1 + entity.bleeding);
        for (let i = 0; i < drops; i++) {
            const fall = (performance.now() / 45 + i * 11) % 16;
            ctx.globalAlpha = 1 - fall / 16;
            ctx.fillRect(x + 10 + i * 4, y + 14 + fall, 2, 2);
        }
        ctx.globalAlpha = 1;
    }
}

// The light over everything drawn so far: the base light from game_config.toml's [lighting],
// and the light of every living character, fire and piece of decor that carries one
// (`light_color`: fungus, glowing walls, monuments), whose light reaches into the view.
// Decor gives its light where decor.js put it, off the grid, and is the first left out when
// there are too many lights.
function drawLighting() {
    if (!webglLighting) return;
    const lights = [];
    const add = (objectId, x, y, decor = false) => shine(objectLights.get(objectId), x, y, decor);
    const shine = (light, x, y, decor = false) => {
        if (!light) return;
        const at = toScreen(x + 0.5, y + 0.5);
        const radius = light.radius * TILE_SIZE;
        if (at.x < -radius || at.y < -radius || at.x > VIEW_PX + radius || at.y > VIEW_PX + radius) return;
        lights.push({ x: at.x, y: at.y, radius, intensity: light.intensity, color: light.color, decor });
    };
    for (const entity of gameState.entities) {
        if (entity.current_health === 0) continue;
        const { x, y } = characterSquare(entity);
        if (sealedTile(x, y)) continue;
        add(entity.object_id, x, y);
        if (entity.burning) add('burning', x, y);
        if (window.MonsterAttacks.isRaging(entity)) add('rage', x, y);
    }
    for (const fire of gameState.fires || []) add('fire_tile', fire.x, fire.y);
    for (const [x, y] of window.MonsterAttacks.marks(gameState)) add('sweep_mark', x, y);
    for (const { x, y } of window.ChargeMarks.marks(gameState)) shine(window.ChargeMarks.LIGHT, x, y);
    for (const d of window.Decor.all()) {
        // A monument's light rises from the fungus round its foot, in the middle of its front; a
        // tree's from its crown, `light_rise` squares above that
        if (d.kind === 'monument') {
            const rise = objectLights.get(d.objectId)?.rise || 0;
            add(d.objectId, d.x + (d.width - 1) / 2, d.y + d.depth - 1 - rise, true);
        } else {
            add(d.objectId, d.x, d.y, true);
        }
    }
    const lighting = gameConfig && gameConfig.lighting;
    webglLighting.render(hexToRgb(currentLocation().base_light || '#ffffff'), lighting ? lighting.light_steps : 8,
        lighting ? lighting.edge_dark : 0, lights);
}

// An object's name from the config ("Vending machine"), or its id before the config arrives
function objectName(objectId) {
    const obj = gameConfig && (gameConfig.game_objects || []).find(o => o.id === objectId);
    return obj ? obj.name : objectId;
}

// '#RRGGBB' as [r, g, b], each from 0 to 1
function hexToRgb(hex) {
    return [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
}

// The UI canvas, above the lighting so the dark never hides it: a feature's menu, then damage
// numbers and gold pickups
function drawUi() {
    const uiCtx = sharpContext(document.getElementById('uiOverlay'));
    window.FeatureMenu.draw(uiCtx, gameState, myPlayerId, toScreen, TILE_SIZE, (objectId, greyed) => {
        const src = spriteSource(getSpriteInfo(objectId));
        if (!src || !greyed) return src;
        return shadedSprite(src, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE, { grey: true, brightness: GREYED_BRIGHTNESS });
    }, objectId => itemInfo.get(objectId) || { name: objectName(objectId) });
    window.SleepMarks.draw(uiCtx, gameState, toScreen, inView, TILE_SIZE, headRise);
    const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    const mySquare = me && characterSquare(me);
    window.Skills.draw(uiCtx, gameState, toScreen, inView, TILE_SIZE, mySquare, headRise);
    window.MoveHint.draw(uiCtx, mySquare && toScreen(mySquare.x, mySquare.y), openWays(), TILE_SIZE);
    window.HitEffects.drawText(uiCtx, toScreen, TILE_SIZE, headRise);
}

// Lay the page out for the window (the phone layout or the desktop's three columns, see
// phone_layout.js) and zoom the view to fit it. The canvases pick the new size up on the next
// frame, through sharpContext.
function fitView() {
    viewZoom = window.PhoneLayout.apply() ? phoneZoom() : desktopZoom();
    document.getElementById('viewWrap').style.zoom = viewZoom;
    document.documentElement.style.setProperty('--view', `${(VIEW_PX + 4) * viewZoom}px`);
    if (!gameState) return;
    // The portraits are cropped for their size, which the layout may have changed
    updateHealthBar();
    window.Party.update(gameState, myPlayerId);
    render();
}

// The biggest whole number that fits the window beside the two columns and between the title
// and the skill bar (at least 1)
function desktopZoom() {
    const el = id => document.getElementById(id);
    const page = getComputedStyle(document.body);
    const gap = parseFloat(getComputedStyle(el('gameArea')).columnGap) || 0;
    const across = window.innerWidth - el('me').offsetWidth - el('right').offsetWidth - 2 * gap
        - parseFloat(page.paddingLeft) - parseFloat(page.paddingRight);
    const down = window.innerHeight - el('gameArea').offsetTop - el('underView').offsetHeight
        - parseFloat(getComputedStyle(el('underView')).marginTop) - parseFloat(page.paddingBottom);
    // Measured from the window, not the page, so a scrollbar that comes and goes can't stack
    // the columns and keep them stacked
    el('gameArea').classList.toggle('stacked', across < VIEW_PX + 4);
    return Math.max(1, Math.floor(Math.min(across, down) / (VIEW_PX + 4)));
}

// How much room the right-hand column needs beside the view on a phone on its side
const SIDEWAYS_COLUMN_PX = 250;

// A sprite's art pixel is 2 game pixels (16-pixel art on 32-pixel squares)
const ART_PIXEL = 2;

// On a phone the view gets what the column leaves it: upright, the width, and the height less
// you on top and the strip, log and thumb bar under it; on its side, the height, beside the
// right-hand column. A phone's screen is too small for whole-number zooms, so it's the biggest
// zoom that still puts each art pixel on a whole number of the screen's own pixels (1 on most
// phones, a little more on the big ones), or on a tiny screen whatever fits.
function phoneZoom() {
    const el = id => document.getElementById(id);
    const area = el('gameArea');
    area.classList.remove('stacked');
    const style = getComputedStyle(area);
    let across = area.clientWidth;
    let down = area.clientHeight;
    if (document.body.classList.contains('sideways')) {
        across -= SIDEWAYS_COLUMN_PX + (parseFloat(style.columnGap) || 0);
    } else {
        const under = el('underView');
        down -= el('me').offsetHeight + (parseFloat(style.rowGap) || 0)
            + naturalHeight(under) + parseFloat(getComputedStyle(under).marginTop);
    }
    const space = Math.min(across, down);
    const steps = ART_PIXEL * (window.devicePixelRatio || 1);  // zoom steps of one screen pixel per art pixel
    const sharp = Math.floor(space * steps / (VIEW_PX + 4)) / steps;
    return sharp >= 1 ? sharp : Math.max(0.5, space / (VIEW_PX + 4));
}

// The height a column of boxes needs, before it's stretched to fill the space it's given. A
// box that grows into what's left (the log) counts at its smallest.
function naturalHeight(box) {
    const gap = parseFloat(getComputedStyle(box).rowGap) || 0;
    const shown = [...box.children].filter(child => child.offsetHeight > 0);
    const height = child => getComputedStyle(child).flexGrow > 0
        ? parseFloat(getComputedStyle(child).minHeight) || 0
        : child.offsetHeight;
    return shown.reduce((sum, child) => sum + height(child), 0) + gap * Math.max(0, shown.length - 1);
}

// Show a sprite as the picture of a page element (a portrait, an item slot): `zoom` page
// pixels to each pixel of the sheet, shifted by `dx`, `dy`. Pixel art stays sharp
// (`image-rendering: pixelated` on the element).
function showSprite(el, info, zoom, dx = 0, dy = 0) {
    loadSpriteSheet(info.sprite_sheet).then(sheet => {
        el.style.backgroundImage = `url(${sheet.src})`;
        el.style.backgroundSize = `${sheet.naturalWidth * zoom}px ${sheet.naturalHeight * zoom}px`;
        el.style.backgroundPosition = `${dx - info.sprite_x * SPRITE_SHEET_TILE_SIZE * zoom}px ${dy - info.sprite_y * SPRITE_SHEET_TILE_SIZE * zoom}px`;
    }).catch(() => {});
}

// A dwarf's portrait: their own sprite, cloak colour and all, twice its size and cropped to
// the helmet and beard. Drawn that big, the game's 16-pixel sprite looks coarse next to the
// items, so it comes from the finer drawing on the character's menu sheet when it has one.
function showPortrait(el, entity) {
    // The phone layout draws the portrait smaller, so its size is part of what it shows
    const inside = el.clientWidth;
    const key = `${entity.object_id}#${entity.variant || 0}#${inside}`;
    if (el.dataset.key === key) return;
    el.dataset.key = key;
    const info = getVariantSpriteInfo(entity.object_id, entity.variant);
    const obj = gameConfig && (gameConfig.game_objects || []).find(o => o.id === entity.object_id);
    const sheet = (obj && obj.menu_sprite_sheet) || info.sprite_sheet;
    showSprite(el, { ...info, sprite_sheet: sheet }, 2, (inside - 64) / 2, -6);
}

// You, in the left column: portrait, health, level, gold, stats and items. Dead dwarves aren't
// sent, so after a fall the panel keeps what it last showed, with the health at nothing.
function updateHealthBar() {
    if (!gameState || !gameState.entities) return;
    const el = id => document.getElementById(id);
    const me = myPlayerInfo();
    if (me) el('myName').textContent = me.name;
    const player = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    el('myPortrait').classList.toggle('turn', !!player && inFight() && isMyTurn());
    el('myPortrait').classList.toggle('fallen', !player && !!me);
    el('myTurn').textContent = player && inFight() ? (isMyTurn() ? 'YOUR MOVE' : 'waiting') : '';
    el('myTurn').classList.toggle('waiting', !isMyTurn());

    if (!player) {
        el('healthText').textContent = me ? 'Fallen' : '- / -';
        el('healthFill').style.width = '0%';
        document.body.classList.remove('low-health');
        return;
    }
    showPortrait(el('myPortrait'), player);

    const health = player.current_health / player.max_health;
    el('healthText').textContent = `${player.current_health} / ${player.max_health}`;
    el('healthFill').style.width = `${health * 100}%`;
    el('healthFill').classList.toggle('critical', health <= 0.25);
    // On a phone your eyes are on the view, so the view glows red too (index.html)
    document.body.classList.toggle('low-health', health <= 0.25);

    if (player.level) {
        const need = player.xp_next || 1;
        const have = player.xp || 0;
        el('levelValue').textContent = player.level.toString();
        el('xpFill').style.width = `${Math.min(100, (have / need) * 100)}%`;
        el('xpText').textContent = `${have} / ${need} XP to level ${player.level + 1}`;
    }
    el('goldValue').textContent = (player.gold || 0).toString();
    el('attackValue').textContent = player.attack.toString();
    el('defenseValue').textContent = (player.defense || 0).toString();
    // Speed is actions per round, sent in hundredths (100 = 1.0)
    el('speedValue').textContent = ((player.speed ?? 100) / 100).toFixed(1);
    el('critChanceValue').textContent = `${player.crit_chance_percent || 0}%`;
    el('critDamageValue').textContent = `${player.crit_damage_percent || 100}%`;

    updateItemBar(player);
}

// The items you carry, as icons with a count, under your stats, then the ones that broke (a
// canary that saved you), greyed out. Hovering one says what it does; on a phone, tapping one
// opens the sheet at it, where every item is listed with what it does. Rebuilt only when what
// you carry changes. Dead players aren't sent, so a fallen dwarf's bar stays as it was.
function updateItemBar(player) {
    const bar = document.getElementById('itemBar');
    const list = document.getElementById('itemList');
    if (!bar) return;
    const items = Object.entries(player.items || {});
    const broken = Object.entries(player.broken_items || {});
    const key = JSON.stringify([items, broken]);
    if (bar.dataset.key === key) return;
    bar.dataset.key = key;
    bar.innerHTML = '';
    list.innerHTML = '';
    const about = document.getElementById('itemAbout');
    if (about) about.textContent = items.length || broken.length ? 'Hover an item to see what it does.' : '';
    if (items.length === 0 && broken.length === 0) {
        bar.innerHTML = list.innerHTML = '<div class="item-empty">None yet. Chests, machines and anvils have them.</div>';
        return;
    }
    const all = [...items.map(([id, count]) => [id, count, false]), ...broken.map(([id, count]) => [id, count, true])];
    for (const [id, count, spent] of all) {
        bar.appendChild(itemSlot(id, count, spent, about));
        list.appendChild(itemRow(id, count, spent));
    }
}

const MENU_ICON_ZOOM = 1.5;

// An item's name, with the count when there's more than one, and what it does
function itemText(id, count, broken) {
    const info = itemInfo.get(id) || { name: id, description: '', brokenDescription: '', rarity: 'common' };
    const name = broken ? `Broken ${info.name.toLowerCase()}` : info.name;
    return {
        rarity: info.rarity,
        title: count > 1 ? `${name} x${count}` : name,
        text: broken ? info.brokenDescription : info.description,
    };
}

// One item in the phone sheet's list: its icon, then its name and what it does
function itemRow(id, count, broken) {
    const { rarity, title, text } = itemText(id, count, broken);
    const row = document.createElement('div');
    row.className = 'item-row';
    row.dataset.item = id;
    const words = document.createElement('div');
    const label = document.createElement('b');
    label.className = rarity;
    label.textContent = title;
    words.append(label, text);
    row.append(itemSlot(id, count, broken, null), words);
    return row;
}

// One icon in the item bar: `count` copies of item `id`, greyed out if they broke
function itemSlot(id, count, broken, about) {
    const { rarity, title, text } = itemText(id, count, broken);
    const sprite = getSpriteInfo(id);
    const slot = document.createElement('div');
    slot.className = `item-slot ${rarity}${broken ? ' spent' : ''}`;
    // The menu shows an item bigger than the game does, half as big again, in the middle of its slot
    showSprite(slot, sprite, MENU_ICON_ZOOM, 2, 2);
    if (count > 1) {
        const badge = document.createElement('span');
        badge.className = 'item-count';
        badge.textContent = `x${count}`;
        slot.appendChild(badge);
    }
    slot.setAttribute('aria-label', `${title}. ${text}`);
    slot.addEventListener('click', () => window.PhoneLayout.showItem(id));
    slot.addEventListener('mouseenter', () => {
        if (!about) return;
        about.innerHTML = '';
        const label = document.createElement('b');
        label.className = rarity;
        label.textContent = title;
        about.append(label, text);
    });
    return slot;
}

// Play what happened since the last update: first any blows the players struck, then the
// monster phase step by step, each monster's blows landing in time with its moves.
// Returns true if there is anything to animate.
function playRound(messages, allSteps, entities) {
    // The "!" of a monster starting a fight waits for the monster's steps (showSpotted)
    const spotted = messages.filter(startsFight);
    // So does what a monster says as it warns of its next move, or jams after it (showMoveWords)
    const moveWords = messages.filter(m => m.effect in MOVE_WORDS);
    messages = messages.filter(m => !startsFight(m) && !(m.effect in MOVE_WORDS));
    // A skill's moves (a toss's flight, a slam's dash and slide) play first, and its blows land
    // as the dwarf gets there
    const lead = allSteps.filter(s => window.MonsterSteps.isSkillMove(s));
    const steps = allSteps.filter(s => !window.MonsterSteps.isSkillMove(s));
    if (lead.length > 0) {
        const { hitAt } = window.MonsterSteps.lead(lead);
        window.HitEffects.holdUntil(hitAt);
    }

    // Pair each monster attack step (a slinger's throw too) with its blow message, in order
    const unpaired = messages.slice();
    const paired = new Map();  // message -> attack step
    const attackSteps = steps.filter(s => ['attack', 'shoot', 'sweep', 'cut'].includes(s.kind));
    for (const step of attackSteps) {
        if (step.kind === 'sweep' || step.kind === 'cut') {
            // One swing or charge, a blow for everyone it caught
            for (let i = unpaired.length - 1; i >= 0; i--) {
                const m = unpaired[i];
                if (m.attacker_id === step.entity_id && step.squares.some(([x, y]) => m.target_pos && x === m.target_pos[0] && y === m.target_pos[1])) {
                    paired.set(unpaired.splice(i, 1)[0], step);
                }
            }
            continue;
        }
        const i = unpaired.findIndex(m => m.attacker_id === step.entity_id &&
            m.target_pos && m.target_pos[0] === step.to[0] && m.target_pos[1] === step.to[1]);
        if (i >= 0) paired.set(unpaired.splice(i, 1)[0], step);
    }

    // What items did (burns, blasts, quills...) plays right after the blow behind it. Those
    // before the monsters' first blow (your swing's, the round's burns) play before they move.
    const firstMonsterBlow = messages.findIndex(m => paired.has(m));
    const early = firstMonsterBlow < 0 ? messages : messages.slice(0, firstMonsterBlow);
    const late = firstMonsterBlow < 0 ? [] : messages.slice(firstMonsterBlow);

    // Players' blows (your swing) play first; the monsters answer after them
    let playing = window.HitEffects.add(unpaired, entities);
    if (window.HitEffects.addLoot(messages)) playing = true;
    if (window.HitEffects.addEffects(early)) playing = true;
    // A level up celebrates once the blow that earned it has landed
    const levelUpAt = window.HitEffects.queueEnd();
    if (window.HitEffects.addLevelUps(messages, levelUpAt)) playing = true;
    playMessageSounds(messages, levelUpAt);
    if (steps.length === 0) return showSpotted(spotted) || playing || lead.length > 0;
    // While nobody is fighting, the monsters get a round with each step someone takes, so
    // their hops have to fit between two steps or the next round cuts them off mid-air
    const exploring = !(gameState.players || []).some(p => p.is_alive && p.in_fight);
    const scheduled = window.MonsterSteps.play(steps, window.HitEffects.queueEnd(),
        exploring ? EXPLORING_HOPS_MS : null, lead.length > 0);
    const shotColors = new Map(entities.map(e => [e.id, monsterShots.get(e.object_id)]));
    const timing = new Map(scheduled.map(a => [a.step, { ...a, color: shotColors.get(a.step.entity_id) }]));
    // When each blow plays. One that's part of a sweep or a charge lands with it.
    const timingOf = m => {
        const a = timing.get(paired.get(m));
        if (!a) return null;
        if (a.step.kind === 'sweep') return { ...a, landsWith: window.HitEffects.landsAt(a.start) };
        return a.reaches ? { ...a, landsWith: a.reaches(m.target_pos) } : a;
    };
    for (const { step, start, from } of scheduled.filter(a => a.step.kind === 'sweep')) {
        window.HitEffects.addSweep(step.entity_id, from, step.squares, start);
        window.Sound.play('sweep', window.HitEffects.landsAt(start));
    }
    for (const { start } of scheduled.filter(a => a.step.kind === 'cut')) window.Sound.play('cut', start);
    showMoveWords(moveWords);
    for (const s of steps.filter(s => s.kind === 'grow')) window.Sound.play('grow', stepStart(s.entity_id, 'grow'));
    window.HitEffects.add([...paired.keys()], entities, timingOf);
    window.HitEffects.addEffects(late);
    showSpotted(spotted);
    return true;
}

// Whether a message is a monster's "!" as a fight starts: it spotted a dwarf, or woke up. The
// two look and play the same, so waking a sleeper starts a fight like walking up to an orc.
function startsFight(m) {
    return m.effect === 'aggro' || m.effect === 'wake';
}

// What a monster says around its big move, by its message's effect: the sound with it, and the
// step it comes with, as that starts or `after` it
const MOVE_WORDS = {
    sweep_warning: { sound: 'creak', step: 'warn' },
    howl: { sound: 'howl', step: 'warn' },
    shears_open: { sound: 'shears', step: 'warn' },
    charge_warning: { sound: 'charge', step: 'warn' },
    jam: { sound: 'jam', step: 'cut', after: true },
};

// When the step of this kind laid out for a monster starts to play, or is over
function stepStart(entityId, kind, after = false) {
    const step = window.MonsterSteps.laid(entityId).find(s => s.kind === kind);
    if (!step) return performance.now();
    return after ? step.end : step.start;
}

// A monster's word and sound for the move it's about to make, as it gets ready for it, or for
// how that left it
function showMoveWords(words) {
    for (const m of words) {
        const { sound, step, after } = MOVE_WORDS[m.effect];
        const start = stepStart(m.target_id, step, after);
        window.HitEffects.addEffects([m], start);
        window.Sound.play(sound, start);
    }
}

// Each monster's "!" for starting a fight, once its steps this round are over, so it pops over
// the monster and not over the square it's heading for. Returns true if any.
function showSpotted(spotted) {
    for (const m of spotted) {
        window.HitEffects.addEffects([m], window.MonsterSteps.arrivesAt(m.target_id) || 0);
    }
    return spotted.length > 0;
}

// --- Sounds (see sound.js) ---

function isPlayerId(id) {
    return !!(gameState && gameState.players && gameState.players.some(p => p.id === id));
}

// The sound of one blow, played as it lands (HitEffects calls this as it queues the blow)
function blowSound(m) {
    if (window.HitEffects.breaksWall(m)) return m.effect;
    const onDwarf = isPlayerId(m.target_id);
    if (m.target_died) return onDwarf ? 'death' : 'kill';
    if (m.is_crit) return 'crit';
    return onDwarf ? 'hurt' : 'hit';
}

// Gold picked up, potions drunk and level ups in this update's messages
function playMessageSounds(messages, levelUpAt) {
    for (const m of messages) {
        if (m.message_type === 'Loot') window.Sound.play('coin');
        // A potion's healing message is a combat message with no attacker, no crit and no item
        // effect (the potion "did" it). Of the item effects, a tooth's heal and a canary's save
        // sound like it too; burns, blasts and the rest are not heals.
        const potion = m.message_type === 'Combat' && !m.attacker_id && m.is_crit == null && !m.effect;
        if (potion || m.effect === 'heal' || m.effect === 'canary') window.Sound.play('heal');
        if (m.effect === 'drum') window.Sound.play('wardrum');
        if (m.message_type === 'LevelUp') window.Sound.play('levelup', levelUpAt);
    }
}

// What changed between two updates that the messages don't tell: a chest opened, gold spent,
// a new depth, victory
function playStateSounds(prev, next) {
    if (!prev || !prev.map) return;
    if (next.map_version !== prev.map_version) {
        // Down the stairs (a party wipe also makes a new map, back at depth 1: that's silent)
        if (next.level > prev.level) window.Sound.play('descend');
        return;
    }
    if (next.victory && !prev.victory) window.Sound.play('victory', window.HitEffects.queueEnd());
    const wasOpen = new Set((prev.chests || []).filter(c => c.is_open).map(c => c.id));
    if ((next.chests || []).some(c => c.is_open && !wasOpen.has(c.id))) window.Sound.play('chest');
    const me = s => (s.entities || []).find(e => e.id === myPlayerId);
    const was = me(prev);
    const now = me(next);
    if (!was || !now) return;
    // Gold only goes down by buying or gambling
    if (now.gold < was.gold) window.Sound.play('buy');
}

// Our dwarf shown a square further on (OwnSteps): a footstep, left foot then right
let leftFoot = false;
function footstep() {
    leftFoot = !leftFoot;
    window.Sound.play(leftFoot ? 'step' : 'step2');
}

// Our own entry in the player list, or null
function myPlayerInfo() {
    if (!gameState || !gameState.players || !myPlayerId) return null;
    return gameState.players.find(p => p.id === myPlayerId) || null;
}

// Whether we're in a fight (a monster close by): we take turns instead of walking freely
function inFight() {
    const me = myPlayerInfo();
    return !!me && me.is_alive && me.in_fight;
}

// Where we stand: { kind, waitingFor }. `kind` is 'exploring', 'mine' (a fight, and our move),
// 'waiting' (a fight, and someone else's move: the dwarves in `waitingFor`, or the monsters if
// it's empty) or 'none' (fallen, the run won, or no game yet).
function turnState() {
    const me = myPlayerInfo();
    if (!gameState || gameState.victory || !me || !me.is_alive) return { kind: 'none', waitingFor: [] };
    if (!me.in_fight) return { kind: 'exploring', waitingFor: [] };
    if (isMyTurn()) return { kind: 'mine', waitingFor: [] };
    const waitingFor = gameState.players
        .filter(p => p.id !== myPlayerId && p.is_alive && !p.away && !p.skipped && p.in_fight && !p.has_acted_this_turn)
        .map(p => p.name);
    return { kind: 'waiting', waitingFor };
}

// The line under the game: which level, and whether we're exploring or fighting and, in a
// fight, whose move it is. The page takes the turn's kind too, for its colours (index.html).
function updateStatus() {
    if (!statusDiv || !gameState) return;
    const level = `Depth ${gameState.level}/${gameState.final_level}`;
    const turn = turnState();
    const texts = {
        none: gameState.victory ? `${level} · Victory!` : level,
        exploring: `${level} · Exploring`,
        mine: `${level} · Fight! Your move`,
        waiting: turn.waitingFor.length
            ? `${level} · Fight - waiting for ${turn.waitingFor.join(', ')}`
            : `${level} · Fight - monsters' move`,
    };
    statusDiv.textContent = texts[turn.kind];
    statusDiv.classList.toggle('fighting', turn.kind === 'mine' || turn.kind === 'waiting');
    document.body.dataset.turn = turn.kind;
}

// Handle game state updates
// Whether we can move now: alive, in the players' phase and, in a fight, not yet acted this
// round (out of a fight we walk freely). Worked out here because one update goes to every
// player in the room.
function isMyTurn() {
    const me = myPlayerInfo();
    return !!me && me.is_alive && gameState.turn_phase === 'player' && !(me.in_fight && me.has_acted_this_turn);
}

// Walking into a fight stops a held key, so we don't keep walking into it by accident
function noticeFightStart() {
    const fightingNow = inFight();
    if (fightingNow && !wasInFight) {
        stopMovementInterval();
        keysPressed.clear();
        clearTimeout(queuedSend);
        queuedSend = null;
        queuedAction = null;
    }
    wasInFight = fightingNow;
}

// The sprite sheets this update needs. The map only changes with map_version and map_edits,
// so its sheets are only looked up once per change (once the config is in: before that every
// tile looks like it's on the default sheet).
const WALL_PIECES = ['wall_face', 'wall_rim_north', 'wall_rim_west', 'wall_rim_east', 'wall_shadow', 'crack_face', 'crack_top',
    'edge_north', 'edge_south', 'edge_west', 'edge_east', 'face_edge_west', 'face_edge_east'];
let mapSheets = { version: null, names: new Set() };
function spriteSheetsFor(state) {
    const version = `${state.map_version}.${state.map_edits}`;
    if (mapSheets.version !== version) {
        const names = new Set();
        for (const row of state.map) {
            for (const tile of row) names.add(getSpriteInfo(tile.tile_id).sprite_sheet);
        }
        mapSheets = { version: gameConfig ? version : null, names };
    }
    const names = new Set(mapSheets.names);
    names.add(getSpriteInfo(stairsObject()).sprite_sheet);
    const place = currentLocation();
    for (const piece of WALL_PIECES) {
        if (place[piece]) names.add(getSpriteInfo(place[piece]).sprite_sheet);
    }
    if (place.leaf) names.add(getSpriteInfo(place.leaf).sprite_sheet);
    // Flames for burning tiles and monsters
    names.add(getSpriteInfo('fire_tile').sprite_sheet);
    names.add(getSpriteInfo('burning').sprite_sheet);
    // A trunk's marks and brambles, which turn up mid-fight
    if (state.entities.some(e => spriteFrames.get(e.object_id) > 1 && e.controller !== 'Player')) names.add(getSpriteInfo('sweep_mark').sprite_sheet);
    for (const e of state.entities) names.add(getVariantSpriteInfo(e.object_id, e.variant).sprite_sheet);
    for (const c of state.consumables) names.add(getSpriteInfo(c.object_id).sprite_sheet);
    for (const c of state.chests) names.add(getSpriteInfo(c.object_id, c.is_open).sprite_sheet);
    for (const feature of state.features || []) {
        names.add(getSpriteInfo(feature.object_id).sprite_sheet);
        for (const item of feature.items) names.add(getSpriteInfo(item.object_id).sprite_sheet);
    }
    return names;
}

async function handleGameStateUpdate(newGameState) {
    // A new map (next level or a restart): where we fell on the old one means nothing here
    if (gameState && newGameState.map_version !== gameState.map_version) {
        lastOwnPosition = null;
        window.MonsterSteps.clear();
        window.OwnSteps.clear();
    }
    const previousState = gameState;
    gameState = newGameState;
    noticeFightStart();
    noticeMovesArrived(previousState);
    window.MonsterAttacks.update(previousState, gameState);

    updateHealthBar();
    window.Party.update(gameState, myPlayerId);
    window.IdlePartner.update(gameState, myPlayerId);
    window.PhoneLayout.update(gameState, myPlayerId);
    updateStatus();
    if (!isMyTurn()) {
        stopMovementInterval();
        keysPressed.clear();
    }

    // Combat, level events and the like go to the log, and the blows and steps play out
    if (gameState.messages.length > 0) window.GameConsole.processMessages(gameState.messages);
    window.OwnSteps.update(gameState, myPlayerId);
    window.MoveHint.update(gameState, myPlayerId);
    window.Skills.update(gameState, myPlayerId);
    if (playRound(gameState.messages, gameState.monster_steps || [], gameState.entities) || window.OwnSteps.active()) {
        startAnimationLoop();
    }
    noticeWallPunched(previousState);
    playStateSounds(previousState, gameState);

    // "You died" screen: shown while we're dead, gone when we're back
    window.DeathScreen.update(gameState, myPlayerId);
    // A feature's menu closes once it's spent or we've left it
    window.FeatureMenu.update(gameState, myPlayerId);
    // The stairs prompt, the card between levels, the boss's health and the victory screen
    window.LevelFlow.update(gameState, myPlayerId);

    // Draw once every sheet this update shows has loaded (a missing one draws as squares)
    await Promise.all([...spriteSheetsFor(gameState)].map(name =>
        loadSpriteSheet(name).catch(e => console.error(`Could not load sprite sheet "${name}":`, e))));
    render();
    // A beat the held key missed while STEPS_AHEAD were out
    if (stepOwed && stepsInFlight.length < STEPS_AHEAD) {
        stepOwed = false;
        sendMovementCommand();
    }
}

// Each update that shows us a square further on is one of our exploring steps arriving
function noticeMovesArrived(previousState) {
    const find = state => state && (state.entities || []).find(e => e.id === myPlayerId && e.current_health > 0);
    const was = find(previousState), now = find(gameState);
    if (inFight() || !now) {
        stepsInFlight = [];
        stepOwed = false;
        return;
    }
    if (was && (was.x !== now.x || was.y !== now.y)) stepsInFlight.shift();
}

// Send a command to the server, if we're connected: { action: 'move_up' }, { action: 'use_feature', feature: 2, slot: 1 }
function sendCommand(command) {
    if (ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(command));
}

// Leave this game for the start screen. The server frees the seat when it reads the command
// and then closes the connection; the page starts over once it has (or after a second, if
// the connection was already gone).
function leaveGame() {
    reconnectEnabled = false;
    let gone = false;
    const toStart = () => { if (!gone) { gone = true; window.Session.leave(); } };
    if (ws && ws.readyState === WebSocket.OPEN) {
        ws.addEventListener('close', toStart);
        sendCommand({ action: 'leave' });
    }
    setTimeout(toStart, 1000);
}

// Initialize WebSocket connection to this page's game (room)
let reconnectEnabled = true;  // false once the server said we can't (or shouldn't) be in this game
let serverId = null;  // which run of the server this page first connected to

function connect() {
    if (!statusDiv) {
        statusDiv = document.getElementById('status');
    }
    const s = window.Session.session;
    reconnectEnabled = true;
    if (!gameState) window.LevelFlow.showLoading();

    const params = new URLSearchParams({ room: s.room, token: s.token });
    // Only the player creating the game says how many seats it has
    if (s.players) params.set('players', String(s.players));
    const visitor = window.Recording.isOn() && window.Recording.visitor();
    if (!window.Recording.isOn()) params.set('record', '0');
    else if (visitor) params.set('visitor', visitor);
    // Next to the page, like its scripts: at the root or in the game's folder on a shared domain
    const wsUrl = new URL(`ws?${params}`, document.baseURI);
    wsUrl.protocol = wsUrl.protocol === 'https:' ? 'wss:' : 'ws:';
    // The server's welcome message tells us which player we are
    myPlayerId = null;
    const socket = new WebSocket(wsUrl);
    ws = socket;

    socket.onopen = () => {
        if (statusDiv) {
            statusDiv.textContent = 'Connected - Waiting for game state...';
        }
    };

    socket.onmessage = async (event) => {
        try {
            const newGameState = JSON.parse(event.data);

            // Messages about the session rather than the game
            if (newGameState.type === 'welcome') {
                // A different server id means the server restarted, probably with new code:
                // reload so this page runs it (the old game is gone anyway)
                if (serverId && newGameState.server && newGameState.server !== serverId) {
                    location.reload();
                    return;
                }
                serverId = newGameState.server;
                myPlayerId = newGameState.player_id;
                s.players = null;  // the game exists now; reconnects just join it
                window.Session.onWelcome(newGameState);
                return;
            }
            if (newGameState.type === 'error') {
                reconnectEnabled = false;
                gameState = null;
                window.Session.onError(newGameState, connect);
                return;
            }
            if (newGameState.type === 'replaced') {
                reconnectEnabled = false;
                window.Session.onReplaced(newGameState, connect);
                return;
            }

            // The server sends the map only when it changes (on joining, a new level, a wall
            // punched through). Every other update reuses the map we already have.
            if (!newGameState.map) {
                if (gameState && gameState.map && gameState.map_version === newGameState.map_version
                    && gameState.map_edits === newGameState.map_edits) {
                    newGameState.map = gameState.map;
                } else {
                    // We missed the new map somehow: ask for the full state and keep drawing the old one
                    sendCommand({ action: 'resync' });
                    if (!gameState || !gameState.map) return;
                    newGameState.map = gameState.map;
                    newGameState.map_version = gameState.map_version;
                    newGameState.map_edits = gameState.map_edits;
                }
            }
            await handleGameStateUpdate(newGameState);
        } catch (error) {
            console.error('[CLIENT] Error handling server message:', error);
            if (statusDiv) {
                statusDiv.textContent = 'Error: ' + error.message;
            }
        }
    };

    socket.onclose = () => {
        if (ws !== socket) return;  // an older connection we already replaced
        if (!reconnectEnabled) {
            if (statusDiv) statusDiv.textContent = 'Not connected.';
            return;
        }
        if (statusDiv) {
            statusDiv.textContent = 'Disconnected. Reconnecting...';
        }
        setTimeout(() => { if (ws === socket && reconnectEnabled) connect(); }, 1000);
    };

    socket.onerror = (error) => {
        console.error('[CLIENT] WebSocket error:', error);
    };
}

// A phone that was locked or switched to another app often comes back with its connection
// gone and the close not yet heard of: reconnect at once rather than wait for it
function reconnectIfDropped() {
    if (document.visibilityState !== 'visible' || !reconnectEnabled || !ws) return;
    if (ws.readyState === WebSocket.CLOSING || ws.readyState === WebSocket.CLOSED) connect();
}

// Where our dwarf's middle is in the view, in game pixels (touch steers from there), or null
function ownCentre() {
    if (!gameState || !lastViewport) return null;
    const me = gameState.entities.find(e => e.id === myPlayerId && e.current_health > 0);
    if (!me) return null;
    const square = characterSquare(me);
    const at = toScreen(square.x, square.y);
    return { x: at.x + TILE_SIZE / 2, y: at.y + TILE_SIZE / 2 };
}

// Handle keyboard input with continuous movement
// The square each move goes to, from where you stand
const STEPS = { move_up: [0, -1], move_down: [0, 1], move_left: [-1, 0], move_right: [1, 0] };

const keyMap = {
    'ArrowUp': 'move_up',
    'ArrowDown': 'move_down',
    'ArrowLeft': 'move_left',
    'ArrowRight': 'move_right',
    'w': 'move_up',
    's': 'move_down',
    'a': 'move_left',
    'd': 'move_right',
    ' ': 'wait',
};

// The key a player pressed, as the game names it: a letter in lower case, or the key's name
// (ArrowUp, Enter, ' '). A letter key typing something other than a-z, as on a Russian or Greek
// layout, counts as the Latin letter on that key, so WASD and Q still play without switching
// layouts. A layout that types Latin letters keeps them, so AZERTY's W is still W.
function gameKey(e) {
    const key = e.key || '';
    if (/^[a-z]$/i.test(key)) return key.toLowerCase();
    const letter = /^Key([A-Z])$/.exec(e.code || '');
    if (letter) return letter[1].toLowerCase();
    return key.length === 1 ? key.toLowerCase() : key;
}

let keysPressed = new Set();
let movementInterval = null;
const MOVEMENT_DELAY = 150; // milliseconds between movements when holding a key
// How long the monsters' round may take while exploring: a little under the step gap
const EXPLORING_HOPS_MS = MOVEMENT_DELAY - 15;

// A move pressed while monsters are still stepping, sent as soon as they finish
let queuedAction = null;
let queuedSend = null;

// Whether we were in a fight as of the last update, to notice walking into one
let wasInFight = false;

// Exploring steps sent and not yet seen in an update, oldest first: which way and when each
// went out. A held
// key keeps sending one every MOVEMENT_DELAY without waiting for the last to come back, so a
// slow answer doesn't make the dwarf skip a beat (the server drops one that lands in a fight).
// At most STEPS_AHEAD are out at once, so a stalled connection doesn't bank a run of steps
// that all play out when it recovers. A step that doesn't move us (opening a chest) is given
// up on after STEP_ACK_TIMEOUT_MS.
let stepsInFlight = [];
const STEPS_AHEAD = 3;
const STEP_ACK_TIMEOUT_MS = 600;
// A held key's beat that found STEPS_AHEAD already out: it goes as soon as one comes back
let stepOwed = false;
// Our fight move on its way, { turn, at }: the key's auto-repeat mustn't send a second one
// before the update that says we've acted (which may come after a teammate's). One the server
// didn't take (a teammate stepped into the square) is given up on after STEP_ACK_TIMEOUT_MS.
let fightMoveSent = null;
function fightMoveOut() {
    return !!fightMoveSent && fightMoveSent.turn === gameState.current_turn &&
        performance.now() - fightMoveSent.at < STEP_ACK_TIMEOUT_MS;
}
function sendFightMove(action) {
    sendCommand({ action });
    fightMoveSent = { turn: gameState.current_turn, at: performance.now() };
}

// Where we will stand once our exploring steps in flight arrive. A held key can be up to
// STEPS_AHEAD squares past what the last update says, so walls, features and monsters are
// judged from there, or a turn at a corner would be judged from a square we've already left.
function ownSquareAhead() {
    if (!gameState || !myPlayerId) return null;
    const me = gameState.entities.find(e => e.id === myPlayerId);
    if (!me) return null;
    let x = me.x, y = me.y;
    const now = performance.now();
    for (const step of stepsInFlight) {
        if (now - step.at >= STEP_ACK_TIMEOUT_MS) continue;  // given up on: it didn't move us
        x += STEPS[step.action][0];
        y += STEPS[step.action][1];
    }
    return { x, y };
}

function isOnScreen(x, y) {
    return !lastViewport || inView(x, y);
}

// How close (in tiles, diagonals counting as one) a monster has to be for a dwarf to be in a
// fight. The server's AGGRO_RANGE (src/ai.rs).
const AGGRO_RANGE = 5;

// A sleeping monster that hasn't been hurt only joins a fight with a dwarf right next to it.
// The server's WAKE_RANGE (src/ai.rs).
const WAKE_RANGE = 1;

// Whether the move would take us within range of a living monster
function entersFight(action) {
    const me = ownSquareAhead();
    if (!me) return false;
    const [dx, dy] = STEPS[action] || [0, 0];
    const x = me.x + dx, y = me.y + dy;
    return gameState.entities.some(e => {
        const range = e.asleep && e.current_health >= e.max_health ? WAKE_RANGE : AGGRO_RANGE;
        return e.controller === 'AI' && e.current_health > 0 &&
            Math.max(Math.abs(e.x - x), Math.abs(e.y - y)) <= range;
    });
}

// True if the move would walk into a wall, the map edge or a teammate. Those don't use up
// the turn on the server, so there's no point sending them. A cracked wall is punched.
function isBlockedMove(action) {
    if (!gameState || !gameState.map) return false;
    const me = ownSquareAhead();
    if (!me) return false;
    const [dx, dy] = STEPS[action] || [0, 0];
    const x = me.x + dx, y = me.y + dy;
    if (y < 0 || y >= gameState.height || x < 0 || x >= gameState.width) return true;
    if (!gameState.map[y][x].walkable) return !isCracked(x, y);
    return gameState.entities.some(e => e.controller === 'Player' && e.id !== myPlayerId && e.x === x && e.y === y);
}

// Whether the move would punch through a cracked wall rather than step
function punchesWall(action) {
    const me = ownSquareAhead();
    const [dx, dy] = STEPS[action] || [0, 0];
    return !!me && isCracked(me.x + dx, me.y + dy);
}

// The ways, as [dx, dy], a touch or a key would walk us right now: none while it isn't our move
// or a card, a menu or a slam has the controls
function openWays() {
    if (!isMyTurn() || window.LevelFlow.busy() || window.FeatureMenu.isOpen() || window.Skills.isAiming()) return [];
    return Object.keys(STEPS)
        .filter(action => !isBlockedMove(action) && !punchesWall(action) && featureInTheWay(action) < 0)
        .map(action => STEPS[action]);
}

// The key hint under the game: how to move, or, while a feature's menu is open, how to
// choose, use it and leave. Kept outside the game view so it never covers anything. The thumb
// bar, the touch screen's version of it, is redrawn with it.
function updateControlsHint() {
    window.TouchControls.update(gameState, myPlayerId);
    const el = document.getElementById('controls');
    if (!el) return;
    const key = k => `<kbd>${k}</kbd>`;
    const menu = window.FeatureMenu.hint(gameState, myPlayerId);
    const aiming = window.Skills.isAiming();
    const skills = window.Skills.hint(gameState, myPlayerId).map(part => {
        const label = `${part.keys.map(key).join('')} ${part.label}`;
        const note = part.note ? ` <span class="need">${part.note}</span>` : '';
        return `<span class="group">${part.unavailable ? `<span class="unavailable">${label}</span>` : label}${note}</span>`;
    }).join('');
    let html;
    if (aiming) {
        html = skills;
    } else if (!menu) {
        html = `<span class="group">${key('W')}${key('A')}${key('S')}${key('D')} or arrows to move</span><span class="group">${key('Space')} Wait</span>${skills}`;
    } else {
        const note = menu.note ? ` <span class="need">${menu.note}</span>` : '';
        const use = menu.ok
            ? `<span class="group">${key('Space')} ${menu.verb}${note}</span>`
            : `<span class="group"><span class="unavailable">${key('Space')} ${menu.verb}</span> <span class="need">${menu.why}</span></span>`;
        const choose = menu.choose ? `<span class="group">${key('A')}${key('D')} Choose</span>` : '';
        html = `${choose}${use}<span class="group">${key('Esc')} Leave</span>`;
    }
    html += `<span class="group">${key('M')} ${window.Sound.isMuted() ? 'Sound on' : 'Mute'}</span>`;
    if (el.dataset.html === html) return;  // redrawn 8 times a second; only touch the page on a change
    el.dataset.html = html;
    el.innerHTML = html;
    el.classList.toggle('using-feature', !!menu || aiming);
}

// The index of the unspent room feature the move would bump into, or -1
function featureInTheWay(action) {
    const me = ownSquareAhead();
    if (!me) return -1;
    const [dx, dy] = STEPS[action] || [0, 0];
    return (gameState.features || []).findIndex(f => !f.spent && f.x === me.x + dx && f.y === me.y + dy);
}

function sendMovementCommand() {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    if (window.LevelFlow.busy()) return;  // the card between levels is up
    if (keysPressed.size === 0) return;
    
    if (!isMyTurn()) return;
    
    // Get the first pressed key (prioritize arrow keys over WASD if both are pressed)
    let action = null;
    const arrowKeys = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'];
    for (const key of arrowKeys) {
        if (keysPressed.has(key)) {
            action = keyMap[key];
            break;
        }
    }
    
    // If no arrow key, use WASD
    if (!action) {
        for (const key of keysPressed) {
            const mapped = keyMap[key];
            if (mapped) {
                action = mapped;
                break;
            }
        }
    }
    
    // Bumping into a room feature opens its menu instead of moving
    const feature = action ? featureInTheWay(action) : -1;
    if (feature >= 0) {
        window.FeatureMenu.open(feature);
        stopMovementInterval();
        keysPressed.clear();
        render();
        return;
    }
    
    if (action && isBlockedMove(action)) {
        keysPressed.clear();
        return;
    }
    
    // In a fight, let the monsters on screen finish their steps first, then send it straight
    // away, even if the key was let go meanwhile. Exploring, monsters wandering don't hold us up.
    const wait = inFight() ? window.MonsterSteps.busyFor(isOnScreen) : 0;
    if (action && wait > 0) {
        queuedAction = action;
        if (!queuedSend) {
            queuedSend = setTimeout(() => {
                queuedSend = null;
                const queued = queuedAction;
                queuedAction = null;
                if (!queued || !isMyTurn() || isBlockedMove(queued) || fightMoveOut()) return;
                sendFightMove(queued);
                stopMovementInterval();
                keysPressed.clear();
            }, wait);
        }
        return;
    }
    
    if (action) {
        const fighting = inFight();
        if (fighting) {
            if (fightMoveOut()) return;
            sendFightMove(action);
        } else if (STEPS[action]) {
            const now = performance.now();
            stepsInFlight = stepsInFlight.filter(step => now - step.at < STEP_ACK_TIMEOUT_MS);
            if (stepsInFlight.length >= STEPS_AHEAD) {
                stepOwed = true;
                return;
            }
            // A punch through a cracked wall leaves the dwarf where they stand: not a step to wait for
            const punch = punchesWall(action);
            sendCommand({ action, exploring: true });
            if (!punch) stepsInFlight.push({ action, at: now });
        } else {
            sendCommand({ action, exploring: true });
        }
        // In a fight, one move per key press: wait for the round. Exploring, a held key keeps
        // walking, one step every MOVEMENT_DELAY, until a step brings a monster within range:
        // stop there rather than wait for the server to say so.
        if (fighting || entersFight(action)) {
            stopMovementInterval();
            keysPressed.clear();
        }
    }
}

// Send a skill (a toss, or a slam with its direction). In a fight it's our move for the
// round: it waits for the monsters on screen to finish their steps, like a move does.
function useSkill(command) {
    if (window.LevelFlow.busy()) return;
    const send = () => {
        if (!isMyTurn() || fightMoveOut()) return;
        sendCommand(command);
        if (inFight()) fightMoveSent = { turn: gameState.current_turn, at: performance.now() };
    };
    const wait = inFight() ? window.MonsterSteps.busyFor(isOnScreen) : 0;
    if (wait > 0) setTimeout(send, wait);
    else send();
}

function startMovementInterval() {
    if (movementInterval) return; // Already running
    
    if (!isMyTurn()) return;
    
    // Send first command immediately
    sendMovementCommand();
    
    // Then send commands at regular intervals (only if still our turn)
    movementInterval = setInterval(() => {
        if (!isMyTurn()) {
            stopMovementInterval();
            keysPressed.clear();
            return;
        }
        sendMovementCommand();
    }, MOVEMENT_DELAY);
}

function stopMovementInterval() {
    stepOwed = false;
    if (movementInterval) {
        clearInterval(movementInterval);
        movementInterval = null;
    }
}

function setupInputHandlers() {
    const keysFromMenu = new Set();  // keys pressed while a feature's menu was open, until let go
    document.addEventListener('keydown', (e) => {
        // Typing in a text box (the room code) is not moving
        if (e.target && e.target.tagName === 'INPUT') return;
        const key = gameKey(e);
        // M turns the sound on and off, whatever else is open
        if (key === 'm' && !e.metaKey && !e.ctrlKey && !e.altKey) {
            if (!e.repeat) {
                window.Sound.toggleMuted();
                updateControlsHint();
            }
            e.preventDefault();
            return;
        }
        // The stairs prompt, the card between levels and the victory and death screens come first
        if (window.LevelFlow.handleKey(e) || window.DeathScreen.handleKey(e)) {
            e.preventDefault();
            stopMovementInterval();
            keysPressed.clear();
            return;
        }
        // A key pressed in a feature's menu (Space to use it, say) doesn't wait or walk once the menu
        // closes, even while it's still held
        if (keysFromMenu.has(key) && !window.FeatureMenu.isOpen()) return;
        // While a feature's menu is open, it has the controls and the game waits
        if (window.FeatureMenu.isOpen()) keysFromMenu.add(key);
        const useFeature = (feature, slot) => sendCommand({ action: 'use_feature', feature, slot });
        if (window.FeatureMenu.handleKey(e, gameState, myPlayerId, useFeature)) {
            e.preventDefault();
            render();
            return;
        }
        // Q tosses; E gets a slam ready and takes the next direction key
        if (window.Skills.handleKey(e, gameState, myPlayerId, isMyTurn(), useSkill)) {
            e.preventDefault();
            stopMovementInterval();
            keysPressed.clear();
            updateControlsHint();
            render();
            return;
        }
        // Only handle movement keys (and space, which mustn't scroll the page)
        if (!keyMap[key]) return;
        e.preventDefault();

        // Ignore if key is already pressed
        if (keysPressed.has(key)) return;
        
        if (!isMyTurn()) return;
        
        keysPressed.add(key);
        
        // Start continuous movement if this is the first key
        if (keysPressed.size === 1) {
            startMovementInterval();
        }
    });
    
    document.addEventListener('keyup', (e) => {
        const key = gameKey(e);
        keysPressed.delete(key);
        keysFromMenu.delete(key);
        
        // Stop continuous movement if no keys are pressed
        if (keysPressed.size === 0) {
            stopMovementInterval();
        }
    });
}

// Initialize the game
function init() {
    statusDiv = document.getElementById('status');
    
    window.GameConsole.init();
    window.PhoneLayout.init();
    window.TouchControls.init(ownCentre, (feature, slot) => sendCommand({ action: 'use_feature', feature, slot }));
    fitView();
    window.addEventListener('resize', fitView);
    document.addEventListener('visibilitychange', reconnectIfDropped);
    // Each blow's sound lands with it
    window.HitEffects.setOnBlow((m, at) => window.Sound.play(blowSound(m), at));
    // A little under the beat a held key sends at, so a backlog after a slow answer drains
    window.OwnSteps.init(MOVEMENT_DELAY - 20, footstep);
    render();
    updateControlsHint();
    
    // The light: two WebGL canvases at game pixels over the view, one dimming it and one lifting
    // it (webgl_lighting.js). No text goes on them.
    const lightCanvases = ['lightingOverlay', 'lightLift'].map(id => document.getElementById(id));
    for (const canvas of lightCanvases) {
        canvas.width = VIEW_PX;
        canvas.height = VIEW_PX;
    }
    try {
        webglLighting = new WebGLLighting(...lightCanvases);
    } catch (error) {
        console.warn('[Client] WebGL lighting not available:', error);
    }
    
    const artLoaded = loadArt();
    setupInputHandlers();
    window.Session.setupButtons(sendCommand, leaveGame);
    window.LevelFlow.init(sendCommand, artLoaded);
    window.DeathScreen.init(sendCommand);
    window.IdlePartner.init(sendCommand);
    window.Recording.setup(sendCommand);
    // Keep drawing between server updates, for the idle bop and the light's pulse
    setInterval(() => { if (gameState) render(); }, REDRAW_MS);
    // Join the game in the URL, or ask whether to play solo or with a friend
    window.Session.begin().then(connect);
}

// Auto-initialize when DOM is ready
if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
} else {
    init();
}

