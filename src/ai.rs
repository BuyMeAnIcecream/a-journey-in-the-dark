use crate::entity::{Entity, EntityController};
use crate::dungeon::Dungeon;
use crate::message::GameMessage;
use crate::combat::attack_entity;
use crate::consumable::Consumable;
use crate::game_object::GameObjectRegistry;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Move,
    Attack,
}

/// One monster action, as it happened, so clients can play a round step by step instead
/// of snapping to where it ended. A blocked move or a monster with nothing to do records nothing.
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
}

/// How far (in tiles, counting diagonals as one) a monster notices a player and starts
/// chasing them. A dwarf with a monster this close is in a fight (see `GameState::in_fight`).
pub const AGGRO_RANGE: usize = 5;

/// Run the monster phase. Returns the combat messages and every monster action in the
/// order it happened.
pub fn process_ai_turns(
    entities: &mut [Entity],
    dungeon: &Dungeon,
    object_registry: &GameObjectRegistry,
    consumables: &mut Vec<Consumable>,
) -> (Vec<GameMessage>, Vec<MonsterStep>) {
    let mut messages = Vec::new();
    let mut steps = Vec::new();
    
    // Process each AI entity
    let ai_indices: Vec<usize> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.controller == EntityController::AI && e.is_alive())
        .map(|(idx, _)| idx)
        .collect();
    
    for ai_idx in ai_indices {
        // Speed decides how many actions this monster gets this round: 0, 1 or 2
        let actions = entities[ai_idx].start_round();
        for action_index in 0..actions {
            let from = [entities[ai_idx].x, entities[ai_idx].y];
            if let Some((kind, to)) = take_ai_action(entities, dungeon, object_registry, consumables, ai_idx, &mut messages) {
                steps.push(MonsterStep {
                    entity_id: entities[ai_idx].id.clone(),
                    kind,
                    from,
                    to,
                    action_index,
                    speed: entities[ai_idx].speed,
                });
            }
        }
    }
    
    (messages, steps)
}

