//! A formal place, like the King's Garden: somebody laid it out. Each room is given one idea
//! (a pair of stones, a giant, a pattern on the floor, an avenue of trees, or nothing), small
//! plants fill beds along its hedges, and nothing is ever drawn over anything else or over a
//! hedge. The halls grow wild instead (`plant_trees`, `grow_bushes` and the rest in
//! `dungeon.rs`).

use rand::seq::SliceRandom;
use rand::Rng;

use super::{footprint, on_the_slabs, Dungeon, Room};
use crate::game_object::GameObject;
use crate::tile::Tile;

/// What a formal place is planted with, and the share of its rooms that get each idea, in
/// percent. What the shares leave of 100 is rooms with nothing in the middle. A room too small
/// for its idea gets a smaller one: one stone or tree for a pair, a pattern for anything that
/// stands. An avenue only lines the hedges, so its room draws again for its middle.
pub struct Planting<'a> {
    /// In the middle of the biggest room with the space for it, every time
    pub landmark: Option<&'a GameObject>,
    pub stones: Vec<&'a GameObject>,
    pub giants: Vec<&'a GameObject>,
    pub trees: Vec<&'a GameObject>,
    pub patterns: Vec<&'a GameObject>,
    pub plants: Vec<&'a GameObject>,
    pub stone_rooms: u32,
    pub giant_rooms: u32,
    pub avenue_rooms: u32,
    pub pattern_rooms: u32,
    /// Chance in percent that a room has beds of plants along its hedges
    pub bed_rooms: u32,
}

/// The one thing a room is about
#[derive(Clone, Copy, PartialEq)]
enum Idea {
    Stones,
    Giant,
    Avenue,
    Pattern,
    Nothing,
}

#[derive(Clone, Copy)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// The squares a picture covers, which is more than it stands on: a crown over its trunk, a
/// fern leaning over the squares beside it. Inclusive, and it can start off the map.
#[derive(Clone, Copy)]
struct Plot {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Plot {
    /// What `thing`'s picture covers with its top left square on (x, y). It stands in the
    /// middle of its picture's bottom edge and rises from there, the way client/game.js draws
    /// it (`monumentTop`, `drawDecor`).
    fn of(thing: &GameObject, x: usize, y: usize) -> Self {
        let (w, d) = footprint(thing);
        let across = thing.picture_width.map_or(w, |wide| wide as usize).max(w) as i32;
        // Something that lies flat is as tall as it is deep, whatever `height` says
        let tall = thing.height.unwrap_or(1).max(d as u32) as i32;
        // In half squares: a picture a square wider than its foot sticks out half a square
        let left = 2 * x as i32 - (across - w as i32);
        let foot = (y + d) as i32;
        Plot { x0: left.div_euclid(2), y0: foot - tall, x1: (left + 2 * across - 1).div_euclid(2), y1: foot - 1 }
    }

    /// Whether the two cover a square in common
    fn overlaps(&self, other: &Plot) -> bool {
        self.x0 <= other.x1 && other.x0 <= self.x1 && self.y0 <= other.y1 && other.y0 <= self.y1
    }

    /// Whether the two overlap, or have less than a square between them
    fn crowds(&self, other: &Plot) -> bool {
        self.x0 <= other.x1 + 1 && other.x0 <= self.x1 + 1 && self.y0 <= other.y1 + 1 && other.y0 <= self.y1 + 1
    }
}

/// Plants a place, remembering what every picture covers so the next one keeps off it
struct Gardener<'d> {
    dungeon: &'d mut Dungeon,
    taken: Vec<Plot>,
    /// The squares the trunks and stones stand on, which the beds keep a square away from
    feet: Vec<Plot>,
}

impl Dungeon {
    /// Lays out a formal place, room by room. The biggest room with the space gets the
    /// landmark; every other one gets its idea, picked by `planting`'s shares, and then maybe
    /// beds of plants along its hedges, wherever the idea left room. Everything keeps a square
    /// clear of every other picture, so a tree's crown never hangs over a flower, and whatever
    /// stands has floor all round it, so nothing is walled off. Plants only grow on floor that
    /// `bare` says nothing grows on.
    pub fn plant_formally(&mut self, planting: &Planting, bare: impl Fn(&Tile) -> bool) {
        let mut rng = rand::thread_rng();
        let mut rooms = self.rooms.clone();
        rooms.shuffle(&mut rng);
        // The shuffle settles which of two equally big rooms gets the landmark
        rooms.sort_by_key(|room| std::cmp::Reverse(room.width * room.height));
        let mut gardener = Gardener { dungeon: self, taken: Vec::new(), feet: Vec::new() };
        let landmark_room = planting.landmark
            .and_then(|landmark| rooms.iter().position(|room| gardener.stand_in_middle(room, landmark)));
        for (i, room) in rooms.iter().enumerate() {
            if Some(i) != landmark_room {
                gardener.lay_out(room, planting, &bare);
            }
            if rng.gen_ratio(planting.bed_rooms.min(100), 100) {
                gardener.plant_beds(room, &planting.plants, &bare);
            }
        }
    }
}

