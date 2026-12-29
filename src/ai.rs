use crate::entity::{Entity, EntityController, ENERGY_PER_ACTION};
use crate::dungeon::Dungeon;
use crate::combat::{self, Fight};
use serde::{Deserialize, Serialize};

mod special;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Move,
    Attack,
    /// Thrown by a toss, in one high arc to where it lands
    Fly,
    /// A dwarf's shoulder slam: a straight run
    Dash,
    /// Rammed along by a slam, in front of the dwarf
    Slide,
    /// A slamming dwarf carrying on behind the monster they rammed, as it slides
    Ram,
    /// The action a stunned monster lost: it stands there seeing stars
    Stunned,
    /// A stone from a goblin slinger, from its square to the dwarf it hit
    Shoot,
    /// A monster's charge (the Warchief's): a straight run up to a dwarf, who it then hits
    Charge,
    /// A monster warns of what it does next round (see `Warning`): the corrupt tree heaves its
    /// trunk up over the `squares` it will hit, the werewolf howls
    Warn,
    /// The corrupt tree's trunk comes across the `squares` it marked, all at once
    Sweep,
    /// The spiky flower grows brambles on `squares`
    Grow,
    /// The hound darts out of reach after a bite
    Run,
    /// The brass gardener runs down the row of `squares` it marked, cutting whoever is on them
    Cut,
}

/// One monster action, as it happened, so clients can play a round step by step instead
/// of snapping to where it ended. A blocked move or a monster with nothing to do records
/// nothing; an action lost to a stun is recorded, so players see the turn it skipped.
/// A skill's moves go out the same way, ahead of the monster phase that follows them: a dwarf
/// or monster flying, a dwarf dashing, a monster sliding (see `GameState::toss`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MonsterStep {
    pub entity_id: String,
    pub kind: StepKind,
    /// Where the monster stood before this action
    pub from: [usize; 2],
    /// Move: the tile it stepped onto. Attack: the tile of the player it hit.
    pub to: [usize; 2],
    /// Which of its actions this round: 0 for the first, 1 for a fast monster's second
    pub action_index: u32,
    /// The monster's speed in hundredths, so clients can time a quick hop or a heavy slide
    pub speed: u32,
    /// The squares a warning marks, a sweep or a cut hits or brambles grow on (left out for the rest)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub squares: Vec<[usize; 2]>,
}

/// How far (in tiles, counting diagonals as one) a monster notices a player and starts
/// chasing them. A dwarf with a monster this close is in a fight (see `GameState::in_fight`).
pub const AGGRO_RANGE: usize = 5;

/// How close (counting diagonals as one) a dwarf has to stand to wake a sleeping monster:
/// right next to it.
pub const WAKE_RANGE: usize = 1;

/// The monster phase in the test hall, whose monsters stand still to be looked at until a dwarf
/// hurts one: then it fights like it would anywhere, so its attacks can be tried. The rest don't
/// act, but the round still passes for them, so a stun wears off when the monster would have
/// acted, as in a real fight, instead of lasting for good.
pub fn stand_still(f: &mut Fight) -> Vec<MonsterStep> {
    let mut steps = Vec::new();
    for monster in f.entities.iter_mut().filter(|e| e.controller == EntityController::AI && !e.is_hurt() && !e.asleep) {
        let actions = monster.start_round();
        steps.extend(come_round(monster, actions));
    }
    steps.extend(act(f, Entity::is_hurt));
    steps
}

/// A stunned monster loses the next action it gets: this ends the stun if it has an action
/// this round, and returns the step that shows the turn it skipped. A slow troll that gets no
/// action this round stays stunned until it does.
fn come_round(monster: &mut Entity, actions: u32) -> Option<MonsterStep> {
    if actions == 0 || !monster.statuses.stunned {
        return None;
    }
    monster.statuses.stunned = false;
    Some(MonsterStep {
        entity_id: monster.id.clone(),
        kind: StepKind::Stunned,
        from: [monster.x, monster.y],
        to: [monster.x, monster.y],
        action_index: 0,
        speed: monster.effective_speed(),
        squares: Vec::new(),
    })
}

