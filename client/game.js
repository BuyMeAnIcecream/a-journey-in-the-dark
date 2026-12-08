// Game client JavaScript - separated from HTML for better organization

const TILE_SIZE = 32;
const SPRITE_SHEET_TILE_SIZE = 32;
const DEFAULT_SPRITE_SHEET = 'tiles.png';
const VIEWPORT_SIZE = 10;  // the view is 10x10 squares
const VIEW_PX = VIEWPORT_SIZE * TILE_SIZE;  // ...which is 320x320 game pixels

// Every 2D canvas runs at the screen's own resolution (2x on Retina) and is drawn in game
// pixels through a scale, so text, lines and glows are sharp. Pixel art is scaled
// nearest-neighbour, so sprites look exactly as before. Give any new 2D canvas its context
// from here: a canvas left at 320px would show blurry, stretched text.
// Note: shadowBlur ignores the scale, so multiply it by screenScale().
function screenScale() {
    return window.devicePixelRatio || 1;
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
let spriteSheetLoaded = false;
let statusDiv = null;
let myPlayerId = null;  // Store this client's own player ID
let lastOwnPosition = null;  // Where our character last stood alive (the camera stays there after we fall)
let lastViewport = null;  // The squares the last frame showed: { minX, maxX, minY, maxY }

// Outline colors that tell you apart from your teammates (the player list uses the same ones)
const MY_COLOR = '#00ff00';
const TEAMMATE_COLOR = '#3d9bff';
const MONSTER_COLOR = '#ff0000';

// A soft glow in those colors around each character, instead of a box. Players glow
// brighter (two passes) than monsters so the dwarves stand out most.
const GLOW_BLUR = 8;
const MONSTER_GLOW = 'rgba(255, 40, 40, 0.75)';
// Loot glows warm gold (a colour no character uses), and an opened chest is dimmed so
// it reads as emptied and doesn't compete with the potion sitting on it.
const ITEM_GLOW = 'rgba(255, 215, 130, 0.9)';
const ITEM_GLOW_PASSES = 2;
const OPEN_CHEST_BRIGHTNESS = 0.45;

// Idle bop: every living character rises 1 pixel and settles back, each on its own
// timing so they don't move in lockstep. The redraw timer below keeps it going between
// server updates.
const BOP_PERIOD_MS = 1000;
const BOP_PIXELS = 1;
const REDRAW_MS = 125;

function bopOffset(entity) {
    if (entity.current_health === 0) return 0;
    // Similar ids (player_0, player_1) must still get very different timings, so mix the hash
    let hash = 0;
    for (const ch of entity.id) hash = Math.imul(hash ^ ch.charCodeAt(0), 2654435761) >>> 0;
    const phase = (Date.now() + (hash % BOP_PERIOD_MS)) % BOP_PERIOD_MS;
    return phase < BOP_PERIOD_MS / 2 ? -BOP_PIXELS : 0;
}

// Redraw every frame while hit effects or monster steps play (the 125 ms redraw timer is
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
        if (hits || steps) {
            requestAnimationFrame(step);
        } else {
            animating = false;
        }
    };
    requestAnimationFrame(step);
}

// A burning monster glows like its flames, a chilled one like ice (docs/design/items.md)
const BURNING_GLOW = 'rgba(255, 140, 40, 0.95)';
const CHILLED_GLOW = 'rgba(140, 210, 255, 0.95)';
const BLEED_COLOR = '#c8102e';

function glowFor(entity) {
    if (entity.burning) return { color: BURNING_GLOW, passes: 2 };
    if (entity.chilled) return { color: CHILLED_GLOW, passes: 2 };
    if (entity.controller === 'Player') return { color: playerColor(entity.id), passes: 2 };
    return { color: MONSTER_GLOW, passes: 1 };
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
let spriteLookup = new Map();  // object_id -> { sprite_x, sprite_y, sprite_sheet }
let spriteFrames = new Map();  // object_id -> how many sprites it has (frames, for animated ones)
let itemInfo = new Map();  // item object_id -> { name, description, rarity, effect }
let webglLighting = null;  // WebGL lighting overlay

// Load a sprite sheet
function loadSpriteSheet(name) {
    return new Promise((resolve, reject) => {
        if (spriteSheets[name]) {
            resolve(spriteSheets[name]);
            return;
        }
        
        const img = new Image();
        img.onload = () => {
            spriteSheets[name] = img;
            resolve(img);
        };
        img.onerror = (e) => {
            console.error(`Failed to load sprite sheet "${name}":`, e);
            reject(e);
        };
        img.src = `/assets/${name}`;
    });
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
        const response = await fetch('/api/config');
        gameConfig = await response.json();
        
        // Build sprite lookup map
        if (gameConfig.game_objects) {
            for (const obj of gameConfig.game_objects) {
                const sprites = obj.sprites || [];
                spriteFrames.set(obj.id, sprites.length);
                if (obj.object_type === 'item' && obj.item) {
                    itemInfo.set(obj.id, {
                        name: obj.name,
                        description: obj.item.description || '',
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
                            spriteLookup.set(`${obj.id}_before`, {
                                sprite_x: sprites[0].x,
                                sprite_y: sprites[0].y,
                                sprite_sheet: obj.sprite_sheet || DEFAULT_SPRITE_SHEET
                            });
                        }
                        // After state (sprites[1])
                        if (sprites[1]) {
                            spriteLookup.set(`${obj.id}_after`, {
                                sprite_x: sprites[1].x,
                                sprite_y: sprites[1].y,
                                sprite_sheet: obj.sprite_sheet || DEFAULT_SPRITE_SHEET
                            });
                        }
                    }
                    // Default state (first sprite)
                    spriteLookup.set(obj.id, {
                        sprite_x: sprites[0].x,
                        sprite_y: sprites[0].y,
                        sprite_sheet: obj.sprite_sheet || DEFAULT_SPRITE_SHEET
                    });
                    // Tiles with several sprites (floor stones) say which one they show
                    sprites.forEach((s, i) => {
                        spriteLookup.set(`${obj.id}#${i}`, {
                            sprite_x: s.x,
                            sprite_y: s.y,
                            sprite_sheet: obj.sprite_sheet || DEFAULT_SPRITE_SHEET
                        });
                    });
                }
            }
        }
        
        console.log('[Client] Loaded game config, sprite lookup entries:', spriteLookup.size);
    } catch (error) {
        console.error('[Client] Failed to load game config:', error);
    }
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
        return { sprite_x: 0, sprite_y: 0, sprite_sheet: DEFAULT_SPRITE_SHEET };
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
    return { sprite_x: 0, sprite_y: 0, sprite_sheet: DEFAULT_SPRITE_SHEET };
}

// Load default sprite sheet
async function loadDefaultSpriteSheet() {
    await loadGameConfig();
    return loadSpriteSheet(DEFAULT_SPRITE_SHEET)
        .then(() => {
            spriteSheetLoaded = true;
            render(); // Always render, even without gameState (shows placeholder)
        })
        .catch(() => {
            spriteSheetLoaded = true;  // Still allow rendering with fallback
            render(); // Always render, even without gameState (shows placeholder)
        });
}

