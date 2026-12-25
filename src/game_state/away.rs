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
    /// While everyone still here has fallen, and can only wait to see if the run goes on
    pub fallen: Duration,
}

impl Default for RejoinWaits {
    fn default() -> Self {
        let minutes = |m: u64| Duration::from_secs(m * 60);
        Self { alone: minutes(60), party: minutes(10), fallen: minutes(2) }
    }
}

/// A run a player can go back to, as the start screen offers it
#[derive(Debug, PartialEq, serde::Serialize)]
pub struct WaitingRun {
    /// Their dwarf
    pub name: String,
    pub depth: u32,
    /// The dwarf is dead, but the rest of the party fights on
    pub fallen: bool,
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
    pub fn someone_is_playing(&self) -> bool {
        self.entities.iter().any(|e| e.controller == EntityController::Player && !self.away.contains_key(&e.id))
    }

    /// How long this game waits, as things stand, for a dwarf who dropped out
    pub fn rejoin_wait(&self) -> Duration {
        let mut here = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && !self.away.contains_key(&e.id))
            .peekable();
        if here.peek().is_none() {
            self.rejoin_waits.alone
        } else if here.any(|e| e.is_alive()) {
            self.rejoin_waits.party
        } else {
            self.rejoin_waits.fallen
        }
    }

    /// The run the holder of this rejoin token left behind, if their dwarf is still in it and it
    /// isn't over
    pub fn waiting_run(&self, token: &str) -> Option<WaitingRun> {
        let player_id = self.sessions.get(token)?;
        let dwarf = self.entities.iter().find(|e| &e.id == player_id)?;
        if self.victory || self.are_all_players_dead() {
            return None;
        }
        Some(WaitingRun { name: dwarf.display_name(&self.object_registry), depth: self.level, fallen: !dwarf.is_alive() })
    }

    /// How long until everyone now away has had their wait; None if nobody is away
    pub fn time_left_for_away(&self) -> Option<Duration> {
        let last_gone = self.away.values().map(|since| since.elapsed()).min()?;
        Some(self.rejoin_wait().saturating_sub(last_gone))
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