/// One action for the AI entity at `ai_idx`: attack an adjacent player, step toward a player
/// in range, or wander. Returns what it did and the tile it moved to or hit, or None if it
/// ended up doing nothing (blocked).
fn take_ai_action(
    entities: &mut [Entity],
    dungeon: &Dungeon,
    object_registry: &GameObjectRegistry,
    consumables: &mut Vec<Consumable>,
    ai_idx: usize,
    messages: &mut Vec<GameMessage>,
) -> Option<(StepKind, [usize; 2])> {
    // Player positions for the AI to chase. Taken per action, since a player may have
    // died to this monster's previous action.
    let player_positions: Vec<(usize, usize)> = entities
        .iter()
        .filter(|e| e.controller == EntityController::Player && e.is_alive())
        .map(|e| (e.x, e.y))
        .collect();
    
    let ai_entity = &entities[ai_idx];
    let ai_x = ai_entity.x;
    let ai_y = ai_entity.y;
    
    // Find the nearest player within AGGRO_RANGE
    let mut nearest_player: Option<(usize, usize)> = None;
    let mut min_distance = AGGRO_RANGE + 1;
    
    for (px, py) in &player_positions {
        let dx = if ai_x > *px { ai_x - *px } else { *px - ai_x };
        let dy = if ai_y > *py { ai_y - *py } else { *py - ai_y };
        let distance = dx.max(dy); // Chebyshev distance (max of dx, dy)
        
        if distance <= AGGRO_RANGE && distance < min_distance {
            min_distance = distance;
            nearest_player = Some((*px, *py));
        }
    }
    
    if let Some((target_x, target_y)) = nearest_player {
        // Check if player is adjacent (orthogonal only, no diagonal attacks)
        let dx = target_x as i32 - ai_x as i32;
        let dy = target_y as i32 - ai_y as i32;
        let is_adjacent_orthogonal = (dx.abs() == 1 && dy == 0) || (dx == 0 && dy.abs() == 1);
        
        // If player is orthogonally adjacent, attack directly
        if is_adjacent_orthogonal {
            if let Some(target_idx) = entities.iter().position(|e| {
                e.x == target_x && 
                e.y == target_y && 
                e.is_alive() &&
                e.controller == EntityController::Player
            }) {
                // Attack player
                if let Some(msg) = attack_entity(entities, ai_idx, target_idx, object_registry, consumables) {
                    messages.push(msg);
                    return Some((StepKind::Attack, [target_x, target_y]));
                }
            }
            None
        } else {
            // Use pathfinding to find the best move towards player.
            // If pathfinding fails, monster stays in place (blocked).
            let (dx, dy) = find_path_step(entities, dungeon, ai_x, ai_y, target_x, target_y, ai_idx)?;
            move_entity(entities, dungeon, ai_idx, dx, dy)
                .then(|| (StepKind::Move, [entities[ai_idx].x, entities[ai_idx].y]))
        }
    } else {
        // No player nearby, wander randomly
        let directions = [(0, -1), (0, 1), (-1, 0), (1, 0)];
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let (dx, dy) = directions[rng.gen_range(0..directions.len())];
        
        move_entity(entities, dungeon, ai_idx, dx, dy)
            .then(|| (StepKind::Move, [entities[ai_idx].x, entities[ai_idx].y]))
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

    /// A map from ASCII rows: '#' is wall, anything else is floor.
    fn dungeon(rows: &[&str]) -> Dungeon {
        let tiles = rows.iter()
            .map(|r| r.chars().map(|c| Tile::new(c != '#', 0, 0)).collect())
            .collect();
        Dungeon { width: rows[0].len(), height: rows.len(), tiles, rooms: Vec::new(), blocked: Default::default() }
    }

    fn entity(id: &str, x: usize, y: usize, controller: EntityController) -> Entity {
        // attack 5, no spread or crits, 100 HP
        Entity::new(id.to_string(), x, y, id.to_string(), 5, 0, 0, 0, 100, 100, controller)
    }

    fn registry() -> GameObjectRegistry {
        GameObjectRegistry::load_from_config(&crate::config::GameConfig { game_objects: Vec::new(), levels: Vec::new(), progression: Default::default() })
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
        let mut consumables = Vec::new();
        let reg = registry();

        process_ai_turns(&mut entities, &d, &reg, &mut consumables);
        let (ox, oy) = (entities[0].x, entities[0].y);
        assert_eq!(ox.abs_diff(2) + oy.abs_diff(2), 1, "orc at ({ox},{oy}) should now be orthogonally adjacent");

        process_ai_turns(&mut entities, &d, &reg, &mut consumables);
        assert!(entities[1].current_health < 100, "orc should have attacked on its second turn");
    }

    #[test]
    fn a_double_speed_monster_closes_in_and_attacks_in_one_round() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let mut orc = entity("orc", 1, 1, EntityController::AI);
        orc.speed = 200;
        let mut entities = vec![orc, entity("p", 2, 2, EntityController::Player)];
        let mut consumables = Vec::new();
        process_ai_turns(&mut entities, &d, &registry(), &mut consumables);
        assert!(entities[1].current_health < 100, "step in, then hit, in the same round");
    }

    #[test]
    fn a_double_action_round_is_recorded_as_two_steps_in_order() {
        let d = dungeon(&["#####", "#...#", "#...#", "#...#", "#####"]);
        let mut orc = entity("orc", 1, 1, EntityController::AI);
        orc.speed = 200;
        let mut entities = vec![orc, entity("p", 2, 2, EntityController::Player)];
        let mut consumables = Vec::new();
        let (_, steps) = process_ai_turns(&mut entities, &d, &registry(), &mut consumables);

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
        let mut consumables = Vec::new();
        for _ in 0..10 {
            let (_, steps) = process_ai_turns(&mut entities, &d, &registry(), &mut consumables);
            assert!(steps.is_empty(), "{steps:?}");
        }
    }

    #[test]
    fn a_speed_zero_monster_never_acts() {
        let d = dungeon(&["#####", "#...#", "#####"]);
        let mut totem = entity("totem", 1, 1, EntityController::AI);
        totem.speed = 0;
        let mut entities = vec![totem, entity("p", 2, 1, EntityController::Player)];
        let mut consumables = Vec::new();
        for _ in 0..10 {
            let (_, steps) = process_ai_turns(&mut entities, &d, &registry(), &mut consumables);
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
        let mut consumables = Vec::new();
        assert_eq!(find_path_step(&entities, &d, 1, 1, 2, 2, 0), None);
        process_ai_turns(&mut entities, &d, &registry(), &mut consumables);
        assert_eq!((entities[0].x, entities[0].y), (1, 1));
        assert_eq!(entities[1].current_health, 100);
    }
}
