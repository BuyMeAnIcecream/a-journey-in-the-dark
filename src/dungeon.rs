use rand::seq::SliceRandom;
use rand::Rng;
use crate::tile::Tile;
use crate::game_object::GameObject;

mod formal;
pub use formal::Planting;

#[derive(Clone)]
pub struct Room {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Room {
    fn center(&self) -> (usize, usize) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }

    /// Whether (x, y) is inside the room's rectangle
    pub fn contains(&self, x: usize, y: usize) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// The top left square of a landmark in the middle of `room`
fn landmark_spot(landmark: &GameObject, room: &Room) -> (usize, usize) {
    let ((cx, cy), (w, d)) = (room.center(), footprint(landmark));
    (cx.saturating_sub(w / 2), cy.saturating_sub(d / 2))
}

/// Whether a pattern with its top left on (x, y) lies square on the floor's slabs: the square
/// one across and one down is a slab's top left (see `flagstone` in client/game.js)
pub fn on_the_slabs(x: usize, y: usize) -> bool {
    let (slab_x, slab_y) = (x + 1, y + 1);
    slab_y % 2 == 0 && (slab_x + slab_y / 2) % 2 == 0
}

/// The squares a monument stands on, or a pattern covers: (across, rows)
fn footprint(monument: &GameObject) -> (usize, usize) {
    (monument.width.unwrap_or(1) as usize, monument.depth.unwrap_or(1) as usize)
}

/// How a depth's rooms are joined (`extra_corridors` and `wide_corridor_percent` in a level
/// of game_config.toml).
#[derive(Clone, Copy, Debug)]
pub struct Corridors {
    /// Corridors added once every room is reachable, so there's a way round instead of
    /// walking back down the corridor you came by
    pub extra: u32,
    /// Chance in percent that a corridor is two squares wide, room for dwarves to pass
    pub wide_percent: u32,
}

impl Default for Corridors {
    fn default() -> Self {
        Self { extra: 2, wide_percent: 33 }
    }
}

#[derive(Clone)]
pub struct Dungeon {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Vec<Tile>>,
    pub rooms: Vec<Room>,
    /// Floor squares something solid stands on (a closed chest, an unsold shop), which nobody
    /// can walk onto. Players bump into them to use them; monsters go around.
    pub blocked: std::collections::HashSet<(usize, usize)>,
    /// Alcoves still sealed behind a cracked wall. Until a dwarf punches through, they are
    /// solid rock on the map, so nobody can see in.
    pub secrets: Vec<SecretRoom>,
    /// Brambles a monster grew (see `ai::special`). Nobody can walk through them, but a dwarf can
    /// cut one down, and a stone or a seed goes over.
    pub brambles: Vec<Bramble>,
}

/// A square of brambles, and how many more rounds before it wilts
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Bramble {
    pub x: usize,
    pub y: usize,
    pub rounds: u32,
}

/// An alcove dug out of the rock but not yet open: `wall` is the cracked square between it and
/// its corridor, `squares` the rest of it, `look` the floor it will have, and `contents` what
/// waits in its `middle` (an object id) once it is open.
#[derive(Clone, Debug)]
pub struct SecretRoom {
    pub wall: (usize, usize),
    pub squares: Vec<(usize, usize)>,
    pub middle: (usize, usize),
    pub contents: Option<String>,
    look: Tile,
}

impl Dungeon {
    /// Solid `wall` with rooms and corridors cut in it, each floor square one of `floors` (at
    /// least one) at random
    pub fn new_with_room_count(width: usize, height: usize, (wall, floors): (Tile, Vec<Tile>), min_rooms: u32, max_rooms: u32, corridors: Corridors) -> Self {
        let mut tiles = vec![vec![wall; width]; height];
        let rooms = Self::generate_rooms(&mut tiles, width, height, &floors, min_rooms, max_rooms);
        let mut rng = rand::thread_rng();
        for (a, b) in plan_links(&rooms, corridors.extra as usize) {
            let wide = rng.gen_ratio(corridors.wide_percent.min(100), 100);
            carve_corridor(&mut tiles, rooms[a].center(), rooms[b].center(), wide, &floors);
        }
        Self { width, height, tiles, rooms, blocked: std::collections::HashSet::new(), secrets: Vec::new(), brambles: Vec::new() }
    }

    fn generate_rooms(tiles: &mut [Vec<Tile>], width: usize, height: usize, floors: &[Tile], min_rooms: u32, max_rooms: u32) -> Vec<Room> {
        let mut rng = rand::thread_rng();
        // Generate rooms based on level config
        let num_rooms = rng.gen_range(min_rooms..=max_rooms) as usize;
        let mut rooms: Vec<Room> = Vec::new();
        const MAX_ATTEMPTS: usize = 200; // Limit attempts to avoid infinite loops

        // Generate rooms with varied sizes (some bigger) and place them closer together
        let mut attempts = 0;
        while rooms.len() < num_rooms && attempts < MAX_ATTEMPTS {
            attempts += 1;
            
            // Vary room sizes: 30% chance for large rooms (10-15), 70% for normal (5-10)
            let (room_width, room_height) = if rng.gen_bool(0.3) {
                // Large room
                (rng.gen_range(10..=15), rng.gen_range(10..=15))
            } else {
                // Normal room
                (rng.gen_range(5..=10), rng.gen_range(5..=10))
            };
            
            // Prefer placing rooms near existing rooms for tighter clusters
            let (x, y) = if !rooms.is_empty() && rng.gen_bool(0.6) {
                // 60% chance to place near an existing room
                let anchor_room = &rooms[rng.gen_range(0..rooms.len())];
                let offset_range = 15; // Max distance from anchor room
                let base_x = anchor_room.x as i32 + (anchor_room.width as i32 / 2) - (room_width as i32 / 2);
                let base_y = anchor_room.y as i32 + (anchor_room.height as i32 / 2) - (room_height as i32 / 2);
                let offset_x = rng.gen_range(-offset_range..=offset_range);
                let offset_y = rng.gen_range(-offset_range..=offset_range);
                let x = (base_x + offset_x).max(1).min((width - room_width - 1) as i32) as usize;
                let y = (base_y + offset_y).max(1).min((height - room_height - 1) as i32) as usize;
                (x, y)
            } else {
                // 40% chance for random placement
                (rng.gen_range(1..(width - room_width - 1)), rng.gen_range(1..(height - room_height - 1)))
            };

            let room = Room {
                x,
                y,
                width: room_width,
                height: room_height,
            };
            
            // Rooms keep at least a 1-square gap between them, for corridors
            let min_gap = 1;
            let overlaps = rooms.iter().any(|other| {
                let close_x = x + room_width + min_gap >= other.x && other.x + other.width + min_gap >= x;
                let close_y = y + room_height + min_gap >= other.y && other.y + other.height + min_gap >= y;
                close_x && close_y
            });

            if !overlaps {
                // An oval room
                let center_x = x as f32 + room_width as f32 / 2.0;
                let center_y = y as f32 + room_height as f32 / 2.0;
                let radius_x = room_width as f32 / 2.0;
                let radius_y = room_height as f32 / 2.0;
                for dy in 0..room_height {
                    for dx in 0..room_width {
                        let dx_norm = (x as f32 + dx as f32 + 0.5 - center_x) / radius_x;
                        let dy_norm = (y as f32 + dy as f32 + 0.5 - center_y) / radius_y;
                        if dx_norm * dx_norm + dy_norm * dy_norm <= 1.0 {
                            tiles[y + dy][x + dx] = random_floor(floors);
                        }
                    }
                }
                rooms.push(room);
            }
        }
        rooms
    }