/// Run the monster phase. The fight collects the messages and kills; this returns every
/// monster action in the order it happened.
pub fn process_ai_turns(f: &mut Fight) -> Vec<MonsterStep> {
    act(f, |_| true)
}

/// Every living monster that `takes_part` acts, in turn
fn act(f: &mut Fight, takes_part: impl Fn(&Entity) -> bool) -> Vec<MonsterStep> {
    let mut steps = Vec::new();

    let ai_indices: Vec<usize> = f.entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.controller == EntityController::AI && e.is_alive() && takes_part(e))
        .map(|(idx, _)| idx)
        .collect();

    for ai_idx in ai_indices {
        // Quills, a blast or a zap may have killed it since the phase began
        if !f.entities[ai_idx].is_alive() {
            continue;
        }
        // Pulling its shears free is all a jammed gardener does this round, so the dwarves always
        // get exactly one free turn at it, and it's ready for the round after
        if f.entities[ai_idx].jammed {
            let monster = &mut f.entities[ai_idx];
            monster.jammed = false;
            monster.energy = ENERGY_PER_ACTION.saturating_sub(monster.effective_speed());
            continue;
        }
        // Speed (less any chill) decides how many actions this monster gets this round: 0, 1 or 2
        let mut actions = f.entities[ai_idx].start_round();
        // What it warned of comes the very next round, however slow it is, so the dwarves know
        // they have exactly one turn to get out of the way
        if actions == 0 && f.entities[ai_idx].warned.is_some() {
            f.entities[ai_idx].energy = 0;
            actions = 1;
        }
        // Waking up is all a sleeping monster does this round, however quick or slow it is
        if f.entities[ai_idx].asleep {
            stir(f, ai_idx);
            continue;
        }
        let mut first = 0;
        if let Some(skipped) = come_round(&mut f.entities[ai_idx], actions) {
            steps.push(skipped);
            first = 1;
        }
        let knack = knack(f, ai_idx);
        let mut has_bitten = false;
        f.entities[ai_idx].cornered = false;
        for action_index in first..actions {
            if !f.entities[ai_idx].is_alive() {
                break;
            }
            let from = [f.entities[ai_idx].x, f.entities[ai_idx].y];
            let running = if has_bitten && knack.bites_and_runs { special::run_off(f, ai_idx, from) } else { None };
            let parts = running.unwrap_or_else(|| take_ai_action(f, ai_idx, &knack, from));
            has_bitten |= parts.iter().any(|p| p.kind == StepKind::Attack);
            for Part { kind, from, to, squares } in parts {
                steps.push(MonsterStep {
                    entity_id: f.entities[ai_idx].id.clone(),
                    kind,
                    from,
                    to,
                    action_index,
                    speed: f.entities[ai_idx].effective_speed(),
                    squares,
                });
            }
            let monster = &mut f.entities[ai_idx];
            monster.cooldowns.special = monster.cooldowns.special.saturating_sub(1);
            // Nobody gets a warning and the blow in the same round, and a jam stops it at once
            if monster.warned.is_some() || monster.jammed {
                break;
            }
        }
        // A round of its own went by, so the chop comes back after that many of them, and the
        // cleaver glints for the whole of the dwarves' turn before it lands
        let cooldowns = &mut f.entities[ai_idx].cooldowns;
        cooldowns.chop = cooldowns.chop.saturating_sub(1);
    }

    // Once everyone has had their turn, so no wolf rages in the same round it was roused. One that
    // lost its turn to a stun is over it by now, but it missed the howl.
    let seeing_stars: Vec<String> = steps.iter()
        .filter(|s| s.kind == StepKind::Stunned)
        .map(|s| s.entity_id.clone())
        .collect();
    steps.extend(special::rouse_packs(f, |e| takes_part(e) && !seeing_stars.contains(&e.id)));
    steps
}