impl Gardener<'_> {
    /// Gives `room` its idea. An avenue only lines the hedges, so a room with one draws again
    /// for its middle, and gets that too if there's the space between the trees.
    fn lay_out(&mut self, room: &Room, planting: &Planting, bare: impl Fn(&Tile) -> bool) {
        let idea = pick_idea(planting, &mut rand::thread_rng());
        if self.lay(idea, room, planting, &bare) == Idea::Avenue {
            let middle = pick_idea(planting, &mut rand::thread_rng());
            if middle != Idea::Avenue {
                self.lay(middle, room, planting, &bare);
            }
        }
    }

    /// Lays `idea` out in `room`, and says what the room got. One too narrow for a pair of
    /// stones or of trees gets one of them in its middle instead, which is the giant's idea;
    /// one too small for anything that stands gets a pattern on its floor, the smallest thing
    /// there is; and one too small for that, or that drew nothing, gets `Nothing`.
    fn lay(&mut self, idea: Idea, room: &Room, planting: &Planting, bare: impl Fn(&Tile) -> bool) -> Idea {
        let thing = match idea {
            Idea::Stones => one_of(&planting.stones),
            Idea::Giant => one_of(&planting.giants),
            Idea::Avenue => one_of(&planting.trees),
            Idea::Pattern => one_of(&planting.patterns),
            Idea::Nothing => None,
        };
        let Some(thing) = thing else { return Idea::Nothing };
        let as_drawn = match idea {
            Idea::Stones => self.stand_pair(room, thing),
            Idea::Avenue => self.plant_avenue(room, thing),
            Idea::Pattern => self.lay_in_middle(room, thing, &bare),
            Idea::Giant | Idea::Nothing => false,
        };
        if as_drawn {
            idea
        } else if idea != Idea::Pattern && self.stand_in_middle(room, thing) {
            Idea::Giant
        } else if idea != Idea::Pattern && self.lay_a_pattern_that_fits(room, &planting.patterns, &bare) {
            Idea::Pattern
        } else {
            Idea::Nothing
        }
    }

    /// Whether `thing` can stand with its top left on (x, y): floor all round what it stands
    /// on, and its whole picture a square clear of every picture already there
    fn can_stand(&self, thing: &GameObject, x: usize, y: usize) -> bool {
        self.dungeon.stands_clear(thing, x, y) && !self.crowded(thing, x, y)
    }

    /// Whether `thing`'s picture, with its top left square on (x, y), would come within a
    /// square of a picture that's already there
    fn crowded(&self, thing: &GameObject, x: usize, y: usize) -> bool {
        let plot = Plot::of(thing, x, y);
        self.taken.iter().any(|taken| taken.crowds(&plot))
    }

    /// Stands `thing` on (x, y), which `can_stand` has said is free
    fn stand(&mut self, thing: &GameObject, x: usize, y: usize) {
        self.dungeon.raise(thing, x, y);
        self.taken.push(Plot::of(thing, x, y));
        let (w, d) = footprint(thing);
        self.feet.push(Plot { x0: x as i32, y0: y as i32, x1: (x + w) as i32 - 1, y1: (y + d) as i32 - 1 });
    }

    /// One `thing` in the middle of `room`, if the room is wider than its picture by a square
    /// on each side and as tall as it: a dwarf walks under a crown, but a tree that fills its
    /// room looks stuffed in. Whether it stands.
    fn stand_in_middle(&mut self, room: &Room, thing: &GameObject) -> bool {
        let ((w, _), plot) = (footprint(thing), Plot::of(thing, 0, 0));
        let (across, tall) = ((plot.x1 - plot.x0 + 1) as usize, (plot.y1 - plot.y0 + 1) as usize);
        let (x, y) = (room.x + room.width.saturating_sub(w) / 2, middle_row(room, thing));
        let fits = room.width >= across + 2 && room.height >= tall && self.can_stand(thing, x, y);
        if fits {
            self.stand(thing, x, y);
        }
        fits
    }

    /// Two of `stone` either side of the middle of `room`, one the mirror of the other, with
    /// three squares of floor between them (four in a room an even number of squares across).
    /// Both or neither. Whether they stand.
    fn stand_pair(&mut self, room: &Room, stone: &GameObject) -> bool {
        let (w, _) = footprint(stone);
        let gap = 3 + (room.width + 1) % 2;
        let tall = stone.height.unwrap_or(1) as usize;
        let Some(left) = (room.x + room.width.saturating_sub(gap) / 2).checked_sub(w) else { return false };
        let (right, y) = (left + w + gap, middle_row(room, stone));
        let fits = room.height >= tall && self.can_stand(stone, left, y) && self.can_stand(stone, right, y);
        if fits {
            self.stand(stone, left, y);
            self.stand(stone, right, y);
        }
        fits
    }

    /// An avenue of `tree`: pairs of it by the hedges on either side, one the mirror of the
    /// other, as many pairs down the room as it has rows for (three at most), a square of
    /// floor between one crown and the trunk behind it. Whether any stand.
    fn plant_avenue(&mut self, room: &Room, tree: &GameObject) -> bool {
        let tall = tree.height.unwrap_or(1) as usize;
        let step = tall + 1;
        room.height >= tall && (1..=3usize).rev().any(|pairs| {
            // Evenly about the room's middle row
            let Some(top) = room.center().1.checked_sub(step * (pairs - 1) / 2) else { return false };
            let spots: Option<Vec<(usize, usize, usize)>> = (0..pairs)
                .map(|i| top + i * step)
                .map(|y| self.pair_by_the_hedges(room, tree, y).map(|(left, right)| (left, right, y)))
                .collect();
            for &(left, right, y) in spots.iter().flatten() {
                self.stand(tree, left, y);
                self.stand(tree, right, y);
            }
            spots.is_some()
        })
    }

    /// Where a pair of `tree` can stand on row `y` of `room`, as near its sides as there's
    /// floor for, with a square of sky between their crowns
    fn pair_by_the_hedges(&self, room: &Room, tree: &GameObject, y: usize) -> Option<(usize, usize)> {
        let (w, _) = footprint(tree);
        (room.x..room.x + room.width).find_map(|left| {
            let right = (2 * room.x + room.width).checked_sub(left + w).filter(|&right| right > left)?;
            let apart = !Plot::of(tree, left, y).crowds(&Plot::of(tree, right, y));
            (apart && self.can_stand(tree, left, y) && self.can_stand(tree, right, y)).then_some((left, right))
        })
    }

    /// One `pattern` on the floor in the middle of `room`, on the spot nearest it that lies
    /// square with the slabs, if the room is bigger than the pattern. Whether it lies there.
    fn lay_in_middle(&mut self, room: &Room, pattern: &GameObject, bare: impl Fn(&Tile) -> bool) -> bool {
        let (w, d) = footprint(pattern);
        if room.width < w + 2 || room.height < d + 2 {
            return false;
        }
        let (mx, my) = (room.x + (room.width - w) / 2, room.y + (room.height - d) / 2);
        let mut spots: Vec<(usize, usize)> = (my.saturating_sub(1)..=my + 1)
            .flat_map(|y| (mx.saturating_sub(2)..=mx + 2).map(move |x| (x, y)))
            .filter(|&(x, y)| on_the_slabs(x, y))
            .collect();
        spots.sort_by_key(|&(x, y)| x.abs_diff(mx) + y.abs_diff(my));
        let spot = spots.into_iter().find(|&(x, y)| !self.crowded(pattern, x, y) && self.dungeon.lay(pattern, x, y, &bare));
        self.taken.extend(spot.map(|(x, y)| Plot::of(pattern, x, y)));
        spot.is_some()
    }

    /// Whichever of `patterns` the middle of `room` has the floor for, tried in any order.
    /// Whether one lies there.
    fn lay_a_pattern_that_fits(&mut self, room: &Room, patterns: &[&GameObject], bare: impl Fn(&Tile) -> bool) -> bool {
        let mut patterns = patterns.to_vec();
        patterns.shuffle(&mut rand::thread_rng());
        patterns.into_iter().any(|pattern| self.lay_in_middle(room, pattern, &bare))
    }

    /// Beds along the hedges of `room`, on every side that has the space. The beds across
    /// from each other hold the same plant, so a room has two kinds at most.
    fn plant_beds(&mut self, room: &Room, plants: &[&GameObject], bare: impl Fn(&Tile) -> bool) {
        for sides in [[Side::Top, Side::Bottom], [Side::Left, Side::Right]] {
            let Some(plant) = one_of(plants) else { return };
            for side in sides {
                self.plant_bed(room, side, plant, &bare);
            }
        }
    }

    /// A bed of `plant` along one side of `room`: shoulder to shoulder, the same on both
    /// halves of the side, wherever there's the floor for one
    fn plant_bed(&mut self, room: &Room, side: Side, plant: &GameObject, bare: impl Fn(&Tile) -> bool) {
        let line = self.along_hedge(room, side, plant);
        // All picked before any is planted: bed-mates' leaves meet, which would look taken
        let spots: Vec<(usize, usize)> = bed_spots(line.len(), bed_step(plant, side)).into_iter()
            .filter_map(|i| line[i])
            .filter(|&(x, y)| self.bed_square(room, x, y, plant, &bare))
            .collect();
        for (x, y) in spots {
            self.dungeon.tiles[y][x] = Tile::from(plant);
            self.taken.push(Plot::of(plant, x, y));
        }
    }

    /// Where a bed of `plant` runs along one `side` of `room`, from one end of that side to
    /// the other. It starts from the floor square with the hedge right behind it, on the
    /// room's edge or up to two squares in where the room is round, so a bed follows the
    /// hedge's curve. From there the plant stands as far into the room as it leans, so no leaf
    /// lies on a hedge: a leaf on a hedge looks like a mistake. None where the floor starts
    /// further in than that, or where the room is open on that side.
    fn along_hedge(&self, room: &Room, side: Side, plant: &GameObject) -> Vec<Option<(usize, usize)>> {
        let (x0, y0, x1, y1) = (room.x as i32, room.y as i32, (room.x + room.width) as i32 - 1, (room.y + room.height) as i32 - 1);
        let lean = leans(plant) as i32;
        // The square `i` along the side and `inward` squares into the room (-1 is behind it)
        let square = |i: i32, inward: i32| match side {
            Side::Top => (x0 + i, y0 + inward),
            Side::Bottom => (x0 + i, y1 - inward),
            Side::Left => (x0 + inward, y0 + i),
            Side::Right => (x1 - inward, y0 + i),
        };
        let floor = |(x, y): (i32, i32)| x >= 0 && y >= 0
            && self.dungeon.tiles.get(y as usize).and_then(|row| row.get(x as usize)).is_some_and(|t| t.walkable);
        let leaves_on_floor = |(x, y): (i32, i32)| (x - lean..=x + lean).all(|nx| floor((nx, y)));
        let length = if matches!(side, Side::Top | Side::Bottom) { room.width } else { room.height };
        (0..length as i32).map(|i| {
            let by_the_hedge = (0..=2).find(|&inward| floor(square(i, inward))).filter(|&inward| !floor(square(i, inward - 1)))?;
            (by_the_hedge..=by_the_hedge + lean).map(|inward| square(i, inward))
                .find(|&at| leaves_on_floor(at))
                .map(|(x, y)| (x as usize, y as usize))
        }).collect()
    }

    /// Whether `plant` can grow on (x, y), a square `along_hedge` picked in `room`: bare
    /// floor, its picture off the doorways (a fern mustn't hide the way in) and off every
    /// picture that's already there, with a square of floor between it and any trunk or
    /// stone. A bed may run right beside a crown, but a flower at the foot of a tree looks
    /// stuffed under it.
    fn bed_square(&self, room: &Room, x: usize, y: usize, plant: &GameObject, bare: impl Fn(&Tile) -> bool) -> bool {
        let picture = Plot::of(plant, x, y);
        let over_a_doorway = (picture.y0.max(0)..=picture.y1).any(|py| (picture.x0.max(0)..=picture.x1).any(|px| {
            room.contains(px as usize, py as usize) && self.dungeon.in_doorway(room, px as usize, py as usize)
        }));
        let over_a_picture = self.taken.iter().any(|taken| taken.overlaps(&picture));
        let at_a_foot = self.feet.iter().any(|foot| foot.crowds(&picture));
        bare(&self.dungeon.tiles[y][x]) && !over_a_doorway && !over_a_picture && !at_a_foot
    }
}