    /// Where players start: the first floor square, reading row by row from the top left.
    /// The map generator keeps monsters off it and puts the stairs as far from it as it can.
    pub fn start(&self) -> (usize, usize) {
        (0..self.height)
            .flat_map(|y| (0..self.width).map(move |x| (x, y)))
            .find(|&(x, y)| self.tiles[y][x].walkable)
            .unwrap_or((1, 1))
    }

    /// Up to `count` sealed alcoves (see `secrets`): a short passage off the side of a corridor
    /// into solid rock that opens into a small round cave, so something can wait in it for a
    /// dwarf who notices the cracked wall. The passage's first square, the one beside the
    /// corridor, is that wall. Each is rock all round, its middle at least `ALCOVE_SPACING` from
    /// the others, and none comes before the start (see `start`), so the start stays where it
    /// was. Nothing is dug until one is opened (`open_secret`). Fewer where the corridors have no
    /// room for more.
    pub fn seal_alcoves(&mut self, count: usize) {
        let mut rng = rand::thread_rng();
        let start = self.start();
        let mut plans: Vec<Alcove> = (1..self.height - 1)
            .flat_map(|y| (1..self.width - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.tiles[y][x].walkable && !self.near_room(x, y))
            .flat_map(|from| [(0, -1), (0, 1), (-1, 0), (1, 0)].map(|dir| Alcove {
                from,
                dir,
                neck: rng.gen_range(1..=2),
                radius: rng.gen_range(2..=3),
            }))
            .collect();
        plans.shuffle(&mut rng);

        for alcove in plans {
            if self.secrets.len() >= count {
                break;
            }
            let Some(room) = self.sealed(&alcove) else { continue };
            let spaced = self.secrets.iter().all(|s| s.middle.0.abs_diff(room.middle.0).max(s.middle.1.abs_diff(room.middle.1)) >= ALCOVE_SPACING);
            let after_start = room.squares.iter().all(|&(x, y)| (y, x) > (start.1, start.0));
            if spaced && after_start {
                self.secrets.push(room);
            }
        }
    }

    /// One small sealed alcove off floor square `from`, going `dir` ((0, -1) is up), if the
    /// rock there has room for it. For the test room, which shows one off each side.
    pub fn seal_alcove(&mut self, from: (usize, usize), dir: (i64, i64)) -> bool {
        let room = self.sealed(&Alcove { from, dir, neck: 1, radius: 2 });
        room.map(|room| self.secrets.push(room)).is_some()
    }

    /// `alcove` as a sealed room, if it fits in the rock
    fn sealed(&self, alcove: &Alcove) -> Option<SecretRoom> {
        let mut squares = self.room_for(alcove)?;
        let (middle, wall) = (alcove.square(alcove.middle(), 0)?, alcove.square(1, 0)?);
        squares.retain(|&s| s != wall);
        let look = self.tiles[alcove.from.1][alcove.from.0].clone();
        Some(SecretRoom { wall, squares, middle, contents: None, look })
    }

    /// The sealed alcove whose cracked wall is on (x, y), if any
    pub fn secret_at(&self, x: usize, y: usize) -> Option<usize> {
        self.secrets.iter().position(|s| s.wall == (x, y))
    }

    /// Break open sealed alcove `i`: its wall and everything behind it become floor like the
    /// corridor's. Returns it, for whatever waits inside.
    pub fn open_secret(&mut self, i: usize) -> SecretRoom {
        let room = self.secrets.remove(i);
        for &(x, y) in room.squares.iter().chain([&room.wall]) {
            self.tiles[y][x] = room.look.clone();
            self.tiles[y][x].randomize_sprite();
        }
        room
    }

    /// Whether (x, y) is in or right beside a room's rectangle: alcoves open off corridors only
    fn near_room(&self, x: usize, y: usize) -> bool {
        self.rooms.iter().any(|r| x + 1 >= r.x && x <= r.x + r.width && y + 1 >= r.y && y <= r.y + r.height)
    }

    /// The squares `alcove` would take, if they and every square around them (but the corridor
    /// it opens off) are solid rock inside the map. None if it doesn't fit.
    fn room_for(&self, alcove: &Alcove) -> Option<Vec<(usize, usize)>> {
        let shape = alcove.shape();
        let rock = |k: i64, side: i64| {
            alcove.square(k, side).is_some_and(|(x, y)| x < self.width && y < self.height && !self.tiles[y][x].walkable)
        };
        for &(k, side) in &shape {
            for (dk, ds) in (-1..=1).flat_map(|dk| (-1..=1).map(move |ds| (dk, ds))) {
                let (nk, ns) = (k + dk, side + ds);
                if nk > 0 && !rock(nk, ns) && !shape.contains(&(nk, ns)) {
                    return None;
                }
            }
            if !rock(k, side) {
                return None;
            }
        }
        shape.iter().map(|&(k, side)| alcove.square(k, side)).collect()
    }

    /// Grows `decor` (the glowing fungus) on room floor along the walls: each room floor square
    /// with a wall beside it gets it, with a chance of `percent`. It is still floor, walked over
    /// like any other; it only looks different and gives light.
    pub fn grow_along_walls(&mut self, decor: &GameObject, percent: u32) {
        let mut rng = rand::thread_rng();
        let spots: Vec<(usize, usize)> = self.rooms.iter()
            .flat_map(|r| (r.y..r.y + r.height).flat_map(move |y| (r.x..r.x + r.width).map(move |x| (x, y))))
            .filter(|&(x, y)| self.tiles[y][x].walkable && self.beside_wall(x, y))
            .collect();
        for (x, y) in spots {
            if rng.gen_ratio(percent.min(100), 100) {
                self.tiles[y][x] = Tile::from(decor);
            }
        }
    }

    /// Raises monuments: `landmark`, if given, in the middle of the biggest room with the space
    /// for it, and a pair of pillars (each one of `pillars` at random, whole or broken) either
    /// side of the middle of `pillar_percent` of the other rooms. A monument is solid over its `width` by
    /// `depth` squares, so you fight around it, and has floor all round it: it never touches a
    /// wall, a doorway or another monument, so every floor square stays reachable. A room
    /// without the space gets none, so only big rooms have them.
    pub fn raise_monuments(&mut self, landmark: Option<&GameObject>, pillars: &[&GameObject], pillar_percent: u32) {
        let mut rng = rand::thread_rng();
        let mut rooms = self.rooms.clone();
        rooms.shuffle(&mut rng);
        // The shuffle settles which of two equally big rooms gets it
        rooms.sort_by_key(|room| std::cmp::Reverse(room.width * room.height));
        let landmark_room = landmark.and_then(|landmark| {
            rooms.iter().position(|room| {
                let (x, y) = landmark_spot(landmark, room);
                self.raise(landmark, x, y)
            })
        });
        for (i, room) in rooms.into_iter().enumerate() {
            let (cx, cy) = room.center();
            if Some(i) != landmark_room && !pillars.is_empty() && rng.gen_ratio(pillar_percent.min(100), 100) {
                // Each pillar's near edge two squares from the middle: three squares of floor
                // run between the pair, a way through the hall
                for left in [true, false] {
                    let pillar = pillars.choose(&mut rng).unwrap();
                    let (w, d) = footprint(pillar);
                    let x = if left { (cx + 1).checked_sub(2 + w) } else { Some(cx + 2) };
                    if let Some(x) = x {
                        self.raise(pillar, x, cy.saturating_sub(d / 2));
                    }
                }
            }
        }
    }

    /// Scatters `decor` (the fungus sprigs) on room floor touching what `grown_id` (the fungus)
    /// grew on, even only at a corner: each such square gets it with a chance of `percent`. Like
    /// the fungus, it never grows in a doorway or a corridor, and it is floor all the same.
    pub fn scatter_around(&mut self, grown_id: &str, decor: &crate::game_object::GameObject, percent: u32) {
        let mut rng = rand::thread_rng();
        let touches = |x: usize, y: usize| (y.saturating_sub(1)..=y + 1)
            .any(|ny| (x.saturating_sub(1)..=x + 1).any(|nx| {
                self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.tile_id == grown_id)
            }));
        let spots: Vec<(usize, usize)> = self.rooms.iter()
            .flat_map(|r| (r.y..r.y + r.height).flat_map(move |y| (r.x..r.x + r.width).map(move |x| (r, x, y))))
            .filter(|&(r, x, y)| {
                let tile = &self.tiles[y][x];
                tile.walkable && tile.tile_id != grown_id && !self.in_doorway(r, x, y) && touches(x, y)
            })
            .map(|(_, x, y)| (x, y))
            .collect();
        for (x, y) in spots {
            if rng.gen_ratio(percent.min(100), 100) {
                self.tiles[y][x] = Tile::from(decor);
            }
        }
    }