/// One part of a monster's action, as `MonsterStep` sends it
struct Part {
    kind: StepKind,
    from: [usize; 2],
    to: [usize; 2],
    squares: Vec<[usize; 2]>,
}

impl Part {
    fn new(kind: StepKind, from: [usize; 2], to: [usize; 2]) -> Self {
        Self { kind, from, to, squares: Vec::new() }
    }
}

/// What a monster does besides walking up and swinging, from its object
#[derive(Default)]
struct Knack {
    /// Throws at a dwarf this far away (0: never)
    ranged_reach: usize,
    /// Doesn't step back from a dwarf next to it, though it throws
    stands_ground: bool,
    /// Runs down a dwarf this far away in a straight line (0: never)
    charge_reach: usize,
    /// Its chop, if it has one
    chop: Option<Chop>,
    // The garden's (see `special`): how many of its turns between two of its special moves, and
    // their numbers
    sweep_cooldown: Option<u32>,
    sweep_power_percent: u32,
    rage_cooldown: Option<u32>,
    rage_blows: u32,
    howl_reach: usize,
    bramble_cooldown: Option<u32>,
    bramble_rounds: u32,
    bites_and_runs: bool,
    cut_cooldown: Option<u32>,
    cut_reach: usize,
    cut_power_percent: u32,
}

/// A blow that leaves a dwarf bleeding, ready again `cooldown` of the monster's rounds after it's used
#[derive(Clone, Copy)]
struct Chop {
    cooldown: u32,
    stacks: u32,
    damage: u32,
    rounds: u32,
}

fn knack(f: &Fight, idx: usize) -> Knack {
    let Some(o) = f.registry.get_object(&f.entities[idx].object_id) else { return Knack::default() };
    Knack {
        ranged_reach: o.ranged_reach.unwrap_or(0) as usize,
        stands_ground: o.stands_ground.unwrap_or(false),
        charge_reach: o.charge_reach.unwrap_or(0) as usize,
        sweep_cooldown: o.sweep_cooldown,
        sweep_power_percent: o.sweep_power_percent.unwrap_or(100),
        rage_cooldown: o.rage_cooldown,
        rage_blows: o.rage_blows.unwrap_or(1),
        howl_reach: o.howl_reach.unwrap_or(0) as usize,
        bramble_cooldown: o.bramble_cooldown,
        bramble_rounds: o.bramble_rounds.unwrap_or(1),
        bites_and_runs: o.bites_and_runs.unwrap_or(false),
        cut_cooldown: o.cut_cooldown,
        cut_reach: o.cut_reach.unwrap_or(1) as usize,
        cut_power_percent: o.cut_power_percent.unwrap_or(100),
        chop: o.chop_cooldown.map(|cooldown| Chop {
            cooldown,
            stacks: o.chop_bleed_stacks.unwrap_or(1),
            damage: o.chop_bleed_damage.unwrap_or(1),
            rounds: o.chop_bleed_rounds.unwrap_or(3),
        }),
    }
}

/// Monster `ai_idx` hits dwarf `t` next to it: a chop if it has one ready, else a plain swing
fn strike(f: &mut Fight, ai_idx: usize, t: usize) {
    match knack(f, ai_idx).chop.filter(|_| f.entities[ai_idx].cooldowns.chop == 0) {
        Some(c) => {
            combat::chop(f, ai_idx, t, c.stacks, c.damage, c.rounds);
            // Ticked down at the end of this round too, so it's ready again after `cooldown` rounds
            f.entities[ai_idx].cooldowns.chop = c.cooldown;
        }
        None => combat::melee(f, ai_idx, t),
    }
}

