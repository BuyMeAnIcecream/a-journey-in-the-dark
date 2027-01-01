//! What the King's Garden's monsters and the Warchief do besides walking up and swinging. Each is switched on by
//! numbers on the monster's object in `game_config.toml`:
//!
//! - `sweep_cooldown`: the corrupt tree heaves up its trunk, and next round brings it across the
//!   three squares it marked.
//! - `rage_cooldown`: the werewolf howls, and next round hits three times.
//! - `howl_reach`: the pack leader's howl sends every werewolf near it into a rage too.
//! - `bramble_cooldown`: the spiky flower grows a row of brambles between it and a dwarf.
//! - `bites_and_runs`: the hound bites, then gets out of reach if it still has an action.
//! - `cut_cooldown`: the brass gardener opens its shears along a row, and next round charges down
//!   it, cutting everyone there. Then it's jammed for a round (`Entity::jammed`).
//! - `charge_reach`: the Warchief lines up along a row, and next round runs down it into the first
//!   dwarf there.
//!
//! None of them does it every time it could: `skill_chance_percent` says how often, so nobody can
//! count the turns to the next one.
//!
//! The tree, the werewolf, the gardener and the Warchief warn a round ahead (`Entity::warned`), so a dwarf always
//! has one turn to do something about it: step away, or knock the monster silly, which makes it forget.

use super::{back_off, dwarf_in_line, knack, nearest_dwarf, Knack, MonsterStep, Part, StepKind, AGGRO_RANGE};
use crate::combat::{self, Fight};
use crate::dungeon::{squares_between, Bramble};
use crate::entity::{Entity, EntityController, Warning};

/// The living dwarf right above, below or beside monster `ai_idx`, where it can hit them
fn dwarf_beside(f: &Fight, ai_idx: usize) -> Option<usize> {
    let (x, y) = (f.entities[ai_idx].x, f.entities[ai_idx].y);
    f.entities.iter().position(|e| {
        e.controller == EntityController::Player && e.is_alive() && e.x.abs_diff(x) + e.y.abs_diff(y) == 1
    })
}

/// The square in front of (x, y) in direction `front`, and the one on each side of it. The one
/// in front comes first; any off the map's edge are left out.
fn row_in_front((x, y): (usize, usize), (fx, fy): (isize, isize)) -> Vec<(usize, usize)> {
    [0, -1, 1].into_iter()
        .filter_map(|side| Some((x.checked_add_signed(fx + side * fy)?, y.checked_add_signed(fy + side * fx)?)))
        .collect()
}

fn as_steps(squares: &[(usize, usize)]) -> Vec<[usize; 2]> {
    squares.iter().map(|&(x, y)| [x, y]).collect()
}

/// Monster `ai_idx` uses its special move if it has one ready, a dwarf to use it on, and feels like
/// it: a warning, or a flower's brambles. None if it does something ordinary instead.
pub(super) fn begin(f: &mut Fight, ai_idx: usize, knack: &Knack, at: [usize; 2]) -> Option<Vec<Part>> {
    if f.entities[ai_idx].cooldowns.special > 0 || !knack.feels_like_it() {
        return None;
    }
    if knack.charge_reach > 0 {
        return line_up(f, ai_idx, knack, at);
    }
    if let Some(cooldown) = knack.bramble_cooldown {
        return grow_brambles(f, ai_idx, knack, cooldown, at);
    }
    if let Some(cooldown) = knack.cut_cooldown {
        return open_shears(f, ai_idx, knack, cooldown, at);
    }
    let cooldown = knack.sweep_cooldown.or(knack.rage_cooldown)?;
    let pack = pack_of(f, ai_idx, knack);
    let t = dwarf_beside(f, ai_idx).or_else(|| pack.iter().find_map(|&wolf| dwarf_beside(f, wolf)))?;
    let target = [f.entities[t].x, f.entities[t].y];
    let mut part = Part::new(StepKind::Warn, at, at);
    let warning = if knack.sweep_cooldown.is_some() {
        let front = (target[0] as isize - at[0] as isize, target[1] as isize - at[1] as isize);
        let squares: Vec<_> = row_in_front((at[0], at[1]), front).into_iter()
            .filter(|&(x, y)| f.dungeon.is_open(x, y))
            .collect();
        part.squares = as_steps(&squares);
        combat::sweep_warning(f, ai_idx);
        Warning::Sweep { squares }
    } else {
        if pack.is_empty() { combat::howl(f, ai_idx) } else { combat::howl_for_the_pack(f, ai_idx) }
        Warning::Rage
    };
    let monster = &mut f.entities[ai_idx];
    if target[0] != at[0] {
        monster.facing_right = target[0] > at[0];
    }
    monster.warned = Some(warning);
    monster.cooldowns.special = cooldown;
    Some(vec![part])
}