    /// Grows a giant tree (one of `giants` at random) in a room with a chance of `percent` each,
    /// one at most, so a depth has a few for landmarks. It stands like a monument with floor all
    /// round, near the room's edge if there is space, so it never walls anything off.
    pub fn plant_giants(&mut self, giants: &[&GameObject], percent: u32) {
        let mut rng = rand::thread_rng();
        for room in self.rooms.clone() {
            let Some(giant) = giants.choose(&mut rng) else { return };
            if !rng.gen_ratio(percent.min(100), 100) {
                continue;
            }
            let mut spots: Vec<(usize, usize)> = (room.y..room.y + room.height)
                .flat_map(|y| (room.x..room.x + room.width).map(move |x| (x, y)))
                .collect();
            spots.shuffle(&mut rng);
            // Spots by the walls first: a giant in the middle of a hall is in everyone's way
            spots.sort_by_key(|&(x, y)| !self.near_solid(x, y));
            spots.into_iter().find(|&(x, y)| self.raise(giant, x, y));
        }
    }

    /// Plants `trees` (each one of them at random) on room floor: each square gets one with a
    /// chance of `percent`, half that away from the walls (see `near_solid`), so a room's edges
    /// and the stone round its monuments grow thickest. A tree stands like a monument on a square
    /// with floor all round it, so it never touches a wall, a doorway, a corridor or another tree,
    /// and every floor square, the stairs' included, stays reachable. One with a crown wider than
    /// its trunk also keeps its distance from anything else that stands in a room.
    pub fn plant_trees(&mut self, trees: &[&GameObject], percent: u32) {
        let mut rng = rand::thread_rng();
        let mut spots = self.room_squares();
        spots.shuffle(&mut rng);
        for (x, y) in spots {
            if let Some(tree) = trees.choose(&mut rng) {
                if tree.picture_width.is_some_and(|across| self.stands_near(x, y, across as usize)) {
                    continue;
                }
                let chance = if self.near_solid(x, y) { percent.min(100) } else { percent.min(100) / 2 };
                if rng.gen_ratio(chance, 100) {
                    self.raise(tree, x, y);
                }
            }
        }
    }

    /// Lays one of `patterns` at random on the floor of a room, with a chance of `percent` each:
    /// roots, a ring of leaves. It is floor, walked over like any other, and covers its `width`
    /// by `depth` squares, all of them room floor that `bare` says nothing grows on. Its second
    /// square across and down is a flagstone's top left one (the client lays those two by two,
    /// every other row shifted by a square), so roots drawn along the joints follow them.
    pub fn lay_patterns(&mut self, patterns: &[&GameObject], percent: u32, bare: impl Fn(&Tile) -> bool) {
        let mut rng = rand::thread_rng();
        for room in self.rooms.clone() {
            let Some(pattern) = patterns.choose(&mut rng) else { return };
            if !rng.gen_ratio(percent.min(100), 100) {
                continue;
            }
            let (w, d) = footprint(pattern);
            let mut spots: Vec<(usize, usize)> = (room.y..(room.y + room.height + 1).saturating_sub(d))
                .flat_map(|y| (room.x..(room.x + room.width + 1).saturating_sub(w)).map(move |x| (x, y)))
                .filter(|&(x, y)| on_the_slabs(x, y))
                .collect();
            spots.shuffle(&mut rng);
            spots.into_iter().find(|&(x, y)| self.lay(pattern, x, y, &bare));
        }
    }