/// One action for the AI entity at `ai_idx`, standing at `at`: what it did, in parts. What it
/// warned of last round comes first, then a special move that's ready (see `special`). A slinger throws at a dwarf in its line of fire, or steps back from one next to
/// it, but only once: a dwarf who catches up with it gets a fight; a charger runs down a dwarf in
/// a straight line and hits them, two parts of one action.
/// Otherwise it attacks an adjacent player, steps toward a player in range, or wanders. Empty
/// if it ended up doing nothing (blocked).
fn take_ai_action(f: &mut Fight, ai_idx: usize, knack: &Knack, at: [usize; 2]) -> Vec<Part> {
    if let Some(warning) = f.entities[ai_idx].warned.take() {
        if let Some(parts) = special::carry_out(f, ai_idx, knack, warning, at) {
            return parts;
        }
    }
    if let Some(parts) = special::begin(f, ai_idx, knack, at) {
        return parts;
    }
    if knack.ranged_reach > 0 {
        if knack.stands_ground || nearest_dwarf(f, at[0], at[1]) > 1 {
            f.entities[ai_idx].stepped_back = false;
        } else if !f.entities[ai_idx].stepped_back {
            if let Some(to) = back_off(f, ai_idx) {
                f.entities[ai_idx].stepped_back = true;
                return vec![Part::new(StepKind::Move, at, to)];
            }
        }
        if let Some(t) = dwarf_in_line(f, ai_idx, 2..=knack.ranged_reach, false) {
            // A thrown stone is a blow like any other, so the dwarf's items answer it
            combat::skill_blow(f, ai_idx, t, 100);
            return vec![Part::new(StepKind::Shoot, at, [f.entities[t].x, f.entities[t].y])];
        }
    }
    if knack.charge_reach > 0 {
        if let Some(t) = dwarf_in_line(f, ai_idx, 2..=knack.charge_reach, true) {
            return charge(f, ai_idx, t, at);
        }
    }
    walk_or_swing(f, ai_idx).map(|(kind, to)| Part::new(kind, at, to)).into_iter().collect()
}

/// The nearest living dwarf a straight line away (any of the 8 ways, or only the 4 straight
/// ones if `straight`, for a charge), at a distance in `reach`, with nothing between: no wall,
/// nothing solid, nobody standing there. A throw goes over brambles; a charge doesn't go through.
fn dwarf_in_line(f: &Fight, ai_idx: usize, reach: std::ops::RangeInclusive<usize>, straight: bool) -> Option<usize> {
    let (x, y) = (f.entities[ai_idx].x, f.entities[ai_idx].y);
    (0..f.entities.len())
        .filter(|&i| f.entities[i].controller == EntityController::Player && f.entities[i].is_alive())
        .filter_map(|i| {
            let (dx, dy) = (f.entities[i].x as i64 - x as i64, f.entities[i].y as i64 - y as i64);
            let in_line = if straight { dx == 0 || dy == 0 } else { dx == 0 || dy == 0 || dx.abs() == dy.abs() };
            let distance = dx.abs().max(dy.abs()) as usize;
            if !in_line || !reach.contains(&distance) {
                return None;
            }
            let (sx, sy) = (dx.signum(), dy.signum());
            let clear = (1..distance as i64).all(|k| {
                let (cx, cy) = ((x as i64 + sx * k) as usize, (y as i64 + sy * k) as usize);
                let open = if straight { f.dungeon.is_walkable(cx, cy) } else { f.dungeon.is_open(cx, cy) };
                open && !f.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (cx, cy))
            });
            clear.then_some((distance, i))
        })
        .min()
        .map(|(_, i)| i)
}

/// How many squares the nearest living dwarf is from (x, y), diagonals counting as one
fn nearest_dwarf(f: &Fight, x: usize, y: usize) -> usize {
    f.entities.iter()
        .filter(|e| e.controller == EntityController::Player && e.is_alive())
        .map(|e| e.x.abs_diff(x).max(e.y.abs_diff(y)))
        .min()
        .unwrap_or(usize::MAX)
}