// Render the game
function render() {
    // Fading to black between levels: keep the old picture until the screen is dark
    if (window.LevelFlow.holdingFrame()) return;
    const canvas = document.getElementById('gameContainer');
    if (!canvas) {
        console.error('Canvas element not found!');
        return;
    }
    
    if (!gameState) {
        // Draw a simple test pattern even without gameState
        const ctx = sharpContext(canvas);
        ctx.fillStyle = '#000000';
        ctx.fillRect(0, 0, VIEW_PX, VIEW_PX);
        ctx.fillStyle = '#ff0000';
        ctx.fillRect(50, 50, 100, 100);
        ctx.fillStyle = '#ffffff';
        ctx.font = '20px Arial';
        ctx.fillText('No gameState', 50, 150);
        return;
    }
    
    // Find player position for camera (follow the current player this client controls)
    let playerX = 0;
    let playerY = 0;
    let playerFound = false;
    
    // Use our stored player ID, not the broadcast one
    const playerIdToFollow = myPlayerId || gameState.current_player_id;
    
    if (gameState.entities && playerIdToFollow) {
        // Find the current player entity (the one this client controls)
        const currentPlayer = gameState.entities.find(
            e => e.id === playerIdToFollow && 
                 e.controller === 'Player' && 
                 e.current_health > 0
        );
        
        if (currentPlayer) {
            playerX = currentPlayer.x;
            playerY = currentPlayer.y;
            playerFound = true;
        }
    }
    
    // While you're alive the camera follows you. Once you fall it stays, live, on the
    // square where you fell (the death screen is see-through), even if your party fights on.
    if (playerFound) {
        lastOwnPosition = { x: playerX, y: playerY };
    } else if (lastOwnPosition) {
        playerX = lastOwnPosition.x;
        playerY = lastOwnPosition.y;
        playerFound = true;
    } else if (gameState.entities) {
        // Joined (or reloaded) while dead: watch a living player instead
        const someone = gameState.entities.find(e => e.controller === 'Player' && e.current_health > 0);
        if (someone) {
            playerX = someone.x;
            playerY = someone.y;
            playerFound = true;
        }
    }
    
    // Camera viewport: 10x10 tiles centered on player
    const HALF_VIEWPORT = Math.floor(VIEWPORT_SIZE / 2);
    
    // Calculate ideal viewport (before clamping)
    const idealViewportMinX = playerX - HALF_VIEWPORT;
    const idealViewportMinY = playerY - HALF_VIEWPORT;
    
    // Calculate viewport bounds (centered on player)
    let viewportMinX = playerX - HALF_VIEWPORT;
    let viewportMaxX = playerX + HALF_VIEWPORT;
    let viewportMinY = playerY - HALF_VIEWPORT;
    let viewportMaxY = playerY + HALF_VIEWPORT;
    
    // Clamp viewport to map boundaries
    viewportMinX = Math.max(0, viewportMinX);
    viewportMaxX = Math.min(gameState.width - 1, viewportMaxX);
    viewportMinY = Math.max(0, viewportMinY);
    viewportMaxY = Math.min(gameState.height - 1, viewportMaxY);
    lastViewport = { minX: viewportMinX, maxX: viewportMaxX, minY: viewportMinY, maxY: viewportMaxY };
    
    // Calculate offset to center the viewport on canvas
    const offsetX = (viewportMinX - idealViewportMinX) * TILE_SIZE;
    const offsetY = (viewportMinY - idealViewportMinY) * TILE_SIZE;
    
    // Always 10x10 squares, at the screen's resolution (see sharpContext)
    const ctx = sharpContext(canvas);
    const scale = screenScale();

    // Also size the lighting overlay. It stays at game pixels: a smooth gradient, no text.
    const lightingCanvas = document.getElementById('lightingOverlay');
    if (lightingCanvas) {
        lightingCanvas.width = VIEW_PX;
        lightingCanvas.height = VIEW_PX;
        if (webglLighting) {
            webglLighting.resize();
        }
    }
    
    // Clear canvas with transparent background to ensure proper transparency
    ctx.clearRect(0, 0, VIEW_PX, VIEW_PX);
    
    // Fill with black background for visibility
    ctx.fillStyle = '#000000';
    ctx.fillRect(0, 0, VIEW_PX, VIEW_PX);
    
    // Draw map tiles within viewport
    for (let y = viewportMinY; y <= viewportMaxY; y++) {
        for (let x = viewportMinX; x <= viewportMaxX; x++) {
            // Safety check for map bounds
            if (!gameState.map || !gameState.map[y] || gameState.map[y][x] === undefined) {
                // Draw fallback tile
                const viewportX = x - viewportMinX;
                const viewportY = y - viewportMinY;
                const destX = viewportX * TILE_SIZE + offsetX;
                const destY = viewportY * TILE_SIZE + offsetY;
                ctx.fillStyle = '#222222';
                ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                continue;
            }
            
            const tile = gameState.map[y][x];
            
            // Calculate position relative to viewport, with offset to center on canvas
            const viewportX = x - viewportMinX;
            const viewportY = y - viewportMinY;
            const destX = viewportX * TILE_SIZE + offsetX;
            const destY = viewportY * TILE_SIZE + offsetY;
            
            // Safety check for canvas bounds
            if (destX < 0 || destX >= VIEW_PX || destY < 0 || destY >= VIEW_PX) {
                continue;
            }
            
            if (!tile) {
                // Fallback: draw dark gray tile if tile is missing
                ctx.fillStyle = '#222222';
                ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                continue;
            }
            
            // Get sprite info from tile_id (new format) or fallback to sprite_x/sprite_y (old format)
            let spriteInfo;
            if (tile.tile_id) {
                spriteInfo = getTileSpriteInfo(tile);
            } else if (tile.sprite_x !== undefined && tile.sprite_y !== undefined) {
                // Fallback for old format
                spriteInfo = {
                    sprite_x: tile.sprite_x,
                    sprite_y: tile.sprite_y,
                    sprite_sheet: DEFAULT_SPRITE_SHEET
                };
            } else {
                spriteInfo = getSpriteInfo('wall_dirt_top');
            }
            const srcX = spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE;
            const srcY = spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE;
            
            // Check if sprite sheet is loaded
            const tileSpriteSheet = getSpriteSheet(spriteInfo.sprite_sheet);
            if (tileSpriteSheet && tileSpriteSheet.complete) {
                // Ensure transparency is preserved for tiles
                ctx.globalCompositeOperation = 'source-over';
                ctx.imageSmoothingEnabled = false;
                ctx.drawImage(
                    tileSpriteSheet,
                    srcX, srcY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                    destX, destY, TILE_SIZE, TILE_SIZE
                );
            } else {
                // Fallback: draw colored rectangle based on walkable (more visible)
                ctx.fillStyle = tile.walkable ? '#555555' : '#222222';
                ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                // Add a border to make tiles more visible
                ctx.strokeStyle = tile.walkable ? '#777777' : '#444444';
                ctx.lineWidth = 1;
                ctx.strokeRect(destX, destY, TILE_SIZE, TILE_SIZE);
            }
        }
    }
    
    // Draw stairs on the floor, under items and characters, but only if within viewport
    if (gameState.stairs_position && Array.isArray(gameState.stairs_position) && gameState.stairs_position.length === 2) {
        const stairsX = gameState.stairs_position[0];
        const stairsY = gameState.stairs_position[1];
        
        // Check if stairs are within viewport
        if (stairsX >= viewportMinX && stairsX <= viewportMaxX &&
            stairsY >= viewportMinY && stairsY <= viewportMaxY) {
            
            // Calculate position relative to viewport, with offset to center on canvas
            const viewportX = stairsX - viewportMinX;
            const viewportY = stairsY - viewportMinY;
            const destX = viewportX * TILE_SIZE + offsetX;
            const destY = viewportY * TILE_SIZE + offsetY;
            
            // Get stairs sprite from config (we'll need to load it from the stairs object)
            // For now, use a default sprite sheet and coordinates
            const stairsSpriteSheet = getSpriteSheet('tiles.png');
            if (stairsSpriteSheet && stairsSpriteSheet.complete) {
                // Stairs sprite coordinates from config (x=7, y=16)
                const stairsSpriteX = 7 * SPRITE_SHEET_TILE_SIZE;
                const stairsSpriteY = 16 * SPRITE_SHEET_TILE_SIZE;
                
                ctx.globalCompositeOperation = 'source-over';
                ctx.imageSmoothingEnabled = false;
                ctx.drawImage(
                    stairsSpriteSheet,
                    stairsSpriteX, stairsSpriteY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                    destX, destY, TILE_SIZE, TILE_SIZE
                );
                
                // Also draw a bright border to make stairs more visible for debugging
                ctx.strokeStyle = '#00ffff';
                ctx.lineWidth = 3;
                ctx.strokeRect(destX, destY, TILE_SIZE, TILE_SIZE);
            } else {
                // Fallback: draw a bright yellow rectangle for stairs (very visible)
                ctx.fillStyle = '#ffff00';
                ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                ctx.strokeStyle = '#ff0000';
                ctx.lineWidth = 3;
                ctx.strokeRect(destX, destY, TILE_SIZE, TILE_SIZE);
                // Draw "S" text on it
                ctx.fillStyle = '#000000';
                ctx.font = 'bold 24px Arial';
                ctx.textAlign = 'center';
                ctx.textBaseline = 'middle';
                ctx.fillText('S', destX + TILE_SIZE / 2, destY + TILE_SIZE / 2);
            }
        }
    }
    
    // Draw closed chests first (behind entities, so they block movement visually)
    if (gameState.chests && Array.isArray(gameState.chests)) {
        for (const chest of gameState.chests) {
            const isOpen = chest.is_open === true || chest.is_open === "true";
            if (isOpen) {
                continue; // Skip open chests - they'll be drawn separately
            }
            
            const chestX = chest.x;
            const chestY = chest.y;
            
            // Check if chest is within viewport
            if (chestX >= viewportMinX && chestX <= viewportMaxX &&
                chestY >= viewportMinY && chestY <= viewportMaxY) {
                
                // Calculate position relative to viewport, with offset to center on canvas
                const viewportX = chestX - viewportMinX;
                const viewportY = chestY - viewportMinY;
                const destX = viewportX * TILE_SIZE + offsetX;
                const destY = viewportY * TILE_SIZE + offsetY;
                
                // Get sprite info from object_id (closed state)
                const spriteInfo = getSpriteInfo(chest.object_id, false);
                const chestSpriteSheet = getSpriteSheet(spriteInfo.sprite_sheet);
                
                if (chestSpriteSheet && chestSpriteSheet.complete) {
                    const srcX = spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE;
                    const srcY = spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE;
                    
                    ctx.globalCompositeOperation = 'source-over';
                    ctx.imageSmoothingEnabled = false;
                    
                    ctx.drawImage(
                        chestSpriteSheet,
                        srcX, srcY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                        destX, destY, TILE_SIZE, TILE_SIZE
                    );
                } else {
                    // Fallback to colored rectangle if sprite not available
                    ctx.fillStyle = '#654321'; // Dark brown for closed chests
                    ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                }
            }
        }
    }
    
    // Draw open chests before entities (so they appear behind characters but are still visible)
    if (gameState.chests && Array.isArray(gameState.chests)) {
        for (const chest of gameState.chests) {
            const isOpen = chest.is_open === true || chest.is_open === "true";
            if (!isOpen) {
                continue; // Skip closed chests - they were already drawn
            }
            
            const chestX = chest.x;
            const chestY = chest.y;
            
            // Check if chest is within viewport
            if (chestX >= viewportMinX && chestX <= viewportMaxX &&
                chestY >= viewportMinY && chestY <= viewportMaxY) {
                
                // Calculate position relative to viewport, with offset to center on canvas
                const viewportX = chestX - viewportMinX;
                const viewportY = chestY - viewportMinY;
                const destX = viewportX * TILE_SIZE + offsetX;
                const destY = viewportY * TILE_SIZE + offsetY;
                
                // Get sprite info from object_id (open state)
                const spriteInfo = getSpriteInfo(chest.object_id, true);
                const chestSpriteSheet = getSpriteSheet(spriteInfo.sprite_sheet);
                
                if (chestSpriteSheet && chestSpriteSheet.complete) {
                    const srcX = spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE;
                    const srcY = spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE;
                    
                    ctx.save();
                    ctx.globalCompositeOperation = 'source-over';
                    ctx.imageSmoothingEnabled = false;
                    ctx.filter = `brightness(${OPEN_CHEST_BRIGHTNESS})`;
                    ctx.drawImage(
                        chestSpriteSheet,
                        srcX, srcY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                        destX, destY, TILE_SIZE, TILE_SIZE
                    );
                    ctx.restore();
                } else {
                    // Fallback to colored rectangle if sprite not available
                    ctx.fillStyle = '#8b4513'; // Light brown for open chests
                    ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                }
            }
        }
    }
    
    // Burning tiles (smoking sleepers): animated flames on the floor, fainter on their last round
    for (const fire of gameState.fires || []) {
        if (fire.x < viewportMinX || fire.x > viewportMaxX || fire.y < viewportMinY || fire.y > viewportMaxY) continue;
        const info = getVariantSpriteInfo('fire_tile', flameFrame('fire_tile', fire.x * 3 + fire.y * 5));
        const sheet = getSpriteSheet(info.sprite_sheet);
        if (!sheet || !sheet.complete) continue;
        ctx.save();
        ctx.imageSmoothingEnabled = false;
        ctx.globalAlpha = fire.rounds <= 1 ? 0.55 : 0.95;
        ctx.shadowColor = BURNING_GLOW;
        ctx.shadowBlur = GLOW_BLUR * scale;
        ctx.drawImage(
            sheet,
            info.sprite_x * SPRITE_SHEET_TILE_SIZE, info.sprite_y * SPRITE_SHEET_TILE_SIZE,
            SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
            (fire.x - viewportMinX) * TILE_SIZE + offsetX, (fire.y - viewportMinY) * TILE_SIZE + offsetY,
            TILE_SIZE, TILE_SIZE
        );
        ctx.restore();
    }

    // Vending machines, under the item a purchase drops onto them. A spent one is dimmed like
    // an opened chest.
    for (const shop of gameState.shops || []) {
        if (shop.x < viewportMinX || shop.x > viewportMaxX || shop.y < viewportMinY || shop.y > viewportMaxY) continue;
        const destX = (shop.x - viewportMinX) * TILE_SIZE + offsetX;
        const destY = (shop.y - viewportMinY) * TILE_SIZE + offsetY;
        const spriteInfo = getSpriteInfo(shop.object_id);
        const sheet = getSpriteSheet(spriteInfo.sprite_sheet);
        if (!sheet || !sheet.complete) continue;
        ctx.save();
        ctx.imageSmoothingEnabled = false;
        if (shop.sold) ctx.filter = `brightness(${OPEN_CHEST_BRIGHTNESS})`;
        ctx.drawImage(
            sheet,
            spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE, spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE,
            SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
            destX, destY, TILE_SIZE, TILE_SIZE
        );
        ctx.restore();
    }
    
    // Draw consumables on top of chests (a chest's potion appears on the chest's own square),
    // but under characters
    if (gameState.consumables && Array.isArray(gameState.consumables)) {
        for (const consumable of gameState.consumables) {
            const consumableX = consumable.x;
            const consumableY = consumable.y;
            
            // Check if consumable is within viewport
            if (consumableX >= viewportMinX && consumableX <= viewportMaxX &&
                consumableY >= viewportMinY && consumableY <= viewportMaxY) {
                
                // Calculate position relative to viewport, with offset to center on canvas
                const viewportX = consumableX - viewportMinX;
                const viewportY = consumableY - viewportMinY;
                const destX = viewportX * TILE_SIZE + offsetX;
                const destY = viewportY * TILE_SIZE + offsetY;
                
                // Get sprite sheet for this consumable
                // Get sprite info from object_id
                // Gold piles pick their sprite by size: a coin, a small stack, a big stack
                const spriteInfo = getVariantSpriteInfo(consumable.object_id, consumable.variant);
                const consumableSpriteSheet = getSpriteSheet(spriteInfo.sprite_sheet);
                
                if (consumableSpriteSheet && consumableSpriteSheet.complete) {
                    const srcX = spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE;
                    const srcY = spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE;
                    
                    ctx.save();
                    ctx.globalCompositeOperation = 'source-over';
                    ctx.imageSmoothingEnabled = false;
                    ctx.shadowColor = ITEM_GLOW;
                    ctx.shadowBlur = GLOW_BLUR * scale;
                    for (let pass = 0; pass < ITEM_GLOW_PASSES; pass++) {
                        ctx.drawImage(
                            consumableSpriteSheet,
                            srcX, srcY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                            destX, destY, TILE_SIZE, TILE_SIZE
                        );
                    }
                    ctx.restore();
                } else {
                    // Fallback to colored rectangle if sprite not available
                    ctx.fillStyle = '#00ffff'; // Cyan for consumables
                    ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
                }
            }
        }
    }
    
    // Draw all entities (player + AI) on top of everything on the floor: stairs, items and chests
    if (gameState.entities) {
        for (const entity of gameState.entities) {
            // A monster still playing its steps is drawn where its steps have got to, not
            // where the server says it ended up (MonsterSteps)
            const step = window.MonsterSteps.pose(entity.id);
            const ex = step ? step.x : entity.x;
            const ey = step ? step.y : entity.y;
            const facingRight = step && step.facingRight !== null ? step.facingRight : entity.facing_right;

            // Check if entity is within viewport (mid-hop it may be partly in)
            if (ex <= viewportMinX - 1 || ex >= viewportMaxX + 1 ||
                ey <= viewportMinY - 1 || ey >= viewportMaxY + 1) {
                continue; // Skip entities outside viewport
            }
            
            // Calculate position relative to viewport, with offset to center on canvas
            const viewportX = ex - viewportMinX;
            const viewportY = ey - viewportMinY;
            const destX = viewportX * TILE_SIZE + offsetX;
            const destY = viewportY * TILE_SIZE + offsetY;
            
            // Get sprite sheet for this entity: its own variant of the object's sprites
            const spriteInfo = getVariantSpriteInfo(entity.object_id, entity.variant);
            const entitySpriteSheet = getSpriteSheet(spriteInfo.sprite_sheet);
            
            if (entitySpriteSheet && entitySpriteSheet.complete) {
                const srcX = spriteInfo.sprite_x * SPRITE_SHEET_TILE_SIZE;
                const srcY = spriteInfo.sprite_y * SPRITE_SHEET_TILE_SIZE;
                
                // Save canvas state
                ctx.save();
                
                // Ensure transparency is preserved
                ctx.globalCompositeOperation = 'source-over';
                ctx.imageSmoothingEnabled = false; // Pixel art should not be smoothed
                
                // Draw around the character's feet, so a hit can tip it like a figurine.
                // Lunges and recoils (HitEffects) shift and tilt it; a hop or the idle bop lifts it.
                const pose = window.HitEffects.pose(entity.id);
                const lift = step ? step.lift : bopOffset(entity);
                ctx.translate(destX + TILE_SIZE / 2 + pose.dx, destY + TILE_SIZE - lift + pose.dy);
                ctx.rotate(pose.angle);
                // Sprite naturally faces LEFT, so we flip when facing RIGHT
                if (facingRight === true) {
                    ctx.scale(-1, 1);
                }
                const x = -TILE_SIZE / 2;
                const y = -TILE_SIZE;

                // The canvas shadow follows the sprite's shape, which gives the glow. Each pass
                // with the shadow on adds to it; the sprite itself is the same every time.
                const glow = glowFor(entity);
                ctx.shadowColor = glow.color;
                ctx.shadowBlur = GLOW_BLUR * scale;
                for (let pass = 0; pass < glow.passes; pass++) {
                    ctx.drawImage(
                        entitySpriteSheet,
                        srcX, srcY, SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                        x, y, TILE_SIZE, TILE_SIZE
                    );
                }

                // Statuses: flames licking up a burning monster, drops falling from a bleeding one
                ctx.shadowBlur = 0;
                ctx.shadowColor = 'transparent';
                if (entity.burning) {
                    const info = getVariantSpriteInfo('burning', flameFrame('burning', entity.id.length));
                    const sheet = getSpriteSheet(info.sprite_sheet);
                    if (sheet && sheet.complete) {
                        ctx.globalAlpha = 0.9;
                        ctx.drawImage(
                            sheet,
                            info.sprite_x * SPRITE_SHEET_TILE_SIZE, info.sprite_y * SPRITE_SHEET_TILE_SIZE,
                            SPRITE_SHEET_TILE_SIZE, SPRITE_SHEET_TILE_SIZE,
                            x + 4, y + 8, TILE_SIZE - 8, TILE_SIZE - 8
                        );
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

                // Flash white when hit
                if (pose.flash > 0) {
                    ctx.shadowBlur = 0;
                    ctx.shadowColor = 'transparent';
                    const white = window.HitEffects.whiteSprite(entitySpriteSheet, srcX, srcY, SPRITE_SHEET_TILE_SIZE, 0.85 * pose.flash);
                    ctx.drawImage(white, x, y, TILE_SIZE, TILE_SIZE);
                }

                // Restore canvas state (also turns the shadow off)
                ctx.restore();
            } else {
                // Fallback to colored rectangle if sprite not available
                if (entity.controller === 'Player') {
                    ctx.fillStyle = playerColor(entity.id);
                } else {
                    ctx.fillStyle = MONSTER_COLOR;
                }
                ctx.fillRect(destX, destY, TILE_SIZE, TILE_SIZE);
            }
        }
    }
    
    // Sparks and dust from hits, over the characters (their numbers go on the UI canvas below)
    window.HitEffects.drawOverlays(ctx, (x, y) => ({
        x: (x - viewportMinX) * TILE_SIZE + offsetX,
        y: (y - viewportMinY) * TILE_SIZE + offsetY,
    }), TILE_SIZE);

    // Apply WebGL lighting overlay (after all Canvas 2D rendering)
    if (webglLighting && playerFound) {
        webglLighting.render(playerX, playerY, viewportMinX, viewportMinY, offsetX, offsetY, TILE_SIZE);
    }
    
    updateControlsHint();
    
    // The UI canvas, above the lighting so the dark never hides it: the shop menu, then
    // damage numbers and gold pickups
    const uiCanvas = document.getElementById('uiOverlay');
    if (uiCanvas) {
        const uiCtx = sharpContext(uiCanvas);
        window.ShopMenu.draw(uiCtx, gameState, myPlayerId, (x, y) => ({
            x: (x - viewportMinX) * TILE_SIZE + offsetX,
            y: (y - viewportMinY) * TILE_SIZE + offsetY,
        }), TILE_SIZE, (objectId) => {
            const info = getSpriteInfo(objectId);
            return {
                sheet: getSpriteSheet(info.sprite_sheet),
                sx: info.sprite_x * SPRITE_SHEET_TILE_SIZE,
                sy: info.sprite_y * SPRITE_SHEET_TILE_SIZE,
            };
        });
        window.HitEffects.drawText(uiCtx, (x, y) => ({
            x: (x - viewportMinX) * TILE_SIZE + offsetX,
            y: (y - viewportMinY) * TILE_SIZE + offsetY,
        }), TILE_SIZE);
    }
}

// Update player list
function updatePlayerList() {
    const playerListDiv = document.getElementById('playerList');
    if (!playerListDiv || !gameState || !gameState.players) {
        return;
    }
    
    // Use our stored player ID, not the broadcast one
    const currentPlayerId = myPlayerId || gameState.current_player_id;
    
    if (gameState.players.length === 0) {
        playerListDiv.innerHTML = '<div style="color: #888;">No players</div>';
        return;
    }
    
    let html = '';
    for (const player of gameState.players) {
        const isCurrentPlayer = currentPlayerId && player.id === currentPlayerId;
        const color = !player.is_alive ? '#888' : (isCurrentPlayer ? MY_COLOR : TEAMMATE_COLOR);
        const style = isCurrentPlayer ? 'font-weight: bold;' : '';
        const status = player.is_alive ? '●' : '✕';
        
        // In a fight: whether they still have to act this round. Out of one: walking freely.
        let turnStatus = '';
        if (player.away) {
            turnStatus = ' <span style="color: #888; font-size: 10px;">(away)</span>';
        } else if (player.is_alive) {
            if (!player.in_fight) {
                turnStatus = ' <span style="color: #888; font-size: 10px;">(exploring)</span>';
            } else if (player.has_acted_this_turn) {
                turnStatus = ' <span style="color: #888; font-size: 10px;">(fighting, acted)</span>';
            } else if (gameState.turn_phase === 'player') {
                turnStatus = ' <span style="color: #ffff00; font-size: 10px;">(fighting, turn)</span>';
            }
        }
        
        html += `<div style="color: ${color}; ${style}">${status} ${player.name}${turnStatus}</div>`;
    }
    
    playerListDiv.innerHTML = html;
}

// Update health bar
function updateHealthBar() {
    if (!gameState || !gameState.entities) {
        return;
    }
    
    // Find the current player entity (the one this client controls)
    // Use our stored player ID, not the broadcast one
    const playerIdToFind = myPlayerId || gameState.current_player_id;
    let player = null;
    if (playerIdToFind) {
        player = gameState.entities.find(
            e => e.id === playerIdToFind && 
                 e.controller === 'Player' && 
                 e.current_health > 0
        );
    }
    
    if (!player) {
        // We're dead (dead entities aren't sent) or not in the game yet
        document.getElementById('healthText').textContent = 'Dead';
        document.getElementById('healthFill').style.width = '0%';
        document.getElementById('healthFill').className = 'health-fill critical';
        document.getElementById('attackValue').textContent = '-';
        if (document.getElementById('defenseValue')) {
            document.getElementById('defenseValue').textContent = '-';
        }
        if (document.getElementById('speedValue')) {
            document.getElementById('speedValue').textContent = '-';
        }
        if (document.getElementById('critChanceValue')) {
            document.getElementById('critChanceValue').textContent = '-';
        }
        if (document.getElementById('critDamageValue')) {
            document.getElementById('critDamageValue').textContent = '-';
        }
        return;
    }
    
    // Update health text
    document.getElementById('healthText').textContent = `${player.current_health} / ${player.max_health}`;
    
    // Calculate health percentage
    const healthPercent = (player.current_health / player.max_health) * 100;
    document.getElementById('healthFill').style.width = `${healthPercent}%`;
    
    // Update health bar color based on percentage
    const healthFill = document.getElementById('healthFill');
    healthFill.className = 'health-fill';
    if (healthPercent > 75) {
        healthFill.classList.add('high');
    } else if (healthPercent > 50) {
        healthFill.classList.add('medium');
    } else if (healthPercent > 25) {
        healthFill.classList.add('low');
    } else {
        healthFill.classList.add('critical');
    }
    
    // Update dwarf level and the XP bar toward the next one
    if (document.getElementById('levelValue') && player.level) {
        const need = player.xp_next || 1;
        const have = player.xp || 0;
        document.getElementById('levelValue').textContent = player.level.toString();
        document.getElementById('xpFill').style.width = `${Math.min(100, (have / need) * 100)}%`;
        document.getElementById('xpText').textContent = `${have} / ${need} XP`;
    }

    // Update gold (kept as it was while we're dead, since dead players aren't sent)
    if (document.getElementById('goldValue')) {
        document.getElementById('goldValue').textContent = (player.gold || 0).toString();
    }
    
    // Update attack value
    document.getElementById('attackValue').textContent = player.attack.toString();
    
    // Update defense value
    if (document.getElementById('defenseValue')) {
        document.getElementById('defenseValue').textContent = (player.defense || 0).toString();
    }
    
    // Update speed: actions per round, sent in hundredths (100 = 1.0)
    if (document.getElementById('speedValue')) {
        document.getElementById('speedValue').textContent = ((player.speed ?? 100) / 100).toFixed(1);
    }
    
    // Update crit chance value
    if (document.getElementById('critChanceValue')) {
        document.getElementById('critChanceValue').textContent = (player.crit_chance_percent || 0).toString() + '%';
    }
    
    // Update crit damage value
    if (document.getElementById('critDamageValue')) {
        document.getElementById('critDamageValue').textContent = (player.crit_damage_percent || 100).toString() + '%';
    }

    updateItemBar(player);
}

// The items you carry, as icons with a count, under your stats. Hovering one says what it does.
// Rebuilt only when what you carry changes. Dead players aren't sent, so a fallen dwarf's
// bar stays as it was.
function updateItemBar(player) {
    const bar = document.getElementById('itemBar');
    if (!bar) return;
    const items = Object.entries(player.items || {});
    const key = JSON.stringify([items, player.canaries_left || 0]);
    if (bar.dataset.key === key) return;
    bar.dataset.key = key;
    bar.innerHTML = '';
    const about = document.getElementById('itemAbout');
    if (about) about.textContent = items.length ? 'Hover an item to see what it does.' : '';
    if (items.length === 0) {
        bar.innerHTML = '<div class="item-empty">None yet. Chests and the vending machine have them.</div>';
        return;
    }
    for (const [id, count] of items) {
        const info = itemInfo.get(id) || { name: id, description: '', rarity: 'common' };
        const sprite = getSpriteInfo(id);
        const slot = document.createElement('div');
        slot.className = `item-slot ${info.rarity}`;
        slot.style.backgroundImage = `url(/assets/${sprite.sprite_sheet})`;
        slot.style.backgroundPosition = `-${sprite.sprite_x * SPRITE_SHEET_TILE_SIZE}px -${sprite.sprite_y * SPRITE_SHEET_TILE_SIZE}px`;
        let extra = '';
        if (info.effect === 'cheat_death') {
            const left = player.canaries_left || 0;
            extra = ` ${left} left on this depth.`;
            if (left === 0) slot.classList.add('spent');
        }
        if (count > 1) {
            const badge = document.createElement('span');
            badge.className = 'item-count';
            badge.textContent = `x${count}`;
            slot.appendChild(badge);
        }
        const title = count > 1 ? `${info.name} x${count}` : info.name;
        slot.setAttribute('aria-label', `${title}. ${info.description}${extra}`);
        slot.addEventListener('mouseenter', () => {
            if (!about) return;
            about.innerHTML = '';
            const name = document.createElement('b');
            name.className = info.rarity;
            name.textContent = title;
            about.append(name, document.createElement('br'), info.description + extra);
        });
        bar.appendChild(slot);
    }
}

// Play what happened since the last update: first any blows the players struck, then the
// monster phase step by step, each monster's blows landing in time with its moves.
// Returns true if there is anything to animate.
function playRound(messages, steps, entities) {
    // Pair each monster attack step with its blow message, in order
    const unpaired = messages.slice();
    const paired = new Map();  // message -> attack step
    const attackSteps = steps.filter(s => s.kind === 'attack');
    for (const step of attackSteps) {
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
    if (steps.length === 0) return playing;
    // While nobody is fighting, the monsters get a round with each step someone takes, so
    // their hops have to fit between two steps or the next round cuts them off mid-air
    const exploring = !(gameState.players || []).some(p => p.is_alive && p.in_fight);
    const scheduled = window.MonsterSteps.play(steps, window.HitEffects.queueEnd(),
        exploring ? EXPLORING_HOPS_MS : null);
    const timing = new Map(scheduled.map(a => [a.step, a]));
    window.HitEffects.add([...paired.keys()], entities, m => timing.get(paired.get(m)) || null);
    window.HitEffects.addEffects(late);
    return true;
}

// --- Sounds (see sound.js) ---

function isPlayerId(id) {
    return !!(gameState && gameState.players && gameState.players.some(p => p.id === id));
}

// The sound of one blow, played as it lands (HitEffects calls this as it queues the blow)
function blowSound(m) {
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
        if (m.message_type === 'LevelUp') window.Sound.play('levelup', levelUpAt);
    }
}

function isOpenChest(chest) {
    return chest.is_open === true || chest.is_open === "true";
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
    const wasOpen = new Set((prev.chests || []).filter(isOpenChest).map(c => c.id));
    if ((next.chests || []).some(c => isOpenChest(c) && !wasOpen.has(c.id))) window.Sound.play('chest');
    const me = s => (s.entities || []).find(e => e.id === myPlayerId);
    const was = me(prev);
    const now = me(next);
    if (!was || !now) return;
    // Gold only goes down by buying
    if (now.gold < was.gold) window.Sound.play('buy');
    // One square further: a footstep, left foot then right
    if (Math.max(Math.abs(now.x - was.x), Math.abs(now.y - was.y)) === 1) {
        leftFoot = !leftFoot;
        window.Sound.play(leftFoot ? 'step' : 'step2');
    }
}
let leftFoot = false;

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

// The line under the game: which level, and whether we're exploring or fighting and, in a
// fight, whose move it is
function updateStatus() {
    if (!statusDiv || !gameState) return;
    const level = `Depth ${gameState.level}/${gameState.final_level}`;
    const me = myPlayerInfo();
    let text;
    if (gameState.victory) {
        text = `${level} · Victory!`;
    } else if (!me || !me.is_alive) {
        text = level;
    } else if (!me.in_fight) {
        text = `${level} · Exploring`;
    } else if (gameState.is_my_turn) {
        text = `${level} · Fight! Your move`;
    } else {
        const waiting = gameState.players
            .filter(p => p.id !== myPlayerId && p.is_alive && !p.away && p.in_fight && !p.has_acted_this_turn)
            .map(p => p.name);
        text = waiting.length
            ? `${level} · Fight - waiting for ${waiting.join(', ')}`
            : `${level} · Fight - monsters' move`;
    }
    statusDiv.textContent = text;
    statusDiv.classList.toggle('fighting', !!me && me.is_alive && me.in_fight && !gameState.victory);
}

// Handle game state updates
async function handleGameStateUpdate(newGameState) {
    try {
        // A new map (next level or a restart): where we fell on the old one means nothing here
        if (gameState && newGameState.map_version !== gameState.map_version) {
            lastOwnPosition = null;
            window.MonsterSteps.clear();
        }
        const previousState = gameState;
        gameState = newGameState;
    
    // Store our player ID from the first update (if not already stored)
    if (!myPlayerId && gameState.current_player_id) {
        myPlayerId = gameState.current_player_id;
    }
    
    // Calculate is_my_turn based on our own player data (not the broadcast value, which is
    // for whoever's command caused it). Out of a fight we can always move; in one, once a round.
    const myPlayer = myPlayerInfo();
    
    const calculatedIsMyTurn = myPlayer && 
        gameState.turn_phase === 'player' && 
        !(myPlayer.in_fight && myPlayer.has_acted_this_turn) && 
        myPlayer.is_alive;
    
    // Override the broadcast is_my_turn with our calculated value
    gameState.is_my_turn = calculatedIsMyTurn || false;
    
    // Walking into a fight stops a held key, so we don't keep walking into it by accident
    const fightingNow = !!myPlayer && myPlayer.is_alive && myPlayer.in_fight;
    if (fightingNow && !wasInFight) {
        stopMovementInterval();
        keysPressed.clear();
        clearTimeout(queuedSend);
        queuedSend = null;
        queuedAction = null;
    }
    wasInFight = fightingNow;

    // Our exploring step went through once we stand somewhere else
    if (stepInFlight) {
        const me = (gameState.entities || []).find(e => e.id === myPlayerId);
        if (!me || me.x !== stepInFlight.x || me.y !== stepInFlight.y) stepInFlight = null;
    }
    
    // Update health bar
    updateHealthBar();
    
    // Update player list
    updatePlayerList();
    
    updateStatus();
    
    // Stop movement if it's not the player's turn
    if (!gameState.is_my_turn) {
        stopMovementInterval();
        keysPressed.clear();
    }
    
    // Process all messages from server (combat, level events, system)
    if (gameState.messages && gameState.messages.length > 0 && window.GameConsole) {
        window.GameConsole.processMessages(gameState.messages);
    }
    if (playRound(gameState.messages || [], gameState.monster_steps || [], gameState.entities)) {
        startAnimationLoop();
    }
    playStateSounds(previousState, gameState);
    
    // "You died" screen: shown while we're dead, gone when we're back
    window.DeathScreen.update(gameState, myPlayerId);
    // The shop menu closes once its shop is spent or we've left it
    window.ShopMenu.update(gameState, myPlayerId);
    
    // The stairs prompt, the card between levels, the boss's health and the victory screen
    window.LevelFlow.update(gameState, myPlayerId);
    
    // Check if restart was confirmed (level was restarted)
    if (gameState.restart_confirmed) {
        window.restartConfirmationShown = false;
        return;
    }
    
    // All players dead - the run starts over from level 1 on its own (no confirmation needed)
    
    // Ensure default sprite sheet is loaded first
    if (!spriteSheetLoaded) {
        try {
            await loadSpriteSheet(DEFAULT_SPRITE_SHEET);
            spriteSheetLoaded = true;
        } catch (e) {
            console.error('Failed to load default sprite sheet:', e);
            spriteSheetLoaded = true; // Still allow rendering with fallback
        }
    }
    
    // Load sprite sheets based on sprite lookup (from config)
    const spriteSheetPromises = [];
    const spriteSheetsToLoad = new Set();
    
    // Collect all sprite sheets needed
    if (gameState.entities) {
        for (const entity of gameState.entities) {
            const spriteInfo = getVariantSpriteInfo(entity.object_id, entity.variant);
            spriteSheetsToLoad.add(spriteInfo.sprite_sheet);
        }
    }
    if (gameState.consumables) {
        for (const consumable of gameState.consumables) {
            const spriteInfo = getSpriteInfo(consumable.object_id);
            spriteSheetsToLoad.add(spriteInfo.sprite_sheet);
        }
    }
    if (gameState.chests) {
        for (const chest of gameState.chests) {
            const spriteInfo = getSpriteInfo(chest.object_id, chest.is_open);
            spriteSheetsToLoad.add(spriteInfo.sprite_sheet);
        }
    }
    // Flames for burning tiles and monsters
    spriteSheetsToLoad.add(getSpriteInfo('fire_tile').sprite_sheet);
    spriteSheetsToLoad.add(getSpriteInfo('burning').sprite_sheet);
    for (const shop of gameState.shops || []) {
        spriteSheetsToLoad.add(getSpriteInfo(shop.object_id).sprite_sheet);
        for (const item of shop.items) spriteSheetsToLoad.add(getSpriteInfo(item.object_id).sprite_sheet);
    }
    if (gameState.map) {
        for (const row of gameState.map) {
            for (const tile of row) {
                if (tile && tile.tile_id) {
                    const spriteInfo = getSpriteInfo(tile.tile_id);
                    spriteSheetsToLoad.add(spriteInfo.sprite_sheet);
                }
            }
        }
    }
    
    // Load all needed sprite sheets
    for (const sheetName of spriteSheetsToLoad) {
        spriteSheetPromises.push(
            loadSpriteSheet(sheetName)
                .catch((e) => console.error(`Could not load sprite sheet "${sheetName}":`, e))
        );
    }
    
    // Wait for all sprite sheets to load before rendering
    await Promise.all(spriteSheetPromises);
    
    updateStatus();
    
    // Update health bar
    updateHealthBar();
    
    render();
    console.log('[CLIENT] handleGameStateUpdate completed successfully');
    } catch (error) {
        console.error('[CLIENT] Error in handleGameStateUpdate:', error);
        console.error('[CLIENT] Error stack:', error.stack);
        throw error;
    }
}

// Initialize WebSocket connection to this page's game (room)
let reconnectEnabled = true;
let serverId = null;  // which run of the server this page first connected to  // false once the server said we can't (or shouldn't) be in this game

function connect() {
    if (!statusDiv) {
        statusDiv = document.getElementById('status');
    }
    const s = window.Session.session;
    reconnectEnabled = true;

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const params = new URLSearchParams({ room: s.room, token: s.token });
    // Only the player creating the game says how many seats it has
    if (s.players) params.set('players', String(s.players));
    const wsUrl = `${protocol}//${window.location.host}/ws?${params}`;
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

            // The server sends the map only when it changes (on joining or a new level).
            // Every other update reuses the map we already have for that map_version.
            if (!newGameState.map) {
                if (gameState && gameState.map && gameState.map_version === newGameState.map_version) {
                    newGameState.map = gameState.map;
                } else {
                    // We missed the new map somehow: ask for the full state and keep drawing the old one
                    if (socket.readyState === WebSocket.OPEN) {
                        socket.send(JSON.stringify({ action: 'resync' }));
                    }
                    if (!gameState || !gameState.map) return;
                    newGameState.map = gameState.map;
                    newGameState.map_version = gameState.map_version;
                }
            }
            await handleGameStateUpdate(newGameState);
            window.Session.onPlayers(newGameState.players || []);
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

// Handle keyboard input with continuous movement
const keyMap = {
    'ArrowUp': 'move_up',
    'ArrowDown': 'move_down',
    'ArrowLeft': 'move_left',
    'ArrowRight': 'move_right',
    'w': 'move_up',
    's': 'move_down',
    'a': 'move_left',
    'd': 'move_right',
};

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

// An exploring step sent and not yet seen in an update: where we stood and when we sent it.
// A step that doesn't move us (opening a chest) is given up on after STEP_ACK_TIMEOUT_MS.
let stepInFlight = null;
const STEP_ACK_TIMEOUT_MS = 600;

function isOnScreen(x, y) {
    return !lastViewport || (x >= lastViewport.minX && x <= lastViewport.maxX &&
        y >= lastViewport.minY && y <= lastViewport.maxY);
}

// How close (in tiles, diagonals counting as one) a monster has to be for a dwarf to be in a
// fight. The server's AGGRO_RANGE (src/ai.rs).
const AGGRO_RANGE = 5;

// Whether the move would take us within AGGRO_RANGE of a living monster
function entersFight(action) {
    if (!gameState || !myPlayerId) return false;
    const me = gameState.entities.find(e => e.id === myPlayerId);
    if (!me) return false;
    const [dx, dy] = { move_up: [0, -1], move_down: [0, 1], move_left: [-1, 0], move_right: [1, 0] }[action] || [0, 0];
    const x = me.x + dx, y = me.y + dy;
    return gameState.entities.some(e => e.controller === 'AI' && e.current_health > 0 &&
        Math.max(Math.abs(e.x - x), Math.abs(e.y - y)) <= AGGRO_RANGE);
}

// True if the move would walk into a wall, the map edge or a teammate. Those don't use up
// the turn on the server, so there's no point sending them.
function isBlockedMove(action) {
    if (!gameState || !gameState.map || !myPlayerId) return false;
    const me = gameState.entities.find(e => e.id === myPlayerId);
    if (!me) return false;
    const [dx, dy] = { move_up: [0, -1], move_down: [0, 1], move_left: [-1, 0], move_right: [1, 0] }[action] || [0, 0];
    const x = me.x + dx, y = me.y + dy;
    if (y < 0 || y >= gameState.height || x < 0 || x >= gameState.width) return true;
    if (!gameState.map[y][x].walkable) return true;
    return gameState.entities.some(e => e.controller === 'Player' && e.id !== myPlayerId && e.x === x && e.y === y);
}

// The key hint under the game: how to move, or, while the shop menu is open, how to choose,
// buy and leave. Kept outside the game view so it never covers anything.
function updateControlsHint() {
    const el = document.getElementById('controls');
    if (!el) return;
    const key = k => `<kbd>${k}</kbd>`;
    const shop = window.ShopMenu.hint(gameState, myPlayerId);
    let html;
    if (!shop) {
        html = `<span class="group">${key('W')}${key('A')}${key('S')}${key('D')} or arrows to move</span>`;
    } else {
        const buy = shop.canBuy
            ? `<span class="group">${key('W')} Buy</span>`
            : `<span class="group"><span class="unavailable">${key('W')} Buy</span> <span class="need">need ${shop.missing} more gold</span></span>`;
        html = `<span class="group">${key('A')}${key('D')} Choose</span>${buy}<span class="group">${key('S')} Leave</span>`;
    }
    html += `<span class="group">${key('M')} ${window.Sound.isMuted() ? 'Sound on' : 'Mute'}</span>`;
    if (el.dataset.html === html) return;  // redrawn 8 times a second; only touch the page on a change
    el.dataset.html = html;
    el.innerHTML = html;
    el.classList.toggle('shopping', !!shop);
}

// The unsold shop the move would bump into, if any
function shopInTheWay(action) {
    if (!gameState || !myPlayerId) return null;
    const me = gameState.entities.find(e => e.id === myPlayerId);
    if (!me) return null;
    const [dx, dy] = { move_up: [0, -1], move_down: [0, 1], move_left: [-1, 0], move_right: [1, 0] }[action] || [0, 0];
    return (gameState.shops || []).find(s => !s.sold && s.x === me.x + dx && s.y === me.y + dy) || null;
}

function sendMovementCommand() {
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    if (window.LevelFlow.busy()) return;  // the card between levels is up
    if (keysPressed.size === 0) return;
    
    // Check if it's the player's turn
    if (gameState && !gameState.is_my_turn) {
        // Not player's turn, don't send movement
        return;
    }
    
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
            const mapped = keyMap[key] || keyMap[key.toLowerCase()];
            if (mapped) {
                action = mapped;
                break;
            }
        }
    }
    
    // Bumping into a vending machine opens its menu instead of moving
    const shop = action && shopInTheWay(action);
    if (shop) {
        window.ShopMenu.open(shop);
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
                if (!queued || !ws || ws.readyState !== WebSocket.OPEN) return;
                if (!gameState || !gameState.is_my_turn || isBlockedMove(queued)) return;
                ws.send(JSON.stringify({ action: queued, confirm_stairs: null, confirm_restart: null }));
                stopMovementInterval();
                keysPressed.clear();
            }, wait);
        }
        return;
    }
    
    if (action) {
        const fighting = inFight();
        // Exploring, one step at a time: the next waits until the server has moved us, so
        // what we know of where we stand (and how close the monsters are) is never behind
        if (!fighting && stepInFlight && performance.now() - stepInFlight.at < STEP_ACK_TIMEOUT_MS) return;
        ws.send(JSON.stringify({ action, confirm_stairs: null, confirm_restart: null }));
        const me = gameState && gameState.entities.find(e => e.id === myPlayerId);
        stepInFlight = !fighting && me ? { x: me.x, y: me.y, at: performance.now() } : null;
        // In a fight, one move per key press: wait for the round. Exploring, a held key keeps
        // walking, one step every MOVEMENT_DELAY, until a step brings a monster within range:
        // stop there rather than wait for the server to say so.
        if (fighting || entersFight(action)) {
            stopMovementInterval();
            keysPressed.clear();
        }
    }
}