    /// Lays `pattern` with its top left on (x, y) if every square it covers is `bare`, and none
    /// of the same lies right beside it (they'd run into one). Whether it lies there now.
    pub fn lay(&mut self, pattern: &GameObject, x: usize, y: usize, bare: impl Fn(&Tile) -> bool) -> bool {
        let (w, d) = footprint(pattern);
        let clear = (y..y + d).all(|ny| (x..x + w).all(|nx| {
            self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.walkable && bare(t))
        }));
        let another = (y.saturating_sub(1)..=y + d).any(|ny| (x.saturating_sub(1)..=x + w).any(|nx| {
            self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.tile_id == pattern.id)
        }));
        if clear && !another {
            for row in &mut self.tiles[y..y + d] {
                row[x..x + w].fill(Tile::from(pattern));
            }
        }
        clear && !another
    }

    /// Grows `bushes` (each one of them at random) on room floor that `bare` says nothing grows
    /// on yet, near something solid (see `near_solid`), with a chance of `percent`. Out in the
    /// open none grow, so a hall's middle is bare stone that's easy to read and to fight in.
    /// Bushes are walked through like floor and never grow in a doorway. One that leans over the
    /// squares beside it (`picture_width`) needs floor on both sides and nothing growing round it.
    pub fn grow_bushes(&mut self, bushes: &[&GameObject], percent: u32, bare: impl Fn(&Tile) -> bool) {
        let mut rng = rand::thread_rng();
        for (x, y) in self.room_squares() {
            let tile = &self.tiles[y][x];
            if !tile.walkable || !bare(tile) || !self.near_solid(x, y)
                || self.rooms.iter().any(|r| r.contains(x, y) && self.in_doorway(r, x, y)) {
                continue;
            }
            if let Some(bush) = bushes.choose(&mut rng) {
                let room_for_it = bush.picture_width.is_none() || self.open_round(x, y, &bare);
                if room_for_it && rng.gen_ratio(percent.min(100), 100) {
                    self.tiles[y][x] = Tile::from(*bush);
                }
            }
        }
    }

    /// Whether (x, y) has floor on both sides and nothing growing on any floor square round it
    fn open_round(&self, x: usize, y: usize, bare: impl Fn(&Tile) -> bool) -> bool {
        let at = |nx: usize, ny: usize| self.tiles.get(ny).and_then(|row| row.get(nx));
        let floor = |nx: usize| at(nx, y).is_some_and(|t| t.walkable);
        x > 0 && y > 0 && floor(x - 1) && floor(x + 1)
            && (y - 1..=y + 1).all(|ny| (x - 1..=x + 1).all(|nx| at(nx, ny).is_none_or(|t| !t.walkable || bare(t))))
    }

    /// Whether something stands in a room (a monument, a tree) less than `across` squares to
    /// the side of (x, y) and less than that up or down: two wide crowns there would tangle.
    fn stands_near(&self, x: usize, y: usize, across: usize) -> bool {
        let rock = &self.tiles[0][0].tile_id;  // the map's corner is never dug out
        (y.saturating_sub(across - 1)..y + across).any(|ny| (x.saturating_sub(across - 1)..x + across).any(|nx| {
            self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| !t.walkable && t.tile_id != *rock)
        }))
    }

    /// Every square of every room, once each
    fn room_squares(&self) -> Vec<(usize, usize)> {
        let mut squares: Vec<(usize, usize)> = self.rooms.iter()
            .flat_map(|r| (r.y..r.y + r.height).flat_map(move |y| (r.x..r.x + r.width).map(move |x| (x, y))))
            .filter(|&(x, y)| x < self.width && y < self.height)
            .collect();
        squares.sort_unstable();
        squares.dedup();
        squares
    }

    /// Whether (x, y) is within two squares of something solid (a wall, a monument, a tree):
    /// plants crowd there and leave the middle of a hall for fighting in
    fn near_solid(&self, x: usize, y: usize) -> bool {
        let solid = |nx: usize, ny: usize| self.tiles.get(ny).and_then(|row| row.get(nx)).is_none_or(|t| !t.walkable);
        (y.saturating_sub(2)..=y + 2).any(|ny| (x.saturating_sub(2)..=x + 2).any(|nx| solid(nx, ny)))
    }

    /// Stands `monument` with its top left on (x, y) if it and every square round it are floor.
    /// Whether it stood.
    pub fn raise(&mut self, monument: &GameObject, x: usize, y: usize) -> bool {
        let (w, d) = footprint(monument);
        let clear = self.stands_clear(monument, x, y);
        if clear {
            for row in &mut self.tiles[y..y + d] {
                row[x..x + w].fill(Tile::from(monument));
            }
        }
        clear
    }

    /// Whether `monument` with its top left on (x, y) would stand on floor with floor all round
    fn stands_clear(&self, monument: &GameObject, x: usize, y: usize) -> bool {
        let (w, d) = footprint(monument);
        let floor = |nx: usize, ny: usize| self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.walkable);
        x > 0 && y > 0 && (y - 1..=y + d).all(|ny| (x - 1..=x + w).all(|nx| floor(nx, ny)))
    }

    /// Whether (x, y), a square of `room`, opens onto floor outside the room: where a corridor
    /// leaves it
    fn in_doorway(&self, room: &Room, x: usize, y: usize) -> bool {
        let inside = |x: usize, y: usize| (room.x..room.x + room.width).contains(&x) && (room.y..room.y + room.height).contains(&y);
        let open = |x: Option<usize>, y: Option<usize>| match (x, y) {
            (Some(x), Some(y)) if x < self.width && y < self.height => !inside(x, y) && self.tiles[y][x].walkable,
            _ => false,
        };
        open(x.checked_sub(1), Some(y)) || open(Some(x + 1), Some(y))
            || open(Some(x), y.checked_sub(1)) || open(Some(x), Some(y + 1))
    }

    /// Whether a wall (or the map's edge) is right above, below or beside (x, y)
    fn beside_wall(&self, x: usize, y: usize) -> bool {
        let solid = |x: Option<usize>, y: Option<usize>| match (x, y) {
            (Some(x), Some(y)) if x < self.width && y < self.height => !self.tiles[y][x].walkable,
            _ => true,
        };
        solid(x.checked_sub(1), Some(y)) || solid(Some(x + 1), Some(y))
            || solid(Some(x), y.checked_sub(1)) || solid(Some(x), Some(y + 1))
    }

    pub fn is_walkable(&self, x: usize, y: usize) -> bool {
        self.is_open(x, y) && !self.brambles.iter().any(|b| (b.x, b.y) == (x, y))
    }

    /// Whether (x, y) is floor with nothing on it taller than brambles: what's thrown gets across
    pub fn is_open(&self, x: usize, y: usize) -> bool {
        if y >= self.height || x >= self.width {
            return false;
        }
        self.tiles[y][x].walkable && !self.blocked.contains(&(x, y))
    }
}

