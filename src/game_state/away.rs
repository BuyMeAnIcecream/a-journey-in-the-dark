//! Dwarves whose connection dropped, and how long the dungeon waits for them. With nobody left
//! playing it stands still, so it can wait long enough for a bus ride or a lesson. While a
//! friend plays on, the missing dwarf holds a seat and can still be hit, so the wait is shorter.

use std::time::{Duration, Instant};

use super::GameState;
use crate::entity::EntityController;
use crate::message::GameMessage;

/// How long a dwarf who dropped out keeps their place
#[derive(Clone, Copy, Debug)]
pub struct RejoinWaits {
    /// When nobody is left playing
    pub alone: Duration,
    /// While someone else plays on
    pub party: Duration,
}

impl Default for RejoinWaits {
    fn default() -> Self {
        Self { alone: Duration::from_secs(60 * 60), party: Duration::from_secs(10 * 60) }
    }
}

/// A dwarf the dungeon stopped waiting for
pub struct GoneForGood {
    pub player_id: String,
    pub name: String,
    /// What happened as they went, if the round was waiting for them
    pub messages: Vec<GameMessage>,
}

impl GameState {
    /// Whether anyone is connected to this game right now
    pub(super) fn someone_is_playing(&self) -> bool {
        self.entities.iter().any(|e| e.controller == EntityController::Player && !self.away.contains_key(&e.id))
    }

    /// How long this game waits, as things stand, for a dwarf who dropped out
    pub fn rejoin_wait(&self) -> Duration {
        if self.someone_is_playing() { self.rejoin_waits.party } else { self.rejoin_waits.alone }
    }

    /// Someone came or went. If that emptied the game, or brought it back to life, everyone still
    /// away gets the full new wait from now: two friends on the same bus don't lose a dwarf
    /// because one of them got their signal back first.
    pub(super) fn restart_waits_if_changed(&mut self, was_playing: bool) {
        if self.someone_is_playing() != was_playing {
            self.away.values_mut().for_each(|since| *since = Instant::now());
        }
    }

    /// Remove the dwarves who have been away for longer than the game waits
    pub fn give_up_on_away(&mut self) -> Vec<GoneForGood> {
        let wait = self.rejoin_wait();
        let overdue: Vec<String> = self.away.iter()
            .filter(|(_, since)| since.elapsed() >= wait)
            .map(|(id, _)| id.clone())
            .collect();
        overdue.into_iter()
            .filter_map(|player_id| {
                let (name, messages) = self.remove_player(&player_id)?;
                Some(GoneForGood { player_id, name, messages })
            })
            .collect()
    }
}