function startMovementInterval() {
    if (movementInterval) return; // Already running
    
    // Check if it's still our turn before starting
    if (gameState && !gameState.is_my_turn) {
        return; // Not our turn, don't start
    }
    
    // Send first command immediately
    sendMovementCommand();
    
    // Then send commands at regular intervals (only if still our turn)
    movementInterval = setInterval(() => {
        // Check again before each command
        if (gameState && !gameState.is_my_turn) {
            stopMovementInterval();
            keysPressed.clear();
            return;
        }
        sendMovementCommand();
    }, MOVEMENT_DELAY);
}

function stopMovementInterval() {
    if (movementInterval) {
        clearInterval(movementInterval);
        movementInterval = null;
    }
}

function setupInputHandlers() {
    const keysFromMenu = new Set();  // keys pressed while the shop menu was open, until let go
    document.addEventListener('keydown', (e) => {
        // Typing in a text box (the room code) is not moving
        if (e.target && e.target.tagName === 'INPUT') return;
        // M turns the sound on and off, whatever else is open
        if ((e.key || '').toLowerCase() === 'm' && !e.metaKey && !e.ctrlKey && !e.altKey) {
            if (!e.repeat) {
                window.Sound.toggleMuted();
                updateControlsHint();
            }
            e.preventDefault();
            return;
        }
        // The stairs prompt, the card between levels and the victory screen come first
        if (window.LevelFlow.handleKey(e)) {
            e.preventDefault();
            stopMovementInterval();
            keysPressed.clear();
            return;
        }
        // A key pressed in the shop menu (S to leave, say) doesn't walk once the menu closes,
        // even while it's still held
        if (keysFromMenu.has(e.key) && !window.ShopMenu.isOpen()) return;
        // While the shop menu is open, it has the controls and the game waits
        if (window.ShopMenu.isOpen()) keysFromMenu.add(e.key);
        if (window.ShopMenu.handleKey(e, gameState, myPlayerId, (slot) => {
            if (ws && ws.readyState === WebSocket.OPEN) {
                ws.send(JSON.stringify({ action: 'buy', slot, confirm_stairs: null, confirm_restart: null }));
            }
        })) {
            e.preventDefault();
            render();
            return;
        }
        // Ignore if key is already pressed
        if (keysPressed.has(e.key)) return;
        
        // Only handle movement keys
        if (!keyMap[e.key] && !keyMap[e.key.toLowerCase()]) return;
        
        // Check if it's the player's turn
        if (gameState && !gameState.is_my_turn) {
            // Not player's turn, ignore input
            return;
        }
        
        keysPressed.add(e.key);
        
        // Start continuous movement if this is the first key
        if (keysPressed.size === 1) {
            startMovementInterval();
        }
    });
    
    document.addEventListener('keyup', (e) => {
        keysPressed.delete(e.key);
        keysFromMenu.delete(e.key);
        
        // Stop continuous movement if no keys are pressed
        if (keysPressed.size === 0) {
            stopMovementInterval();
        }
    });
}