/// The squares a straight line from `a` to `b` passes over, not counting either end
pub fn squares_between(a: (usize, usize), b: (usize, usize)) -> Vec<(usize, usize)> {
    let (x0, y0) = (a.0 as i64, a.1 as i64);
    let (x1, y1) = (b.0 as i64, b.1 as i64);
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    let mut squares = Vec::new();
    while (x, y) != (x1, y1) {
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
        if (x, y) != (x1, y1) {
            squares.push((x as usize, y as usize));
        }
    }
    squares
}

/// The fewest squares (counting diagonals as one) between the middles of two alcoves, so
/// they're spread along the corridors rather than bunched up
const ALCOVE_SPACING: usize = 12;

/// A pocket dug from corridor square `from` in direction `dir`: a passage `neck` squares long,
/// then a round cave `radius` squares from its middle to its edge
struct Alcove {
    from: (usize, usize),
    dir: (i64, i64),
    neck: i64,
    radius: i64,
}

impl Alcove {
    /// How deep the cave's middle is, counted from the corridor
    fn middle(&self) -> i64 {
        self.neck + self.radius + 1
    }

    /// Every square of the pocket, as (how deep, how far to the side)
    fn shape(&self) -> Vec<(i64, i64)> {
        let r = self.radius;
        let neck = (1..=self.neck).map(|k| (k, 0));
        // Round: within the radius, plus a little so the edges aren't flat
        let cave = (-r..=r).flat_map(|a| (-r..=r).map(move |b| (a, b)))
            .filter(move |&(a, b)| a * a + b * b <= r * r + 1)
            .map(|(a, b)| (self.middle() + a, b));
        neck.chain(cave).collect()
    }

    /// The square `k` deep into the pocket and `side` squares across from its middle line
    fn square(&self, k: i64, side: i64) -> Option<(usize, usize)> {
        let (dx, dy) = self.dir;
        let x = self.from.0 as i64 + dx * k + dy * side;
        let y = self.from.1 as i64 + dy * k + dx * side;
        Some((usize::try_from(x).ok()?, usize::try_from(y).ok()?))
    }
}

/// A floor square in one of the floor looks, picked at random
fn random_floor(floors: &[Tile]) -> Tile {
    let mut tile = floors.choose(&mut rand::thread_rng()).expect("at least one floor look").clone();
    tile.randomize_sprite();
    tile
}

/// Which rooms get a corridor between them. First a tree that reaches every room by the
/// shortest corridors. Then `extra` more, each between the two rooms whose walk round is
/// longest compared to the straight way, which tends to be neighbours the tree didn't join.
fn plan_links(rooms: &[Room], extra: usize) -> Vec<(usize, usize)> {
    let n = rooms.len();
    let straight = |a: usize, b: usize| {
        let ((ax, ay), (bx, by)) = (rooms[a].center(), rooms[b].center());
        ax.abs_diff(bx) + ay.abs_diff(by)
    };
    let mut pairs: Vec<(usize, usize)> = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b))).collect();
    pairs.sort_by_key(|&(a, b)| straight(a, b));

    // The tree: the shortest pair that joins two parts not yet joined, until all are one
    let mut group: Vec<usize> = (0..n).collect();
    let mut links = Vec::new();
    for &(a, b) in &pairs {
        let (ga, gb) = (group[a], group[b]);
        if ga != gb {
            group.iter_mut().filter(|g| **g == gb).for_each(|g| *g = ga);
            links.push((a, b));
        }
    }

    for _ in 0..extra {
        let walk = walking_distances(n, &links, straight);
        let best = pairs
            .iter()
            .filter(|&&(a, b)| walk[a][b] > straight(a, b))
            .max_by(|&&(a, b), &&(c, d)| (walk[a][b] * straight(c, d)).cmp(&(walk[c][d] * straight(a, b))));
        match best {
            Some(&pair) => links.push(pair),
            None => break,
        }
    }
    links
}

/// How far it is from each room to each other along the corridors in `links`
fn walking_distances(n: usize, links: &[(usize, usize)], straight: impl Fn(usize, usize) -> usize) -> Vec<Vec<usize>> {
    let far = usize::MAX / 4;
    let mut walk = vec![vec![far; n]; n];
    for (i, row) in walk.iter_mut().enumerate() {
        row[i] = 0;
    }
    for &(a, b) in links {
        walk[a][b] = straight(a, b);
        walk[b][a] = straight(a, b);
    }
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                walk[i][j] = walk[i][j].min(walk[i][k] + walk[k][j]);
            }
        }
    }
    walk
}

/// An L-shaped corridor from `from` to `to`, one or two squares wide, along the shorter
/// side first. Never touches the map's edge, so the map stays closed.
fn carve_corridor(tiles: &mut [Vec<Tile>], from: (usize, usize), to: (usize, usize), wide: bool, floors: &[Tile]) {
    let ((x1, y1), (x2, y2)) = (from, to);
    let w = usize::from(wide);
    let (xs, ys) = (x1.min(x2)..=x1.max(x2) + w, y1.min(y2)..=y1.max(y2) + w);
    if x1.abs_diff(x2) < y1.abs_diff(y2) {
        carve(tiles, xs, y1..=y1 + w, floors);
        carve(tiles, x2..=x2 + w, ys, floors);
    } else {
        carve(tiles, x1..=x1 + w, ys, floors);
        carve(tiles, xs, y2..=y2 + w, floors);
    }
}

