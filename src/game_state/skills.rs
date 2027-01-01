//! The dwarves' skills: Toss and Shoulder slam. See docs/design/skills.md.
//!
//! A skill is a dwarf's move, like a step or a swing: in a fight it's their action for the
//! round, out of one it counts like a step. Each has a cooldown that counts down only in fight
//! rounds, so a skill used to end one fight may not be ready for the next. A skill with nothing
//! to do (nobody to throw, a wall in the way) does nothing and doesn't use the turn, like
//! walking into a wall.

use super::GameState;
use crate::ai::{MonsterStep, StepKind};
use crate::combat::{self, Fight};
use crate::entity::{EntityController, Skill};
use crate::message::GameMessage;

/// Squares apart, counting a diagonal as one
fn distance(a: (usize, usize), b: (usize, usize)) -> usize {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}

/// The square one step from `at` by (dx, dy), if it's on the map's side of zero
fn step(at: (usize, usize), (dx, dy): (i32, i32)) -> Option<(usize, usize)> {
    Some((at.0.checked_add_signed(dx as isize)?, at.1.checked_add_signed(dy as isize)?))
}

/// The squares a straight line from `a` to `b` passes over, not counting either end
fn squares_between(a: (usize, usize), b: (usize, usize)) -> Vec<(usize, usize)> {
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

impl GameState {
    /// The dwarf `player_id` throws whoever stands next to them, a dwarf before a monster, at
    /// the biggest crowd of monsters in reach. They land on a free square beside the crowd,
    /// and every monster around the landing takes a blow and loses its next action. A thrown
    /// dwarf takes nothing and keeps their own move; a thrown monster takes the blow too.
    pub(super) fn toss(&mut self, player_id: &str) -> Vec<GameMessage> {
        let Some((thrower, fighting)) = self.ready_for_skill(player_id, Skill::Toss) else { return Vec::new() };
        let Some(thrown) = self.toss_grab(thrower) else { return Vec::new() };
        let Some((landing, _)) = self.toss_landing(thrower, thrown) else { return Vec::new() };

        let from = (self.entities[thrown].x, self.entities[thrown].y);
        let body = &mut self.entities[thrown];
        (body.x, body.y) = landing;
        if landing.0 != from.0 {
            body.facing_right = landing.0 > from.0;
        }
        self.monster_steps.push(MonsterStep {
            entity_id: self.entities[thrown].id.clone(),
            kind: StepKind::Fly,
            from: [from.0, from.1],
            to: [landing.0, landing.1],
            action_index: 0,
            speed: self.entities[thrown].speed,
            squares: Vec::new(),
        });

        let thrower_name = self.entities[thrower].display_name(&self.object_registry);
        let thrown_name = self.entities[thrown].display_name(&self.object_registry);
        let mut messages = vec![GameMessage::effect(
            "toss",
            format!("{thrower_name} tosses {thrown_name}!"),
            thrown_name,
            self.entities[thrown].id.clone(),
            [landing.0, landing.1],
        )];
        messages.extend(self.toss_landing_hits(thrower, thrown));
        if self.entities[thrown].controller == EntityController::Player && self.entities[thrown].is_alive() {
            messages.extend(self.pick_up(thrown));
        }
        self.entities[thrower].cooldowns.toss = self.skills.toss_cooldown;
        messages.extend(self.end_move(player_id, fighting));
        messages
    }

    /// Who `thrower` grabs: a living dwarf next to them first (throwing friends is the point),
    /// else the monster next to them with the most health left, one that's awake and not heavy.
    fn toss_grab(&self, thrower: usize) -> Option<usize> {
        let at = (self.entities[thrower].x, self.entities[thrower].y);
        let next_to = |i: usize| {
            let e = &self.entities[i];
            i != thrower && e.is_alive() && distance((e.x, e.y), at) == 1
        };
        let dwarf = (0..self.entities.len())
            .find(|&i| next_to(i) && self.entities[i].controller == EntityController::Player);
        dwarf.or_else(|| {
            (0..self.entities.len())
                .filter(|&i| next_to(i) && self.entities[i].controller == EntityController::AI)
                .filter(|&i| !self.entities[i].asleep && !self.is_heavy(i))
                .max_by_key(|&i| self.entities[i].current_health)
        })
    }

    /// How many monsters a toss by the dwarf at `thrower` would land among right now, or None
    /// if it would do nothing (the simulator's bot asks before it throws)
    pub fn toss_crowd(&self, thrower: usize) -> Option<usize> {
        let thrown = self.toss_grab(thrower)?;
        self.toss_landing(thrower, thrown).map(|(_, crowd)| crowd)
    }

    /// Where `thrown` lands, and how many monsters stand around it: the free square within
    /// reach of `thrower`, in a clear line from them, with the most monsters in the 8 squares
    /// around it. On a tie, the nearest. None if no square in reach has a monster next to it.
    fn toss_landing(&self, thrower: usize, thrown: usize) -> Option<((usize, usize), usize)> {
        let from = (self.entities[thrower].x, self.entities[thrower].y);
        let reach = self.skills.toss_reach as usize;
        let mut best: Option<(usize, usize, (usize, usize))> = None;  // (crowd, distance, square)
        for y in from.1.saturating_sub(reach)..=from.1 + reach {
            for x in from.0.saturating_sub(reach)..=from.0 + reach {
                let square = (x, y);
                if !self.dungeon.is_walkable(x, y) || self.someone_on(square) {
                    continue;
                }
                if !squares_between(from, square).iter().all(|&(bx, by)| self.dungeon.is_walkable(bx, by)) {
                    continue;
                }
                let crowd = self.entities.iter().enumerate()
                    .filter(|&(i, e)| i != thrown && e.controller == EntityController::AI && e.is_alive())
                    .filter(|(_, e)| distance((e.x, e.y), square) == 1)
                    .count();
                let away = distance(from, square);
                let better = best.is_none_or(|(c, d, _)| crowd > c || (crowd == c && away < d));
                if crowd > 0 && better {
                    best = Some((crowd, away, square));
                }
            }
        }
        best.map(|(crowd, _, square)| (square, crowd))
    }

    /// The landing: every monster around where `thrown` came down takes a blow and is stunned.
    /// A thrown dwarf's own blow; a thrown monster is the thrower's, and it takes one too.
    fn toss_landing_hits(&mut self, thrower: usize, thrown: usize) -> Vec<GameMessage> {
        let landing = (self.entities[thrown].x, self.entities[thrown].y);
        let dwarf_thrown = self.entities[thrown].controller == EntityController::Player;
        let hitter = if dwarf_thrown { thrown } else { thrower };
        let mut hit: Vec<usize> = self.entities.iter().enumerate()
            .filter(|&(i, e)| i != thrown && e.controller == EntityController::AI && e.is_alive())
            .filter(|(_, e)| distance((e.x, e.y), landing) == 1)
            .map(|(i, _)| i)
            .collect();
        if !dwarf_thrown {
            hit.push(thrown);
        }
        let power = self.skills.toss_damage_percent;
        let dropped_from = self.consumables.len();
        let gold_percent = self.gold_percent();
        let mut fight = Fight::new(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
        fight.gold_percent = gold_percent;
        if !dwarf_thrown {
            combat::stepped_onto(&mut fight, thrown);
        }
        for &t in &hit {
            combat::skill_blow(&mut fight, hitter, t, power);
        }
        for &t in &hit {
            combat::stun(&mut fight, t);
        }
        let (mut messages, kills) = fight.finish();
        // These hits come from the landing, not a swing: clients play them as the crash where
        // it came down, without the hitter lunging from where they stand
        mark_blows(&mut messages, &self.entities[hitter].id, "landing");
        self.spread_drops(dropped_from);
        messages.extend(self.count_kills(kills));
        messages
    }

    /// The dwarf `player_id` charges up to the slam's reach in direction (dx, dy). The first
    /// monster in the way takes a blow and is rammed along in front of the dwarf for the rest
    /// of the charge; if it hits something solid or anyone on the way, both stop and it's
    /// stunned. A heavy monster stops the dwarf and is stunned where it stands. With nobody in
    /// the way it's a dash. A wall or a dwarf right in front does nothing and doesn't use the turn.
    pub(super) fn slam(&mut self, player_id: &str, (dx, dy): (i32, i32)) -> Vec<GameMessage> {
        let Some((dwarf, fighting)) = self.ready_for_skill(player_id, Skill::Slam) else { return Vec::new() };
        let start = (self.entities[dwarf].x, self.entities[dwarf].y);
        let Some((at, ran, target)) = self.charge(dwarf, (dx, dy)) else { return Vec::new() };

        let body = &mut self.entities[dwarf];
        (body.x, body.y) = at;
        if dx != 0 {
            body.facing_right = dx > 0;
        }
        if ran > 0 {
            self.monster_steps.push(MonsterStep {
                entity_id: self.entities[dwarf].id.clone(),
                kind: StepKind::Dash,
                from: [start.0, start.1],
                to: [at.0, at.1],
                action_index: 0,
                speed: self.entities[dwarf].speed,
                squares: Vec::new(),
            });
        }
        let mut messages = Vec::new();
        if let Some(t) = target {
            let met = (self.entities[t].x, self.entities[t].y);
            messages.extend(self.slam_into(dwarf, t, (dx, dy), self.skills.slam_reach as usize - ran));
            // The dwarf keeps running behind the monster, as far as it was rammed
            let rammed = distance(met, (self.entities[t].x, self.entities[t].y));
            if rammed > 0 && self.entities[dwarf].is_alive() {
                let to = (0..rammed).fold(at, |square, _| step(square, (dx, dy)).unwrap_or(square));
                (self.entities[dwarf].x, self.entities[dwarf].y) = to;
                self.monster_steps.push(MonsterStep {
                    entity_id: self.entities[dwarf].id.clone(),
                    kind: StepKind::Ram,
                    from: [at.0, at.1],
                    to: [to.0, to.1],
                    action_index: 0,
                    speed: self.entities[dwarf].speed,
                    squares: Vec::new(),
                });
            }
        }
        messages.extend(self.pick_up(dwarf));
        self.entities[dwarf].cooldowns.slam = self.skills.slam_cooldown;
        messages.extend(self.end_move(player_id, fighting));
        messages
    }

    /// Where a slam by `dwarf` in `direction` would stop, how many squares they'd run, and the
    /// monster they'd hit. None if a wall or a dwarf right in front stops it before it starts.
    fn charge(&self, dwarf: usize, direction: (i32, i32)) -> Option<((usize, usize), usize, Option<usize>)> {
        let mut at = (self.entities[dwarf].x, self.entities[dwarf].y);
        let mut ran = 0;
        let mut target = None;
        for _ in 0..self.skills.slam_reach {
            let Some(next) = step(at, direction).filter(|&(x, y)| self.dungeon.is_walkable(x, y)) else { break };
            if let Some(i) = self.entities.iter().position(|e| e.is_alive() && (e.x, e.y) == next) {
                if self.entities[i].controller == EntityController::AI {
                    target = Some(i);
                }
                break;
            }
            at = next;
            ran += 1;
        }
        (ran > 0 || target.is_some()).then_some((at, ran, target))
    }

    /// Whether a slam by the dwarf at `dwarf` in `direction` would stun a monster right now
    /// (barring the blow killing it): the simulator's bot asks before it charges
    pub fn slam_would_stun(&self, dwarf: usize, direction: (i32, i32)) -> bool {
        let Some((_, ran, Some(t))) = self.charge(dwarf, direction) else { return false };
        if self.is_heavy(t) {
            return true;
        }
        let mut at = (self.entities[t].x, self.entities[t].y);
        for _ in 0..self.skills.slam_reach as usize - ran {
            match step(at, direction).filter(|&(x, y)| self.dungeon.is_walkable(x, y) && !self.someone_on((x, y))) {
                Some(next) => at = next,
                None => return true,
            }
        }
        false
    }

    /// `dwarf` slams monster `t`: a blow, then a ram of up to `shove` squares in (dx, dy).
    /// Stopped by something solid or anyone standing there, it's stunned. Heavy, it doesn't
    /// budge and is stunned anyway.
    fn slam_into(&mut self, dwarf: usize, t: usize, direction: (i32, i32), shove: usize) -> Vec<GameMessage> {
        let heavy = self.is_heavy(t);
        let power = self.skills.slam_damage_percent;
        let from = (self.entities[t].x, self.entities[t].y);
        let dropped_from = self.consumables.len();
        let gold_percent = self.gold_percent();
        let mut fight = Fight::new(&mut self.entities, &self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
        fight.gold_percent = gold_percent;
        combat::skill_blow(&mut fight, dwarf, t, power);
        if fight.entities[t].is_alive() {
            let stopped = heavy || shove_back(&mut fight, t, direction, shove);
            if stopped {
                combat::stun(&mut fight, t);
            }
        }
        let (mut messages, kills) = fight.finish();
        // The dwarf hits it by running into it, so clients play no swing: the push starts the
        // moment the dash arrives
        mark_blows(&mut messages, &self.entities[dwarf].id, "ram");
        let to = (self.entities[t].x, self.entities[t].y);
        if to != from {
            self.monster_steps.push(MonsterStep {
                entity_id: self.entities[t].id.clone(),
                kind: StepKind::Slide,
                from: [from.0, from.1],
                to: [to.0, to.1],
                action_index: 0,
                speed: self.entities[t].speed,
                squares: Vec::new(),
            });
        }
        self.spread_drops(dropped_from);
        messages.extend(self.count_kills(kills));
        messages
    }

    /// `player_id`'s dwarf, if they may use `skill` now, and whether they're in a fight: it's
    /// the dwarves' phase, they're alive, they haven't had their move this round, and it's the
    /// skill they learned and it's off cooldown
    fn ready_for_skill(&self, player_id: &str, skill: Skill) -> Option<(usize, bool)> {
        if self.turn_phase != super::TurnPhase::PlayerPhase || self.players_acted_this_turn.contains(player_id) {
            return None;
        }
        let idx = self.living_player(player_id)?;
        let dwarf = &self.entities[idx];
        let cooldown = match skill {
            Skill::Toss => dwarf.cooldowns.toss,
            Skill::Slam => dwarf.cooldowns.slam,
        };
        (dwarf.skill == Some(skill) && cooldown == 0).then(|| (idx, self.in_fight(player_id)))
    }

    /// Too big to throw or shove (the `heavy` setting on its object)
    fn is_heavy(&self, idx: usize) -> bool {
        self.object_registry.get_object(&self.entities[idx].object_id).and_then(|o| o.heavy).unwrap_or(false)
    }

    fn someone_on(&self, square: (usize, usize)) -> bool {
        self.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == square)
    }

    /// A fight round went by: every dwarf in a fight is a round nearer to using each skill
    /// again. Walking about doesn't count, or a skill would be ready for every new fight and
    /// its cooldown would hardly matter. Called after the monsters' round.
    pub(super) fn tick_cooldowns(&mut self) {
        let fighting: Vec<usize> = (0..self.entities.len())
            .filter(|&i| self.entities[i].controller == EntityController::Player && self.in_fight(&self.entities[i].id))
            .collect();
        for i in fighting {
            self.entities[i].cooldowns.tick();
        }
    }
}

/// Tag the blows `attacker_id` struck (not what items did) with how they were struck, for clients
fn mark_blows(messages: &mut [GameMessage], attacker_id: &str, how: &str) {
    for m in messages.iter_mut().filter(|m| m.attacker_id.as_deref() == Some(attacker_id) && m.effect.is_none()) {
        m.effect = Some(how.into());
    }
}

/// Slide monster `t` up to `squares` in `direction`, catching fire on any burning square it
/// crosses. Returns true if something solid or someone standing there stopped it.
fn shove_back(f: &mut Fight, t: usize, direction: (i32, i32), squares: usize) -> bool {
    for _ in 0..squares {
        let at = (f.entities[t].x, f.entities[t].y);
        let next = step(at, direction).filter(|&(x, y)| f.dungeon.is_walkable(x, y));
        let Some(next) = next.filter(|&sq| !f.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == sq)) else {
            return true;
        };
        (f.entities[t].x, f.entities[t].y) = next;
        combat::stepped_onto(f, t);
        if !f.entities[t].is_alive() {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_passes_over_the_squares_between_its_ends() {
        assert_eq!(squares_between((0, 0), (3, 0)), vec![(1, 0), (2, 0)]);
        assert_eq!(squares_between((0, 0), (2, 2)), vec![(1, 1)]);
        assert_eq!(squares_between((5, 5), (5, 4)), vec![]);
        assert_eq!(squares_between((4, 1), (0, 3)).len(), 3);
    }
}
