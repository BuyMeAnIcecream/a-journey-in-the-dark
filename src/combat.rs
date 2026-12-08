use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::game_object::GameObjectRegistry;
use crate::message::GameMessage;

/// The chance a monster leaves a potion when it dies, when its object has no
/// `potion_drop_percent`.
pub const DEFAULT_POTION_DROP_PERCENT: u32 = 25;

/// Entity `attacker_idx` hits `target_idx`: its attack, give or take its spread, maybe a
/// critical hit, less the target's defense (at least 1). A monster that dies drops its loot.
/// Returns the message for the log, or None if either index is out of range.
pub fn attack_entity(
    entities: &mut [Entity],
    attacker_idx: usize,
    target_idx: usize,
    object_registry: &GameObjectRegistry,
    consumables: &mut Vec<Consumable>,
) -> Option<GameMessage> {
    if attacker_idx >= entities.len() || target_idx >= entities.len() {
        return None;
    }
    
    // Get attacker's values before mutable borrow
    let attacker_attack = entities[attacker_idx].attack;
    let attacker_spread = entities[attacker_idx].attack_spread_percent;
    let attacker_crit_chance = entities[attacker_idx].crit_chance_percent;
    let attacker_crit_damage = entities[attacker_idx].crit_damage_percent;
    let attacker_x = entities[attacker_idx].x;
    
    // Get target's defense
    let target_defense = entities[target_idx].defense;
    
    // Calculate base damage with variance
    // Apply percentage spread: base_attack * (1 ± spread_percent/100)
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let spread_amount = if attacker_spread > 0 {
        // Calculate spread range: ±spread_percent% of base attack
        let spread_range = (attacker_attack as f32 * attacker_spread as f32 / 100.0) as i32;
        // Random value between -spread_range and +spread_range
        rng.gen_range(-spread_range..=spread_range)
    } else {
        0
    };
    
    let base_damage = attacker_attack + spread_amount;
    
    // Check for critical hit
    let is_crit = attacker_crit_chance > 0 && rng.gen_range(0..100) < attacker_crit_chance;
    let final_base_damage = if is_crit {
        // Apply crit damage multiplier: base_damage * (crit_damage_percent / 100)
        (base_damage as f32 * attacker_crit_damage as f32 / 100.0) as i32
    } else {
        base_damage
    };
    
    // Calculate final damage: final_base_damage - defense, minimum 1
    let raw_damage = final_base_damage - target_defense;
    let damage = raw_damage.max(1) as u32;  // Minimum 1 damage
    
    // Get target position before mutable borrow
    let target_y = entities[target_idx].y;
    
    // Apply damage to target
    let target = &mut entities[target_idx];
    let target_x = target.x;
    
    if damage >= target.current_health {
        target.current_health = 0;
    } else {
        target.current_health -= damage;
    }
    
    let health_after = target.current_health;
    let target_died = health_after == 0;
    let was_monster = target.controller == EntityController::AI;
    let target_object_id = target.object_id.clone();
    
    // A dead monster leaves its gold, and maybe a potion
    if target_died && was_monster {
        let chance = object_registry.get_object(&target_object_id)
            .and_then(|o| o.potion_drop_percent)
            .unwrap_or(DEFAULT_POTION_DROP_PERCENT);
        if rng.gen_range(0..100) < chance {
            if let Some(potion) = object_registry.random_of_type("consumable") {
                consumables.push(Consumable::new(target_x, target_y, potion.id.clone()));
            }
        }
        if let Some(pile) = drop_gold(object_registry, &target_object_id, target_x, target_y) {
            consumables.push(pile);
        }
    }

    // Update attacker's facing direction based on relative position
    if attacker_x < target_x {
        entities[attacker_idx].facing_right = true;
    } else if attacker_x > target_x {
        entities[attacker_idx].facing_right = false;
    }
    
    // Get attacker and target names for better message display
    let attacker_name = entities[attacker_idx].display_name(object_registry);
    let target_name = entities[target_idx].display_name(object_registry);
    
    // Create combat message with crit indicator
    let mut message = if is_crit {
        GameMessage::combat_crit(
            attacker_name,
            target_name,
            damage,
            health_after,
            target_died,
        )
    } else {
        GameMessage::combat(
            attacker_name,
            target_name,
            damage,
            health_after,
            target_died,
        )
    };
    message.attacker_id = Some(entities[attacker_idx].id.clone());
    message.target_id = Some(entities[target_idx].id.clone());
    message.target_pos = Some([target_x, target_y]);
    Some(message)
}


/// The gold a dead monster leaves behind: a random amount within its object's gold_min..=gold_max,
/// as a pile on the tile where it fell. None if it carries no gold or there is no gold object.
pub fn drop_gold(
    object_registry: &GameObjectRegistry,
    monster_object_id: &str,
    x: usize,
    y: usize,
) -> Option<Consumable> {
    use rand::Rng;
    let monster = object_registry.get_object(monster_object_id)?;
    let min = monster.gold_min.unwrap_or(0);
    let max = monster.gold_max.unwrap_or(min).max(min);
    let amount = rand::thread_rng().gen_range(min..=max);
    if amount == 0 {
        return None;
    }
    let gold = object_registry.random_of_type("gold")?;
    Some(Consumable::gold(x, y, gold.id.clone(), amount))
}
