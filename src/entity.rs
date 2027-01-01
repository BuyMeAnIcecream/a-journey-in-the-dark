use serde::{Deserialize, Serialize};
use crate::game_object::GameObject;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EntityController {
    Player,
    AI,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,  // Unique entity ID
    pub x: usize,
    pub y: usize,
    pub object_id: String,  // Reference to GameObject
    pub attack: i32,
    pub defense: i32,
    pub attack_spread_percent: u32,  // Attack damage variance as percentage (0 = no variance)
    pub crit_chance_percent: u32,  // Critical hit chance as percentage (0 = no crits)
    pub crit_damage_percent: u32,  // Critical hit damage multiplier as percentage (100 = normal damage, 150 = 1.5x)
    pub max_health: u32,
    pub current_health: u32,
    pub controller: EntityController,
    pub facing_right: bool,
    #[serde(default)]
    pub name: Option<String>,  // Display name for players (a dwarf name); monsters use their GameObject name
    /// Which of the GameObject's sprites this entity is drawn with (players each get their own dwarf)
    #[serde(default)]
    pub variant: usize,
    /// Actions per round in hundredths: 100 is one action a round, 90 is nine in ten rounds.
    /// See docs/design/speed.md.
    #[serde(default = "default_speed")]
    pub speed: u32,
    /// Progress toward the next action, in hundredths. Always below ENERGY_PER_ACTION between rounds.
    #[serde(default = "starting_energy")]
    pub energy: u32,
    /// Gold this player has picked up. Starts at 0 on every new dungeon.
    #[serde(default)]
    pub gold: u32,
    /// A dwarf's level, from 1. Monsters stay at 1.
    #[serde(default = "first_level")]
    pub level: u32,
    /// XP earned toward the next level; it starts over at 0 on every level up.
    #[serde(default)]
    pub xp: u32,
    /// Items carried: item object id -> copies. Kept down the stairs. See docs/design/items.md.
    #[serde(default)]
    pub items: crate::items::Inventory,
    /// Burning, bleeding and chilled
    #[serde(default)]
    pub statuses: crate::items::Statuses,
    /// Items that broke (a canary that saved you): kept to show, greyed out; they do nothing
    #[serde(default)]
    pub broken_items: crate::items::Inventory,
    /// Max health the trophy belt has added so far
    #[serde(default)]
    pub trophy_health: u32,
    /// A monster asleep in an alcove: it does nothing until a dwarf stands next to it or it
    /// gets hurt, and waking takes its turn, so a dwarf who creeps up gets the first blow.
    #[serde(default)]
    pub asleep: bool,
    /// A slinger that stepped back from a dwarf: if one catches up with it, it stands and fights
    /// instead of hopping again, until no dwarf is next to it
    #[serde(default)]
    pub stepped_back: bool,
    /// The one skill this dwarf has learned at a training dummy, if any
    #[serde(default)]
    pub skill: Option<Skill>,
    /// Fight rounds before this dwarf can use each skill again (0: ready)
    #[serde(default)]
    pub cooldowns: Cooldowns,
    /// What this monster does with its next action, which it has warned everyone about
    #[serde(default)]
    pub warned: Option<Warning>,
    /// A hound that had nowhere to run after its bite, and stands its ground
    #[serde(default)]
    pub cornered: bool,
    /// A brass gardener whose shears are stuck after its charge: it does nothing next round
    #[serde(default)]
    pub jammed: bool,
}

/// What a monster has warned it will do next round. The client marks the squares it will hit and
/// makes a raging werewolf glow. See `ai::special`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    /// The corrupt tree brings its trunk across these squares
    Sweep { squares: Vec<(usize, usize)> },
    /// The werewolf hits whoever is next to it several times over
    Rage,
    /// The brass gardener charges down this row of squares, the one in front of it first
    Cut { squares: Vec<(usize, usize)> },
    /// The Warchief charges down this row of squares, the one in front of him first
    Charge { squares: Vec<(usize, usize)> },
}