/// A monster with a dwarf right next to it (diagonals too) steps back to a free square no
/// dwarf stands next to, the one furthest from them. None if there's nowhere to go: then it
/// fights.
fn back_off(f: &mut Fight, ai_idx: usize) -> Option<[usize; 2]> {
    let (x, y) = (f.entities[ai_idx].x, f.entities[ai_idx].y);
    let nearest = |sx: usize, sy: usize| nearest_dwarf(f, sx, sy);
    let (dx, dy) = [(0, -1), (0, 1), (-1, 0), (1, 0)].into_iter()
        .filter_map(|(dx, dy): (i32, i32)| {
            let (nx, ny) = (x.checked_add_signed(dx as isize)?, y.checked_add_signed(dy as isize)?);
            let free = f.dungeon.is_walkable(nx, ny) && !f.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (nx, ny));
            (free && nearest(nx, ny) >= 2).then_some((nearest(nx, ny), (dx, dy)))
        })
        .max_by_key(|&(distance, _)| distance)?
        .1;
    if !move_entity(f.entities, f.dungeon, ai_idx, dx, dy) {
        return None;
    }
    combat::stepped_onto(f, ai_idx);
    Some([f.entities[ai_idx].x, f.entities[ai_idx].y])
}

/// The charger at `ai_idx` runs straight at dwarf `t` to the square in front of them, catching
/// fire on any burning square it crosses, and hits them if it's still standing
fn charge(f: &mut Fight, ai_idx: usize, t: usize, at: [usize; 2]) -> Vec<Part> {
    let target = [f.entities[t].x, f.entities[t].y];
    let (sx, sy) = ((target[0] as i32 - at[0] as i32).signum(), (target[1] as i32 - at[1] as i32).signum());
    let run = at[0].abs_diff(target[0]).max(at[1].abs_diff(target[1])) - 1;
    for _ in 0..run {
        if !f.entities[ai_idx].is_alive() || !move_entity(f.entities, f.dungeon, ai_idx, sx, sy) {
            break;
        }
        combat::stepped_onto(f, ai_idx);
    }
    let landed = [f.entities[ai_idx].x, f.entities[ai_idx].y];
    let mut parts = vec![Part::new(StepKind::Charge, at, landed)];
    let next_to = landed[0].abs_diff(target[0]) + landed[1].abs_diff(target[1]) == 1;
    if f.entities[ai_idx].is_alive() && next_to {
        strike(f, ai_idx, t);
        parts.push(Part::new(StepKind::Attack, landed, target));
    }
    parts
}

/// The plain monster's action: attack an adjacent player, step toward a player in range, or
/// wander. Returns what it did and the tile it moved to or hit, or None if it ended up doing
/// nothing (blocked).
fn walk_or_swing(f: &mut Fight, ai_idx: usize) -> Option<(StepKind, [usize; 2])> {
    // Player positions for the AI to chase. Taken per action, since a player may have
    // died to this monster's previous action.
    let player_positions: Vec<(usize, usize)> = f.entities
        .iter()
        .filter(|e| e.controller == EntityController::Player && e.is_alive())
        .map(|e| (e.x, e.y))
        .collect();

    let ai_x = f.entities[ai_idx].x;
    let ai_y = f.entities[ai_idx].y;

    // Find the nearest player within AGGRO_RANGE
    let mut nearest_player: Option<(usize, usize)> = None;
    let mut min_distance = AGGRO_RANGE + 1;

    for (px, py) in &player_positions {
        let distance = ai_x.abs_diff(*px).max(ai_y.abs_diff(*py)); // Chebyshev distance
        if distance <= AGGRO_RANGE && distance < min_distance {
            min_distance = distance;
            nearest_player = Some((*px, *py));
        }
    }

    let (dx, dy) = if let Some((target_x, target_y)) = nearest_player {
        // Check if player is adjacent (orthogonal only, no diagonal attacks)
        let dx = target_x as i32 - ai_x as i32;
        let dy = target_y as i32 - ai_y as i32;
        let is_adjacent_orthogonal = (dx.abs() == 1 && dy == 0) || (dx == 0 && dy.abs() == 1);

        // If player is orthogonally adjacent, attack directly
        if is_adjacent_orthogonal {
            let target_idx = f.entities.iter().position(|e| {
                e.x == target_x && e.y == target_y && e.is_alive() && e.controller == EntityController::Player
            })?;
            strike(f, ai_idx, target_idx);
            return Some((StepKind::Attack, [target_x, target_y]));
        }
        // Use pathfinding to find the best move towards player.
        // If pathfinding fails, monster stays in place (blocked).
        find_path_step(f.entities, f.dungeon, ai_x, ai_y, target_x, target_y, ai_idx)?
    } else {
        // No player nearby, wander randomly
        let directions = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        use rand::Rng;
        directions[rand::thread_rng().gen_range(0..directions.len())]
    };

    if !move_entity(f.entities, f.dungeon, ai_idx, dx, dy) {
        return None;
    }
    // Walking into fire sets it alight
    combat::stepped_onto(f, ai_idx);
    Some((StepKind::Move, [f.entities[ai_idx].x, f.entities[ai_idx].y]))
}