/// Which squares of a side `length` long a bed's plants stand by, `step` apart: counted out
/// from the middle, so the two halves match and a short side still gets its one
fn bed_spots(length: usize, step: usize) -> Vec<usize> {
    // Twice how far from the middle, so a side with no middle square counts in whole numbers
    let nearest = if length % 2 == 1 { 0 } else { 2 * (step / 2) + 1 };
    (0..).map(|pair| nearest + 2 * step * pair)
        .take_while(|&twice| twice < length)
        .flat_map(|twice| {
            let near_end = (length - 1 - twice) / 2;
            if twice == 0 { vec![near_end] } else { vec![near_end, length - 1 - near_end] }
        })
        .collect()
}

/// How many squares to each side of the one it stands on `plant`'s picture covers
fn leans(plant: &GameObject) -> usize {
    let picture = Plot::of(plant, 0, 0);
    (picture.x1 - picture.x0) as usize / 2
}

/// How far apart the plants of a bed along `side` stand. Side by side, a square less than
/// their picture is wide: a picture is drawn with air round the plant, so neighbours' leaves
/// meet and it reads as one bed. Down a side hedge, as far as the picture is tall, so the one
/// in front doesn't cover the one behind.
fn bed_step(plant: &GameObject, side: Side) -> usize {
    let picture = Plot::of(plant, 0, 0);
    let step = if matches!(side, Side::Top | Side::Bottom) { picture.x1 - picture.x0 } else { picture.y1 - picture.y0 + 1 };
    (step as usize).max(1)
}

