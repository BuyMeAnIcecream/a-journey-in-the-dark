use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum MessageType {
    Combat,
    LevelEvent,
    System,
    Loot,
    LevelUp,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GameMessage {
    pub message_type: MessageType,
    pub text: String,  // Pre-formatted message text
    // Optional structured data for client-side formatting if needed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attacker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damage: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_health_after: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_died: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_crit: Option<bool>,
    /// Who hit whom, by entity id, and the square that was hit, so clients can animate
    /// the blow (names aren't enough: every orc is called "Orc")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attacker_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_pos: Option<[usize; 2]>,
    /// What an item did, for the client to show: "burn", "bleed", "blast", "zap", "thorns",
    /// "ignite", "frost", "spilled", "canary", "heal", "item", "wake", "aggro" (a monster pulled a
    /// dwarf into a fight), "drum" (a wardrum beaten, at the drum), "crumble" (a wall punched
    /// through, at the wall) or "snip" (a hollow bush cut through). On a blow, "landing"
    /// (a toss's landing) or "ram" (a slam's charge) says it wasn't a swing
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// A short word to float over the tile instead of the number ("Spilled!", "SAVED")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub float_text: Option<String>,
}

// Helper functions to create messages
impl GameMessage {
    pub fn combat(attacker: String, target: String, damage: u32, health_after: u32, died: bool) -> Self {
        let text = if died {
            format!("{} killed {}!", attacker, target)
        } else {
            format!("{} dealt {} damage to {}", attacker, damage, target)
        };
        
        Self {
            message_type: MessageType::Combat,
            text,
            attacker: Some(attacker),
            target: Some(target),
            damage: Some(damage),
            target_health_after: Some(health_after),
            target_died: Some(died),
            is_crit: Some(false),
            attacker_id: None,
            target_id: None,
            target_pos: None,
            effect: None,
            float_text: None,
        }
    }
    
    pub fn combat_crit(attacker: String, target: String, damage: u32, health_after: u32, died: bool) -> Self {
        let text = if died {
            format!("{} CRITICALLY killed {}!", attacker, target)
        } else {
            format!("{} CRITICALLY dealt {} damage to {}", attacker, damage, target)
        };
        
        Self {
            message_type: MessageType::Combat,
            text,
            attacker: Some(attacker),
            target: Some(target),
            damage: Some(damage),
            target_health_after: Some(health_after),
            target_died: Some(died),
            is_crit: Some(true),
            attacker_id: None,
            target_id: None,
            target_pos: None,
            effect: None,
            float_text: None,
        }
    }
    
    pub fn healing(item: String, target: String, amount: u32, health_after: u32) -> Self {
        let text = format!("{} healed {} for {} HP", item, target, amount);
        
        Self {
            message_type: MessageType::Combat,  // Healing is combat-related
            text,
            attacker: Some(item),
            target: Some(target),
            damage: Some(amount),
            target_health_after: Some(health_after),
            target_died: Some(false),
            is_crit: None,
            attacker_id: None,
            target_id: None,
            target_pos: None,
            effect: None,
            float_text: None,
        }
    }
    
    /// `player` picked up `amount` gold at `pos`. target_id lets the client pop up "+N" over them.
    pub fn gold(player: String, player_id: String, amount: u32, pos: [usize; 2]) -> Self {
        Self {
            message_type: MessageType::Loot,
            text: format!("{} picked up {} gold", player, amount),
            attacker: None,
            target: Some(player),
            damage: Some(amount),
            target_health_after: None,
            target_died: None,
            is_crit: None,
            attacker_id: None,
            target_id: Some(player_id),
            target_pos: Some(pos),
            effect: None,
            float_text: None,
        }
    }

    /// `player` reached `level` at `pos`. target_id lets the client celebrate over them.
    pub fn level_up(player: String, player_id: String, level: u32, pos: [usize; 2]) -> Self {
        Self {
            message_type: MessageType::LevelUp,
            text: format!("{} reached level {}!", player, level),
            attacker: None,
            target: Some(player),
            damage: Some(level),
            target_health_after: None,
            target_died: None,
            is_crit: None,
            attacker_id: None,
            target_id: Some(player_id),
            target_pos: Some(pos),
            effect: None,
            float_text: None,
        }
    }

    /// Something an item did to the character `target_id` standing at `pos`. Set `damage` for
    /// the damage or healing it shows as a number, `float_text` for a word to show instead, and
    /// `target_died` if it killed them.
    pub fn effect(effect: &str, text: String, target: String, target_id: String, pos: [usize; 2]) -> Self {
        let message_type = if effect == "item" { MessageType::Loot } else { MessageType::Combat };
        Self {
            message_type,
            text,
            attacker: None,
            target: Some(target),
            damage: None,
            target_health_after: None,
            target_died: None,
            is_crit: None,
            attacker_id: None,
            target_id: Some(target_id),
            target_pos: Some(pos),
            effect: Some(effect.to_string()),
            float_text: None,
        }
    }

    pub fn level_event(text: String) -> Self {
        Self {
            message_type: MessageType::LevelEvent,
            text,
            attacker: None,
            target: None,
            damage: None,
            target_health_after: None,
            target_died: None,
            is_crit: None,
            attacker_id: None,
            target_id: None,
            target_pos: None,
            effect: None,
            float_text: None,
        }
    }
}

/// What a client can ask for, as JSON with its name in "action": `{"action":"move_up"}`,
/// `{"action":"use_feature","feature":2,"slot":1}`. Anything else doesn't parse and is ignored.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PlayerCommand {
    /// Step one square, or bump what is there (see `GameState::player_step`). `exploring` says
    /// the dwarf was walking freely when the key was pressed: a held key sends its steps (and
    /// waits) without waiting for the last one to come back, and one that lands after a fight has
    /// started was meant for walking, not as the dwarf's fight move, so it is dropped.
    MoveUp { #[serde(default)] exploring: bool },
    MoveDown { #[serde(default)] exploring: bool },
    MoveLeft { #[serde(default)] exploring: bool },
    MoveRight { #[serde(default)] exploring: bool },
    /// Let the moment pass without moving (space): your action for the round in a fight
    Wait { #[serde(default)] exploring: bool },
    /// Use room feature number `feature` (its index in the update's `features`), standing next
    /// to it: buy or trade for its item `slot`, pull the gambling machine, pray at the shrine, beat the wardrum
    UseFeature { feature: usize, #[serde(default)] slot: usize },
    /// Throw whoever stands next to you (a dwarf before a monster) at the biggest crowd of
    /// monsters in reach (see `GameState::toss`)
    Toss,
    /// Charge in `direction`, ramming the first monster in the way (see `GameState::slam`):
    /// `{"action":"slam","direction":"left"}`
    Slam { direction: Direction },
    /// Fight on without the dwarves who have held up this fight too long (see `GameState::skip_idle`)
    SkipIdle,
    /// Take the whole party down the stairs you stand on
    ConfirmStairs,
    /// After a win, or once everyone has fallen: start a new run
    PlayAgain,
    /// Send me the full state, map included (I'm missing the current map)
    Resync,
    /// Leave this game for the start screen: your dwarf goes and the seat is free at once
    Leave,
    /// Make a solo game one for two, so a friend can join this run with the link
    InviteFriend,
    /// Whether my runs may be recorded (the switch in the page's corner; see `recorder`):
    /// `{"action":"record","on":false}`. Switching it on also sends the browser's ID, as
    /// joining does: `{"action":"record","on":true,"visitor":"..."}`
    Record { on: bool, visitor: Option<String> },
}

/// Which way a skill goes: the four ways a dwarf can step
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    /// The step it takes, as (dx, dy)
    pub fn step(self) -> (i32, i32) {
        match self {
            Direction::Up => (0, -1),
            Direction::Down => (0, 1),
            Direction::Left => (-1, 0),
            Direction::Right => (1, 0),
        }
    }
}

impl PlayerCommand {
    /// Sent while the dwarf was walking freely (see `MoveUp`)
    pub fn exploring(&self) -> bool {
        use PlayerCommand::*;
        matches!(*self, MoveUp { exploring: true } | MoveDown { exploring: true } | MoveLeft { exploring: true }
            | MoveRight { exploring: true } | Wait { exploring: true })
    }
}