/// A sleeping monster's round: it wakes if it's been hurt or a dwarf stands next to it.
fn stir(f: &mut Fight, ai_idx: usize) {
    let monster = &f.entities[ai_idx];
    let hurt = monster.is_hurt();
    let dwarf_close = f.entities.iter().any(|e| {
        e.controller == EntityController::Player && e.is_alive()
            && e.x.abs_diff(monster.x).max(e.y.abs_diff(monster.y)) <= WAKE_RANGE
    });
    if hurt || dwarf_close {
        f.wake(ai_idx);
    }
}

// BFS pathfinding to find the next step towards target
pub fn find_path_step(
    entities: &[Entity],
    dungeon: &Dungeon,
    start_x: usize,
    start_y: usize,
    target_x: usize,
    target_y: usize,
    entity_idx: usize,
) -> Option<(i32, i32)> {
    use std::collections::{VecDeque, HashSet, HashMap};
    
    // Monsters move and attack orthogonally only. A player standing diagonally is two
    // orthogonal steps away, so the BFS below steps the monster into attack range
    // instead of returning a diagonal move that would be blocked by the player.
    let dx = target_x as i32 - start_x as i32;
    let dy = target_y as i32 - start_y as i32;
    
    // BFS to find path
    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    let mut parent = HashMap::new();
    
    queue.push_back((start_x, start_y));
    visited.insert((start_x, start_y));
    
    while let Some((x, y)) = queue.pop_front() {
        if x == target_x && y == target_y {
            // Reconstruct path to find first step
            let mut current = (target_x, target_y);
            let mut path = Vec::new();
            
            while current != (start_x, start_y) {
                path.push(current);
                if let Some(&prev) = parent.get(&current) {
                    current = prev;
                } else {
                    break;
                }
            }
            
            if let Some(&(first_x, first_y)) = path.last() {
                let step_dx = first_x as i32 - start_x as i32;
                let step_dy = first_y as i32 - start_y as i32;
                return Some((step_dx.signum(), step_dy.signum()));
            }
            break;
        }
        
        // Check all 4 directions
        let neighbors = [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ];
        
        for (nx, ny) in neighbors.iter() {
            if *nx >= dungeon.width || *ny >= dungeon.height {
                continue;
            }
            
            if visited.contains(&(*nx, *ny)) {
                continue;
            }
            
            // Check if tile is walkable
            if !dungeon.is_walkable(*nx, *ny) {
                continue;
            }
            
            // Check if position is occupied by another entity (except target)
            if entities.iter().any(|e| {
                e.id != entities[entity_idx].id && 
                e.x == *nx && 
                e.y == *ny && 
                e.is_alive() &&
                !(e.x == target_x && e.y == target_y) // Allow target position
            }) {
                continue;
            }
            
            visited.insert((*nx, *ny));
            parent.insert((*nx, *ny), (x, y));
            queue.push_back((*nx, *ny));
        }
    }
    
    // No path (e.g. another monster blocks the corridor): take one orthogonal step that
    // closes the distance, preferring the longer axis, if that tile is open. Never diagonal,
    // so monsters can't cut through wall corners.
    let mut candidates = Vec::new();
    let x_step = (dx.signum(), 0);
    let y_step = (0, dy.signum());
    if dx.abs() >= dy.abs() {
        candidates.push(x_step);
        candidates.push(y_step);
    } else {
        candidates.push(y_step);
        candidates.push(x_step);
    }
    candidates.into_iter()
        .filter(|&(sx, sy)| sx != 0 || sy != 0)
        .find(|&(sx, sy)| {
            let nx = start_x as i32 + sx;
            let ny = start_y as i32 + sy;
            if nx < 0 || ny < 0 {
                return false;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            nx < dungeon.width && ny < dungeon.height && dungeon.is_walkable(nx, ny) &&
                !entities.iter().any(|e| e.is_alive() && e.x == nx && e.y == ny)
        })
}

// Helper function to move an entity (extracted from GameState for reuse).
// Returns true if it moved.
fn move_entity(
    entities: &mut [Entity],
    dungeon: &Dungeon,
    entity_idx: usize,
    dx: i32,
    dy: i32,
) -> bool {
    if entity_idx >= entities.len() {
        return false;
    }
    // Only single orthogonal steps are legal
    if dx.abs() + dy.abs() != 1 {
        return false;
    }
    
    // Update facing direction based on horizontal movement
    if dx > 0 {
        // Moving right
        entities[entity_idx].facing_right = true;
    } else if dx < 0 {
        // Moving left
        entities[entity_idx].facing_right = false;
    }
    // If dx == 0, keep current facing direction
    
    let entity = &entities[entity_idx];
    let new_x = entity.x as i32 + dx;
    let new_y = entity.y as i32 + dy;
    
    if new_x >= 0 && new_y >= 0 {
        let new_x = new_x as usize;
        let new_y = new_y as usize;
        
        // Check bounds
        if new_x >= dungeon.width || new_y >= dungeon.height {
            return false;
        }
        
        // Check if tile is walkable
        if !dungeon.is_walkable(new_x, new_y) {
            return false;
        }
        
        // Check if there's another entity at the target position
        if entities.iter().any(|e| e.id != entities[entity_idx].id && e.x == new_x && e.y == new_y && e.is_alive()) {
            return false;  // Can't move through other entities
        }
        
        // Move the entity
        entities[entity_idx].x = new_x;
        entities[entity_idx].y = new_y;
        return true;
    }
    false
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::Tile;
    use crate::game_object::GameObjectRegistry;

    /// A map from ASCII rows: '#' is wall, anything else is floor.
    fn dungeon(rows: &[&str]) -> Dungeon {
        let tiles = rows.iter()
            .map(|r| r.chars().map(|c| Tile::new(c != '#', 0, 0)).collect())
            .collect();
        Dungeon { width: rows[0].len(), height: rows.len(), tiles, rooms: Vec::new(), blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() }
    }

    fn entity(id: &str, x: usize, y: usize, controller: EntityController) -> Entity {
        // attack 5, no spread or crits, 100 HP
        let mut e = Entity::new(id.to_string(), x, y, id.to_string(), 100, controller);
        e.attack = 5;
        e
    }

    fn registry() -> GameObjectRegistry {
        GameObjectRegistry::load_from_config(&crate::config::GameConfig { game_objects: Vec::new(), levels: Vec::new(), locations: Vec::new(), progression: Default::default(), party: Default::default(), room_features: Default::default(), lighting: Default::default(), skills: Default::default() })
    }

    /// One monster phase on `d`
    fn phase(entities: &mut [Entity], d: &Dungeon) -> Vec<MonsterStep> {
        let mut d = d.clone();
        let reg = registry();
        let (mut consumables, mut fires) = (Vec::new(), Vec::new());
        let mut f = Fight::new(entities, &mut d, &reg, &mut consumables, &mut fires);
        process_ai_turns(&mut f)
    }

    #[test]
    fn diagonal_target_gets_an_orthogonal_step() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let entities = vec![entity("orc", 1, 1, EntityController::AI), entity("p", 2, 2, EntityController::Player)];
        let (dx, dy) = find_path_step(&entities, &d, 1, 1, 2, 2, 0).expect("a step");
        assert_eq!(dx.abs() + dy.abs(), 1, "step ({dx},{dy}) must be orthogonal");
    }

    #[test]
    fn monster_diagonal_to_player_closes_in_and_attacks() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let mut entities = vec![entity("orc", 1, 1, EntityController::AI), entity("p", 2, 2, EntityController::Player)];

        phase(&mut entities, &d);
        let (ox, oy) = (entities[0].x, entities[0].y);
        assert_eq!(ox.abs_diff(2) + oy.abs_diff(2), 1, "orc at ({ox},{oy}) should now be orthogonally adjacent");

        phase(&mut entities, &d);
        assert!(entities[1].current_health < 100, "orc should have attacked on its second turn");
    }

    #[test]
    fn a_double_speed_monster_closes_in_and_attacks_in_one_round() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let mut orc = entity("orc", 1, 1, EntityController::AI);
        orc.speed = 200;
        let mut entities = vec![orc, entity("p", 2, 2, EntityController::Player)];
        phase(&mut entities, &d);
        assert!(entities[1].current_health < 100, "step in, then hit, in the same round");
    }

    #[test]
    fn a_double_action_round_is_recorded_as_two_steps_in_order() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let mut orc = entity("orc", 1, 1, EntityController::AI);
        orc.speed = 200;
        let mut entities = vec![orc, entity("p", 2, 2, EntityController::Player)];
        let steps = phase(&mut entities, &d);

        assert_eq!(steps.len(), 2, "{steps:?}");
        let (step, hit) = (&steps[0], &steps[1]);
        assert_eq!((step.kind, step.action_index, step.from), (StepKind::Move, 0, [1, 1]));
        assert_eq!(step.to, [entities[0].x, entities[0].y], "the move ends where the orc now stands");
        assert_eq!((hit.kind, hit.action_index, hit.from, hit.to), (StepKind::Attack, 1, step.to, [2, 2]));
        assert!(steps.iter().all(|s| s.entity_id == "orc" && s.speed == 200));
    }

    #[test]
    fn a_blocked_or_idle_monster_records_no_steps() {
        // Boxed in by walls: every wander fails
        let d = dungeon(&["###", "#.#", "###"]);
        let mut entities = vec![entity("orc", 1, 1, EntityController::AI)];
        for _ in 0..10 {
            let steps = phase(&mut entities, &d);
            assert!(steps.is_empty(), "{steps:?}");
        }
    }

    #[test]
    fn a_speed_zero_monster_never_acts() {
        let d = dungeon(&["#####", "#...#", "#####"]);
        let mut totem = entity("totem", 1, 1, EntityController::AI);
        totem.speed = 0;
        let mut entities = vec![totem, entity("p", 2, 1, EntityController::Player)];
        for _ in 0..10 {
            let steps = phase(&mut entities, &d);
            assert!(steps.is_empty());
        }
        assert_eq!(entities[1].current_health, 100);
        assert_eq!((entities[0].x, entities[0].y), (1, 1));
    }

    #[test]
    fn monster_never_cuts_a_wall_corner() {
        // The orc's only way toward the player is diagonal between two walls
        let d = dungeon(&["#####", "#.###", "##.##", "#####"]);
        let mut entities = vec![entity("orc", 1, 1, EntityController::AI), entity("p", 2, 2, EntityController::Player)];
        assert_eq!(find_path_step(&entities, &d, 1, 1, 2, 2, 0), None);
        phase(&mut entities, &d);
        assert_eq!((entities[0].x, entities[0].y), (1, 1));
        assert_eq!(entities[1].current_health, 100);
    }
}