/// The others that monster `leader`'s howl reaches: awake, and able to rage themselves
fn pack_of(f: &Fight, leader: usize, knack_of_leader: &Knack) -> Vec<usize> {
    let (x, y) = (f.entities[leader].x, f.entities[leader].y);
    (0..f.entities.len())
        .filter(|&i| i != leader && f.entities[i].is_alive() && !f.entities[i].asleep)
        .filter(|&i| f.entities[i].x.abs_diff(x).max(f.entities[i].y.abs_diff(y)) <= knack_of_leader.howl_reach)
        .filter(|&i| knack(f, i).rage_cooldown.is_some())
        .collect()
}

/// The end of the monsters' round: every wolf near a pack leader who howled this round is in a rage
/// with it, and hits like one next round. It counts as its own rage, so it doesn't howl for another
/// right after. A stunned wolf hears nothing, and nor does one that `can_hear` says no to.
pub(super) fn rouse_packs(f: &mut Fight, can_hear: impl Fn(&Entity) -> bool) -> Vec<MonsterStep> {
    let mut steps = Vec::new();
    // Listed before anyone is roused: a leader roused by another doesn't pass the howl on
    let howled: Vec<usize> = (0..f.entities.len())
        .filter(|&i| f.entities[i].is_alive() && f.entities[i].warned == Some(Warning::Rage))
        .collect();
    for leader in howled {
        for wolf in pack_of(f, leader, &knack(f, leader)) {
            let cooldown = knack(f, wolf).rage_cooldown.unwrap_or(0);
            let wolf = &mut f.entities[wolf];
            if wolf.warned.is_some() || wolf.statuses.stunned || !can_hear(wolf) {
                continue;
            }
            wolf.warned = Some(Warning::Rage);
            // This round would have counted, had it howled itself
            wolf.cooldowns.special = cooldown.saturating_sub(1);
            steps.push(MonsterStep {
                entity_id: wolf.id.clone(),
                kind: StepKind::Warn,
                from: [wolf.x, wolf.y],
                to: [wolf.x, wolf.y],
                action_index: 0,
                speed: wolf.effective_speed(),
                squares: Vec::new(),
            });
        }
    }
    steps
}

/// Monster `ai_idx` does what it warned of last round. A trunk comes down on its marks whether
/// anyone still stands there or not, and shears and the Warchief charge down their row the same way; a rage with
/// nobody in reach is wasted (None), and the werewolf goes after them like any other monster.
pub(super) fn carry_out(f: &mut Fight, ai_idx: usize, knack: &Knack, warning: Warning, at: [usize; 2]) -> Option<Vec<Part>> {
    match warning {
        Warning::Sweep { squares } => {
            let caught: Vec<usize> = (0..f.entities.len())
                .filter(|&i| f.entities[i].controller == EntityController::Player && squares.contains(&(f.entities[i].x, f.entities[i].y)))
                .filter(|&i| f.entities[i].is_alive())
                .collect();
            if caught.is_empty() {
                combat::sweep_missed(f, ai_idx);
            }
            for t in caught {
                combat::skill_blow(f, ai_idx, t, knack.sweep_power_percent);
            }
            let middle = squares.first().map_or(at, |&(x, y)| [x, y]);
            let mut part = Part::new(StepKind::Sweep, at, middle);
            part.squares = as_steps(&squares);
            Some(vec![part])
        }
        Warning::Rage => {
            let t = dwarf_beside(f, ai_idx)?;
            let target = [f.entities[t].x, f.entities[t].y];
            let mut parts = Vec::new();
            for _ in 0..knack.rage_blows {
                // Quills may finish the werewolf first, or the dwarf may be down already
                if !f.entities[ai_idx].is_alive() || !f.entities[t].is_alive() {
                    break;
                }
                combat::skill_blow(f, ai_idx, t, 100);
                parts.push(Part::new(StepKind::Attack, at, target));
            }
            Some(parts)
        }
        Warning::Cut { squares } => Some(vec![cut(f, ai_idx, knack, &squares, at)]),
        Warning::Charge { squares } => Some(charge(f, ai_idx, knack, &squares, at)),
    }
}