/// A skill a dwarf can learn at a training dummy. Its name in snake case is the id of its
/// object in game_config.toml (object_type "skill"), which holds its name and description.
/// See docs/design/skills.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skill {
    Toss,
    Slam,
}

impl Skill {
    pub fn from_id(id: &str) -> Option<Skill> {
        match id {
            "toss" => Some(Skill::Toss),
            "slam" => Some(Skill::Slam),
            _ => None,
        }
    }

    /// The id of its object in game_config.toml
    pub fn id(self) -> &'static str {
        match self {
            Skill::Toss => "toss",
            Skill::Slam => "slam",
        }
    }
}

/// Fight rounds left before each skill is ready again. See docs/design/skills.md. A monster's
/// chop (`chop_cooldown` on its object) counts down in its own rounds instead, and the garden
/// monsters' special moves in their own turns, both in `ai`. How soon after that it strikes again
/// is up to the dice (`skill_chance_percent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cooldowns {
    pub toss: u32,
    pub slam: u32,
    #[serde(default)]
    pub chop: u32,
    #[serde(default)]
    pub special: u32,
}

impl Cooldowns {
    /// A fight round went by
    pub fn tick(&mut self) {
        self.toss = self.toss.saturating_sub(1);
        self.slam = self.slam.saturating_sub(1);
    }
}

fn first_level() -> u32 {
    1
}

/// Energy one action costs; speed and energy are both counted in hundredths of an action.
pub const ENERGY_PER_ACTION: u32 = 100;
/// The fastest speed allowed: two actions every round.
pub const MAX_SPEED: u32 = 200;

fn default_speed() -> u32 {
    ENERGY_PER_ACTION
}

/// Half full, so anything with speed 0.5 or more acts on its first round and a skipped or
/// extra action lands mid-cycle rather than on first contact.
pub fn starting_energy() -> u32 {
    ENERGY_PER_ACTION / 2
}

/// Turn a speed from the game config (1.0 = one action a round) into hundredths,
/// clamped to 0..=2. Missing means 1.0.
pub fn speed_from_config(speed: Option<f32>) -> u32 {
    let speed = speed.unwrap_or(1.0);
    if !speed.is_finite() {
        return default_speed();
    }
    ((speed.clamp(0.0, 2.0) * ENERGY_PER_ACTION as f32).round() as u32).min(MAX_SPEED)
}

impl Entity {
    /// A bare entity with `health` and no attack, defense, spread or crits. `from_object`
    /// gives it the stats from its GameObject; tests set the ones they need.
    pub fn new(id: String, x: usize, y: usize, object_id: String, health: u32, controller: EntityController) -> Self {
        Self {
            id,
            x,
            y,
            object_id,
            attack: 0,
            defense: 0,
            attack_spread_percent: 0,
            crit_chance_percent: 0,
            crit_damage_percent: 100,
            max_health: health,
            current_health: health,
            controller,
            variant: 0,
            facing_right: true,
            name: None,
            speed: default_speed(),
            energy: starting_energy(),
            gold: 0,
            level: 1,
            xp: 0,
            items: Default::default(),
            statuses: Default::default(),
            broken_items: Default::default(),
            trophy_health: 0,
            asleep: false,
            stepped_back: false,
            skill: None,
            cooldowns: Cooldowns::default(),
            warned: None,
            cornered: false,
            jammed: false,
        }
    }

    /// A new entity with full health and the stats of its GameObject `obj`. Stats the object
    /// leaves out get defaults, sturdier for a dwarf than for a monster.
    pub fn from_object(obj: &GameObject, id: String, x: usize, y: usize, controller: EntityController) -> Self {
        let (health, attack) = match controller {
            EntityController::Player => (100, 10),
            EntityController::AI => (50, 5),
        };
        let mut e = Self::new(id, x, y, obj.id.clone(), obj.health.unwrap_or(health), controller);
        e.attack = obj.attack.unwrap_or(attack);
        e.defense = obj.defense.unwrap_or(0);
        e.attack_spread_percent = obj.attack_spread_percent.unwrap_or(20);
        e.crit_chance_percent = obj.crit_chance_percent.unwrap_or(0);
        e.crit_damage_percent = obj.crit_damage_percent.unwrap_or(150);
        e.speed = speed_from_config(obj.speed);
        e
    }

