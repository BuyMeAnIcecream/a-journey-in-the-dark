use rand::seq::SliceRandom;
use rand::Rng;
use crate::tile::Tile;
use crate::tile_registry::TileRegistry;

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
}

fn room_holds(room: &Room, x: usize, y: usize) -> bool {
    (room.x..room.x + room.width).contains(&x) && (room.y..room.y + room.height).contains(&y)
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
}

impl Dungeon {
    pub fn new_with_room_count(width: usize, height: usize, registry: &TileRegistry, min_rooms: u32, max_rooms: u32, corridors: Corridors) -> Self {
        let wall = registry.get_wall_tiles().into_iter().next().unwrap_or_else(|| registry.get_wall_dirt_top());
        let mut floors = registry.get_walkable_tiles();
        if floors.is_empty() {
            floors.push(registry.get_floor_dark());
        }
        let mut tiles = vec![vec![wall; width]; height];
        let rooms = Self::generate_rooms(&mut tiles, width, height, &floors, min_rooms, max_rooms);
        let mut rng = rand::thread_rng();
        for (a, b) in plan_links(&rooms, corridors.extra as usize) {
            let wide = rng.gen_ratio(corridors.wide_percent.min(100), 100);
            carve_corridor(&mut tiles, rooms[a].center(), rooms[b].center(), wide, &floors);
        }
        Self { width, height, tiles, rooms, blocked: std::collections::HashSet::new() }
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

    /// Up to `count` alcoves: a short passage off the side of a corridor into solid rock that
    /// opens into a small round cave, so something can wait in it for a dwarf who glances that
    /// way. Each is walled all round, its middle at least `ALCOVE_SPACING` from the others, and
    /// none comes before the start (see `start`), so the start stays where it was. Returns the
    /// middle of each cave. Fewer where the corridors have no room for more.
    pub fn carve_alcoves(&mut self, count: usize) -> Vec<(usize, usize)> {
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

        let mut middles: Vec<(usize, usize)> = Vec::new();
        for alcove in plans {
            if middles.len() >= count {
                break;
            }
            let Some(squares) = self.room_for(&alcove) else { continue };
            let Some(middle) = alcove.square(alcove.middle(), 0) else { continue };
            let spaced = middles.iter().all(|m| m.0.abs_diff(middle.0).max(m.1.abs_diff(middle.1)) >= ALCOVE_SPACING);
            let after_start = squares.iter().all(|&(x, y)| (y, x) > (start.1, start.0));
            if spaced && after_start {
                let look = self.tiles[alcove.from.1][alcove.from.0].clone();
                for (x, y) in squares {
                    self.tiles[y][x] = look.clone();
                    self.tiles[y][x].randomize_sprite();
                }
                middles.push(middle);
            }
        }
        middles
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
    pub fn grow_along_walls(&mut self, decor: &crate::game_object::GameObject, percent: u32) {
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

    /// Stands `statue` in the middle of some big rooms (`statue_percent` of them) and four of
    /// `pillar` set in from the corners of some others (`pillar_percent`). They are solid, so
    /// rooms have corners to fight around. Each stands with floor all round it, clear of the
    /// room's (oval) wall where the corridors come in, and the pillars never touch each other,
    /// so every floor square stays reachable. A room with no room for that gets none.
    pub fn raise_pillars(&mut self, pillar: Option<&crate::game_object::GameObject>, statue: Option<&crate::game_object::GameObject>, pillar_percent: u32, statue_percent: u32) {
        let mut rng = rand::thread_rng();
        for room in self.rooms.clone() {
            let (w, h) = (room.width, room.height);
            let (cx, cy) = room.center();
            if let Some(statue) = statue.filter(|_| w >= 7 && h >= 7 && rng.gen_ratio(statue_percent.min(100), 100)) {
                if self.clear_around(cx, cy) {
                    self.tiles[cy][cx] = Tile::from(statue);
                }
            } else if let Some(pillar) = pillar.filter(|_| w >= 6 && h >= 6 && rng.gen_ratio(pillar_percent.min(100), 100)) {
                let inset = if w >= 8 && h >= 8 { 2 } else { 1 };
                let corners = [(room.x + inset, room.y + inset), (room.x + w - 1 - inset, room.y + inset),
                               (room.x + inset, room.y + h - 1 - inset), (room.x + w - 1 - inset, room.y + h - 1 - inset)];
                let spots: Option<Vec<(usize, usize)>> = corners.iter().map(|&c| self.slide_in(c, (cx, cy))).collect();
                let apart = |s: &[(usize, usize)]| s.iter().enumerate().all(|(i, a)| s[i + 1..].iter()
                    .all(|b| a.0.abs_diff(b.0) >= 2 || a.1.abs_diff(b.1) >= 2));
                if let Some(spots) = spots.filter(|s| apart(s)) {
                    for (x, y) in spots {
                        self.tiles[y][x] = Tile::from(pillar);
                    }
                }
            }
        }
    }

    /// The first square from `from` stepping diagonally toward `middle` that has floor all round
    /// it, or None if it reaches the middle without finding one
    fn slide_in(&self, from: (usize, usize), middle: (usize, usize)) -> Option<(usize, usize)> {
        let (mut x, mut y) = from;
        loop {
            if self.clear_around(x, y) {
                return Some((x, y));
            }
            if (x, y) == middle {
                return None;
            }
            x = if x < middle.0 { x + 1 } else if x > middle.0 { x - 1 } else { x };
            y = if y < middle.1 { y + 1 } else if y > middle.1 { y - 1 } else { y };
        }
    }

    /// Whether (x, y) and all eight squares round it are floor
    fn clear_around(&self, x: usize, y: usize) -> bool {
        (y.saturating_sub(1)..=y + 1).all(|ny| (x.saturating_sub(1)..=x + 1)
            .all(|nx| x > 0 && y > 0 && self.tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.walkable)))
    }

    /// A puddle of one to three squares of `puddle` in `percent` of the rooms, on floor with no
    /// wall (or pillar) beside it, so it lies out in the room. It is floor, walked over like any
    /// other.
    pub fn pool_puddles(&mut self, puddle: &crate::game_object::GameObject, percent: u32) {
        let mut rng = rand::thread_rng();
        for room in self.rooms.clone() {
            if !rng.gen_ratio(percent.min(100), 100) {
                continue;
            }
            let open = |d: &Self, (x, y): (usize, usize)| room_holds(&room, x, y) && d.tiles[y][x].walkable
                && d.tiles[y][x].tile_id != puddle.id && !d.beside_wall(x, y);
            let spots: Vec<(usize, usize)> = (room.y..room.y + room.height)
                .flat_map(|y| (room.x..room.x + room.width).map(move |x| (x, y)))
                .filter(|&p| open(self, p))
                .collect();
            let Some(&(mut x, mut y)) = spots.choose(&mut rng) else { continue };
            for _ in 0..rng.gen_range(1..=3) {
                self.tiles[y][x] = Tile::from(puddle);
                let next: Vec<(usize, usize)> = [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
                    .into_iter().filter(|&p| open(self, p)).collect();
                match next.choose(&mut rng) {
                    Some(&p) => (x, y) = p,
                    None => break,
                }
            }
        }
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
        if y >= self.height || x >= self.width {
            return false;
        }
        self.tiles[y][x].walkable && !self.blocked.contains(&(x, y))
    }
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
        Dungeon { width: 20, height: 20, tiles, rooms, blocked: Default::default() }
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
    fn big_room(w: usize, h: usize) -> Dungeon {
        let mut tiles = walls(20);
        for row in tiles.iter_mut().skip(2).take(h) {
            for tile in row.iter_mut().skip(2).take(w) {
                *tile = Tile::new(true, 1, 0);
            }
        }
        Dungeon { width: 20, height: 20, tiles, rooms: vec![Room { x: 2, y: 2, width: w, height: h }], blocked: Default::default() }
    }

    fn object(id: &str, walkable: bool) -> crate::game_object::GameObject {
        crate::game_object::GameObject { id: id.into(), object_type: "decor".into(), walkable, ..Default::default() }
    }

    /// How many floor squares can be reached from (x, y)
    fn reachable(d: &Dungeon, from: (usize, usize)) -> usize {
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

    fn solid_squares(d: &Dungeon, id: &str) -> Vec<(usize, usize)> {
        (0..d.height).flat_map(|y| (0..d.width).map(move |x| (x, y))).filter(|&(x, y)| d.tiles[y][x].tile_id == id).collect()
    }

    #[test]
    fn a_big_room_gets_four_pillars_set_in_from_its_corners_and_every_square_stays_reachable() {
        let mut d = big_room(8, 8);
        d.raise_pillars(Some(&object("pillar", false)), None, 100, 0);
        assert_eq!(solid_squares(&d, "pillar"), vec![(4, 4), (7, 4), (4, 7), (7, 7)]);
        assert_eq!(reachable(&d, (2, 2)), 64 - 4);
    }

    #[test]
    fn a_statue_stands_in_the_middle_of_a_big_room_instead_of_pillars() {
        let mut d = big_room(7, 7);
        d.raise_pillars(Some(&object("pillar", false)), Some(&object("statue", false)), 100, 100);
        assert_eq!(solid_squares(&d, "statue"), vec![(5, 5)]);
        assert!(solid_squares(&d, "pillar").is_empty());
        assert_eq!(reachable(&d, (2, 2)), 49 - 1);
    }

    #[test]
    fn in_an_oval_room_pillars_move_in_off_the_curved_wall() {
        // A 7 by 7 room carved round, the way rooms are: the pillars' first spots touch rock
        let mut d = big_room(7, 7);
        for y in 0..7 {
            for x in 0..7 {
                let (dx, dy) = ((x as f32 + 0.5 - 3.5) / 3.5, (y as f32 + 0.5 - 3.5) / 3.5);
                if dx * dx + dy * dy > 1.0 {
                    d.tiles[y + 2][x + 2] = Tile::new(false, 0, 0);
                }
            }
        }
        let floor = d.tiles.iter().flatten().filter(|t| t.walkable).count();
        d.raise_pillars(Some(&object("pillar", false)), None, 100, 0);
        let pillars = solid_squares(&d, "pillar");
        assert_eq!(pillars, vec![(4, 4), (6, 4), (4, 6), (6, 6)]);
        for &(x, y) in &pillars {
            let rock = |nx: usize, ny: usize| !d.tiles[ny][nx].walkable && d.tiles[ny][nx].tile_id != "pillar";
            assert!(!(x - 1..=x + 1).any(|nx| (y - 1..=y + 1).any(|ny| rock(nx, ny))), "({}, {}) touches the wall", x, y);
        }
        assert_eq!(reachable(&d, (5, 5)), floor - 4, "nothing is cut off");
    }

    #[test]
    fn a_small_room_stays_open() {
        let mut d = big_room(5, 5);
        d.raise_pillars(Some(&object("pillar", false)), Some(&object("statue", false)), 100, 100);
        assert!(d.tiles.iter().flatten().all(|t| t.tile_id != "pillar" && t.tile_id != "statue"));
    }

    #[test]
    fn a_puddle_is_one_to_three_squares_out_in_the_room_and_is_walked_over() {
        for _ in 0..20 {
            let mut d = big_room(9, 9);
            d.pool_puddles(&object("puddle", true), 100);
            let wet = solid_squares(&d, "puddle");
            assert!((1..=3).contains(&wet.len()), "{:?}", wet);
            for &(x, y) in &wet {
                assert!(!d.beside_wall(x, y), "({}, {}) is beside a wall", x, y);
                assert!(d.is_walkable(x, y));
            }
        }
    }

    #[test]
    fn a_depth_without_fungus_grows_none() {
        let mut d = one_room();
        d.grow_along_walls(&fungus(), 0);
        assert!(d.tiles.iter().flatten().all(|t| t.tile_id != "fungus"));
    }

    /// 40 by 30 of rock with one corridor along row 10, and no rooms
    fn one_corridor() -> Dungeon {
        let mut tiles = walls(40);
        tiles.truncate(30);
        for x in 1..39 {
            tiles[10][x] = Tile::new(true, 1, 0);
        }
        Dungeon { width: 40, height: 30, tiles, rooms: Vec::new(), blocked: Default::default() }
    }

    /// Every floor square reachable from `from` without stepping on row 10 (the corridor)
    fn off_the_corridor(d: &Dungeon, from: (usize, usize)) -> std::collections::HashSet<(usize, usize)> {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![from];
        while let Some((x, y)) = todo.pop() {
            if y == 10 || !d.tiles[y][x].walkable || !seen.insert((x, y)) {
                continue;
            }
            todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
        seen
    }

    #[test]
    fn an_alcove_is_a_round_cave_with_its_middle_open_all_round() {
        for _ in 0..20 {
            let mut d = one_corridor();
            let middles = d.carve_alcoves(1);
            assert_eq!(middles.len(), 1);
            let (x, y) = middles[0];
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
            let mut d = one_corridor();
            let middle = d.carve_alcoves(1)[0];
            let doorways = (1..39).filter(|&x| d.tiles[9][x].walkable || d.tiles[11][x].walkable).count();
            assert_eq!(doorways, 1, "one way in");
            let cave = off_the_corridor(&d, middle);
            assert!([22, 23, 38, 39].contains(&cave.len()), "a cave of 21 or 37 squares and a passage of 1 or 2: {}", cave.len());
        }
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