/// The squares from `at` in direction (dx, dy), up to `reach` of them, as far as the first thing
/// a charge can't get past: a hedge, a pillar, a closed chest. Brambles and bodies don't stop shears.
fn row_ahead(f: &Fight, at: [usize; 2], (dx, dy): (isize, isize), reach: usize) -> Vec<(usize, usize)> {
    (1..=reach as isize)
        .map_while(|k| Some((at[0].checked_add_signed(dx * k)?, at[1].checked_add_signed(dy * k)?)))
        .take_while(|&(x, y)| f.dungeon.is_open(x, y))
        .collect()
}

/// The gardener opens its shears along the row toward the nearest dwarf in a straight line from it.
/// The row runs on past them, so stepping straight back isn't enough. Only at a dwarf near enough
/// to be in the fight, who gets a turn to step aside.
fn open_shears(f: &mut Fight, ai_idx: usize, knack: &Knack, cooldown: u32, at: [usize; 2]) -> Option<Vec<Part>> {
    let is_dwarf = |&(x, y): &(usize, usize)| {
        f.entities.iter().any(|e| e.controller == EntityController::Player && e.is_alive() && (e.x, e.y) == (x, y))
    };
    let (_, squares) = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter()
        .map(|way| row_ahead(f, at, way, knack.cut_reach))
        .filter_map(|row| Some((row.iter().take(AGGRO_RANGE).position(is_dwarf)?, row)))
        .min()?;
    let mut part = Part::new(StepKind::Warn, at, at);
    part.squares = as_steps(&squares);
    let ahead = squares[0].0;
    let monster = &mut f.entities[ai_idx];
    if ahead != at[0] {
        monster.facing_right = ahead > at[0];
    }
    monster.warned = Some(Warning::Cut { squares });
    monster.cooldowns.special = cooldown;
    combat::shears_open(f, ai_idx);
    Some(vec![part])
}

/// The gardener runs down its row: a blow for whoever is on each square, dwarf or monster, on
/// past anyone who survives it, to the last square with room for it. Then it's jammed.
fn cut(f: &mut Fight, ai_idx: usize, knack: &Knack, squares: &[(usize, usize)], at: [usize; 2]) -> Part {
    for &(x, y) in squares {
        // A friend who joined since the warning may have brought a chest with them
        if !f.dungeon.is_open(x, y) {
            break;
        }
        if f.dungeon.brambles.iter().any(|b| (b.x, b.y) == (x, y)) {
            combat::trim_bramble(f, ai_idx, (x, y));
        }
        let someone = |f: &Fight| f.entities.iter().position(|e| e.is_alive() && (e.x, e.y) == (x, y));
        if let Some(t) = someone(f) {
            combat::skill_blow(f, ai_idx, t, knack.cut_power_percent);
        }
        // Quills may stop it halfway
        if !f.entities[ai_idx].is_alive() {
            break;
        }
        if someone(f).is_none() {
            (f.entities[ai_idx].x, f.entities[ai_idx].y) = (x, y);
            combat::stepped_onto(f, ai_idx);
        }
    }
    let gardener = &mut f.entities[ai_idx];
    let mut part = Part::new(StepKind::Cut, at, [gardener.x, gardener.y]);
    part.squares = as_steps(squares);
    if gardener.is_alive() {
        gardener.jammed = true;
        combat::jam(f, ai_idx);
    }
    part
}

/// The Warchief marks the row he will run down next round: his whole reach toward a dwarf in a
/// straight line from him, as far as the first thing that would stop him. The row runs on past
/// them, so backing up isn't enough.
fn line_up(f: &mut Fight, ai_idx: usize, knack: &Knack, at: [usize; 2]) -> Option<Vec<Part>> {
    let t = dwarf_in_line(f, ai_idx, 2..=knack.charge_reach, true)?;
    let way = |to: usize, from: usize| (to as isize - from as isize).signum();
    let (dx, dy) = (way(f.entities[t].x, at[0]), way(f.entities[t].y, at[1]));
    let squares: Vec<_> = row_ahead(f, at, (dx, dy), knack.charge_reach).into_iter()
        // Unlike shears, he doesn't go through brambles
        .take_while(|&(x, y)| f.dungeon.is_walkable(x, y))
        .collect();
    let mut part = Part::new(StepKind::Warn, at, at);
    part.squares = as_steps(&squares);
    let charger = &mut f.entities[ai_idx];
    if dx != 0 {
        charger.facing_right = dx > 0;
    }
    charger.warned = Some(Warning::Charge { squares });
    combat::charge_warning(f, ai_idx);
    Some(vec![part])
}