    /// Start a new round for this entity: add its speed to its energy and return how many
    /// actions it gets this round (0, 1 or 2), spending the energy for them.
    pub fn start_round(&mut self) -> u32 {
        self.energy += self.effective_speed();
        let actions = self.energy / ENERGY_PER_ACTION;
        self.energy %= ENERGY_PER_ACTION;
        actions
    }
    
    /// Speed after any chill: `speed` slowed by the chill's share, at most MAX_SPEED
    pub fn effective_speed(&self) -> u32 {
        let slow = self.statuses.chill.as_ref().map_or(0, |c| c.percent.min(crate::items::MAX_CHILL_PERCENT));
        self.speed.min(MAX_SPEED) * (100 - slow) / 100
    }

    /// The name to show in the UI and in messages: the entity's own name if it has one,
    /// otherwise the name of its GameObject, otherwise its ID.
    pub fn display_name(&self, registry: &crate::game_object::GameObjectRegistry) -> String {
        self.name.clone()
            .or_else(|| registry.get_object(&self.object_id).map(|o| o.name.clone()))
            .unwrap_or_else(|| self.id.clone())
    }

    pub fn is_alive(&self) -> bool {
        self.current_health > 0
    }

    /// Below full health. A sleeping monster that's been hurt wakes on its next round.
    pub fn is_hurt(&self) -> bool {
        self.current_health < self.max_health
    }
    
    pub fn heal(&mut self, amount: u32) {
        self.current_health = (self.current_health + amount).min(self.max_health);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn with_speed(speed: f32) -> Entity {
        let mut e = Entity::new("e".into(), 0, 0, "e".into(), 10, EntityController::AI);
        e.speed = speed_from_config(Some(speed));
        e
    }

    fn actions_over(speed: f32, rounds: u32) -> Vec<u32> {
        let mut e = with_speed(speed);
        (0..rounds).map(|_| e.start_round()).collect()
    }

    #[test]
    fn speed_gives_that_many_actions_per_ten_rounds() {
        for (speed, per_ten) in [(0.0, 0), (0.5, 5), (0.8, 8), (0.9, 9), (1.0, 10), (1.1, 11), (1.5, 15), (2.0, 20)] {
            // Exact over every window of ten rounds, not just on average
            let actions = actions_over(speed, 100);
            for window in actions.windows(10) {
                assert_eq!(window.iter().sum::<u32>(), per_ten, "speed {speed}: {actions:?}");
            }
        }
    }

    #[test]
    fn speed_one_acts_exactly_once_every_round() {
        assert!(actions_over(1.0, 50).iter().all(|&a| a == 1));
    }

    #[test]
    fn anything_half_speed_or_faster_acts_on_its_first_round() {
        for speed in [0.5, 0.8, 0.9, 1.0, 1.1, 2.0] {
            assert!(actions_over(speed, 1)[0] >= 1, "speed {speed}");
        }
    }

    #[test]
    fn never_more_than_two_actions_a_round() {
        let mut e = with_speed(2.0);
        e.speed = 1000; // even if someone sets it past the cap directly
        assert!((0..20).all(|_| e.start_round() <= 2));
    }

    #[test]
    fn config_speed_is_clamped_and_defaults_to_one() {
        assert_eq!(speed_from_config(None), 100);
        assert_eq!(speed_from_config(Some(-1.0)), 0);
        assert_eq!(speed_from_config(Some(5.0)), 200);
        assert_eq!(speed_from_config(Some(f32::NAN)), 100);
        assert_eq!(speed_from_config(Some(1.1)), 110);
    }
}