/// The row `thing` stands on to look like it's in the middle of `room`: a tall one a row lower,
/// since its picture rises from its foot
fn middle_row(room: &Room, thing: &GameObject) -> usize {
    let (_, d) = footprint(thing);
    (room.center().1 + thing.height.unwrap_or(1) as usize / 4).saturating_sub(d / 2)
}

/// One of `things` at random: a room's stones, trees and beds are all of one kind
fn one_of<'a>(things: &[&'a GameObject]) -> Option<&'a GameObject> {
    things.choose(&mut rand::thread_rng()).copied()
}

/// The idea for a room, by `planting`'s shares. They are shares of 100, or of their sum if
/// that is more.
fn pick_idea(planting: &Planting, rng: &mut impl Rng) -> Idea {
    let shares = [
        (Idea::Stones, planting.stone_rooms),
        (Idea::Giant, planting.giant_rooms),
        (Idea::Avenue, planting.avenue_rooms),
        (Idea::Pattern, planting.pattern_rooms),
    ];
    let total: u32 = shares.iter().map(|&(_, share)| share).sum();
    let mut roll = rng.gen_range(0..total.max(100));
    for (idea, share) in shares {
        if roll < share {
            return idea;
        }
        roll -= share;
    }
    Idea::Nothing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::tests::{big_room, monument, object, reachable, solid_squares};

    const BARE: fn(&Tile) -> bool = |t| t.tile_id == "tile_1_0";

    fn tall(id: &str, width: u32, picture_width: u32, height: u32) -> GameObject {
        GameObject { picture_width: Some(picture_width), height: Some(height), ..monument(id, width, 1) }
    }

    /// Two kinds of everything a garden has, the size of the King's Garden's own
    fn kinds() -> Vec<GameObject> {
        vec![
            tall("slabs", 2, 3, 5), tall("column", 2, 2, 5),
            tall("upside_down_tree", 2, 4, 5), tall("lantern_tree", 2, 4, 5),
            tall("planet_tree", 1, 4, 5), tall("parted_tree", 1, 3, 5),
            GameObject { walkable: true, ..monument("leaf_ring", 3, 2) }, GameObject { walkable: true, ..monument("root_seam", 4, 4) },
            GameObject { picture_width: Some(3), height: Some(3), ..object("fern", true) },
            GameObject { picture_width: Some(3), height: Some(2), ..object("grass", true) },
        ]
    }

    /// A planting of `kinds` with these shares of rooms: stones, giants, avenues, patterns, beds
    fn planting(kinds: &[GameObject], [stone_rooms, giant_rooms, avenue_rooms, pattern_rooms, bed_rooms]: [u32; 5]) -> Planting<'_> {
        let pair = |i: usize| kinds[i..i + 2].iter().collect();
        Planting {
            landmark: None, stones: pair(0), giants: pair(2), trees: pair(4), patterns: pair(6), plants: pair(8),
            stone_rooms, giant_rooms, avenue_rooms, pattern_rooms, bed_rooms,
        }
    }

    /// The top left square of each thing called one of `ids`, with its id
    fn pieces<'a>(d: &Dungeon, ids: &[&'a str]) -> Vec<(&'a str, usize, usize)> {
        ids.iter().flat_map(|&id| {
            let same = move |x: usize, y: usize| d.tiles[y][x].tile_id == id;
            solid_squares(d, id).into_iter().filter(move |&(x, y)| !same(x - 1, y) && !same(x, y - 1)).map(move |(x, y)| (id, x, y))
        }).collect()
    }

    #[test]
    fn a_pattern_covers_every_row_it_lies_on() {
        let pattern = Plot::of(&GameObject { walkable: true, ..monument("root_seam", 4, 4) }, 10, 10);
        assert_eq!((pattern.x0, pattern.y0, pattern.x1, pattern.y1), (10, 10, 13, 13), "all sixteen squares, with no `height` set");
    }

    #[test]
    fn a_picture_covers_every_square_its_crown_hangs_over() {
        let plot = Plot::of(&tall("planet_tree", 1, 4, 5), 10, 10);
        assert_eq!((plot.x0, plot.x1), (8, 12), "a square and a half to each side of its trunk");
        assert_eq!((plot.y0, plot.y1), (6, 10), "and four rows up from it");
        let stone = Plot::of(&tall("slabs", 2, 3, 5), 10, 10);
        assert_eq!((stone.x0, stone.x1), (9, 12), "half a square past each end of its two");
        assert!(plot.crowds(&Plot { x0: 13, y0: 10, x1: 13, y1: 10 }), "the square right beside it is too close");
        assert!(!plot.crowds(&Plot { x0: 14, y0: 10, x1: 14, y1: 10 }), "one square of floor between is enough");
    }

    /// Checks that nothing among `there` is drawn over anything else: the big pieces a square
    /// clear of each other, a plant off every other picture and a square from whatever a big
    /// piece stands on, and plants of one kind (which may share a bed, where their leaves
    /// meet) never on squares side by side
    fn nothing_overlaps(d: &Dungeon, there: &[(&str, usize, usize)], plants: &[&str], plot: impl Fn(&(&str, usize, usize)) -> Plot) {
        let foot = |&(id, x, y): &(&str, usize, usize)| {
            let wide = (x..).take_while(|&fx| d.tiles[y][fx].tile_id == id).count();
            Plot { x0: x as i32, y0: y as i32, x1: (x + wide) as i32 - 1, y1: y as i32 }
        };
        for (i, a) in there.iter().enumerate() {
            for b in &there[i + 1..] {
                let apart = match (plants.contains(&a.0), plants.contains(&b.0)) {
                    (true, true) if a.0 == b.0 => a.1.abs_diff(b.1) >= 2 || a.2.abs_diff(b.2) >= 2,
                    (false, false) => !plot(a).crowds(&plot(b)),
                    (a_is_plant, _) => {
                        let (plant, other) = if a_is_plant { (a, b) } else { (b, a) };
                        let at_its_foot = !d.tiles[other.2][other.1].walkable && foot(other).crowds(&plot(plant));
                        !plot(a).overlaps(&plot(b)) && !at_its_foot
                    }
                };
                assert!(apart, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_garden_room_has_one_thing_in_its_middle_and_maybe_an_avenue_round_it() {
        let kinds = kinds();
        let middle = [["slabs", "column"], ["upside_down_tree", "lantern_tree"], ["leaf_ring", "root_seam"]];
        let (mut seen, mut framed) = ([0; 3], 0);
        for _ in 0..200 {
            let mut d = big_room(15, 15);
            d.plant_formally(&planting(&kinds, [25, 25, 25, 25, 100]), BARE);
            let there: Vec<usize> = (0..3).filter(|&i| !pieces(&d, &middle[i]).is_empty()).collect();
            assert!(there.len() <= 1, "one thing in the middle at most: {there:?}");
            let trees = pieces(&d, &["planet_tree", "parted_tree"]);
            assert!(!there.is_empty() || !trees.is_empty(), "the shares add up to 100, so every room gets something");
            for ids in middle.iter().chain([&["planet_tree", "parted_tree"]]) {
                let kinds_there = ids.iter().filter(|id| !solid_squares(&d, id).is_empty()).count();
                assert!(kinds_there <= 1, "all of one kind: {ids:?}");
            }
            if let Some(&i) = there.first() {
                seen[i] += 1;
                framed += usize::from(!trees.is_empty());
            }
        }
        assert!(seen.iter().all(|&n| n > 5), "each idea comes up: {seen:?}");
        assert!(framed > 0, "and an avenue sometimes has one of them between its trees");
    }

    #[test]
    fn nothing_in_a_garden_room_is_drawn_over_anything_else_or_walls_anything_off() {
        let kinds = kinds();
        let ids: Vec<&str> = kinds.iter().map(|k| k.id.as_str()).collect();
        for _ in 0..100 {
            let mut d = big_room(15, 15);
            d.plant_formally(&planting(&kinds, [25, 25, 25, 25, 100]), BARE);
            let there = pieces(&d, &ids);
            nothing_overlaps(&d, &there, &["fern", "grass"], |&(id, x, y)| Plot::of(kinds.iter().find(|k| k.id == id).unwrap(), x, y));
            let floor = d.tiles.iter().flatten().filter(|t| t.walkable).count();
            assert_eq!(reachable(&d, (2, 2)), floor, "every floor square can still be walked to");
        }
    }

    #[test]
    fn a_pair_of_stones_stands_either_side_of_the_middle_one_the_mirror_of_the_other() {
        let kinds = kinds();
        for (width, between) in [(14, 4), (15, 3)] {
            let mut d = big_room(width, 9);
            d.plant_formally(&planting(&kinds, [100, 0, 0, 0, 0]), BARE);
            let stones = pieces(&d, &["slabs", "column"]);
            let [(a, left, row), (b, right, same_row)] = stones[..] else { panic!("two stones: {stones:?}") };
            assert_eq!((a, row), (b, same_row), "the same stone twice, side by side");
            assert_eq!(left - 2, 2 + width - (right + 2), "as far from the west hedge as its twin is from the east");
            assert_eq!(right - (left + 2), between, "floor between them to walk through");
        }
    }

    #[test]
    fn an_avenue_is_pairs_of_one_tree_by_the_hedges_with_the_middle_left_open() {
        let kinds = kinds();
        for _ in 0..20 {
            let mut d = big_room(15, 15);
            d.plant_formally(&planting(&kinds, [0, 0, 100, 0, 0]), BARE);
            let trees = pieces(&d, &["planet_tree", "parted_tree"]);
            assert_eq!(trees.len(), 6, "three pairs fit down fifteen rows, a crown's height apart: {trees:?}");
            assert!(trees.iter().all(|t| t.0 == trees[0].0), "all the same tree");
            for &(_, x, y) in &trees {
                let twin = 2 + 15 - 1 - (x - 2);
                assert!(trees.iter().any(|&(_, tx, ty)| (tx, ty) == (twin, y)), "({x}, {y}) has no twin across the room");
                assert!(x == 3 || x == 15, "({x}, {y}) is a square in from the hedge");
            }
        }
    }

    #[test]
    fn a_room_too_small_for_anything_that_stands_gets_a_pattern_and_a_tiny_one_stays_empty() {
        let kinds = kinds();
        for shares in [[100, 0, 0, 0, 0], [0, 100, 0, 0, 0], [0, 0, 100, 0, 0]] {
            // Four rows are too few for anything five squares tall, but the ring fits
            let mut d = big_room(7, 4);
            d.plant_formally(&planting(&kinds, shares), BARE);
            assert_eq!(pieces(&d, &["leaf_ring"]).len(), 1, "{shares:?}");
            assert!(d.tiles.iter().flatten().filter(|t| !BARE(t)).all(|t| !t.walkable || t.tile_id == "leaf_ring"), "and nothing else");
            let mut tiny = big_room(4, 4);
            tiny.plant_formally(&planting(&kinds, shares), BARE);
            assert_eq!(tiny.tiles.iter().flatten().filter(|t| t.walkable && BARE(t)).count(), 16, "{shares:?}");
        }
    }

    #[test]
    fn a_room_too_narrow_for_a_pair_gets_one_in_its_middle() {
        // Only the narrow-crowned tree: the other is too wide to stand alone in a room this size
        let mut kinds = kinds();
        kinds[4] = kinds[5].clone();
        for (shares, ids, width) in [([100, 0, 0, 0, 0], ["slabs", "column"], 8), ([0, 0, 100, 0, 0], ["planet_tree", "parted_tree"], 6)] {
            for _ in 0..20 {
                let mut d = big_room(width, 8);
                d.plant_formally(&planting(&kinds, shares), BARE);
                let there = pieces(&d, &ids);
                let [(id, x, y)] = there[..] else { panic!("one of them: {there:?}") };
                let wide = if ids[0] == "slabs" { 2 } else { 1 };
                assert!((2 * x + wide).abs_diff(2 * 2 + width) <= 1, "{id} at ({x}, {y}) is off to one side");
                assert_eq!(y, 2 + 8 / 2 + 1, "a row below the middle one, so its picture is in the middle");
            }
        }
    }

    #[test]
    fn a_pattern_lies_in_the_middle_of_its_room_square_with_the_slabs() {
        let kinds = kinds();
        for _ in 0..20 {
            let mut d = big_room(11, 9);
            d.plant_formally(&planting(&kinds, [0, 0, 0, 100, 0]), BARE);
            let patterns = pieces(&d, &["leaf_ring", "root_seam"]);
            let [(id, x, y)] = patterns[..] else { panic!("one pattern: {patterns:?}") };
            assert!(on_the_slabs(x, y), "({x}, {y})");
            let (w, h) = if id == "leaf_ring" { (3, 2) } else { (4, 4) };
            // Twice its middle against twice the room's: the slabs can pull it two squares
            // across and one down
            assert!((2 * x + w).abs_diff(2 * 2 + 11) <= 5 && (2 * y + h).abs_diff(2 * 2 + 9) <= 3, "{id} at ({x}, {y}) is off to one side");
        }
    }

    /// Eleven by nine, with a corridor out of the middle of its east side
    fn room_with_a_doorway() -> Dungeon {
        let mut d = big_room(11, 9);
        for x in 13..18 {
            d.tiles[6][x] = Tile::new(true, 1, 0);
        }
        d
    }

    #[test]
    fn beds_run_along_every_hedge_the_same_on_both_halves_and_keep_off_the_doorway() {
        let kinds = kinds();
        for _ in 0..20 {
            let mut d = room_with_a_doorway();
            d.plant_formally(&planting(&kinds, [0, 0, 0, 0, 100]), BARE);
            let plants = pieces(&d, &["fern", "grass"]);
            let row = |y: usize| -> Vec<usize> { plants.iter().filter(|p| p.2 == y).map(|p| p.1).collect() };
            assert_eq!(row(2), [3, 5, 7, 9, 11], "shoulder to shoulder along the top hedge");
            assert_eq!(row(10), row(2), "and the same along the bottom one");
            let column = |x: usize| -> Vec<usize> { plants.iter().filter(|p| p.1 == x && ![2, 10].contains(&p.2)).map(|p| p.2).collect() };
            assert!(!column(3).is_empty(), "a bed down the west hedge too: {plants:?}");
            assert!(column(11).iter().all(|y| column(3).contains(y)), "the east one grows on the same rows, less the doorway's");
            for &(id, x, y) in &plants {
                assert!([3, 11].contains(&x) || [2, 10].contains(&y), "({x}, {y}) is out in the middle");
                let picture = Plot::of(kinds.iter().find(|k| k.id == id).unwrap(), x, y);
                assert!(!(picture.x1 >= 12 && picture.y0 <= 6 && picture.y1 >= 6), "{id} at ({x}, {y}) leans over the doorway");
                assert!(d.tiles[y][x].walkable, "a plant is walked through");
            }
            assert!((13..18).all(|x| BARE(&d.tiles[6][x])), "the corridor stays bare");
        }
    }

    #[test]
    fn a_plant_in_a_bed_never_leans_over_a_hedge() {
        let kinds = kinds();
        for _ in 0..20 {
            // A round room: its corners are hedge, three squares deep on the edge rows
            let mut d = big_room(11, 9);
            for (x, y) in [(2, 2), (3, 2), (4, 2), (2, 3), (3, 3), (2, 4)] {
                for (cx, cy) in [(x, y), (14 - x, y), (x, 12 - y), (14 - x, 12 - y)] {
                    d.tiles[cy][cx] = Tile::new(false, 0, 0);
                }
            }
            d.plant_formally(&planting(&kinds, [0, 0, 0, 0, 100]), BARE);
            let plants = pieces(&d, &["fern", "grass"]);
            assert!(plants.len() >= 6, "beds follow the curve: {plants:?}");
            for &(id, x, y) in &plants {
                // Both test plants are three squares wide: one square to each side
                assert!((x - 1..=x + 1).all(|nx| d.tiles[y][nx].walkable), "{id} at ({x}, {y}) has a leaf on the hedge");
            }
        }
    }

    #[test]
    fn the_beds_across_from_each_other_hold_the_same_plant() {
        let kinds = kinds();
        for _ in 0..20 {
            let mut d = big_room(15, 15);
            d.plant_formally(&planting(&kinds, [0, 100, 0, 0, 100]), BARE);
            let plants = pieces(&d, &["fern", "grass"]);
            let kinds_on = |rows: bool| -> Vec<&str> {
                let mut ids: Vec<&str> = plants.iter().filter(|p| [2, 16].contains(&p.2) == rows).map(|p| p.0).collect();
                ids.dedup();
                ids
            };
            assert_eq!(kinds_on(true).len(), 1, "one plant along the top and the bottom: {plants:?}");
            assert_eq!(kinds_on(false).len(), 1, "and one down the two sides: {plants:?}");
            assert_eq!(pieces(&d, &["upside_down_tree", "lantern_tree"]).len(), 1, "round the giant in the middle");
        }
    }

    #[test]
    fn nothing_in_the_kings_garden_is_drawn_over_anything_else() {
        use crate::config::{GameConfig, LevelConfig, Location};
        use crate::game_object::GameObjectRegistry;
        let config = GameConfig::load("game_config.toml").expect("game_config.toml");
        let (objects, tiles) = (GameObjectRegistry::load_from_config(&config), crate::tile_registry::TileRegistry::load_from_config(&config));
        let garden = Location::find(&config.locations, "garden");
        assert_eq!(garden.planting, "formal");
        let depth = LevelConfig { pillar_percent: 25, giant_percent: 25, tree_percent: 25, pattern_percent: 25, bush_percent: 100, ..config.levels[0].clone() };
        let mut grown: Vec<&str> = [&garden.pillars, &garden.giants, &garden.trees, &garden.patterns, &garden.bushes].into_iter().flatten().map(String::as_str).collect();
        // A plant listed twice only comes up twice as often
        grown.sort_unstable();
        grown.dedup();
        let bushes: Vec<&str> = garden.bushes.iter().map(String::as_str).collect();
        let mut count = 0;
        for _ in 0..30 {
            let map = crate::map_generator::MapGenerator::generate_map(&tiles, &objects, Some(&depth), &garden);
            let there = pieces(&map.dungeon, &grown);
            count += there.len();
            nothing_overlaps(&map.dungeon, &there, &bushes, |&(id, x, y)| Plot::of(objects.get_object(id).unwrap(), x, y));
            for &(id, x, y) in there.iter().filter(|p| bushes.contains(&p.0)) {
                let lean = leans(objects.get_object(id).unwrap());
                assert!((x - lean..=x + lean).all(|nx| map.dungeon.tiles[y][nx].walkable), "{id} at ({x}, {y}) has a leaf on the hedge");
            }
        }
        // Thirty gardens hold about 690 things, 550 to 830 with luck, but only about 170 when no
        // beds are planted: low enough that luck never fails it, high enough to miss the beds
        assert!(count > 400, "a garden has plenty in it: {count} over 30 depths");
    }
}