/// The Warchief runs down the row he marked, catching fire on any burning square he crosses, until
/// someone or something is in the way. A dwarf there is hit, whoever they are: a friend can step in
/// and take it. Another monster only spoils the run.
fn charge(f: &mut Fight, ai_idx: usize, knack: &Knack, squares: &[(usize, usize)], at: [usize; 2]) -> Vec<Part> {
    let mut in_the_way = None;
    for &(x, y) in squares {
        in_the_way = f.entities.iter().position(|e| e.is_alive() && (e.x, e.y) == (x, y));
        // A chest may have turned up since the warning, with a friend who joined
        if in_the_way.is_some() || !f.entities[ai_idx].is_alive() || !f.dungeon.is_walkable(x, y) {
            break;
        }
        (f.entities[ai_idx].x, f.entities[ai_idx].y) = (x, y);
        combat::stepped_onto(f, ai_idx);
    }
    let landed = [f.entities[ai_idx].x, f.entities[ai_idx].y];
    let mut run = Part::new(StepKind::Charge, at, landed);
    run.squares = as_steps(squares);
    let mut parts = vec![run];
    if !f.entities[ai_idx].is_alive() {
        return parts;
    }
    match in_the_way.filter(|&t| f.entities[t].controller == EntityController::Player) {
        Some(t) => {
            let target = [f.entities[t].x, f.entities[t].y];
            combat::skill_blow(f, ai_idx, t, knack.charge_power_percent);
            parts.push(Part::new(StepKind::Attack, landed, target));
        }
        None => combat::charge_missed(f, ai_idx),
    }
    parts
}

/// The flower grows brambles on the row of squares in front of it, toward the nearest dwarf it
/// can see within its throwing reach, so they have to go round or cut through. Not on anyone, not
/// over loot, and not at all if the square in front of it is taken.
fn grow_brambles(f: &mut Fight, ai_idx: usize, knack: &Knack, cooldown: u32, at: [usize; 2]) -> Option<Vec<Part>> {
    let here = (at[0], at[1]);
    let away = |x: usize, y: usize| x.abs_diff(here.0).max(y.abs_diff(here.1));
    let (_, dwarf) = f.entities.iter()
        .filter(|e| e.controller == EntityController::Player && e.is_alive())
        .map(|e| (away(e.x, e.y), (e.x, e.y)))
        .filter(|&(distance, _)| (2..=knack.ranged_reach).contains(&distance))
        .filter(|&(_, dwarf)| squares_between(here, dwarf).iter().all(|&(x, y)| f.dungeon.is_open(x, y)))
        .min()?;
    // Someone else is already past where the brambles would be
    if nearest_dwarf(f, here.0, here.1) < 2 {
        return None;
    }
    let (dx, dy) = (dwarf.0 as isize - here.0 as isize, dwarf.1 as isize - here.1 as isize);
    let front = if dx.abs() >= dy.abs() { (dx.signum(), 0) } else { (0, dy.signum()) };
    let free = |&(x, y): &(usize, usize)| {
        f.dungeon.is_walkable(x, y)
            && !f.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (x, y))
            && !f.consumables.iter().any(|c| (c.x, c.y) == (x, y))
    };
    let row = row_in_front(here, front);
    if !row.first().is_some_and(free) {
        return None;
    }
    let grown: Vec<_> = row.into_iter().filter(free).collect();
    // The end of this round takes one off, so the dwarves see them for this many of their turns
    let rounds = knack.bramble_rounds + 1;
    f.dungeon.brambles.extend(grown.iter().map(|&(x, y)| Bramble { x, y, rounds }));
    let monster = &mut f.entities[ai_idx];
    monster.cooldowns.special = cooldown;
    if dx != 0 {
        monster.facing_right = dx > 0;
    }
    combat::brambles_grew(f, ai_idx);
    let mut part = Part::new(StepKind::Grow, at, at);
    part.squares = as_steps(&grown);
    Some(vec![part])
}

/// The hound, having bitten, runs to a square no dwarf can reach it on. None if it's cornered: then
/// it stands and fights.
pub(super) fn run_off(f: &mut Fight, ai_idx: usize, at: [usize; 2]) -> Option<Vec<Part>> {
    let to = back_off(f, ai_idx);
    f.entities[ai_idx].cornered = to.is_none();
    Some(vec![Part::new(StepKind::Run, at, to?)])
}
