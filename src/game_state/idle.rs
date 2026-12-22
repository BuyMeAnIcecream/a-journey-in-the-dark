//! A dwarf who has gone quiet in the middle of a fight. A fight waits for everyone in it, so a
//! player who went to answer the door used to leave their friend unable to do anything. Once
//! they have held the fight up for a while (`skip_idle_after_secs`), whoever is waiting may
//! choose to fight on without them. They are then left out of the count, as a player whose
//! connection dropped is, until they do anything at all.

use std::time::{Duration, Instant};

use super::{GameState, TurnPhase};
use crate::message::GameMessage;

impl GameState {
    /// The dwarves this round is waiting for: someone has had their move, and these haven't
    pub(super) fn holding_up(&self) -> Vec<String> {
        if self.players_acted_this_turn.is_empty() {
            return Vec::new();
        }
        self.active_players().into_iter()
            .filter(|p| self.in_fight(p) && !self.players_acted_this_turn.contains(p))
            .collect()
    }

    /// How long a dwarf may hold up a fight before the others may go on without them
    pub fn idle_limit(&self) -> Duration {
        Duration::from_secs(self.party_scaling.skip_idle_after_secs)
    }

    /// Start the clock on everyone the round is now waiting for, and stop it for the rest.
    /// True if a clock started, so the server knows to look again once it has run out.
    pub fn time_waits(&mut self) -> bool {
        let holding = self.holding_up();
        self.held_up_since.retain(|p, _| holding.contains(p));
        let timed = self.held_up_since.len();
        for p in holding {
            self.held_up_since.entry(p).or_insert_with(Instant::now);
        }
        self.held_up_since.len() > timed
    }

    /// Whether this dwarf has held up the fight for so long that the others may skip them
    pub fn is_idle(&self, player_id: &str) -> bool {
        self.held_up_since.get(player_id).is_some_and(|since| since.elapsed() >= self.idle_limit())
            && self.holding_up().iter().any(|p| p == player_id)
    }

    /// `player_id`, who has had their move and is waiting, fights on without the idle ones
    pub(super) fn skip_idle(&mut self, player_id: &str) -> Vec<GameMessage> {
        if self.turn_phase != TurnPhase::PlayerPhase || self.living_player(player_id).is_none()
            || !self.players_acted_this_turn.contains(player_id) {
            return Vec::new();
        }
        let idle: Vec<String> = self.holding_up().into_iter().filter(|p| self.is_idle(p)).collect();
        if idle.is_empty() {
            return Vec::new();
        }
        let mut messages = Vec::new();
        for id in idle {
            messages.push(GameMessage::level_event(format!("{} is miles away. The fight goes on without them.", self.name_of(&id))));
            self.skipped.insert(id);
        }
        messages.extend(self.advance_turn_if_ready());
        messages
    }

    /// `player_id` did something, so they're there: their clock starts over, and if they had
    /// been skipped the fight counts them in again.
    pub(super) fn stir(&mut self, player_id: &str) -> Option<GameMessage> {
        self.held_up_since.remove(player_id);
        self.skipped.remove(player_id)
            .then(|| GameMessage::level_event(format!("{} is back.", self.name_of(player_id))))
    }

    fn name_of(&self, player_id: &str) -> String {
        self.entities.iter().find(|e| e.id == player_id)
            .map_or_else(String::new, |e| e.display_name(&self.object_registry))
    }
}