/// Turn the walls in a rectangle into floor, leaving the map's edge alone
fn carve(tiles: &mut [Vec<Tile>], xs: std::ops::RangeInclusive<usize>, ys: std::ops::RangeInclusive<usize>, floors: &[Tile]) {
    let (height, width) = (tiles.len(), tiles[0].len());
    for y in ys.filter(|&y| y > 0 && y < height - 1) {
        for x in xs.clone().filter(|&x| x > 0 && x < width - 1) {
            if !tiles[y][x].walkable {
                tiles[y][x] = random_floor(floors);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(x: usize, y: usize) -> Room {
        Room { x, y, width: 4, height: 4 }
    }

    /// Five rooms in a U, 20 squares apart: the tree runs round the U, leaving its two tips
    /// side by side but 80 squares apart on foot.
    fn u_of_rooms() -> Vec<Room> {
        vec![room(0, 0), room(0, 20), room(20, 20), room(40, 20), room(40, 0)]
    }

    #[test]
    fn an_extra_corridor_joins_rooms_that_are_close_but_a_long_walk_apart() {
        let links = plan_links(&u_of_rooms(), 1);
        assert_eq!(links.len(), 5, "the four of the tree and one more");
        assert_eq!(links[4], (0, 4), "the tips of the U");
    }

    #[test]
    fn no_corridor_is_added_where_it_would_not_shorten_a_walk() {
        assert_eq!(plan_links(&u_of_rooms(), 10).len(), 5, "once the U is a ring, nothing is shorter");
    }

    /// A 5 by 5 room at (5, 5) in 20 by 20 of rock, with a corridor leaving it east along row 7
    fn one_room() -> Dungeon {
        let mut tiles = walls(20);
        for y in 5..10 {
            for x in 5..10 {
                tiles[y][x] = Tile::new(true, 1, 0);
            }
        }
        for x in 10..15 {
            tiles[7][x] = Tile::new(true, 1, 0);
        }
        let rooms = vec![Room { x: 5, y: 5, width: 5, height: 5 }];
        Dungeon { width: 20, height: 20, tiles, rooms, blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() }
    }

    fn fungus() -> crate::game_object::GameObject {
        crate::game_object::GameObject { id: "fungus".into(), object_type: "decor".into(), walkable: true, ..Default::default() }
    }

    #[test]
    fn fungus_grows_along_a_rooms_walls_but_not_in_its_middle_its_doorways_or_the_corridors() {
        let mut d = one_room();
        d.grow_along_walls(&fungus(), 100);
        let grown = |x: usize, y: usize| d.tiles[y][x].tile_id == "fungus";
        for y in 5..10 {
            for x in 5..10 {
                // The doorway onto the corridor has no wall beside it, so it stays clear
                let edge = (x == 5 || x == 9 || y == 5 || y == 9) && (x, y) != (9, 7);
                assert_eq!(grown(x, y), edge, "({}, {})", x, y);
                assert!(d.tiles[y][x].walkable, "fungus is walked over like floor");
            }
        }
        assert!((10..15).all(|x| !grown(x, 7)), "the corridor stays bare");
    }

    /// A `w` by `h` room at (2, 2) in 20 by 20 of rock
    pub(super) fn big_room(w: usize, h: usize) -> Dungeon {
        let mut tiles = walls(20);
        for row in tiles.iter_mut().skip(2).take(h) {
            for tile in row.iter_mut().skip(2).take(w) {
                *tile = Tile::new(true, 1, 0);
            }
        }
        Dungeon { width: 20, height: 20, tiles, rooms: vec![Room { x: 2, y: 2, width: w, height: h }], blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() }
    }

    pub(super) fn object(id: &str, walkable: bool) -> GameObject {
        GameObject { id: id.into(), object_type: "decor".into(), walkable, ..Default::default() }
    }

    /// How many floor squares can be reached from (x, y)
    pub(super) fn reachable(d: &Dungeon, from: (usize, usize)) -> usize {
        let mut seen = std::collections::HashSet::from([from]);
        let mut todo = vec![from];
        while let Some((x, y)) = todo.pop() {
            for p in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if d.is_walkable(p.0, p.1) && seen.insert(p) {
                    todo.push(p);
                }
            }
        }
        seen.len()
    }

    pub(super) fn solid_squares(d: &Dungeon, id: &str) -> Vec<(usize, usize)> {
        (0..d.height).flat_map(|y| (0..d.width).map(move |x| (x, y))).filter(|&(x, y)| d.tiles[y][x].tile_id == id).collect()
    }

    pub(super) fn monument(id: &str, width: u32, depth: u32) -> GameObject {
        GameObject { width: Some(width), depth: Some(depth), ..object(id, false) }
    }

    #[test]
    fn a_statue_stands_in_the_middle_of_a_big_room_with_floor_all_round() {
        let mut d = big_room(9, 9);
        d.raise_monuments(Some(&monument("statue", 3, 2)), &[], 0);
        assert_eq!(solid_squares(&d, "statue"), vec![(5, 5), (6, 5), (7, 5), (5, 6), (6, 6), (7, 6)]);
        assert_eq!(reachable(&d, (2, 2)), 81 - 6);
    }

    #[test]
    fn a_landmark_stands_in_the_biggest_room() {
        for _ in 0..10 {
            // A 5 by 5 room with just enough space for it, beside a 9 by 9 one
            let mut d = big_room(5, 5);
            for row in d.tiles.iter_mut().skip(9).take(9) {
                for tile in row.iter_mut().skip(9).take(9) {
                    *tile = Tile::new(true, 1, 0);
                }
            }
            d.rooms.push(Room { x: 9, y: 9, width: 9, height: 9 });
            d.raise_monuments(Some(&monument("statue", 3, 2)), &[], 0);
            assert_eq!(solid_squares(&d, "statue").first(), Some(&(12, 12)));
        }
    }

    #[test]
    fn a_wide_room_gets_a_pair_of_pillars_either_side_of_its_middle() {
        let mut d = big_room(13, 9);
        let (whole, broken) = (monument("pillar", 3, 1), monument("pillar_broken", 3, 1));
        d.raise_monuments(None, &[&whole, &broken], 100);
        let mut pillars = [solid_squares(&d, "pillar"), solid_squares(&d, "pillar_broken")].concat();
        pillars.sort();
        assert_eq!(pillars, vec![(4, 6), (5, 6), (6, 6), (10, 6), (11, 6), (12, 6)]);
        assert_eq!(reachable(&d, (2, 2)), 117 - 6, "three squares of floor run between them");
    }

    #[test]
    fn a_room_without_the_space_for_a_monument_gets_none() {
        let mut d = big_room(9, 9);
        d.raise_monuments(None, &[&monument("pillar", 3, 1)], 100);
        let mut small = big_room(4, 6);
        small.raise_monuments(Some(&monument("statue", 3, 2)), &[], 0);
        assert!(solid_squares(&d, "pillar").is_empty(), "a pair of pillars needs a wider room");
        assert!(solid_squares(&small, "statue").is_empty(), "a statue needs floor all round it");
    }

    #[test]
    fn in_an_oval_room_monuments_keep_clear_of_the_curved_wall() {
        // A 13 by 11 room carved round, the way rooms are
        let mut d = big_room(13, 11);
        for y in 0..11 {
            for x in 0..13 {
                let (dx, dy) = ((x as f32 + 0.5 - 6.5) / 6.5, (y as f32 + 0.5 - 5.5) / 5.5);
                if dx * dx + dy * dy > 1.0 {
                    d.tiles[y + 2][x + 2] = Tile::new(false, 0, 0);
                }
            }
        }
        let floor = d.tiles.iter().flatten().filter(|t| t.walkable).count();
        let (statue, pillar) = (monument("statue", 3, 2), monument("pillar", 3, 1));
        for (statue, pillars) in [(Some(&statue), 0), (None, 100)] {
            let mut d = d.clone();
            d.raise_monuments(statue, &[&pillar], pillars);
            let solid = [solid_squares(&d, "statue"), solid_squares(&d, "pillar")].concat();
            assert!(!solid.is_empty());
            for &(x, y) in &solid {
                let rock = |nx: usize, ny: usize| !d.tiles[ny][nx].walkable && !solid.contains(&(nx, ny));
                assert!(!(x - 1..=x + 1).any(|nx| (y - 1..=y + 1).any(|ny| rock(nx, ny))), "({}, {}) touches the wall", x, y);
            }
            assert_eq!(reachable(&d, (8, 4)), floor - solid.len(), "nothing is cut off");
        }
    }

    #[test]
    fn sprigs_grow_on_room_floor_touching_fungus_but_not_in_its_doorway_or_the_corridor() {
        let mut d = one_room();
        d.grow_along_walls(&fungus(), 100);
        let sprig = crate::game_object::GameObject { id: "fungus_sprig".into(), object_type: "decor".into(), walkable: true, ..Default::default() };
        d.scatter_around("fungus", &sprig, 100);
        let sprouted = |x: usize, y: usize| d.tiles[y][x].tile_id == "fungus_sprig";
        for y in 5..10 {
            for x in 5..10 {
                // The ring inside the fungus touches it; the middle square doesn't
                let ring = (6..=8).contains(&x) && (6..=8).contains(&y) && (x, y) != (7, 7);
                assert_eq!(sprouted(x, y), ring, "({}, {})", x, y);
            }
        }
        assert!(!sprouted(9, 7), "the doorway touches fungus but stays clear");
        assert!((10..15).all(|x| !sprouted(x, 7)), "the corridor stays bare");
    }

    #[test]
    fn a_depth_without_fungus_grows_none() {
        let mut d = one_room();
        d.grow_along_walls(&fungus(), 0);
        assert!(d.tiles.iter().flatten().all(|t| t.tile_id != "fungus"));
    }

    #[test]
    fn trees_never_wall_off_the_stairs_or_any_other_floor_square() {
        let (fern, dragon) = (monument("tree_fern", 1, 1), monument("dragon_tree", 1, 1));
        for _ in 0..50 {
            let mut d = one_room();
            d.tiles[8][8] = Tile::new(false, 0, 0);  // a pillar in the corner, to grow round
            let floor = d.tiles.iter().flatten().filter(|t| t.walkable).count();
            d.plant_trees(&[&fern, &dragon], 100);
            let trees = [solid_squares(&d, "tree_fern"), solid_squares(&d, "dragon_tree")].concat();
            assert!(!trees.is_empty(), "a room with floor all round a square grows a tree on it");
            for &(x, y) in &trees {
                assert!(x > 5 && x < 9 && y > 5 && y < 9, "({x}, {y}) is off the room's edge, out of its doorway and the corridor");
            }
            assert_eq!(reachable(&d, (14, 7)), floor - trees.len(), "from the corridor's end, every floor square but the trees'");
        }
    }

    #[test]
    fn a_room_grows_one_giant_tree_at_most_and_it_walls_nothing_off() {
        let giant = monument("lantern_tree", 2, 1);
        for _ in 0..50 {
            let mut d = big_room(8, 8);
            let floor = d.tiles.iter().flatten().filter(|t| t.walkable).count();
            d.plant_giants(&[&giant], 100);
            let squares = solid_squares(&d, "lantern_tree");
            assert_eq!(squares.len(), 2, "one giant, two squares across");
            assert_eq!(reachable(&d, (2, 2)), floor - 2, "every other floor square can be walked to");
        }
        let mut d = big_room(8, 8);
        d.plant_giants(&[&giant], 0);
        assert!(solid_squares(&d, "lantern_tree").is_empty(), "no chance, no giant");
    }

    #[test]
    fn bushes_grow_on_bare_room_floor_but_not_in_its_doorway_the_corridor_or_the_fungus() {
        let mut d = one_room();
        // A second room off the corridor's end: its doorways are nothing to do with this room's
        d.rooms.push(Room { x: 15, y: 5, width: 3, height: 5 });
        d.grow_along_walls(&fungus(), 100);
        d.grow_bushes(&[&object("sundew", true)], 100, |t| t.tile_id == "tile_1_0");
        let grown = |x: usize, y: usize| d.tiles[y][x].tile_id == "sundew";
        for y in 5..10 {
            for x in 5..10 {
                // The ring inside the fungus is all near a wall; its middle, three squares from
                // every wall, is open floor and stays bare
                let ring = (6..=8).contains(&x) && (6..=8).contains(&y) && (x, y) != (7, 7);
                assert_eq!(grown(x, y), ring, "({x}, {y})");
                assert!(d.tiles[y][x].walkable, "a bush is walked through");
            }
        }
        assert!(!grown(9, 7), "the doorway stays clear");
        assert!((10..15).all(|x| !grown(x, 7)), "the corridor stays bare");
    }

    #[test]
    fn a_pattern_lies_whole_on_bare_floor_square_with_the_slabs() {
        let ring = GameObject { walkable: true, ..monument("leaf_ring", 3, 2) };
        for _ in 0..50 {
            let mut d = big_room(8, 8);
            d.tiles[5][5] = Tile::from(&fungus());
            d.lay_patterns(&[&ring], 100, |t| t.tile_id == "tile_1_0");
            let squares = solid_squares(&d, "leaf_ring");
            assert_eq!(squares.len(), 6, "one ring, three squares by two");
            assert!(on_the_slabs(squares[0].0, squares[0].1), "{:?}", squares[0]);
            assert_eq!(reachable(&d, (2, 2)), 64, "it is walked over");
        }
    }

    #[test]
    fn wide_crowned_trees_never_tangle() {
        let tree = GameObject { picture_width: Some(4), ..monument("planet_tree", 1, 1) };
        for _ in 0..20 {
            let mut d = big_room(15, 15);
            d.plant_trees(&[&tree], 100);
            let trees = solid_squares(&d, "planet_tree");
            assert!(trees.len() > 1, "a hall has space for a few");
            for (i, a) in trees.iter().enumerate() {
                for b in &trees[i + 1..] {
                    assert!(a.0.abs_diff(b.0) >= 4 || a.1.abs_diff(b.1) >= 4, "{a:?} and {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_big_plant_grows_with_floor_on_both_sides_and_no_other_plant_touching_it() {
        let fern = GameObject { picture_width: Some(3), ..object("coil_fern", true) };
        let mut d = big_room(9, 9);
        d.grow_bushes(&[&fern], 100, |t| t.tile_id == "tile_1_0");
        let ferns = solid_squares(&d, "coil_fern");
        assert!(ferns.len() > 1);
        for (i, a) in ferns.iter().enumerate() {
            assert!((3..=9).contains(&a.0), "{a:?} would lean into the wall");
            assert!(ferns[i + 1..].iter().all(|b| a.0.abs_diff(b.0) > 1 || a.1.abs_diff(b.1) > 1), "{a:?} is crowded");
        }
    }

    #[test]
    fn plants_crowd_a_rooms_edges_and_leave_its_middle_open() {
        let d = big_room(15, 15);
        assert!(d.near_solid(3, 9), "two squares from the west wall");
        assert!(!d.near_solid(9, 9), "out in the middle of the hall");
    }

    /// 40 by 30 of rock with one corridor: along row 10, or with `down` down column 10. The
    /// start is a one-square room in the top left corner, so alcoves can go off any side.
    fn corridor(down: bool) -> Dungeon {
        let mut tiles = walls(40);
        tiles.truncate(30);
        if down {
            (1..29).for_each(|y| tiles[y][10] = Tile::new(true, 1, 0));
        } else {
            (1..39).for_each(|x| tiles[10][x] = Tile::new(true, 1, 0));
        }
        tiles[1][1] = Tile::new(true, 1, 0);
        let start = Room { x: 1, y: 1, width: 1, height: 1 };
        Dungeon { width: 40, height: 30, tiles, rooms: vec![start], blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() }
    }

    fn on_corridor((x, y): (usize, usize), down: bool) -> bool {
        if down { x == 10 } else { y == 10 }
    }

    /// Every floor square reachable from `from` without stepping on the corridor
    fn off_the_corridor(d: &Dungeon, from: (usize, usize), down: bool) -> std::collections::HashSet<(usize, usize)> {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![from];
        while let Some((x, y)) = todo.pop() {
            if on_corridor((x, y), down) || !d.tiles[y][x].walkable || !seen.insert((x, y)) {
                continue;
            }
            todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
        seen
    }

    /// One alcove off the corridor, sealed and then broken open. Its middle.
    fn opened_alcove(d: &mut Dungeon) -> (usize, usize) {
        d.seal_alcoves(1);
        assert_eq!(d.secrets.len(), 1);
        d.open_secret(0).middle
    }

    #[test]
    fn an_alcove_is_a_round_cave_with_its_middle_open_all_round() {
        for _ in 0..20 {
            let mut d = corridor(false);
            let (x, y) = opened_alcove(&mut d);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1), (-2, 0), (2, 0), (0, -2), (0, 2)] {
                assert!(d.tiles[(y as i64 + dy) as usize][(x as i64 + dx) as usize].walkable, "floor at ({dx}, {dy}) from the middle");
            }
            for (dx, dy) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                let (cx, cy) = ((x as i64 + dx) as usize, (y as i64 + dy) as usize);
                let small = !d.tiles[cy][cx].walkable;
                let big = [(-3, 0), (3, 0), (0, -3), (0, 3)].iter().all(|&(ex, ey)| d.tiles[(y as i64 + ey) as usize][(x as i64 + ex) as usize].walkable);
                assert!(small || big, "a small cave's corners are cut off; only a big one reaches them");
            }
        }
    }

    #[test]
    fn an_alcove_opens_onto_its_corridor_through_one_square_and_is_walled_all_round() {
        for _ in 0..20 {
            let mut d = corridor(false);
            let middle = opened_alcove(&mut d);
            let doorways = (1..39).filter(|&x| d.tiles[9][x].walkable || d.tiles[11][x].walkable).count();
            assert_eq!(doorways, 1, "one way in");
            let cave = off_the_corridor(&d, middle, false);
            assert!([22, 23, 38, 39].contains(&cave.len()), "a cave of 21 or 37 squares and a passage of 1 or 2: {}", cave.len());
        }
    }

    #[test]
    fn a_sealed_alcove_is_solid_rock_behind_a_cracked_wall_on_whichever_side_of_the_corridor_it_lies() {
        let mut sides = std::collections::HashSet::new();
        for down in [false, true] {
            for _ in 0..200 {
                let mut d = corridor(down);
                let before = d.tiles.clone();
                d.seal_alcoves(1);
                let room = d.secrets[0].clone();
                let walkable = |d: &Dungeon| d.tiles.iter().flatten().filter(|t| t.walkable).count();
                assert_eq!(walkable(&d), before.iter().flatten().filter(|t| t.walkable).count(), "nothing is dug while it's sealed");

                let (wx, wy) = room.wall;
                let side = [(0i64, -1i64), (0, 1), (-1, 0), (1, 0)].into_iter()
                    .find(|&(dx, dy)| on_corridor(((wx as i64 - dx) as usize, (wy as i64 - dy) as usize), down))
                    .expect("the cracked wall is right beside the corridor");
                sides.insert(side);
                assert_eq!(d.secret_at(wx, wy), Some(0));

                d.open_secret(0);
                assert!(d.secrets.is_empty());
                assert!(d.tiles[wy][wx].walkable, "the wall is gone");
                let cave = off_the_corridor(&d, room.wall, down);
                assert_eq!(cave.len(), room.squares.len() + 1, "all of it opens, and nothing else");
                assert!(cave.contains(&room.middle));
            }
        }
        assert_eq!(sides.len(), 4, "alcoves go off up, down, left and right: {sides:?}");
    }

    fn walls(size: usize) -> Vec<Vec<Tile>> {
        vec![vec![Tile::new(false, 0, 0); size]; size]
    }

    #[test]
    fn a_wide_corridor_is_two_squares_across_all_the_way() {
        let mut tiles = walls(12);
        carve_corridor(&mut tiles, (2, 2), (8, 6), true, &[Tile::new(true, 1, 0)]);
        for x in 2..=8 {
            assert!(tiles[6][x].walkable && tiles[7][x].walkable, "across at x {x}");
        }
        for y in 2..=6 {
            assert!(tiles[y][2].walkable && tiles[y][3].walkable, "down at y {y}");
        }
    }

    #[test]
    fn a_corridor_never_opens_the_edge_of_the_map() {
        let mut tiles = walls(10);
        carve_corridor(&mut tiles, (1, 1), (8, 8), true, &[Tile::new(true, 1, 0)]);
        for i in 0..10 {
            assert!(!tiles[0][i].walkable && !tiles[9][i].walkable && !tiles[i][0].walkable && !tiles[i][9].walkable);
        }
    }
}