// Initialize the game
function init() {
    statusDiv = document.getElementById('status');
    
    // Initialize console
    if (window.GameConsole) {
        window.GameConsole.init();
    }
    
    // Each blow's sound lands with it
    window.HitEffects.setOnBlow((m, at) => window.Sound.play(blowSound(m), at));

    // Initial render to show placeholder
    render();
    updateControlsHint();
    
    // Initialize WebGL lighting overlay (on separate canvas)
    const lightingCanvas = document.getElementById('lightingOverlay');
    if (lightingCanvas) {
        // Match the main canvas size
        lightingCanvas.width = VIEW_PX;
        lightingCanvas.height = VIEW_PX;
        try {
            webglLighting = new WebGLLighting(lightingCanvas);
            console.log('[Client] WebGL lighting initialized');
        } catch (error) {
            console.warn('[Client] WebGL lighting not available:', error);
        }
    }
    
    // Load default sprite sheet and start connection
    loadDefaultSpriteSheet();
    setupInputHandlers();
    window.Session.setupInvite();
    window.LevelFlow.init((command) => {
        if (ws && ws.readyState === WebSocket.OPEN) {
            ws.send(JSON.stringify({ confirm_stairs: null, confirm_restart: null, ...command }));
        }
    });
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

// Export for use in HTML (if needed)
if (typeof module !== 'undefined' && module.exports) {
    module.exports = { render, loadDefaultSpriteSheet, loadSpriteSheet, getSpriteSheet, init, connect };
}

