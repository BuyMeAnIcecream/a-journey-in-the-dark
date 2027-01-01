use std::collections::{HashMap, HashSet};

use crate::dungeon::Dungeon;
use crate::tile_registry::TileRegistry;
use crate::game_object::GameObjectRegistry;
use crate::entity::{Entity, EntityController};
use crate::consumable::Consumable;
use crate::chest::Chest;
use crate::feature::Feature;
use crate::message::{GameMessage, PlayerCommand};
use crate::map_generator::{AlcoveFind, GeneratedMap, MapGenerator, BOSS_ID};
use crate::combat::{self, Fight, Kill};
use crate::ai::{process_ai_turns, stand_still, MonsterStep, AGGRO_RANGE, WAKE_RANGE};
use crate::items::{self, Effect, FireTile};
use crate::config::{GameConfig, LevelConfig, Location, PartyScaling, Progression, RoomFeatures, Skills};

mod away;
mod features;
mod idle;
mod sandbox;
mod skills;

pub use away::{GoneForGood, RejoinWaits, WaitingRun};

/// Player names: dwarves from the list in the Old Norse Völuspá. Each player gets a random
/// one that nobody else in the game has.
pub const DWARF_NAMES: &[&str] = &[
    "Austri", "Vestri", "Nordri", "Sudri", "Nori", "Oin", "Thrain", "Thorin", "Thror",
    "Regin", "Fili", "Kili", "Fundin", "Nali", "Vili", "Frar", "Loni", "Jari", "Draupnir",
    "Gloin", "Dori", "Ori", "Andvari", "Alf", "Yngvi", "Fjalar", "Frosti", "Durin", "Dvalin",
    "Bombor", "Bivor", "Bavor", "Anar", "Vindalf", "Hannar", "Ginnar", "Skirfir", "Har",
];

/// A random dwarf name not in `taken`. If every name is used, adds a number ("Thorin 2").
fn pick_dwarf_name(taken: &HashSet<String>) -> String {
    use rand::seq::SliceRandom;
    let free: Vec<&&str> = DWARF_NAMES.iter().filter(|n| !taken.contains(**n)).collect();
    if let Some(name) = free.choose(&mut rand::thread_rng()) {
        return name.to_string();
    }
    let base = DWARF_NAMES.choose(&mut rand::thread_rng()).unwrap();
    (2..).map(|n| format!("{} {}", base, n)).find(|n| !taken.contains(n)).unwrap()
}

/// A random sprite variant out of `count`, preferring one nobody in `taken` has,
/// so each player in a game looks different while there are enough sprites.
fn pick_variant(count: usize, taken: &[usize]) -> usize {
    use rand::seq::SliceRandom;
    if count <= 1 {
        return 0;
    }
    let free: Vec<usize> = (0..count).filter(|v| !taken.contains(v)).collect();
    let pool: Vec<usize> = if free.is_empty() { (0..count).collect() } else { free };
    *pool.choose(&mut rand::thread_rng()).unwrap()
}

/// "a Match box", "an Ace of spades": the name with the article that goes in front of it
fn with_article(name: &str) -> String {
    let vowel = name.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c));
    format!("{} {}", if vowel { "an" } else { "a" }, name)
}

/// Whose turn it is: the dwarves, then the monsters. See `in_fight` for who waits on whom.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub enum TurnPhase {
    #[serde(rename = "player")]
    PlayerPhase,
    #[serde(rename = "ai")]
    AIPhase,
}

pub struct GameState {
    pub dungeon: Dungeon,
    /// Every player and monster, the dead ones included (fallen players stay until the next map)
    pub entities: Vec<Entity>,
    pub consumables: Vec<Consumable>,
    pub chests: Vec<Chest>,
    /// Vending machines, shrines, wardrums and the rest: most rooms have one. A feature's
    /// index here is how a client names it.
    pub features: Vec<Feature>,
    pub tile_registry: TileRegistry,
    pub object_registry: GameObjectRegistry,
    /// None on a boss's depth until he falls: they open where he does
    pub stairs_position: Option<(usize, usize)>,
    pub turn_phase: TurnPhase,
    /// Players in a fight who are done for this round
    pub players_acted_this_turn: HashSet<String>,
    /// Fight actions a fast dwarf still has this round, once they've taken their first.
    /// See `spend_fight_action`.
    fight_actions_left: HashMap<String, u32>,
    /// Steps taken by dwarves out of any fight since the last monster phase. While nobody is
    /// in a fight, the monsters get a round once this reaches the number of active dwarves.
    pub free_moves: usize,
    pub current_turn: u32,
    /// Which of a depth's `beyond` lines this run would end on. One further each run, from a
    /// random one, so a new game doesn't always open with the same joke.
    beyond_line: usize,
    /// Bumped whenever a new map is generated (a new depth, or starting over)
    pub map_version: u32,
    /// Bumped whenever a square of this map changes (a wall punched through). Clients get the
    /// map again when this or `map_version` changes; only `map_version` means a new depth.
    pub map_edits: u32,
    /// The map version and edits last broadcast to all clients
    pub map_broadcast: (u32, u32),
    /// Most players this game takes (1 = solo)
    pub capacity: usize,
    /// Rejoin token -> player ID
    pub sessions: HashMap<String, String>,
    /// Players whose connection dropped, and since when; kept for a while so they can rejoin.
    /// See `away`.
    pub away: HashMap<String, std::time::Instant>,
    /// How long they are kept
    pub rejoin_waits: RejoinWaits,
    /// Players who went quiet in a fight and whom the others chose to stop waiting for, until
    /// they do something. See `idle`.
    pub skipped: HashSet<String>,
    /// Dwarves this round is waiting for, and since when
    held_up_since: HashMap<String, std::time::Instant>,
    /// Bumped on every (re)connection of a player, so an old connection closing changes nothing
    pub connection_epoch: HashMap<String, u64>,
    /// Closes a player's current connection when a newer one takes over
    pub kickers: HashMap<String, tokio::sync::oneshot::Sender<()>>,
    /// Where this room's runs are recorded; None when recording is off (and in the simulator
    /// and tests). See `recorder`.
    pub recorder: Option<crate::recorder::Recorder>,
    /// Monster actions from the last monster phase, in order, waiting to go out with the next
    /// broadcast so clients can play them step by step. The broadcast takes them.
    pub monster_steps: Vec<MonsterStep>,
    /// Which depth of the dungeon the party is on, from 1
    pub level: u32,
    /// Every depth's config, from the game config. Empty means one depth with default settings.
    pub levels: Vec<LevelConfig>,
    /// The places the depths are in, from the game config
    pub locations: Vec<Location>,
    /// The party won: the last depth's boss is dead (or, with no boss, they took its stairs).
    /// The game waits for someone to play again.
    pub victory: bool,
    /// The name of whoever took the party down to this depth; None on depth 1
    pub descended_by: Option<String>,
    /// Totals for this run, from depth 1, for the victory screen
    pub run: RunStats,
    /// How dwarves earn XP and level up, from the game config
    pub progression: Progression,
    /// How much a depth grows for each extra dwarf, from the game config
    pub party_scaling: PartyScaling,
    /// How often rooms get a feature and chests are mimics, and the features' numbers
    pub room_features: RoomFeatures,
    /// The numbers behind Toss and Shoulder slam
    pub skills: Skills,
    /// The test room (see `sandbox.rs`): every dwarf who joins gets gold and items
    pub sandbox: bool,
    /// The monsters on this map are only there to be looked at (the test room's hall): they
    /// never move or swing. Every real depth, the test room's stairs included, clears it.
    monsters_on_show: bool,
    /// Monsters this depth was built with, for one dwarf (the boss not counted)
    solo_monsters: usize,
    /// Chests this depth was built with, for one dwarf
    solo_chests: usize,
    /// Vending machines this depth was furnished with, for one dwarf
    solo_shops: usize,
    /// The party size this depth's monsters are scaled for
    scaled_for_party: u32,
    /// Tiles on fire (from the smoking sleepers)
    pub fires: Vec<FireTile>,
}

/// `value` × `num` / `den`, rounded
fn scale(value: u32, num: u32, den: u32) -> u32 {
    ((value as u64 * num as u64 + den as u64 / 2) / den.max(1) as u64) as u32
}

/// What a run added up to, across its depths.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RunStats {
    /// Rounds played
    pub turns: u32,
    /// Monsters the party killed
    pub kills: u32,
    /// Times a dwarf fell
    pub falls: u32,
}

/// How a connection got its player.
#[derive(Debug, PartialEq)]
pub enum JoinOutcome {
    /// A new character, with this player ID
    New { player_id: String, epoch: u64 },
    /// The token's existing character, picked up again
    Rejoined { player_id: String, epoch: u64 },
}

#[derive(Debug, PartialEq)]
pub enum JoinError {
    Full,
}

impl GameState {
    /// A game on depth 1 of `levels` (see `level_config`), whose depths are in `locations`.
    pub fn new_with_levels(tile_registry: TileRegistry, object_registry: GameObjectRegistry, levels: Vec<LevelConfig>, locations: Vec<Location>) -> Self {
        let level_config = levels.iter().find(|l| l.level_number == 1).cloned();
        let location = Location::find(&locations, level_config.as_ref().map_or("", |l| &l.location));
        let GeneratedMap { dungeon, monsters, chests, stairs } =
            MapGenerator::generate_map(&tile_registry, &object_registry, level_config.as_ref(), &location);

        let mut game = Self {
            dungeon,
            entities: monsters,
            consumables: Vec::new(),
            chests,
            features: Vec::new(),
            tile_registry,
            object_registry,
            stairs_position: stairs,
            turn_phase: TurnPhase::PlayerPhase,
            players_acted_this_turn: HashSet::new(),
            fight_actions_left: HashMap::new(),
            free_moves: 0,
            current_turn: 1,
            beyond_line: rand::random::<u16>() as usize,
            map_version: 1,
            map_edits: 0,
            map_broadcast: (1, 0),
            capacity: usize::MAX,
            sessions: HashMap::new(),
            away: HashMap::new(),
            rejoin_waits: RejoinWaits::default(),
            skipped: HashSet::new(),
            held_up_since: HashMap::new(),
            connection_epoch: HashMap::new(),
            kickers: HashMap::new(),
            recorder: None,
            monster_steps: Vec::new(),
            level: 1,
            levels,
            locations,
            victory: false,
            descended_by: None,
            run: RunStats::default(),
            progression: Progression::default(),
            party_scaling: PartyScaling::default(),
            room_features: RoomFeatures::default(),
            skills: Skills::default(),
            sandbox: false,
            monsters_on_show: false,
            solo_monsters: 0,
            solo_chests: 0,
            solo_shops: 0,
            scaled_for_party: 1,
            fires: Vec::new(),
        };
        game.solo_monsters = game.entities.iter().filter(|e| e.id != BOSS_ID).count();
        game.solo_chests = game.chests.len();
        game.furnish_rooms();
        game
    }

    /// A game the way the server makes one: every setting from `config`, then depth 1.
    pub fn from_config(config: &GameConfig) -> Self {
        let mut game = Self::new_with_levels(
            TileRegistry::load_from_config(config),
            GameObjectRegistry::load_from_config(config),
            config.levels.clone(),
            config.locations.clone(),
        );
        game.progression = config.progression.clone();
        game.party_scaling = config.party.clone();
        game.room_features = config.room_features.clone();
        game.skills = config.skills.clone();
        // Depth 1 again, furnished by the config's numbers rather than the defaults
        game.build_level(Vec::new());
        game
    }

    /// The config for depth `n`, if the game config has one.
    pub fn level_config(&self, n: u32) -> Option<&LevelConfig> {
        self.levels.iter().find(|l| l.level_number == n)
    }

    /// Where the party is: the location this depth is in (see `LevelConfig::location`)
    pub fn location(&self) -> Location {
        Location::find(&self.locations, self.level_config(self.level).map_or("", |l| &l.location))
    }

    /// How much of their usual gold monsters drop on this depth (see `LevelConfig::gold_percent`)
    pub fn gold_percent(&self) -> u32 {
        self.level_config(self.level).map_or(100, |l| l.gold_percent)
    }

    /// The last depth: the highest one in the config, or 1 if there are none.
    pub fn final_level(&self) -> u32 {
        self.levels.iter().map(|l| l.level_number).max().unwrap_or(1)
    }

    /// The name of the current depth's boss, if it has one ("Orc Warchief").
    pub fn boss_name(&self) -> Option<String> {
        let id = self.level_config(self.level)?.boss.as_deref()?;
        Some(self.object_registry.get_object(id)?.name.clone())
    }

    /// The current depth's name, for the card shown between depths.
    pub fn level_name(&self) -> Option<String> {
        self.level_config(self.level).and_then(|l| l.name.clone())
    }

    /// What a party that has fallen here didn't get to see, for the death screen; None while
    /// anyone is standing, or if the boss went down with them. The next run picks the next line,
    /// so falling on the same depth again doesn't tell you the same thing.
    pub fn beyond(&self) -> Option<String> {
        if !self.are_all_players_dead() || self.victory {
            return None;
        }
        let lines = &self.level_config(self.level)?.beyond;
        lines.get(self.beyond_line % lines.len().max(1)).cloned()
    }

    /// Apply one command from `player_id` and return what happened, for everyone's log. A
    /// monster that pulls a dwarf into a fight gets a "!" over it, so the player sees why their
    /// dwarf stopped walking, and at what.
    pub fn handle_command(&mut self, cmd: &PlayerCommand, player_id: &str) -> Vec<GameMessage> {
        let fighting_before = self.dwarves_in_fight();
        let mut messages: Vec<GameMessage> = match cmd {
            PlayerCommand::Leave => Vec::new(),  // they're going, not coming back
            _ => self.stir(player_id).into_iter().collect(),
        };
        messages.extend(self.apply_command(cmd, player_id));
        let spotting = self.monsters_spotting(&fighting_before, &messages);
        messages.extend(spotting);
        messages
    }

    fn apply_command(&mut self, cmd: &PlayerCommand, player_id: &str) -> Vec<GameMessage> {
        use PlayerCommand::*;
        // Leaving and inviting work whatever is going on: mid-fight, dead, after a win
        match *cmd {
            Leave => return self.leave(player_id),
            InviteFriend => return self.invite_friend(player_id),
            _ => {}
        }
        // Once the run is over, won or lost, the game waits for someone to play again; nothing
        // else does anything
        if self.victory || self.are_all_players_dead() {
            if *cmd != PlayAgain {
                return Vec::new();
            }
            let text = if self.victory {
                "A new journey into the dark begins."
            } else {
                "Everyone fell. The journey starts over from depth 1."
            };
            self.new_run();
            return vec![GameMessage::level_event(text.to_string())];
        }
        // A held key's step or wait that reaches us after a fight began (a monster wandered
        // close, or the step before it walked in) would otherwise be taken as the dwarf's fight move
        if cmd.exploring() && self.in_fight(player_id) {
            return Vec::new();
        }
        let (dx, dy) = match *cmd {
            MoveUp { .. } => (0, -1),
            MoveDown { .. } => (0, 1),
            MoveLeft { .. } => (-1, 0),
            MoveRight { .. } => (1, 0),
            Wait { .. } => return self.wait(player_id),
            SkipIdle => return self.skip_idle(player_id),
            // Neither of these uses up the turn, so they work whenever you're alive
            ConfirmStairs => return self.confirm_stairs(player_id).into_iter().collect(),
            UseFeature { feature, slot } => return self.use_feature(player_id, feature, slot).into_iter().collect(),
            Toss => return self.toss(player_id),
            Slam { direction } => return self.slam(player_id, direction.step()),
            PlayAgain | Resync | Record { .. } | Leave | InviteFriend => return Vec::new(),
        };
        self.player_step(player_id, dx, dy)
    }

    /// `player_id` steps one square, or uses what is there: a closed chest opens, a monster
    /// gets hit. Only in the players' phase. A dwarf in a fight acts once a round and then
    /// waits for the monsters; out of a fight they walk freely (see `in_fight`). Bumping a
    /// wall, a teammate, a shop or the map edge does nothing and doesn't use up the turn.
    fn player_step(&mut self, player_id: &str, dx: i32, dy: i32) -> Vec<GameMessage> {
        if self.turn_phase != TurnPhase::PlayerPhase {
            return Vec::new();
        }
        let fighting = self.in_fight(player_id);
        let acted_this_round = self.players_acted_this_turn.contains(player_id);
        if fighting && acted_this_round {
            return Vec::new();
        }
        let Some(idx) = self.living_player(player_id) else { return Vec::new() };
        let from = (self.entities[idx].x, self.entities[idx].y);
        let (Some(x), Some(y)) = (from.0.checked_add_signed(dx as isize), from.1.checked_add_signed(dy as isize)) else {
            return Vec::new();
        };
        // A dwarf who took their fight move this round (and stepped out of range with it)
        // can't step back into the fight before the round is over
        if acted_this_round && self.monster_within_range(x, y) {
            return Vec::new();
        }

        let mut messages = Vec::new();
        let acted = if let Some(chest) = self.chests.iter().position(|c| (c.x, c.y) == (x, y) && !c.is_open) {
            messages.extend(self.open_chest(chest));
            true
        } else if let Some(target) = self.entities.iter().position(|e| {
            (e.x, e.y) == (x, y) && e.is_alive() && e.controller == EntityController::AI
        }) {
            messages.extend(self.player_attacks(idx, target));
            true
        } else if let Some(secret) = self.dungeon.secret_at(x, y) {
            messages.push(self.punch_through(idx, secret));
            true
        } else if let Some(bramble) = self.dungeon.brambles.iter().position(|b| (b.x, b.y) == (x, y)) {
            messages.push(self.cut_bramble(idx, bramble));
            true
        } else {
            self.move_entity(idx, dx, dy);
            let moved = (self.entities[idx].x, self.entities[idx].y) != from;
            if moved {
                self.maybe_leave_fire(idx, from);
                messages.extend(self.pick_up(idx));
            }
            moved
        };

        if acted {
            messages.extend(self.end_move(player_id, fighting));
        }
        messages
    }

    /// `player_id` made a move (a step, a swing, a skill); `fighting` says whether they were in
    /// a fight when they made it. A fight move, or one that took them into a fight, is their
    /// action for the round, and the monsters act once every dwarf in a fight has had theirs.
    /// Out of a fight it's a free step.
    fn end_move(&mut self, player_id: &str, fighting: bool) -> Vec<GameMessage> {
        if fighting || self.in_fight(player_id) {
            self.spend_fight_action(player_id);
            self.advance_turn_if_ready()
        } else {
            self.free_move()
        }
    }

    /// `player_id` stands still for a moment. In a fight it's their action for the round, so a
    /// dwarf boxed in by teammates can still let the round go on. Out of one it counts like a
    /// step, so the monsters wander as if they had walked.
    fn wait(&mut self, player_id: &str) -> Vec<GameMessage> {
        if self.turn_phase != TurnPhase::PlayerPhase || self.living_player(player_id).is_none() {
            return Vec::new();
        }
        if !self.in_fight(player_id) {
            return self.free_move();
        }
        if self.players_acted_this_turn.contains(player_id) {
            return Vec::new();
        }
        self.spend_fight_action(player_id);
        self.advance_turn_if_ready()
    }

    /// `player_id` took a fight action. A dwarf acts once a round, and a fast one (speed above
    /// 1, from a shrine) sometimes twice: their first action of the round adds their speed to
    /// their energy, the way a monster's round does, and a full second action's worth lets them
    /// go again before the monsters. Once out of actions they're done until the next round.
    fn spend_fight_action(&mut self, player_id: &str) {
        let left = match self.fight_actions_left.remove(player_id) {
            Some(left) => left,
            None => self.living_player(player_id).map_or(1, |i| self.entities[i].start_round().max(1)),
        };
        if left > 1 {
            self.fight_actions_left.insert(player_id.to_string(), left - 1);
        } else {
            self.players_acted_this_turn.insert(player_id.to_string());
        }
    }

    /// Open chest `i`. Its square can be walked onto from now on, and an item drops on it (a
    /// potion if the config has no items). A mimic wakes up instead.
    fn open_chest(&mut self, i: usize) -> Option<GameMessage> {
        if self.chests[i].mimic {
            if let Some(message) = self.wake_mimic(i) {
                return Some(message);
            }
        }
        let chest = &mut self.chests[i];
        chest.is_open = true;
        let (x, y) = (chest.x, chest.y);
        self.dungeon.blocked.remove(&(x, y));
        let loot = items::random_item(&self.object_registry)
            .or_else(|| self.object_registry.random_of_type("consumable"))?;
        let dropped_from = self.consumables.len();
        self.consumables.push(Consumable::new(x, y, loot.id.clone()));
        self.spread_drops(dropped_from);
        Some(GameMessage::level_event("Chest opened!".to_string()))
    }

    /// Player `idx` breaks through the cracked wall of sealed alcove `i` (a hollow bush, in the
    /// garden). The alcove opens
    /// (everyone gets the new map) and whatever waited in it is there: a monster still asleep,
    /// a chest, gold or a potion.
    fn punch_through(&mut self, idx: usize, i: usize) -> GameMessage {
        let room = self.dungeon.open_secret(i);
        self.map_edits += 1;
        let id = format!("alcove_{}_{}", room.wall.0, room.wall.1);
        let found = room.contents.as_deref().map_or(AlcoveFind::Nothing, |contents| {
            MapGenerator::fill_alcove(&self.object_registry, contents, room.middle, &id, self.gold_percent())
        });
        match found {
            AlcoveFind::Monster(sleeper) => self.entities.push(*sleeper),
            AlcoveFind::Chest(chest) => {
                self.dungeon.blocked.insert((chest.x, chest.y));
                self.chests.push(chest);
            }
            AlcoveFind::Loot(loot) => self.consumables.push(loot),
            AlcoveFind::Nothing => {}
        }
        let name = self.entities[idx].display_name(&self.object_registry);
        let (effect, word, news) = match self.location().crack_effect.as_str() {
            "snip" => ("snip", "SNIP", format!("{name} cuts through a hollow bush. Call it topiary.")),
            _ => ("crumble", "CRUNCH", format!("{name} punches through a cracked wall. Who needs doors?")),
        };
        self.blow_on_scenery(idx, effect, word, news, room.wall)
    }

    /// Player `idx` cuts down bramble `i`. Anyone can walk there from now on.
    fn cut_bramble(&mut self, idx: usize, i: usize) -> GameMessage {
        let bramble = self.dungeon.brambles.remove(i);
        let news = format!("{} hacks down a bramble. Gardening, dwarf style.", self.entities[idx].display_name(&self.object_registry));
        self.blow_on_scenery(idx, "hack", "HACK", news, (bramble.x, bramble.y))
    }

    /// Player `idx` hits something at `at` that isn't anyone (a cracked wall, a bramble). It plays
    /// as the dwarf's blow, lunge and all, landing there with `word`. Nobody is on the receiving
    /// end, so nobody flinches.
    fn blow_on_scenery(&self, idx: usize, effect: &str, word: &str, news: String, at: (usize, usize)) -> GameMessage {
        let name = self.entities[idx].display_name(&self.object_registry);
        let id = self.entities[idx].id.clone();
        let mut message = GameMessage::effect(effect, news, name.clone(), id.clone(), [at.0, at.1]);
        (message.attacker, message.attacker_id) = (Some(name), Some(id));
        (message.target, message.target_id) = (None, None);
        message.float_text = Some(word.into());
        message.message_type = crate::message::MessageType::LevelEvent;  // news, not a blow
        message
    }

    /// Player `idx` hits monster `target`, and their items go off. Kills count toward the run,
    /// give every living dwarf their XP, and win the game if one was the boss.
    fn player_attacks(&mut self, idx: usize, target: usize) -> Vec<GameMessage> {
        let dropped_from = self.consumables.len();
        let gold_percent = self.gold_percent();
        let mut fight = Fight::new(&mut self.entities, &mut self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
        fight.gold_percent = gold_percent;
        combat::melee(&mut fight, idx, target);
        let (mut messages, kills) = fight.finish();
        self.spread_drops(dropped_from);
        messages.extend(self.count_kills(kills));
        messages
    }

    /// Player `idx` takes everything on their square: every pile of gold, every item (into
    /// their pack), then a potion, which heals them.
    fn pick_up(&mut self, idx: usize) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        let (x, y) = (self.entities[idx].x, self.entities[idx].y);
        while let Some(i) = self.consumables.iter().position(|c| (c.x, c.y) == (x, y) && c.amount > 0) {
            let pile = self.consumables.remove(i);
            let player = &mut self.entities[idx];
            player.gold += pile.amount;
            messages.push(GameMessage::gold(
                player.display_name(&self.object_registry),
                player.id.clone(),
                pile.amount,
                [x, y],
            ));
        }
        while let Some(i) = self.consumables.iter().position(|c| {
            (c.x, c.y) == (x, y) && self.object_registry.get_object(&c.object_id).and_then(items::stats).is_some()
        }) {
            let item = self.consumables.remove(i);
            messages.push(self.take_item(idx, &item.object_id));
        }
        let Some(i) = self.consumables.iter().position(|c| (c.x, c.y) == (x, y)) else { return messages };
        let Some(potion) = self.object_registry.get_object(&self.consumables[i].object_id) else { return messages };
        if let Some(healing_power) = potion.healing_power {
            let player = &mut self.entities[idx];
            let before = player.current_health;
            player.heal(healing_power);
            messages.push(GameMessage::healing(
                potion.name.clone(),
                player.display_name(&self.object_registry),
                player.current_health - before,
                player.current_health,
            ));
            self.consumables.remove(i);
        }
        messages
    }

    /// Player `idx` puts item `object_id` in their pack. The message says how many they now
    /// carry when it's more than one.
    fn take_item(&mut self, idx: usize, object_id: &str) -> GameMessage {
        items::give(&mut self.entities[idx], object_id, 1);
        let player = &self.entities[idx];
        let item_name = self.object_registry.get_object(object_id).map_or(object_id.to_string(), |o| o.name.clone());
        let copies = player.items.get(object_id).copied().unwrap_or(1);
        let name = player.display_name(&self.object_registry);
        let (text, float) = if copies > 1 {
            (format!("{} picked up {} ({} now)", name, with_article(&item_name), copies), format!("{} x{}", item_name, copies))
        } else {
            (format!("{} picked up {}", name, with_article(&item_name)), item_name.clone())
        };
        let mut msg = GameMessage::effect("item", text, name, player.id.clone(), [player.x, player.y]);
        msg.float_text = Some(float);
        msg
    }

    /// Whether this dwarf is in a fight: alive, with a living monster within AGGRO_RANGE (the
    /// range at which monsters start chasing). Dwarves in a fight take turns: one action each,
    /// then the monsters act. Everyone else walks freely.
    pub fn in_fight(&self, player_id: &str) -> bool {
        self.living_player(player_id)
            .is_some_and(|i| self.monster_within_range(self.entities[i].x, self.entities[i].y))
    }

    /// Whether a living monster is within AGGRO_RANGE of (x, y)
    fn monster_within_range(&self, x: usize, y: usize) -> bool {
        self.entities.iter().any(|m| Self::threatens(m, x, y))
    }

    /// Whether `m` is a living monster close enough to (x, y) to fight there. A sleeping one
    /// only counts once it's about to wake (hurt, or a dwarf right next to it): walking past an
    /// alcove isn't a fight, but nobody gets free blows on a sleeper while a fight elsewhere
    /// holds up the round.
    fn threatens(m: &Entity, x: usize, y: usize) -> bool {
        let range = if m.asleep && !m.is_hurt() { WAKE_RANGE } else { AGGRO_RANGE };
        m.controller == EntityController::AI && m.is_alive()
            && m.x.abs_diff(x).max(m.y.abs_diff(y)) <= range
    }

    /// The living dwarves who are in a fight right now
    fn dwarves_in_fight(&self) -> Vec<String> {
        self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && self.in_fight(&e.id))
            .map(|e| e.id.clone())
            .collect()
    }

    /// A "!" over each awake monster that has a dwarf in a fight who wasn't in one before
    /// (`fighting_before`), once per monster. A sleeper gets its "!" when it wakes
    /// (`Fight::wake`), so one that woke in this command's `messages` doesn't get a second.
    fn monsters_spotting(&self, fighting_before: &[String], messages: &[GameMessage]) -> Vec<GameMessage> {
        let mut spotted: Vec<&String> = messages.iter()
            .filter(|m| m.effect.as_deref() == Some("wake"))
            .filter_map(|m| m.target_id.as_ref())
            .collect();
        let mut marks = Vec::new();
        for dwarf_id in self.dwarves_in_fight().iter().filter(|d| !fighting_before.contains(d)) {
            let Some(d) = self.living_player(dwarf_id) else { continue };
            let dwarf = &self.entities[d];
            for m in &self.entities {
                if m.asleep || spotted.contains(&&m.id) || !Self::threatens(m, dwarf.x, dwarf.y) {
                    continue;
                }
                spotted.push(&m.id);
                let name = m.display_name(&self.object_registry);
                let text = format!("{name} spots {}!", dwarf.display_name(&self.object_registry));
                let mut message = GameMessage::effect("aggro", text, name, m.id.clone(), [m.x, m.y]);
                message.float_text = Some("!".into());
                marks.push(message);
            }
        }
        marks
    }

    /// Living dwarves who are connected and haven't been skipped for going quiet: the ones whose
    /// moves the game waits on or counts.
    fn active_players(&self) -> Vec<String> {
        self.entities.iter()
            .filter(|e| e.controller == EntityController::Player && e.is_alive()
                && !self.away.contains_key(&e.id) && !self.skipped.contains(&e.id))
            .map(|e| e.id.clone())
            .collect()
    }

    /// A dwarf out of any fight took a step. It doesn't wait for anyone. So the monsters far
    /// away still wander, they get a round once the free steps add up to one per active dwarf,
    /// unless a fight somewhere is already driving the rounds. Solo, that's every step.
    fn free_move(&mut self) -> Vec<GameMessage> {
        self.free_moves += 1;
        let active = self.active_players();
        let someone_fighting = active.iter().any(|p| self.in_fight(p));
        if !someone_fighting && self.free_moves >= active.len() {
            return self.monster_phase();
        }
        Vec::new()
    }

    /// If every dwarf in a fight has acted this round, let the monsters act and start the next
    /// round. Dwarves out of a fight, away (connection dropped) or skipped don't hold it up.
    /// Called after a dwarf acts and after one leaves, so a departure can't strand the others.
    pub fn advance_turn_if_ready(&mut self) -> Vec<GameMessage> {
        if self.players_acted_this_turn.is_empty() || !self.holding_up().is_empty() {
            return Vec::new();
        }
        self.monster_phase()
    }

    /// The monsters act, and the next round starts.
    fn monster_phase(&mut self) -> Vec<GameMessage> {
        self.turn_phase = TurnPhase::AIPhase;
        let standing = self.living_players();
        let dropped_from = self.consumables.len();
        let on_show = self.monsters_on_show;
        let gold_percent = self.gold_percent();
        let mut fight = Fight::new(&mut self.entities, &mut self.dungeon, &self.object_registry, &mut self.consumables, &mut self.fires);
        fight.gold_percent = gold_percent;
        // Burns and bleeds tick before the monsters move, so one may die before it swings
        combat::tick_statuses(&mut fight);
        let steps = if on_show { stand_still(&mut fight) } else { process_ai_turns(&mut fight) };
        combat::end_round(&mut fight);
        let (mut messages, kills) = fight.finish();
        self.spread_drops(dropped_from);
        self.run.falls += (standing - self.living_players()) as u32;
        messages.extend(self.count_kills(kills));
        self.monster_steps.extend(steps);
        self.tick_cooldowns();
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.held_up_since.clear();
        self.fight_actions_left.clear();
        self.free_moves = 0;
        self.current_turn += 1;
        self.run.turns += 1;
        messages
    }

    /// Count the monsters a fight killed: the run's kill count, XP for the party, and if one was
    /// the boss, the way on (see `boss_fell`). Returns the level-up and boss messages.
    fn count_kills(&mut self, kills: Vec<Kill>) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        for kill in kills {
            self.run.kills += 1;
            let xp = self.object_registry.get_object(&kill.object_id).and_then(|o| o.xp).unwrap_or(0);
            messages.extend(self.award_xp(xp));
            if kill.entity_id == BOSS_ID && !self.victory {
                messages.push(self.boss_fell(&kill));
            }
        }
        messages
    }

    /// The boss is dead. On the last depth that wins the game; on any other, the stairs he kept
    /// open on the square where he fell, so nobody has to go looking for the way down.
    fn boss_fell(&mut self, kill: &Kill) -> GameMessage {
        let boss = self.object_registry.get_object(&kill.object_id).map_or(&kill.object_id, |o| &o.name).clone();
        if self.level >= self.final_level() {
            self.victory = true;
            return GameMessage::level_event(format!("The {boss} has fallen. You have beaten the dark!"));
        }
        self.stairs_position = Some(kill.at);
        // What he dropped mustn't lie on them, hiding the way down
        for i in 0..self.consumables.len() {
            if (self.consumables[i].x, self.consumables[i].y) == kill.at {
                if let Some((x, y)) = self.free_drop_tile(kill.at.0, kill.at.1, i) {
                    (self.consumables[i].x, self.consumables[i].y) = (x, y);
                }
            }
        }
        GameMessage::level_event(format!("The {boss} has fallen. The stairs were right underneath, the whole time."))
    }

    /// The smoking sleepers: the tile a player just stepped off may catch fire
    fn maybe_leave_fire(&mut self, idx: usize, (x, y): (usize, usize)) {
        let player = &self.entities[idx];
        let Some(h) = items::held(player, &self.object_registry, Effect::FireTrail) else { return };
        if !items::roll(h.chance(), items::luck(player, &self.object_registry)) {
            return;
        }
        let fire = FireTile {
            x,
            y,
            rounds: h.rounds(),
            damage: h.damage(),
            burn_rounds: h.stats.burn_rounds.unwrap_or(3),
            source: Some(player.id.clone()),
        };
        self.fires.retain(|f| (f.x, f.y) != (x, y));
        self.fires.push(fire);
    }

    /// Give every living dwarf `xp` (the whole party shares a kill, so nobody steals one)
    /// and level up anyone who now has enough. A level up raises max health and attack and
    /// heals a share of the new max health, all by `self.progression`. Returns a message per
    /// level gained.
    pub fn award_xp(&mut self, xp: u32) -> Vec<GameMessage> {
        let mut messages = Vec::new();
        if xp == 0 {
            return messages;
        }
        let p = &self.progression;
        let registry = &self.object_registry;
        for e in self.entities.iter_mut() {
            if e.controller != EntityController::Player || !e.is_alive() {
                continue;
            }
            e.xp += xp;
            while e.xp >= p.xp_to_next(e.level) {
                e.xp -= p.xp_to_next(e.level);
                e.level += 1;
                e.max_health += p.health_per_level;
                e.attack += p.attack_per_level;
                e.heal(e.max_health * p.heal_percent / 100);
                messages.push(GameMessage::level_up(e.display_name(registry), e.id.clone(), e.level, [e.x, e.y]));
            }
        }
        messages
    }

    /// The index of `player_id`'s dwarf, if they are in the game and alive.
    fn living_player(&self, player_id: &str) -> Option<usize> {
        self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player && e.is_alive())
    }

    fn living_players(&self) -> usize {
        self.entities.iter().filter(|e| e.controller == EntityController::Player && e.is_alive()).count()
    }

    pub fn are_all_players_dead(&self) -> bool {
        self.player_count() > 0 && self.living_players() == 0
    }

    /// Start the run over: depth 1, a new dungeon, every player back at full health with no
    /// gold and at level 1. Names and sprites stay. Used to play again after a win or a party
    /// wipe, and when a friend joins a party that has fallen.
    pub fn new_run(&mut self) {
        let fresh: Vec<Entity> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .filter_map(|old| {
                let mut player = self.new_player_entity(old.id.clone())?;
                player.name = old.name.clone();
                player.variant = old.variant;
                Some(player)
            })
            .collect();
        self.level = 1;
        self.victory = false;
        self.descended_by = None;
        self.run = RunStats::default();
        self.beyond_line += 1;
        self.build_level(fresh);
    }

    /// Take the whole party down to the next depth. Players keep their health, gold and
    /// dwarf level; anyone who fell comes back with half their health and loses the XP they
    /// had toward their next level. Below a boss's depth a new chapter starts, and everyone
    /// starts it at full health, the fallen too.
    pub fn descend(&mut self, leader: Option<String>) {
        let new_chapter = self.level_config(self.level).is_some_and(|l| l.boss.is_some());
        let carried: Vec<Entity> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .map(|p| {
                let mut p = p.clone();
                if !p.is_alive() {
                    p.current_health = (p.max_health / 2).max(1);
                    p.xp = 0;
                }
                if new_chapter {
                    p.current_health = p.max_health;
                }
                p
            })
            .collect();
        self.level += 1;
        self.descended_by = leader;
        self.build_level(carried);
    }

    /// Replace the map with a new one for `self.level` and put `players` on it, side by side
    /// at the start. Clears everything from the old map and starts the turn count over.
    fn build_level(&mut self, players: Vec<Entity>) {
        self.turn_phase = TurnPhase::PlayerPhase;
        self.players_acted_this_turn.clear();
        self.held_up_since.clear();
        self.fight_actions_left.clear();
        self.free_moves = 0;
        self.current_turn = 1;
        self.monster_steps.clear();  // they happened on the old map
        self.monsters_on_show = false;

        let level_config = self.level_config(self.level).cloned();
        let GeneratedMap { dungeon, mut monsters, chests, stairs } =
            MapGenerator::generate_map(&self.tile_registry, &self.object_registry, level_config.as_ref(), &self.location());
        self.dungeon = dungeon;
        self.map_version += 1;
        self.consumables.clear();
        self.chests = chests;
        self.features.clear();
        self.fires.clear();
        self.stairs_position = stairs;
        self.entities.clear();

        let start = self.dungeon.start();
        for mut player in players {
            let (x, y) = self.spawn_spot_near(start);
            player.x = x;
            player.y = y;
            player.facing_right = true;
            player.energy = crate::entity::starting_energy();
            // Nothing burns or bleeds down the stairs
            player.statuses = Default::default();
            self.entities.push(player);
        }

        // The map keeps monsters away from the start; the third and fourth dwarf may land further off
        monsters.retain(|m| m.id == BOSS_ID || !self.entities.iter().any(|p| Self::threatens(m, p.x, p.y)));
        self.solo_monsters = monsters.iter().filter(|m| m.id != BOSS_ID).count();
        self.solo_chests = self.chests.len();
        self.solo_shops = 0;  // the rooms are furnished below, once the depth fits the party
        self.scaled_for_party = 1;
        self.entities.extend(monsters);
        self.fit_depth_to_party();
        self.furnish_rooms();
    }

    /// How this depth grows with the party: like every other, but for what it says itself about how
    /// many more monsters come and how much tougher they are
    pub(super) fn depth_scaling(&self) -> PartyScaling {
        let mut scaling = self.party_scaling.clone();
        if let Some(depth) = self.level_config(self.level) {
            scaling.extra_monsters_percent = depth.extra_monsters_percent.unwrap_or(scaling.extra_monsters_percent);
            scaling.extra_health_percent = depth.extra_health_percent.unwrap_or(scaling.extra_health_percent);
        }
        scaling
    }

    /// Grow this depth for a bigger party: more monsters, placed well away from every dwarf, more
    /// health for each (the boss gets its full health again per dwarf), and more chests. Runs when
    /// a depth is built and when a dwarf joins. A dwarf leaving doesn't shrink it.
    fn fit_depth_to_party(&mut self) {
        let party = self.player_count() as u32;
        let was = self.scaled_for_party;
        if party <= was {
            return;
        }
        let scaling = self.depth_scaling();
        let (from, to) = (scaling.health_percent(was), scaling.health_percent(party));
        for m in self.entities.iter_mut().filter(|e| e.controller == EntityController::AI && e.is_alive()) {
            let (num, den) = if m.id == BOSS_ID { (party, was) } else { (to, from) };
            m.max_health = scale(m.max_health, num, den);
            m.current_health = scale(m.current_health, num, den).max(1);
        }

        let more = scaling.monsters(self.solo_monsters, party) - scaling.monsters(self.solo_monsters, was);
        let taken: Vec<(usize, usize)> = self.entities.iter().map(|e| (e.x, e.y))
            .chain(self.chests.iter().map(|c| (c.x, c.y)))
            .chain(self.stairs_position)
            .collect();
        let dwarves: Vec<(usize, usize)> = self.entities.iter()
            .filter(|e| e.controller == EntityController::Player)
            .map(|e| (e.x, e.y))
            .collect();
        let level_config = self.level_config(self.level).cloned();
        let mut extra = MapGenerator::extra_monsters(&self.dungeon, &self.object_registry, level_config.as_ref(),
            more, &taken, &dwarves, &format!("party{party}_"));
        for m in &mut extra {
            m.max_health = scale(m.max_health, to, 100);
            m.current_health = m.max_health;
        }
        self.entities.extend(extra);

        let more_chests = scaling.chests(self.solo_chests, party) - scaling.chests(self.solo_chests, was);
        let taken: Vec<(usize, usize)> = self.entities.iter().map(|e| (e.x, e.y))
            .chain(self.consumables.iter().map(|c| (c.x, c.y)))
            .chain(self.chests.iter().map(|c| (c.x, c.y)))
            .chain(self.stairs_position)
            .collect();
        let chests = MapGenerator::place_chests(&mut self.dungeon, &self.object_registry, more_chests,
            &taken, &self.chests, &format!("party{party}_chest_"));
        let from = self.chests.len();
        self.chests.extend(chests);
        self.hide_mimics(from);
        self.add_party_shops(was, party);
        self.scaled_for_party = party;
    }

    /// `near` if nobody stands there, else the nearest free floor square around it. With none
    /// within 5 squares, the first free floor square on the map (`near` if the map is full).
    fn spawn_spot_near(&self, near: (usize, usize)) -> (usize, usize) {
        let free = |x: usize, y: usize| {
            self.dungeon.is_walkable(x, y) && !self.entities.iter().any(|e| (e.x, e.y) == (x, y) && e.is_alive())
        };
        for r in 0..6usize {
            for y in near.1.saturating_sub(r)..=near.1 + r {
                for x in near.0.saturating_sub(r)..=near.0 + r {
                    if x.abs_diff(near.0).max(y.abs_diff(near.1)) == r && free(x, y) {
                        return (x, y);
                    }
                }
            }
        }
        (0..self.dungeon.height)
            .flat_map(|y| (0..self.dungeon.width).map(move |x| (x, y)))
            .find(|&(x, y)| free(x, y))
            .unwrap_or(near)
    }

    /// A new dwarf from the "player" GameObject, at (0, 0), with full health.
    fn new_player_entity(&self, id: String) -> Option<Entity> {
        let template = self.object_registry.get_object("player")?;
        Some(Entity::from_object(template, id, 0, 0, EntityController::Player))
    }

    /// Loot that just dropped (the consumables from index `from` on) lies side by side instead
    /// of in a heap: an item that landed where another already lies moves to the nearest free
    /// floor tile, reached by walking from where it fell, so it never ends up behind a wall.
    /// If there is no free tile close by it stays where it fell.
    fn spread_drops(&mut self, from: usize) {
        for i in from..self.consumables.len() {
            let (x, y) = (self.consumables[i].x, self.consumables[i].y);
            let heaped = self.consumables.iter().enumerate().any(|(j, c)| j != i && (c.x, c.y) == (x, y));
            if heaped {
                if let Some((nx, ny)) = self.free_drop_tile(x, y, i) {
                    self.consumables[i].x = nx;
                    self.consumables[i].y = ny;
                }
            }
        }
    }

    /// The nearest tile to (x, y), at most DROP_SPREAD steps away, that loot can lie on alone:
    /// walkable, with no other consumable (ignoring consumable `skip`), no closed chest, no
    /// living creature standing on it and not the stairs. Neighbours are tried in random order
    /// so drops don't always spill the same way.
    fn free_drop_tile(&self, x: usize, y: usize, skip: usize) -> Option<(usize, usize)> {
        use rand::seq::SliceRandom;
        const DROP_SPREAD: usize = 3;
        let free = |tx: usize, ty: usize| {
            !self.consumables.iter().enumerate().any(|(j, c)| j != skip && (c.x, c.y) == (tx, ty))
                && !self.chests.iter().any(|c| !c.is_open && (c.x, c.y) == (tx, ty))
                && !self.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (tx, ty))
                && self.stairs_position != Some((tx, ty))
        };
        let mut seen = std::collections::HashSet::from([(x, y)]);
        let mut ring = vec![(x, y)];
        let mut rng = rand::thread_rng();
        for _ in 0..DROP_SPREAD {
            let mut next = Vec::new();
            for &(cx, cy) in &ring {
                let mut dirs = [(0i32, -1i32), (0, 1), (-1, 0), (1, 0)];
                dirs.shuffle(&mut rng);
                for (dx, dy) in dirs {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx < 0 || ny < 0 {
                        continue;
                    }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if self.dungeon.is_walkable(nx, ny) && seen.insert((nx, ny)) {
                        next.push((nx, ny));
                    }
                }
            }
            next.shuffle(&mut rng);
            if let Some(&spot) = next.iter().find(|&&(tx, ty)| free(tx, ty)) {
                return Some(spot);
            }
            ring = next;
        }
        None
    }

    /// A player standing on the stairs chose to go down: the whole party goes with them.
    /// On the last depth the stairs lead out, and that wins the game.
    pub fn confirm_stairs(&mut self, player_id: &str) -> Option<GameMessage> {
        let player = &self.entities[self.living_player(player_id)?];
        if self.stairs_position != Some((player.x, player.y)) {
            return None;
        }
        let name = player.display_name(&self.object_registry);
        if self.level >= self.final_level() {
            self.victory = true;
            return Some(GameMessage::level_event(format!("{} led the party out of the dark!", name)));
        }
        self.descend(Some(name.clone()));
        Some(GameMessage::level_event(format!("{} led the party down to depth {}.", name, self.level)))
    }

    /// A new dwarf for `player_id`, next to the first living player (or at the start), with a
    /// name and a sprite nobody else in the game has. Returns its index, or None if the config
    /// has no "player" object.
    pub fn add_player(&mut self, player_id: String) -> Option<usize> {
        let mut player = self.new_player_entity(player_id.clone())?;
        let party_fell = self.are_all_players_dead();
        let players: Vec<&Entity> = self.entities.iter().filter(|e| e.controller == EntityController::Player).collect();
        let near = players.iter()
            .find(|e| e.is_alive())
            .map_or_else(|| self.dungeon.start(), |e| (e.x, e.y));
        let taken_names: HashSet<String> = players.iter().filter_map(|e| e.name.clone()).collect();
        let taken_variants: Vec<usize> = players.iter().map(|e| e.variant).collect();
        let sprites = self.object_registry.get_object("player").map_or(0, |o| o.get_sprites_vec().len());

        (player.x, player.y) = self.spawn_spot_near(near);
        player.name = Some(pick_dwarf_name(&taken_names));
        player.variant = pick_variant(sprites, &taken_variants);
        self.entities.push(player);
        // A friend who opens the link while the others look at the death screen came to play:
        // start over together, rather than leave them alone on a depth the party couldn't manage
        if party_fell {
            self.new_run();
        }
        let index = self.entities.iter().position(|e| e.id == player_id)?;
        if self.sandbox {
            self.equip_for_sandbox(index);
        }
        self.fit_depth_to_party();
        Some(index)
    }

    /// Remove a player who disconnected. Returns their display name and any messages from the
    /// monsters' turn, or None if they were already gone. If everyone left was waiting on them,
    /// the turn advances and the monsters act.
    pub fn remove_player(&mut self, player_id: &str) -> Option<(String, Vec<GameMessage>)> {
        let idx = self.entities.iter().position(|e| e.id == player_id && e.controller == EntityController::Player)?;
        let name = self.entities[idx].display_name(&self.object_registry);
        let was_playing = self.someone_is_playing();
        self.entities.remove(idx);
        self.players_acted_this_turn.remove(player_id);
        self.fight_actions_left.remove(player_id);
        self.away.remove(player_id);
        self.skipped.remove(player_id);
        self.held_up_since.remove(player_id);
        self.sessions.retain(|_, pid| pid != player_id);
        self.connection_epoch.remove(player_id);
        self.kickers.remove(player_id);
        self.restart_waits_if_changed(was_playing);
        Some((name, self.advance_turn_if_ready()))
    }

    /// `player_id` chose to leave. Unlike a dropped connection, nothing is kept for them:
    /// their dwarf goes and the seat is free for someone else straight away.
    fn leave(&mut self, player_id: &str) -> Vec<GameMessage> {
        let Some((name, mut messages)) = self.remove_player(player_id) else { return Vec::new() };
        messages.insert(0, GameMessage::level_event(format!("{} left the game.", name)));
        messages
    }

    /// A solo game gets a second seat, so a friend can join this run with the link. A game
    /// that already seats more than one stays as it is.
    fn invite_friend(&mut self, player_id: &str) -> Vec<GameMessage> {
        if self.capacity > 1 {
            return Vec::new();
        }
        let Some(name) = self.entities.iter().find(|e| e.id == player_id).map(|e| e.display_name(&self.object_registry)) else {
            return Vec::new();
        };
        self.capacity = 2;
        vec![GameMessage::level_event(format!("{} pulls up a second stool. A friend can join with the link.", name))]
    }

    pub fn player_count(&self) -> usize {
        self.entities.iter().filter(|e| e.controller == EntityController::Player).count()
    }

    /// Attach a connection to a player. A token this game already knows gets its character
    /// back (even if another connection holds it: the newest connection wins). Otherwise a
    /// new character is created, if the game has room.
    pub fn join(&mut self, token: &str) -> Result<JoinOutcome, JoinError> {
        let was_playing = self.someone_is_playing();
        if let Some(player_id) = self.sessions.get(token).cloned() {
            if self.entities.iter().any(|e| e.id == player_id) {
                self.away.remove(&player_id);
                self.skipped.remove(&player_id);
                self.held_up_since.remove(&player_id);
                let epoch = self.connection_epoch.entry(player_id.clone()).or_insert(0);
                *epoch += 1;
                let epoch = *epoch;
                self.restart_waits_if_changed(was_playing);
                return Ok(JoinOutcome::Rejoined { player_id, epoch });
            }
            self.sessions.remove(token);
        }
        if self.player_count() >= self.capacity {
            return Err(JoinError::Full);
        }
        use std::sync::atomic::{AtomicU64, Ordering};
        static PLAYER_COUNTER: AtomicU64 = AtomicU64::new(0);
        let player_id = format!("player_{}", PLAYER_COUNTER.fetch_add(1, Ordering::Relaxed));
        self.add_player(player_id.clone());
        self.sessions.insert(token.to_string(), player_id.clone());
        self.connection_epoch.insert(player_id.clone(), 1);
        self.restart_waits_if_changed(was_playing);
        Ok(JoinOutcome::New { player_id, epoch: 1 })
    }

    /// Whether connection `epoch` is still the one playing `player_id`, rather than an older tab
    /// or socket that a newer connection took the dwarf from.
    pub fn is_current_connection(&self, player_id: &str, epoch: u64) -> bool {
        self.connection_epoch.get(player_id) == Some(&epoch)
    }

    /// A connection ended. If it was the player's current one, mark them away (they keep their
    /// character and slot for a while) and let the turn continue without them.
    /// Returns None if a newer connection has already taken the player over.
    pub fn connection_lost(&mut self, player_id: &str, epoch: u64) -> Option<(String, Vec<GameMessage>)> {
        if !self.is_current_connection(player_id, epoch) {
            return None;
        }
        let name = self.entities.iter().find(|e| e.id == player_id)?.display_name(&self.object_registry);
        let was_playing = self.someone_is_playing();
        self.away.insert(player_id.to_string(), std::time::Instant::now());
        self.restart_waits_if_changed(was_playing);
        self.kickers.remove(player_id);
        Some((name, self.advance_turn_if_ready()))
    }

    /// Move entity `idx` one square by (dx, dy) if the square is floor and nobody living stands
    /// there. A sideways move turns it to face that way, even if it couldn't move.
    fn move_entity(&mut self, idx: usize, dx: i32, dy: i32) {
        let entity = &mut self.entities[idx];
        if dx != 0 {
            entity.facing_right = dx > 0;
        }
        let (Some(x), Some(y)) = (entity.x.checked_add_signed(dx as isize), entity.y.checked_add_signed(dy as isize)) else {
            return;
        };
        let occupied = self.entities.iter().any(|e| (e.x, e.y) == (x, y) && e.is_alive());
        if self.dungeon.is_walkable(x, y) && !occupied {
            self.entities[idx].x = x;
            self.entities[idx].y = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::PlayerCommand;
    use crate::feature::{FeatureKind, OfferItem};
    use crate::entity::{Skill, Warning};
    use crate::ai::StepKind;

    #[test]
    fn the_kings_statue_stands_on_the_first_depth_of_every_run_and_nowhere_else() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut game = GameState::from_config(&config);
        for _ in 0..30 {
            game.new_run();
            for depth in 1..=game.final_level() {
                if depth > 1 {
                    game.descend(None);
                }
                let squares = game.dungeon.tiles.iter().flatten().filter(|t| t.tile_id == "statue").count();
                let expected = if depth == 1 { 6 } else { 0 };
                assert_eq!(squares, expected, "depth {}: one statue, three squares by two", depth);
            }
        }
    }

    #[test]
    fn the_halls_are_more_overgrown_the_deeper_you_go() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let growth = |depth: usize| {
            let l = &config.levels[depth - 1];
            [l.fungus_percent, l.bush_percent, l.tree_percent, l.giant_percent]
        };
        for depth in 2..=3 {
            assert!(growth(depth - 1).iter().zip(growth(depth)).all(|(above, below)| *above < below), "depth {}", depth);
        }
    }

    #[test]
    fn the_stairs_and_the_boss_are_in_a_room_never_out_in_a_corridor() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let (tiles, objects) = (TileRegistry::load_from_config(&config), GameObjectRegistry::load_from_config(&config));
        for depth in &config.levels {
            let place = crate::config::Location::find(&config.locations, &depth.location);
            for _ in 0..40 {
                let map = MapGenerator::generate_map(&tiles, &objects, Some(depth), &place);
                let boss = map.monsters.iter().find(|m| m.id == crate::map_generator::BOSS_ID).map(|m| (m.x, m.y));
                let (x, y) = map.stairs.or(boss).expect("stairs or a boss");
                assert!(map.dungeon.rooms.iter().any(|r| r.contains(x, y)), "depth {}: ({x}, {y})", depth.level_number);
            }
        }
    }

    #[test]
    fn nothing_in_the_garden_hides_the_stairs_down() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let objects = GameObjectRegistry::load_from_config(&config);
        let garden = config.locations.iter().find(|l| l.id == "garden").expect("the garden");
        // Every room with something in its middle, the stairs' room too
        let depth = crate::config::LevelConfig { pillar_percent: 30, giant_percent: 30, tree_percent: 20, pattern_percent: 20, bush_percent: 70, ..config.levels[0].clone() };
        let mut hidden = 0;
        for _ in 0..40 {
            let map = MapGenerator::generate_map(&TileRegistry::load_from_config(&config), &objects, Some(&depth), garden);
            let (x, y) = map.stairs.expect("stairs");
            assert!(map.dungeon.is_walkable(x, y));
            let trunk_below = (1..5).any(|down| map.dungeon.tiles.get(y + down).is_some_and(|row| {
                objects.get_object(&row[x].tile_id).is_some_and(|o| o.object_type == "decor" && !o.walkable && o.height.unwrap_or(1) as usize > down)
            }));
            hidden += usize::from(trunk_below);
        }
        assert!(hidden <= 2, "only in a room with no clear square: {hidden} of 40");
    }

    #[test]
    fn the_glowing_trees_never_stand_between_a_dwarf_and_the_stairs() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        // Trees on each depth, over all the runs: a single depth 1 is bare enough to have none
        let mut grown = vec![0; config.levels.len()];
        for _ in 0..5 {
            let mut game = GameState::new_with_levels(
                TileRegistry::load_from_config(&config),
                GameObjectRegistry::load_from_config(&config),
                config.levels.clone(),
                config.locations.clone(),
            );
            for depth in 1..=config.levels.len() as u32 {
                if depth > 1 {
                    game.descend(None);
                }
                let place = game.location();
                let tiles = &game.dungeon.tiles;
                grown[depth as usize - 1] += tiles.iter().flatten().filter(|t| place.trees.iter().chain(&place.giants).any(|tree| *tree == t.tile_id)).count();
                let mut seen = std::collections::HashSet::from([game.dungeon.start()]);
                let mut todo = vec![game.dungeon.start()];
                while let Some((x, y)) = todo.pop() {
                    for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                        if tiles.get(ny).and_then(|row| row.get(nx)).is_some_and(|t| t.walkable) && seen.insert((nx, ny)) {
                            todo.push((nx, ny));
                        }
                    }
                }
                let floor = tiles.iter().flatten().filter(|t| t.walkable).count();
                assert_eq!(seen.len(), floor, "on depth {depth} every floor square can be walked to");
                assert!(game.stairs_position.is_none_or(|stairs| seen.contains(&stairs)), "depth {depth}'s stairs");
            }
        }
        assert!(grown.iter().all(|&trees| trees > 0), "every depth grows trees: {grown:?}");
    }

    fn game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
            Vec::new(),
            config.locations.clone(),
        )
    }

    fn cmd(action: &str) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"{}"}}"#, action)).unwrap()
    }

    /// Put a player on a floor tile with a wall directly above it and nothing else around.
    fn park_below_wall(g: &mut GameState, id: &str) -> (usize, usize) {
        g.entities.retain(|e| e.controller == EntityController::Player);  // no monsters
        g.chests.clear();
        g.consumables.clear();
        g.features.clear();
        g.dungeon.blocked.clear();
        for y in 1..g.dungeon.height - 1 {
            for x in 1..g.dungeon.width - 1 {
                let free = g.dungeon.is_walkable(x, y) && !g.dungeon.is_walkable(x, y - 1) && g.dungeon.is_walkable(x, y + 1)
                    && !g.entities.iter().any(|e| (e.x, e.y) == (x, y) || (e.x, e.y) == (x, y + 1));
                if free {
                    let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
                    p.x = x;
                    p.y = y;
                    return (x, y);
                }
            }
        }
        panic!("no floor tile below a wall");
    }

    #[test]
    fn a_blow_says_who_hit_whom_and_where() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1000, EntityController::AI);
        orc.attack = 1;
        g.entities.push(orc);
        let messages = g.handle_command(&cmd("move_down"), "a");
        let blow = messages.iter().find(|m| m.attacker_id.as_deref() == Some("a")).expect("a hit something");
        assert_eq!(blow.target_id.as_deref(), Some("orc_1"));
        assert_eq!(blow.target_pos, Some([x, y + 1]));
        assert!(blow.damage.unwrap() > 0);
    }

    #[test]
    fn players_get_distinct_names() {
        let mut g = game();
        g.add_player("player_0".into());
        g.add_player("player_1".into());
        let names: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.display_name(&g.object_registry)).collect();
        assert_eq!(names.len(), 2);
        assert_ne!(names[0], names[1]);
        assert!(names.iter().all(|n| DWARF_NAMES.contains(&n.as_str())), "{names:?}");
    }

    #[test]
    fn players_get_different_sprites_while_there_are_enough() {
        let mut taken = Vec::new();
        for _ in 0..4 {
            let v = pick_variant(4, &taken);
            assert!(!taken.contains(&v), "variant {v} given twice");
            taken.push(v);
        }
        assert!(pick_variant(4, &taken) < 4, "a fifth player still gets a real sprite");
        assert_eq!(pick_variant(1, &[0]), 0);
        assert_eq!(pick_variant(0, &[]), 0);
    }

    #[test]
    fn names_stay_distinct_when_every_dwarf_is_taken() {
        let mut taken = std::collections::HashSet::new();
        for _ in 0..DWARF_NAMES.len() + 5 {
            let name = pick_dwarf_name(&taken);
            assert!(taken.insert(name.clone()), "{name} given twice");
        }
    }

    #[test]
    fn walking_into_a_wall_does_not_use_the_turn() {
        let mut g = game();
        g.add_player("a".into());
        park_below_wall(&mut g, "a");
        let turn = g.current_turn;
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(g.current_turn, turn, "bumping a wall must not end the turn");
        assert!(!g.players_acted_this_turn.contains("a"));
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.current_turn, turn + 1, "a real move ends the turn");
    }

    #[test]
    fn an_unknown_action_is_not_a_command() {
        // The server ignores whatever doesn't parse, so it can't use up anyone's turn
        assert!(serde_json::from_str::<PlayerCommand>(r#"{"action":"dance"}"#).is_err());
        assert!(serde_json::from_str::<PlayerCommand>(r#"{"action":"use_feature"}"#).is_err(), "which feature?");
    }

    #[test]
    fn closed_chests_block_their_square_until_opened() {
        let mut g = game();
        for c in g.chests.iter().filter(|c| !c.is_open) {
            assert!(!g.dungeon.is_walkable(c.x, c.y), "monsters must walk around the chest at ({}, {})", c.x, c.y);
        }
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.chests.push(Chest { id: "chest_t".into(), x, y: y + 1, object_id: "chest_wood".into(), is_open: false, mimic: false });
        g.dungeon.blocked.insert((x, y + 1));

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(messages.iter().any(|m| m.text == "Chest opened!"));
        assert_eq!((player(&g, "a").x, player(&g, "a").y), (x, y), "opening uses the turn but doesn't move you");
        assert!(g.dungeon.is_walkable(x, y + 1), "an open chest can be walked onto");
        assert!(g.consumables.iter().any(|c| (c.x, c.y) == (x, y + 1)), "a potion drops on it");
    }

    #[test]
    fn a_chest_never_cuts_off_a_corridor() {
        // Monsters walk around closed chests, so a chest needs floor all around it
        let mut g = game();
        for _ in 0..30 {
            g.new_run();
            for c in &g.chests {
                for y in c.y - 1..=c.y + 1 {
                    for x in c.x - 1..=c.x + 1 {
                        assert!(g.dungeon.tiles[y][x].walkable, "chest at ({}, {}) has a wall at ({x}, {y})", c.x, c.y);
                    }
                }
            }
        }
    }

    #[test]
    fn every_room_can_be_reached_from_the_start() {
        let mut g = game();
        for _ in 0..30 {
            g.new_run();
            let d = &g.dungeon;
            let mut seen = vec![vec![false; d.width]; d.height];
            let mut todo = vec![d.start()];
            while let Some((x, y)) = todo.pop() {
                if seen[y][x] || !d.tiles[y][x].walkable {
                    continue;
                }
                seen[y][x] = true;
                todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
            }
            for r in &d.rooms {
                assert!(seen[r.y + r.height / 2][r.x + r.width / 2], "room at ({}, {}) is cut off", r.x, r.y);
            }
        }
    }

    #[test]
    fn a_wide_corridor_has_room_for_two_dwarves_side_by_side_all_along() {
        // Every square of corridor (floor outside every room) is in a 2 by 2 of floor
        use crate::dungeon::Corridors;
        let g = game();
        for _ in 0..20 {
            let d = Dungeon::new_with_room_count(80, 50, g.tile_registry.location_tiles(&g.location()), 6, 9, Corridors { extra: 2, wide_percent: 100 });
            let in_room = |x: usize, y: usize| d.rooms.iter().any(|r| (r.x..r.x + r.width).contains(&x) && (r.y..r.y + r.height).contains(&y));
            let floor = |x: usize, y: usize| d.tiles[y][x].walkable;
            let square_from = |x: usize, y: usize| floor(x, y) && floor(x + 1, y) && floor(x, y + 1) && floor(x + 1, y + 1);
            for y in 1..d.height - 1 {
                for x in 1..d.width - 1 {
                    if floor(x, y) && !in_room(x, y) {
                        let wide = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)].iter().any(|&(x, y)| square_from(x, y));
                        assert!(wide, "corridor at ({x}, {y}) is one square across");
                    }
                }
            }
        }
    }

    /// Swap the map for a long empty hall (floor at x 1..=38, y 1..=3) holding only the
    /// players, moved to the given spots. No monsters, chests, loot, shop or stairs.
    fn hall(g: &mut GameState, spots: &[(&str, usize, usize)]) {
        use crate::tile::Tile;
        let (w, h) = (40, 5);
        let tiles = (0..h)
            .map(|y| (0..w).map(|x| Tile::new(x > 0 && y > 0 && x < w - 1 && y < h - 1, 0, 0)).collect())
            .collect();
        g.dungeon = Dungeon { width: w, height: h, tiles, rooms: Vec::new(), blocked: Default::default(), secrets: Vec::new(), brambles: Vec::new() };
        g.entities.retain(|e| e.controller == EntityController::Player);
        g.chests.clear();
        g.consumables.clear();
        g.features.clear();
        g.stairs_position = None;
        for &(id, x, y) in spots {
            let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
            p.x = x;
            p.y = y;
        }
    }

    /// A monster at (x, y) that never acts. Any dwarf within AGGRO_RANGE of it is in a fight.
    fn lurker(g: &mut GameState, x: usize, y: usize) {
        let mut m = Entity::new(format!("lurker_{x}_{y}"), x, y, "orc".into(), 1000, EntityController::AI);
        m.attack = 1;
        m.speed = 0;
        g.entities.push(m);
    }

    fn pos(g: &GameState, id: &str) -> (usize, usize) {
        let p = g.entities.iter().find(|e| e.id == id).unwrap();
        (p.x, p.y)
    }

    #[test]
    fn dwarves_out_of_a_fight_walk_without_waiting_for_each_other() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 20, 2)]);
        let turn = g.current_turn;
        for _ in 0..4 {
            g.handle_command(&cmd("move_right"), "a");
        }
        assert_eq!(pos(&g, "a"), (9, 2), "every step went through, with b standing still");
        assert!(!g.in_fight("a") && !g.in_fight("b"));
        assert_eq!(g.current_turn, turn + 2, "the monsters get a round per two free steps, one per dwarf");
    }

    #[test]
    fn solo_out_of_a_fight_every_step_is_a_round() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_right"), "a");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(g.current_turn, turn + 2);
    }

    #[test]
    fn dwarves_in_a_fight_take_turns() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 1)]);
        lurker(&mut g, 10, 2);
        assert!(g.in_fight("a") && g.in_fight("b"));
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (5, 3));
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(pos(&g, "a"), (5, 3), "one action per round in a fight");
        assert_eq!(g.current_turn, turn, "waiting on b");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1, "both acted: the monsters' turn, then a new round");
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(pos(&g, "a"), (5, 2));
    }

    #[test]
    fn waiting_in_a_fight_is_your_move_for_the_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 1)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("wait"), "a");
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "a"), (5, 2), "waiting doesn't move you");
        assert_eq!(g.current_turn, turn, "one wait a round, and b still to act");
        g.handle_command(&cmd("wait"), "b");
        assert_eq!(g.current_turn, turn + 1, "both waited: the monsters act");
    }

    #[test]
    fn waiting_alone_out_of_a_fight_lets_the_monsters_wander() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 30, 2)]);
        let turn = g.current_turn;
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "a"), (30, 2));
        assert_eq!(g.current_turn, turn + 1);
    }

    /// A giant rat asleep at (x, y), quick enough for two actions a round, with a bite that
    /// would show if it got to use one
    fn spotted(messages: &[GameMessage]) -> Vec<&str> {
        messages.iter()
            .filter(|m| m.effect.as_deref() == Some("aggro"))
            .map(|m| m.target_id.as_deref().unwrap())
            .collect()
    }

    #[test]
    fn a_monster_that_pulls_a_dwarf_into_a_fight_gets_a_mark_over_it() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        lurker(&mut g, 16, 2);
        assert!(!g.in_fight("a"), "six squares off");
        let messages = g.handle_command(&cmd("move_right"), "a");
        assert!(g.in_fight("a"));
        assert_eq!(spotted(&messages), ["lurker_16_2"]);
        let mark = messages.iter().find(|m| m.effect.as_deref() == Some("aggro")).unwrap();
        assert_eq!(mark.float_text.as_deref(), Some("!"));
        assert_eq!(mark.target_pos, Some([16, 2]), "over the monster, not the dwarf");
    }

    #[test]
    fn the_mark_shows_when_the_fight_starts_not_every_round() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        lurker(&mut g, 16, 2);
        g.handle_command(&cmd("move_right"), "a");
        lurker(&mut g, 7, 2);
        let messages = g.handle_command(&cmd("wait"), "a");
        assert!(spotted(&messages).is_empty(), "already fighting, so a newcomer doesn't get one either");
    }

    #[test]
    fn a_dwarf_walking_up_to_a_teammates_fight_sees_the_monster_spot_them() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 12, 2), ("b", 5, 2)]);
        lurker(&mut g, 16, 2);
        assert!(g.in_fight("a") && !g.in_fight("b"));
        let messages = g.handle_command(&cmd("move_right"), "b");
        assert!(spotted(&messages).is_empty(), "b is still too far off");
        for _ in 0..4 {
            g.handle_command(&cmd("move_right"), "b");
        }
        let messages = g.handle_command(&cmd("move_right"), "b");
        assert!(g.in_fight("b"));
        assert_eq!(spotted(&messages), ["lurker_16_2"]);
    }

    #[test]
    fn a_waking_monster_gets_one_mark_not_two() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 12, 2);
        let messages = g.handle_command(&cmd("move_right"), "a");
        assert!(messages.iter().any(|m| m.effect.as_deref() == Some("wake")), "waking has its own \"!\"");
        assert!(spotted(&messages).is_empty());
    }

    fn sleeping_rat(g: &mut GameState, x: usize, y: usize) {
        let mut rat = Entity::new("rat".into(), x, y, "giant_rat".into(), 10, EntityController::AI);
        rat.attack = 5;
        rat.speed = crate::entity::MAX_SPEED;
        rat.asleep = true;
        g.entities.push(rat);
    }

    fn rat(g: &GameState) -> &Entity {
        g.entities.iter().find(|e| e.id == "rat").unwrap()
    }

    #[test]
    fn walking_past_a_sleeping_monster_is_not_a_fight() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 13, 2);
        assert!(!g.in_fight("a"));
        for _ in 0..5 {
            g.handle_command(&cmd("wait"), "a");
        }
        assert!(rat(&g).asleep, "three squares off, it sleeps on");
        assert_eq!((rat(&g).x, rat(&g).y), (13, 2), "and doesn't wander");
    }

    #[test]
    fn a_sleeping_monster_wakes_when_a_dwarf_steps_next_to_it_and_the_dwarf_strikes_first() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 12, 2);
        let health = g.entities.iter().find(|e| e.id == "a").unwrap().current_health;
        let messages = g.handle_command(&cmd("move_right"), "a");
        assert!(!rat(&g).asleep);
        assert!(messages.iter().any(|m| m.text.contains("wakes up")), "the log says so");
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().current_health, health, "waking took its whole round");
        assert!(g.in_fight("a"));
        g.handle_command(&cmd("move_right"), "a");
        assert!(rat(&g).current_health < 10, "the dwarf's blow lands first");
    }

    fn walking_step(direction: &str) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"move_{}","exploring":true}}"#, direction)).unwrap()
    }

    #[test]
    fn a_held_key_walks_the_dwarf_while_exploring() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        g.handle_command(&walking_step("right"), "a");
        g.handle_command(&walking_step("right"), "a");
        let a = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!((a.x, a.y), (12, 2));
    }

    #[test]
    fn a_held_key_step_that_arrives_after_walking_into_a_fight_does_not_become_the_fight_move() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 12, 2);
        g.handle_command(&walking_step("right"), "a");
        assert!(g.in_fight("a"), "the first step walks in and wakes it");
        assert!(g.handle_command(&walking_step("right"), "a").is_empty(), "the next one was sent before we knew");
        assert_eq!(rat(&g).current_health, 10, "so it doesn't swing at the rat");
        g.handle_command(&cmd("move_right"), "a");
        assert!(rat(&g).current_health < 10, "a key pressed in the fight still does");
    }

    #[test]
    fn a_held_wait_that_arrives_after_a_fight_began_does_not_become_the_fight_move() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 1)]);
        lurker(&mut g, 10, 2);
        let held_wait: PlayerCommand = serde_json::from_str(r#"{"action":"wait","exploring":true}"#).unwrap();
        g.handle_command(&held_wait, "a");
        assert!(!g.players_acted_this_turn.contains("a"), "sent before we knew of the fight");
        g.handle_command(&cmd("wait"), "a");
        assert!(g.players_acted_this_turn.contains("a"), "Space pressed in the fight still waits");
    }

    #[test]
    fn a_sleeping_monster_hurt_from_afar_wakes_up() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 14, 2);
        g.entities.iter_mut().find(|e| e.id == "rat").unwrap().current_health = 7;
        g.handle_command(&cmd("wait"), "a");
        assert!(!rat(&g).asleep);
    }

    #[test]
    fn a_dwarf_beside_a_sleeper_gets_no_free_blows_while_a_fight_elsewhere_holds_up_the_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 10, 2), ("b", 30, 2)]);
        sleeping_rat(&mut g, 12, 2);
        g.entities.push(Entity::new("orc".into(), 33, 2, "orc".into(), 10, EntityController::AI));
        assert!(g.in_fight("b"));
        g.handle_command(&cmd("move_right"), "a");
        assert!(g.in_fight("a"), "next to it, a sleeper is a fight");
        for _ in 0..3 {
            g.handle_command(&cmd("move_right"), "a");
        }
        assert_eq!(rat(&g).current_health, 10, "a waits for b like in any fight");
        g.handle_command(&cmd("wait"), "b");
        assert!(!rat(&g).asleep, "the round goes on and the rat wakes");
    }

    #[test]
    fn a_sleeping_monster_too_slow_to_act_still_wakes_when_a_dwarf_steps_next_to_it() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 10, 2)]);
        sleeping_rat(&mut g, 12, 2);
        g.entities.iter_mut().find(|e| e.id == "rat").unwrap().speed = 0;
        g.handle_command(&cmd("move_right"), "a");
        assert!(!rat(&g).asleep);
    }

    /// A game on the real depths of game_config.toml, alcoves and all
    fn game_on_depths() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
            config.levels,
            config.locations.clone(),
        )
    }

    /// Where a dwarf stands to punch the cracked wall of sealed alcove `i`, and the move that
    /// punches it
    fn before_cracked_wall(g: &GameState, i: usize) -> ((usize, usize), &'static str) {
        let (x, y) = g.dungeon.secrets[i].wall;
        [((x, y + 1), "move_up"), ((x, y - 1), "move_down"), ((x + 1, y), "move_left"), ((x - 1, y), "move_right")]
            .into_iter()
            .find(|&((cx, cy), _)| g.dungeon.tiles[cy][cx].walkable)
            .expect("a cracked wall is right beside its corridor")
    }

    /// Our only dwarf, "a", alone on (x, y)
    fn stand_alone(g: &mut GameState, (x, y): (usize, usize)) {
        g.entities.retain(|e| e.controller == EntityController::Player);
        let a = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
        (a.x, a.y) = (x, y);
    }

    #[test]
    fn alcoves_are_sealed_behind_cracked_walls_off_the_corridors_and_hide_what_is_in_them() {
        let mut g = game_on_depths();
        let mut sealed = 0;
        for _ in 0..20 {
            g.new_run();
            let d = &g.dungeon;
            assert!(d.secrets.len() <= 3, "depth 1 asks for 3");
            for room in &d.secrets {
                sealed += 1;
                let (x, y) = room.wall;
                assert!(!d.rooms.iter().any(|r| r.contains(x, y)), "({x}, {y}) is beside a corridor, not a room");
                assert!(room.squares.iter().chain([&room.wall]).all(|&(x, y)| !d.tiles[y][x].walkable), "solid rock until it opens");
                assert!(room.contents.is_some());
            }
            assert!(!g.entities.iter().any(|e| e.asleep), "nobody waits in the open");
            assert!(g.consumables.is_empty(), "nothing lies about in the open");
            let update = crate::api::game_state_to_update(&g, false);
            assert_eq!(update.cracked_walls.len(), g.dungeon.secrets.len(), "every client sees the cracks");
            let (sx, sy) = d.start();
            assert!(d.rooms.iter().any(|r| r.contains(sx, sy)), "players still start in a room");
        }
        assert!(sealed > 20, "alcoves get sealed: {sealed} in 20 dungeons");
    }

    #[test]
    fn punching_a_cracked_wall_opens_the_alcove_behind_it_from_whichever_side() {
        let mut g = game_on_depths();
        g.add_player("a".into());
        let mut punched_with = HashSet::new();
        for _ in 0..100 {
            g.new_run();
            if g.dungeon.secrets.is_empty() {
                continue;
            }
            let room = g.dungeon.secrets[0].clone();
            let (from, punch) = before_cracked_wall(&g, 0);
            stand_alone(&mut g, from);
            let (map, edits) = (g.map_version, g.map_edits);
            g.handle_command(&cmd(punch), "a");

            assert_eq!(pos(&g, "a"), from, "the punch is the move: the dwarf stays put");
            assert!(g.dungeon.secret_at(room.wall.0, room.wall.1).is_none());
            assert!(room.squares.iter().chain([&room.wall]).all(|&(x, y)| g.dungeon.tiles[y][x].walkable), "the alcove is open");
            assert!(g.map_edits > edits, "everyone gets the new map");
            assert_eq!(g.map_version, map, "it's still the same depth");
            punched_with.insert(punch);
        }
        assert_eq!(punched_with.len(), 4, "walls punched from every side: {punched_with:?}");
    }

    #[test]
    fn a_dwarf_punching_a_cracked_wall_swings_at_the_wall_and_nobody_flinches() {
        let mut g = game_on_depths();
        g.add_player("a".into());
        while g.dungeon.secrets.is_empty() {
            g.new_run();
        }
        let wall = g.dungeon.secrets[0].wall;
        let (from, punch) = before_cracked_wall(&g, 0);
        stand_alone(&mut g, from);
        let messages = g.handle_command(&cmd(punch), "a");
        let crunch = messages.iter().find(|m| m.effect.as_deref() == Some("crumble")).expect("the wall crumbles");
        assert_eq!(crunch.attacker_id.as_deref(), Some("a"), "the dwarf throws the punch");
        assert_eq!(crunch.target_pos, Some([wall.0, wall.1]), "it lands on the wall");
        assert_eq!(crunch.target_id, None, "a wall has nobody to flinch");
        assert_eq!(crunch.float_text.as_deref(), Some("CRUNCH"));
    }

    #[test]
    fn a_dwarf_in_the_garden_cuts_through_a_hollow_bush_into_the_room_behind_it() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        let mut g = GameState::sandbox(&config, "garden");
        assert_eq!(g.location().id, "garden");
        g.add_player("a".into());
        let room = g.dungeon.secrets[0].clone();
        assert_eq!(g.dungeon.tiles[room.wall.1][room.wall.0].tile_id, "hedge", "until then it's hedge like the rest");
        let (from, cut) = before_cracked_wall(&g, 0);
        stand_alone(&mut g, from);
        let messages = g.handle_command(&cmd(cut), "a");
        let snip = messages.iter().find(|m| m.effect.as_deref() == Some("snip")).expect("the bush is cut");
        assert_eq!(snip.float_text.as_deref(), Some("SNIP"));
        assert!(!messages.iter().any(|m| m.effect.as_deref() == Some("crumble")), "a bush has no stone in it");
        assert!(room.squares.iter().chain([&room.wall]).all(|&(x, y)| g.dungeon.tiles[y][x].walkable), "the room behind is open");
    }

    #[test]
    fn behind_a_cracked_wall_waits_a_sleeping_monster_a_chest_gold_or_a_potion() {
        let mut g = game_on_depths();
        g.add_player("a".into());
        let mut found = HashSet::new();
        for _ in 0..200 {
            g.new_run();
            let Some(room) = g.dungeon.secrets.first().cloned() else { continue };
            let (from, punch) = before_cracked_wall(&g, 0);
            stand_alone(&mut g, from);
            g.handle_command(&cmd(punch), "a");

            let (x, y) = room.middle;
            if g.entities.iter().any(|e| (e.x, e.y) == (x, y) && e.asleep) {
                found.insert("monster");
            } else if let Some(chest) = g.chests.iter().find(|c| (c.x, c.y) == (x, y)) {
                assert!(!chest.is_open && !chest.mimic, "a closed chest, and a real one");
                assert!(g.dungeon.blocked.contains(&(x, y)), "solid until it's opened");
                found.insert("chest");
            } else if g.consumables.iter().any(|c| (c.x, c.y) == (x, y) && c.amount > 0) {
                found.insert("gold");
            } else if g.consumables.iter().any(|c| (c.x, c.y) == (x, y)) {
                found.insert("potion");
            }
        }
        assert_eq!(found.len(), 4, "every kind turns up: {found:?}");
    }

    #[test]
    fn a_dwarf_punching_a_cracked_wall_in_a_fight_uses_their_action() {
        let mut g = game_on_depths();
        g.add_player("a".into());
        while g.dungeon.secrets.is_empty() {
            g.new_run();
        }
        let wall = g.dungeon.secrets[0].wall;
        let (from, punch) = before_cracked_wall(&g, 0);
        stand_alone(&mut g, from);
        lurker(&mut g, from.0 + 2, from.1 + 2);
        assert!(g.in_fight("a"));
        let turn = g.current_turn;
        g.handle_command(&cmd(punch), "a");
        assert!(g.dungeon.secret_at(wall.0, wall.1).is_none(), "the wall breaks");
        assert_eq!(g.current_turn, turn + 1, "the punch was the dwarf's action for the round, and the monsters went");
    }

    #[test]
    fn a_dwarf_out_of_the_fight_does_not_hold_it_up_and_walks_meanwhile() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 30, 2), ("b", 3, 2)]);
        lurker(&mut g, 34, 2);
        let turn = g.current_turn;
        for _ in 0..3 {
            g.handle_command(&cmd("move_right"), "b");
        }
        assert_eq!(pos(&g, "b"), (6, 2), "b walks freely while a fights");
        assert_eq!(g.current_turn, turn, "a's fight drives the rounds, not b's walking");
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.current_turn, turn + 1, "a doesn't wait for b");
    }

    #[test]
    fn walking_into_range_is_your_first_fight_move() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 3, 2), ("b", 12, 2)]);
        lurker(&mut g, 9, 2);  // 6 from a, just out of range; b is already fighting it
        assert!(!g.in_fight("a") && g.in_fight("b"));
        let turn = g.current_turn;
        g.handle_command(&cmd("move_right"), "a");
        assert!(g.in_fight("a"));
        assert!(g.players_acted_this_turn.contains("a"), "the step counts as a's action this round");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (4, 2), "now a waits like everyone in the fight");
        g.handle_command(&cmd("move_left"), "b");
        assert_eq!(g.current_turn, turn + 1);
    }

    #[test]
    fn stepping_out_of_a_fight_frees_you_while_the_others_finish_the_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 9, 1)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_left"), "a");  // 6 away now: out of the fight
        assert!(!g.in_fight("a"));
        assert_eq!(g.current_turn, turn, "b still has to act");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!(pos(&g, "a"), (3, 2), "a walks on without waiting");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1);
    }

    #[test]
    fn a_dwarf_who_stepped_out_of_the_fight_cannot_step_back_in_that_round() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 9, 1)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_left"), "a");  // 6 away: out of the fight, a's move for the round
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (4, 2), "back into range would be a second fight move");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!(pos(&g, "a"), (3, 2), "walking on away from it is fine");
        g.handle_command(&cmd("move_down"), "b");
        assert_eq!(g.current_turn, turn + 1);
        g.handle_command(&cmd("move_right"), "a");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (5, 2), "a new round: a may walk back in");
    }

    #[test]
    fn leaving_player_does_not_strand_the_others() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 2)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (5, 3));
        assert_eq!(g.current_turn, turn, "still waiting on b");
        let b_name = g.entities.iter().find(|e| e.id == "b").unwrap().name.clone().unwrap();
        let (name, _) = g.remove_player("b").expect("b was in the game");
        assert_eq!(name, b_name);
        assert_eq!(g.current_turn, turn + 1, "b leaving should end the turn");
        assert!(g.players_acted_this_turn.is_empty(), "a can move again");
        assert!(g.remove_player("b").is_none(), "second removal is a no-op");
    }

    #[test]
    fn token_rejoins_the_same_character() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch } = g.join("token-aaaaaaaaaaaaaaaa").unwrap() else { panic!() };
        let name = g.entities.iter().find(|e| e.id == player_id).unwrap().name.clone();
        g.connection_lost(&player_id, epoch).expect("was connected");
        assert!(g.away.contains_key(&player_id));
        let again = g.join("token-aaaaaaaaaaaaaaaa").unwrap();
        assert_eq!(again, JoinOutcome::Rejoined { player_id: player_id.clone(), epoch: 2 });
        assert!(!g.away.contains_key(&player_id));
        assert_eq!(g.player_count(), 1);
        assert_eq!(g.entities.iter().find(|e| e.id == player_id).unwrap().name, name, "same dwarf after rejoining");
    }

    #[test]
    fn full_game_turns_new_players_away_but_not_returning_ones() {
        let mut g = game();
        g.capacity = 1;
        let JoinOutcome::New { player_id, epoch } = g.join("solo-token-aaaaaaaaaa").unwrap() else { panic!() };
        assert_eq!(g.join("someone-else-aaaaaaaa"), Err(JoinError::Full));
        g.connection_lost(&player_id, epoch);
        assert_eq!(g.join("someone-else-aaaaaaaa"), Err(JoinError::Full), "an away player keeps their slot");
        assert!(matches!(g.join("solo-token-aaaaaaaaaa"), Ok(JoinOutcome::Rejoined { .. })));
    }

    #[test]
    fn away_player_does_not_hold_up_the_turn_and_expires() {
        let mut g = game();
        let JoinOutcome::New { player_id: a, .. } = g.join("aaaaaaaaaaaaaaaaaaaa").unwrap() else { panic!() };
        let JoinOutcome::New { player_id: b, epoch: eb } = g.join("bbbbbbbbbbbbbbbbbbbb").unwrap() else { panic!() };
        hall(&mut g, &[(a.as_str(), 5, 2), (b.as_str(), 6, 2)]);
        lurker(&mut g, 10, 2);
        let turn = g.current_turn;
        g.handle_command(&cmd("move_down"), &a);
        assert_eq!(g.current_turn, turn, "waiting on b");
        g.connection_lost(&b, eb);
        assert_eq!(g.current_turn, turn + 1, "b dropping out ends the turn");
        // While b is away, a's moves alone end each turn
        g.handle_command(&cmd("move_up"), &a);
        assert_eq!(g.current_turn, turn + 2);
        // b's slot and character are kept until the wait for them is over
        assert_eq!(g.player_count(), 2);
        let b_name = g.entities.iter().find(|e| e.id == b).unwrap().name.clone().unwrap();
        assert!(g.give_up_on_away().is_empty(), "b only just left");
        gone_for(&mut g, &b, 10);
        let gone = g.give_up_on_away();
        assert_eq!(gone.len(), 1);
        assert_eq!(gone[0].name, b_name);
        assert_eq!(g.player_count(), 1);
        assert!(g.sessions.values().all(|pid| pid != &b));
    }

    /// `player_id`'s connection dropped this many minutes ago
    fn gone_for(g: &mut GameState, player_id: &str, minutes: u64) {
        let since = std::time::Instant::now() - std::time::Duration::from_secs(minutes * 60);
        g.away.insert(player_id.to_string(), since);
    }

    /// Two dwarves, both connected: their IDs and connections
    fn two_friends(g: &mut GameState) -> [(String, u64); 2] {
        ["friend-token-aaaaaaaa", "friend-token-bbbbbbbb"].map(|token| {
            let JoinOutcome::New { player_id, epoch } = g.join(token).unwrap() else { panic!() };
            (player_id, epoch)
        })
    }

    #[test]
    fn a_solo_run_waits_an_hour_for_you() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch } = g.join("solo-token-aaaaaaaaaa").unwrap() else { panic!() };
        g.connection_lost(&player_id, epoch);
        gone_for(&mut g, &player_id, 59);
        assert!(g.give_up_on_away().is_empty(), "a lesson later the dwarf is still there");
        gone_for(&mut g, &player_id, 60);
        assert_eq!(g.give_up_on_away().len(), 1);
        assert_eq!(g.player_count(), 0);
    }

    #[test]
    fn a_friend_who_plays_on_waits_ten_minutes_for_you() {
        let mut g = game();
        let [_, (b, eb)] = two_friends(&mut g);
        g.connection_lost(&b, eb);
        gone_for(&mut g, &b, 9);
        assert!(g.give_up_on_away().is_empty());
        gone_for(&mut g, &b, 10);
        assert_eq!(g.give_up_on_away().len(), 1);
        assert_eq!(g.player_count(), 1, "the friend plays on, with a seat free");
    }

    #[test]
    fn the_start_screen_offers_the_run_you_left() {
        let mut g = game();
        let [(a, ea), (b, _)] = two_friends(&mut g);
        g.connection_lost(&a, ea);
        g.level = 2;
        let name = g.entities.iter().find(|e| e.id == a).unwrap().name.clone().unwrap();
        let run = |fallen| Some(WaitingRun { name: name.clone(), depth: 2, fallen });
        assert_eq!(g.waiting_run("friend-token-aaaaaaaa"), run(false));
        assert_eq!(g.waiting_run("someone-else-aaaaaaaa"), None, "nobody else hears about it");

        g.entities.iter_mut().find(|e| e.id == a).unwrap().current_health = 0;
        assert_eq!(g.waiting_run("friend-token-aaaaaaaa"), run(true), "the friend fights on");
        g.entities.iter_mut().find(|e| e.id == b).unwrap().current_health = 0;
        assert_eq!(g.waiting_run("friend-token-aaaaaaaa"), None, "nothing to go back to");
    }

    #[test]
    fn dying_while_your_friend_is_away_does_not_strand_you() {
        let mut g = game();
        let [(a, _), (b, eb)] = two_friends(&mut g);
        g.connection_lost(&b, eb);
        gone_for(&mut g, &b, 1);
        g.entities.iter_mut().find(|e| e.id == a).unwrap().current_health = 0;
        assert!(g.give_up_on_away().is_empty(), "b may still come back and fight on");
        assert!(g.time_left_for_away().unwrap().as_secs() <= 60);
        gone_for(&mut g, &b, 2);
        assert_eq!(g.give_up_on_away().len(), 1);
        assert!(g.are_all_players_dead(), "a can play again");
    }

    #[test]
    fn when_your_friend_drops_out_too_the_run_waits_an_hour_for_both() {
        let mut g = game();
        let [(a, ea), (b, eb)] = two_friends(&mut g);
        g.connection_lost(&b, eb);
        gone_for(&mut g, &b, 9);
        g.connection_lost(&a, ea);
        assert!(g.away[&b].elapsed().as_secs() < 60, "the hour starts when the last one goes");
        gone_for(&mut g, &a, 59);
        gone_for(&mut g, &b, 59);
        assert!(g.give_up_on_away().is_empty());
    }

    #[test]
    fn the_first_one_back_does_not_cost_their_friend_a_dwarf() {
        let mut g = game();
        let [(a, ea), (b, eb)] = two_friends(&mut g);
        g.connection_lost(&a, ea);
        g.connection_lost(&b, eb);
        gone_for(&mut g, &a, 45);
        gone_for(&mut g, &b, 45);
        g.join("friend-token-aaaaaaaa").unwrap();
        assert!(g.give_up_on_away().is_empty(), "b gets ten minutes from now");
        gone_for(&mut g, &b, 10);
        assert_eq!(g.give_up_on_away().len(), 1);
    }

    #[test]
    fn a_friend_who_leaves_on_purpose_leaves_you_the_full_hour() {
        let mut g = game();
        let [(a, _), (b, eb)] = two_friends(&mut g);
        g.connection_lost(&b, eb);
        gone_for(&mut g, &b, 9);
        g.handle_command(&cmd("leave"), &a);
        assert!(g.away[&b].elapsed().as_secs() < 60);
        gone_for(&mut g, &b, 59);
        assert!(g.give_up_on_away().is_empty());
    }

    /// Two dwarves in a fight, "a" having moved and "b" having held up the round for `secs`
    fn b_holds_up_the_fight(secs: u64) -> GameState {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 6, 2)]);
        lurker(&mut g, 10, 2);
        g.handle_command(&cmd("move_down"), "a");
        assert!(g.time_waits(), "the clock starts once a has moved");
        g.held_up_since.insert("b".into(), std::time::Instant::now() - std::time::Duration::from_secs(secs));
        g
    }

    #[test]
    fn a_dwarf_who_goes_quiet_in_a_fight_can_be_skipped_and_the_fight_goes_on() {
        let mut g = b_holds_up_the_fight(20);
        let turn = g.current_turn;
        assert!(g.is_idle("b") && !g.is_idle("a"));
        g.handle_command(&cmd("skip_idle"), "a");
        assert_eq!(g.current_turn, turn + 1, "the round a was stuck in ends");
        g.handle_command(&cmd("move_up"), "a");
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.current_turn, turn + 3, "and the next ones don't wait for b either");
    }

    #[test]
    fn a_dwarf_who_is_only_thinking_cannot_be_skipped() {
        let mut g = b_holds_up_the_fight(10);
        let turn = g.current_turn;
        assert!(g.handle_command(&cmd("skip_idle"), "a").is_empty());
        assert_eq!(g.current_turn, turn, "still waiting on b");
        assert!(!g.skipped.contains("b"));
    }

    #[test]
    fn only_a_dwarf_who_has_moved_and_is_waiting_can_skip_someone() {
        let mut g = b_holds_up_the_fight(20);
        assert!(g.handle_command(&cmd("skip_idle"), "b").is_empty(), "b can't skip themself");
        assert!(!g.is_idle("b"), "asking showed b is there after all");
        assert!(g.skipped.is_empty());
    }

    #[test]
    fn a_skipped_dwarf_who_moves_again_is_back_in_the_fight() {
        let mut g = b_holds_up_the_fight(20);
        g.handle_command(&cmd("skip_idle"), "a");
        let turn = g.current_turn;
        let messages = g.handle_command(&cmd("move_down"), "b");
        assert!(messages.iter().any(|m| m.text.ends_with("is back.")));
        assert_eq!(pos(&g, "b"), (6, 3), "the key that brought b back also moves them");
        assert_eq!(g.current_turn, turn, "and b is counted again, so the round waits for a");
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(g.current_turn, turn + 1);
    }

    #[test]
    fn a_dwarf_who_stepped_out_of_the_fight_can_skip_an_idle_one_and_walk_back_in() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 9, 1)]);
        lurker(&mut g, 10, 2);
        g.handle_command(&cmd("move_left"), "a");
        assert!(!g.in_fight("a"));
        g.time_waits();
        g.held_up_since.insert("b".into(), std::time::Instant::now() - std::time::Duration::from_secs(20));
        g.handle_command(&cmd("skip_idle"), "a");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (5, 2), "the round b was holding up is over");
    }

    #[test]
    fn opening_the_game_in_another_tab_starts_the_idle_clock_over() {
        let mut g = game();
        let JoinOutcome::New { player_id: a, .. } = g.join("aaaaaaaaaaaaaaaaaaaa").unwrap() else { panic!() };
        let JoinOutcome::New { player_id: b, .. } = g.join("bbbbbbbbbbbbbbbbbbbb").unwrap() else { panic!() };
        hall(&mut g, &[(a.as_str(), 5, 2), (b.as_str(), 6, 2)]);
        lurker(&mut g, 10, 2);
        g.handle_command(&cmd("move_down"), &a);
        g.held_up_since.insert(b.clone(), std::time::Instant::now() - std::time::Duration::from_secs(20));
        assert!(g.is_idle(&b));
        g.join("bbbbbbbbbbbbbbbbbbbb").unwrap();
        assert!(!g.is_idle(&b));
    }

    #[test]
    fn a_dwarf_gets_the_full_time_to_think_every_round() {
        let mut g = b_holds_up_the_fight(20);
        g.handle_command(&cmd("wait"), "b");
        g.handle_command(&cmd("wait"), "a");
        assert!(g.time_waits(), "a new round, a new clock");
        assert!(!g.is_idle("b"));
    }

    #[test]
    fn leaving_frees_your_seat_for_someone_else_at_once() {
        let mut g = game();
        g.capacity = 1;
        let JoinOutcome::New { player_id, .. } = g.join("leaver-token-aaaaaaaa").unwrap() else { panic!() };
        let messages = g.handle_command(&cmd("leave"), &player_id);
        assert!(messages.iter().any(|m| m.text.ends_with("left the game.")));
        assert_eq!(g.player_count(), 0);
        assert!(matches!(g.join("someone-else-aaaaaaaa"), Ok(JoinOutcome::New { .. })), "no wait holds the seat");
    }

    #[test]
    fn coming_back_after_leaving_brings_a_new_dwarf() {
        let mut g = game();
        let JoinOutcome::New { player_id, .. } = g.join("leaver-token-aaaaaaaa").unwrap() else { panic!() };
        g.handle_command(&cmd("leave"), &player_id);
        assert!(matches!(g.join("leaver-token-aaaaaaaa"), Ok(JoinOutcome::New { .. })));
    }

    #[test]
    fn you_can_leave_after_the_party_has_won() {
        let mut g = game();
        let JoinOutcome::New { player_id, .. } = g.join("winner-token-aaaaaaaa").unwrap() else { panic!() };
        g.victory = true;
        g.handle_command(&cmd("leave"), &player_id);
        assert_eq!(g.player_count(), 0);
    }

    #[test]
    fn inviting_a_friend_opens_a_second_seat_in_a_solo_game() {
        let mut g = game();
        g.capacity = 1;
        let JoinOutcome::New { player_id, .. } = g.join("solo-token-aaaaaaaaaa").unwrap() else { panic!() };
        assert_eq!(g.join("friend-token-aaaaaaaa"), Err(JoinError::Full));
        let messages = g.handle_command(&cmd("invite_friend"), &player_id);
        assert_eq!(messages.len(), 1, "the log says a friend can join");
        assert!(matches!(g.join("friend-token-aaaaaaaa"), Ok(JoinOutcome::New { .. })), "the friend joins the same run");
        assert_eq!(g.player_count(), 2);
    }

    #[test]
    fn inviting_in_a_game_for_two_changes_nothing() {
        let mut g = game();
        g.capacity = 2;
        let JoinOutcome::New { player_id, .. } = g.join("pair-token-aaaaaaaaaa").unwrap() else { panic!() };
        assert!(g.handle_command(&cmd("invite_friend"), &player_id).is_empty());
        assert_eq!(g.capacity, 2);
    }

    #[test]
    fn leaving_from_a_tab_that_was_taken_over_keeps_the_dwarf() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch: old } = g.join("dddddddddddddddddddd").unwrap() else { panic!() };
        let JoinOutcome::Rejoined { epoch: new, .. } = g.join("dddddddddddddddddddd").unwrap() else { panic!() };
        assert!(!g.is_current_connection(&player_id, old), "the old tab's Leave is ignored");
        assert!(g.is_current_connection(&player_id, new));
        assert_eq!(g.player_count(), 1);
    }

    #[test]
    fn a_newer_connection_wins() {
        let mut g = game();
        let JoinOutcome::New { player_id, epoch: old } = g.join("cccccccccccccccccccc").unwrap() else { panic!() };
        // Same token connects again (e.g. after a laptop wakes, before the old socket is noticed)
        let JoinOutcome::Rejoined { epoch: new, .. } = g.join("cccccccccccccccccccc").unwrap() else { panic!() };
        assert!(g.connection_lost(&player_id, old).is_none(), "the old connection closing changes nothing");
        assert!(!g.away.contains_key(&player_id));
        assert!(g.connection_lost(&player_id, new).is_some());
    }

    #[test]
    fn restart_keeps_names_and_keeps_monsters_off_the_spawn() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        let names: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.name.clone().unwrap()).collect();
        let variants: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player)
            .map(|e| e.variant).collect();
        for e in g.entities.iter_mut().filter(|e| e.controller == EntityController::Player) {
            e.current_health = 0;
        }
        assert!(g.are_all_players_dead());
        for _ in 0..20 {
            g.new_run();
            assert!(!g.are_all_players_dead());
            let players: Vec<_> = g.entities.iter().filter(|e| e.controller == EntityController::Player).collect();
            assert_eq!(players.iter().map(|p| p.name.clone().unwrap()).collect::<Vec<_>>(), names);
            assert_eq!(players.iter().map(|p| p.variant).collect::<Vec<_>>(), variants, "same dwarves after a restart");
            for m in g.entities.iter().filter(|e| e.controller == EntityController::AI) {
                for p in &players {
                    assert!(p.x.abs_diff(m.x) > 1 || p.y.abs_diff(m.y) > 1, "monster at ({},{}) next to spawn ({},{})", m.x, m.y, p.x, p.y);
                }
            }
        }
    }

    #[test]
    fn monsters_drop_gold_within_their_range() {
        let g = game();
        for _ in 0..200 {
            let orc = crate::combat::drop_gold(&g.object_registry, "orc", 0, 0, 100).expect("orcs always drop gold");
            assert!((2..=5).contains(&orc.amount), "orc dropped {}", orc.amount);
            assert_eq!(orc.object_id, "gold");
            let goblin = crate::combat::drop_gold(&g.object_registry, "goblin_slinger", 0, 0, 100).expect("slingers always drop gold");
            assert!((1..=3).contains(&goblin.amount), "slinger dropped {}", goblin.amount);
        }
        // Anything without a gold range drops nothing
        assert!(crate::combat::drop_gold(&g.object_registry, "player", 0, 0, 100).is_none());
    }

    #[test]
    fn on_a_depth_at_half_gold_monsters_drop_half_as_much_on_average() {
        let g = game();
        let drops: Vec<u32> = (0..4000)
            .filter_map(|_| crate::combat::drop_gold(&g.object_registry, "orc", 0, 0, 50))
            .map(|pile| pile.amount)
            .collect();
        let average = drops.iter().sum::<u32>() as f64 / 4000.0;
        assert!((1.65..1.85).contains(&average), "an orc drops 3.5 on average, half is 1.75, got {average}");
    }

    #[test]
    fn a_monster_on_a_depth_without_gold_drops_none() {
        let mut g = game();
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut depth = config.levels[0].clone();
        (depth.level_number, depth.gold_percent) = (g.level, 0);
        g.levels.push(depth);
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1, EntityController::AI);
        orc.attack = 1;
        g.entities.push(orc);
        g.consumables.clear();
        g.handle_command(&cmd("move_down"), "a");
        assert!(g.entities.iter().all(|e| e.id != "orc_1" || !e.is_alive()), "the orc died");
        assert!(g.consumables.iter().all(|c| c.amount == 0), "no gold: {:?}", g.consumables);
    }

    #[test]
    fn stepping_on_gold_picks_up_every_pile_there() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.consumables.push(Consumable::gold(x, y + 1, "gold".into(), 3));
        g.consumables.push(Consumable::gold(x, y + 1, "gold".into(), 2));
        g.consumables.push(Consumable::new(x, y + 1, "lesser_potion".into()));
        let messages = g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!(player.gold, 5);
        assert!(g.consumables.iter().all(|c| (c.x, c.y) != (x, y + 1)), "everything on the tile was taken");
        let loot: Vec<_> = messages.iter().filter(|m| m.message_type == crate::message::MessageType::Loot).collect();
        assert_eq!(loot.len(), 2);
        assert!(loot.iter().all(|m| m.target_id.as_deref() == Some("a") && m.target_pos == Some([x, y + 1])));
    }

    #[test]
    fn a_monsters_gold_and_potion_land_on_different_tiles() {
        // The potion is a 25% chance, so kill orcs until one leaves both
        for _ in 0..400 {
            let mut g = game();
            g.add_player("a".into());
            let (x, y) = park_below_wall(&mut g, "a");
            let mut orc = Entity::new("orc_1".into(), x, y + 1, "orc".into(), 1000, EntityController::AI);
            orc.attack = 1;
            orc.current_health = 1;
            g.entities.push(orc);
            g.handle_command(&cmd("move_down"), "a");
            if g.consumables.len() < 2 {
                continue;
            }
            let tiles: std::collections::HashSet<_> = g.consumables.iter().map(|c| (c.x, c.y)).collect();
            assert_eq!(tiles.len(), g.consumables.len(), "drops share a tile: {:?}", g.consumables);
            assert!(tiles.contains(&(x, y + 1)), "one drop stays where the orc fell");
            assert!(tiles.iter().all(|&(tx, ty)| g.dungeon.is_walkable(tx, ty) && (tx, ty) != (x, y)),
                "drops lie on free floor, not under the player: {:?}", tiles);
            return;
        }
        panic!("no orc dropped a potion in 400 kills");
    }

    #[test]
    fn a_drop_spills_onto_the_nearest_free_floor() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let below = (x, y + 1);
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 3));
        g.consumables.push(Consumable::new(below.0, below.1, "lesser_potion".into()));
        g.spread_drops(1);
        assert_eq!((g.consumables[0].x, g.consumables[0].y), below, "what was there first stays");
        let spot = (g.consumables[1].x, g.consumables[1].y);
        assert_ne!(spot, below);
        assert_ne!(spot, (x, y), "not under the player");
        assert!(g.dungeon.is_walkable(spot.0, spot.1));
        assert_eq!(spot.0.abs_diff(below.0) + spot.1.abs_diff(below.1), 1, "right next to it: {:?}", spot);
    }

    #[test]
    fn a_drop_with_nowhere_to_go_stays_put() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let below = (x, y + 1);
        // Wall in every tile around except the player's own
        for ty in below.1.saturating_sub(4)..=below.1 + 4 {
            for tx in below.0.saturating_sub(4)..=below.0 + 4 {
                if (tx, ty) != below && (tx, ty) != (x, y) {
                    g.dungeon.blocked.insert((tx, ty));
                }
            }
        }
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 3));
        g.consumables.push(Consumable::gold(below.0, below.1, "gold".into(), 2));
        g.spread_drops(1);
        assert!(g.consumables.iter().all(|c| (c.x, c.y) == below));
    }

    #[test]
    fn a_new_dungeon_starts_with_no_gold() {
        let mut g = game();
        g.add_player("a".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 10;
        g.new_run();
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 0);
    }

    #[test]
    fn bigger_piles_show_more_coins() {
        assert_eq!(Consumable::gold_sprite(1, 3), 0);
        assert_eq!(Consumable::gold_sprite(2, 3), 1);
        assert_eq!(Consumable::gold_sprite(3, 3), 1);
        assert_eq!(Consumable::gold_sprite(5, 3), 2);
        assert_eq!(Consumable::gold_sprite(5, 1), 0, "never past the sprites the object has");
    }

    fn use_feature(feature: usize, slot: usize) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"use_feature","feature":{},"slot":{}}}"#, feature, slot)).unwrap()
    }

    /// A player standing right above a fresh feature of `kind` (feature 0), carrying `gold`.
    fn at_a(kind: FeatureKind, gold: u32) -> (GameState, (usize, usize)) {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = gold;
        g.add_feature(kind, x, y + 1).expect("the config has one and something to offer");
        (g, (x, y + 1))
    }

    fn at_a_shop(gold: u32) -> (GameState, (usize, usize)) {
        at_a(FeatureKind::Shop, gold)
    }

    #[test]
    fn a_shop_sells_three_items_that_have_a_price() {
        let (g, _) = at_a_shop(0);
        let items = &g.features[0].items;
        assert_eq!(items.len(), 3);
        for item in items {
            let object = g.object_registry.get_object(&item.object_id).unwrap();
            assert_eq!(Some(item.price), object.price, "{:?}", item);
        }
        let mut ids: Vec<&str> = items.iter().map(|i| i.object_id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), items.len(), "three different things: {:?}", items);
    }

    #[test]
    fn bumping_a_feature_neither_moves_you_nor_uses_your_turn() {
        for kind in FeatureKind::ALL {
            let (mut g, spot) = at_a(kind, 0);
            let before = g.entities.iter().find(|e| e.id == "a").map(|e| (e.x, e.y)).unwrap();
            g.handle_command(&cmd("move_down"), "a");
            let player = g.entities.iter().find(|e| e.id == "a").unwrap();
            assert_eq!((player.x, player.y), before, "{kind:?}");
            assert!(!g.players_acted_this_turn.contains("a"));
            assert!(!g.dungeon.is_walkable(spot.0, spot.1), "monsters can't walk through a {kind:?} either");
        }
    }

    #[test]
    fn you_cant_buy_what_you_cant_afford() {
        let (mut g, shop) = at_a_shop(4);
        g.features[0].items[0].price = 5;
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages.is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 4);
        assert!(!g.features[0].spent);
        assert!(!g.dungeon.is_walkable(shop.0, shop.1));
    }

    #[test]
    fn buying_pays_spends_the_shop_and_drops_the_item_on_it() {
        let (mut g, shop) = at_a_shop(7);
        g.features[0].items[1] = OfferItem { object_id: "lesser_potion".into(), price: 5 };
        let messages = g.handle_command(&use_feature(0, 1), "a");
        assert_eq!(messages.len(), 1);
        assert!(messages[0].text.contains("bought a Lesser Potion for 5 gold"), "{}", messages[0].text);
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 2);
        assert!(g.features[0].spent);
        assert!(g.consumables.iter().any(|c| (c.x, c.y) == shop && c.object_id == "lesser_potion"));
        assert!(!g.players_acted_this_turn.contains("a"), "buying doesn't use up the turn");

        // One purchase per shop
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 50;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty());
        assert_eq!(g.entities.iter().find(|e| e.id == "a").unwrap().gold, 50);

        // And the spent shop's square can be walked onto, to pick the item up
        g.handle_command(&cmd("move_down"), "a");
        let player = g.entities.iter().find(|e| e.id == "a").unwrap();
        assert_eq!((player.x, player.y), shop);
        assert!(!g.consumables.iter().any(|c| (c.x, c.y) == shop));
    }

    #[test]
    fn you_have_to_stand_next_to_a_feature_to_use_it() {
        for kind in FeatureKind::ALL {
            let (mut g, spot) = at_a(kind, 1000);
            items::give(player_mut(&mut g, "a"), "match_box", 2);
            let far = (0..g.dungeon.height)
                .flat_map(|y| (0..g.dungeon.width).map(move |x| (x, y)))
                .find(|&(x, y)| g.dungeon.is_walkable(x, y) && x.abs_diff(spot.0) + y.abs_diff(spot.1) > 3)
                .unwrap();
            let p = player_mut(&mut g, "a");
            (p.x, p.y) = far;
            assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "{kind:?} used from afar");
        }
    }

    #[test]
    fn features_stand_in_open_floor_away_from_the_start() {
        for _ in 0..30 {
            let g = game();
            for f in &g.features {
                let (x, y) = (f.x, f.y);
                for ny in y - 1..=y + 1 {
                    for nx in x - 1..=x + 1 {
                        assert!(g.dungeon.tiles[ny][nx].walkable, "({}, {}) next to the {:?} is a wall", nx, ny, f.kind);
                        assert!((nx, ny) == (x, y) || !g.dungeon.blocked.contains(&(nx, ny)), "something solid next to the {:?}", f.kind);
                    }
                }
                assert!(g.dungeon.blocked.contains(&(x, y)));
                assert!(!g.entities.iter().any(|e| (e.x, e.y) == (x, y)));
                assert_ne!(Some((x, y)), g.stairs_position);
            }
        }
    }

    #[test]
    fn most_rooms_have_a_feature_and_every_kind_turns_up() {
        let mut g = game();
        g.add_player("a".into());
        let (mut rooms, mut features) = (0, 0);
        let mut kinds = HashSet::new();
        for _ in 0..40 {
            g.new_run();
            rooms += g.dungeon.rooms.len();
            features += g.features.len();
            kinds.extend(g.features.iter().map(|f| format!("{:?}", f.kind)));
            assert!(g.dungeon.rooms.len() >= g.features.len(), "at most one a room");
            let closed_chests = g.chests.iter().filter(|c| !c.is_open).count();
            assert_eq!(g.dungeon.blocked.len(), g.features.len() + closed_chests);
        }
        let share = features as f32 / rooms as f32;
        assert!((0.6..=0.95).contains(&share), "{share} of rooms have a feature");
        assert_eq!(kinds.len(), FeatureKind::ALL.len(), "{kinds:?}");
    }

    /// Take every feature off the map and put new ones in the same rooms: far quicker than a
    /// new run when a test needs many rolls of the features
    fn refurnish(g: &mut GameState) {
        for f in std::mem::take(&mut g.features) {
            g.dungeon.blocked.remove(&(f.x, f.y));
        }
        g.furnish_rooms();
    }

    #[test]
    fn a_second_dwarf_brings_another_vending_machine_in_a_room_without_a_feature() {
        let mut g = game();
        g.party_scaling.extra_shops_percent = 100;
        g.room_features.percent = 0;
        refurnish(&mut g);
        g.add_player("a".into());
        let room = (0..g.dungeon.rooms.len()).find(|&r| g.feature_spot(r).is_some()).expect("a room with space");
        let (x, y) = g.feature_spot(room).unwrap();
        g.add_feature(FeatureKind::Shop, x, y);
        g.solo_shops = 1;
        g.add_player("b".into());
        let shops: Vec<_> = g.features.iter().filter(|f| f.kind == FeatureKind::Shop).collect();
        assert_eq!(shops.len(), 2);
        assert!(!g.dungeon.rooms[room].contains(shops[1].x, shops[1].y), "not in the room that had one");
    }

    #[test]
    fn shrines_turn_up_half_as_often_as_the_other_features() {
        let mut g = game();
        g.add_player("a".into());
        let (mut shrines, mut shops) = (0, 0);
        for _ in 0..200 {
            refurnish(&mut g);
            shrines += g.features.iter().filter(|f| f.kind == FeatureKind::Shrine).count();
            shops += g.features.iter().filter(|f| f.kind == FeatureKind::Shop).count();
        }
        let ratio = shrines as f32 / shops as f32;
        assert!((0.35..=0.7).contains(&ratio), "{shrines} shrines to {shops} vending machines");
    }

    #[test]
    fn a_feature_kind_with_weight_zero_never_turns_up() {
        let mut g = game();
        g.room_features.shrine_weight = 0;
        g.add_player("a".into());
        for _ in 0..20 {
            refurnish(&mut g);
            assert!(g.features.iter().all(|f| f.kind != FeatureKind::Shrine));
        }
    }

    #[test]
    fn a_gambling_machine_doubles_its_price_with_every_pull() {
        let (mut g, _) = at_a(FeatureKind::Gamble, 100);
        g.room_features.gamble_win_percent = 0;
        assert_eq!(g.features[0].price, g.room_features.gamble_first_price);
        g.features[0].price = 5;
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.contains("put 5 gold in the gambling machine. Nothing."), "{}", messages[0].text);
        g.handle_command(&use_feature(0, 0), "a");
        g.handle_command(&use_feature(0, 0), "a");
        assert_eq!(player(&g, "a").gold, 100 - 5 - 10 - 20);
        assert_eq!(g.features[0].price, 40, "the next pull costs 40, whoever pulls");
        assert!(!g.features[0].spent, "losing pulls don't use it up");
        assert!(!g.players_acted_this_turn.contains("a"), "pulling doesn't use up the turn");

        // Not enough gold: nothing happens
        player_mut(&mut g, "a").gold = 39;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty());
        assert_eq!(player(&g, "a").gold, 39);
    }

    #[test]
    fn a_gambling_machine_is_used_up_after_paying_out_two_items() {
        let (mut g, machine) = at_a(FeatureKind::Gamble, 1000);
        g.room_features.gamble_win_percent = 100;
        assert_eq!(g.features[0].prizes_left, 2);
        g.handle_command(&use_feature(0, 0), "a");
        assert!(!g.features[0].spent, "one prize left");
        g.handle_command(&use_feature(0, 0), "a");
        assert!(g.features[0].spent);
        let gold = player(&g, "a").gold;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "it takes no more gold");
        assert_eq!(player(&g, "a").gold, gold);
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!((player(&g, "a").x, player(&g, "a").y), machine, "and it can be walked over");
    }

    #[test]
    fn a_winning_pull_puts_an_item_in_your_pack() {
        let (mut g, _) = at_a(FeatureKind::Gamble, 5);
        g.room_features.gamble_win_percent = 100;
        g.features[0].price = 5;
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.contains("and won"), "{}", messages[0].text);
        assert_eq!(player(&g, "a").items.values().sum::<u32>(), 1);
        assert_eq!(player(&g, "a").gold, 0);
    }

    #[test]
    fn a_shrine_takes_health_and_gives_one_blessing_once() {
        let (mut g, _) = at_a(FeatureKind::Shrine, 0);
        let before = player(&g, "a").clone();
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.contains("gave the shrine 40 health and was blessed"), "{}", messages[0].text);
        let after = player(&g, "a");
        let blessings = [
            after.defense == before.defense + 2,
            after.max_health == before.max_health + 15,
            after.speed == before.speed + 10,
        ];
        assert_eq!(blessings.iter().filter(|b| **b).count(), 1, "exactly one blessing: {blessings:?}");
        let healed = if blessings[1] { 15 } else { 0 };
        assert_eq!(after.current_health, before.current_health - 40 + healed, "40% of 100 health");
        assert!(g.features[0].spent);
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "one blessing per shrine");
    }

    #[test]
    fn a_shrine_takes_a_share_of_max_health_out_of_current_health() {
        let (mut g, _) = at_a(FeatureKind::Shrine, 0);
        player_mut(&mut g, "a").current_health = 60;
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.contains("gave the shrine 40 health"), "40% of 100 max health: {}", messages[0].text);
        let after = player(&g, "a");
        let healed = if after.max_health > 100 { 15 } else { 0 };
        assert_eq!(after.current_health, 20 + healed);
        assert_eq!(after.max_health, 100 + healed, "max health only goes up, with the max health blessing");
    }

    #[test]
    fn a_used_shrine_can_be_walked_over_like_an_opened_chest() {
        let (mut g, shrine) = at_a(FeatureKind::Shrine, 0);
        assert!(!g.dungeon.is_walkable(shrine.0, shrine.1), "solid until someone prays");
        g.handle_command(&use_feature(0, 0), "a");
        assert!(g.features[0].spent);
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!((player(&g, "a").x, player(&g, "a").y), shrine);
    }

    #[test]
    fn a_shrine_never_takes_your_last_point_of_health() {
        let (mut g, _) = at_a(FeatureKind::Shrine, 0);
        player_mut(&mut g, "a").current_health = 2;
        g.handle_command(&use_feature(0, 0), "a");
        assert!(player(&g, "a").current_health >= 1);
        let (mut g, _) = at_a(FeatureKind::Shrine, 0);
        player_mut(&mut g, "a").current_health = 1;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "nothing left to give");
        assert!(!g.features[0].spent);
    }

    /// A hall with "a" at (10, 2) next to a wardrum (feature 0), on depth `depth` of the real game
    fn at_a_wardrum(depth: u32) -> GameState {
        let mut g = game_on_depths();
        g.add_player("a".into());
        while g.level < depth {
            g.descend(None);
        }
        hall(&mut g, &[("a", 10, 2)]);
        g.add_feature(FeatureKind::Wardrum, 11, 2).expect("the config has a wardrum");
        g
    }

    #[test]
    fn beating_a_wardrum_starts_a_fight_with_a_group_of_the_depths_own_monsters() {
        for depth in 1..=3 {
            let mut g = at_a_wardrum(depth);
            let allowed = g.level_config(depth).unwrap().allowed_monsters.clone();
            assert!(!g.in_fight("a"));
            let messages = g.handle_command(&use_feature(0, 0), "a");
            let came = monsters(&g);
            assert_eq!(came.len(), g.room_features.wardrum_monsters);
            assert!(came.iter().all(|m| allowed.contains(&m.object_id) && !m.asleep), "{came:?}");
            assert!(came.iter().all(|m| m.x.abs_diff(10).max(m.y.abs_diff(2)) >= 3), "nobody lands on top of the dwarf");
            assert!(g.in_fight("a"), "the fight is on at once");
            assert!(!g.players_acted_this_turn.contains("a"), "and the first move is the dwarf's");
            assert_eq!(messages[0].effect.as_deref(), Some("drum"));
            assert_eq!(spotted(&messages).len(), came.len(), "a ! over each of them");
        }
    }

    #[test]
    fn a_wardrum_pays_nothing_itself_and_its_monsters_carry_what_they_always_do() {
        let mut g = at_a_wardrum(1);
        g.levels[0].allowed_monsters = vec!["orc".into()];  // a rat's pockets can be empty
        g.handle_command(&use_feature(0, 0), "a");
        assert!(g.consumables.is_empty(), "no loot appears with the monsters");
        assert_eq!(player(&g, "a").gold, 0);
        assert!(monsters(&g).iter().all(|m| m.max_health == own_health(&g, m)), "the same ones a dwarf meets anywhere");

        // One at a time onto the beaten drum's square, for a blow that kills
        let ids: Vec<String> = monsters(&g).iter().map(|m| m.id.clone()).collect();
        for m in g.entities.iter_mut().filter(|e| e.controller == EntityController::AI) {
            m.speed = 0;
        }
        for (killed, id) in ids.iter().enumerate() {
            let m = g.entities.iter_mut().find(|e| e.id == *id).unwrap();
            (m.x, m.y, m.current_health) = (11, 2, 1);
            g.handle_command(&cmd("move_right"), "a");
            assert_eq!(g.run.kills as usize, killed + 1);
            let piles = g.consumables.iter().filter(|c| c.object_id == "gold").count();
            assert_eq!(piles, killed + 1, "it leaves its gold to pick up");
        }
    }

    #[test]
    fn a_wardrum_can_be_beaten_once_and_walked_over_after() {
        let mut g = at_a_wardrum(1);
        g.handle_command(&use_feature(0, 0), "a");
        let came = monsters(&g).len();
        assert!(g.features[0].spent);
        assert!(g.dungeon.is_walkable(11, 2));
        g.handle_command(&use_feature(0, 0), "a");
        assert_eq!(monsters(&g).len(), came, "nobody comes a second time");
    }

    #[test]
    fn a_bigger_party_beating_a_wardrum_gets_a_bigger_tougher_group() {
        let mut g = at_a_wardrum(1);
        g.add_player("b".into());
        hall(&mut g, &[("a", 10, 2), ("b", 9, 2)]);
        g.add_feature(FeatureKind::Wardrum, 11, 2);
        g.handle_command(&use_feature(0, 0), "a");
        let came = monsters(&g);
        assert_eq!(came.len(), g.party_scaling.monsters(g.room_features.wardrum_monsters, 2));
        assert!(came.len() > g.room_features.wardrum_monsters);
        assert!(came.iter().all(|m| m.max_health == scale(own_health(&g, m), g.party_scaling.health_percent(2), 100)));
    }

    #[test]
    fn a_wardrum_with_no_room_for_anyone_to_come_stays_unbeaten() {
        let mut g = at_a_wardrum(1);
        for y in 1..=3 {
            g.dungeon.tiles[y][8].walkable = false;
            g.dungeon.tiles[y][12].walkable = false;
        }
        g.dungeon.tiles[1][11].walkable = false;
        g.dungeon.tiles[3][11].walkable = false;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty());
        assert!(!g.features[0].spent && monsters(&g).is_empty(), "nothing appears behind the walls either");
    }

    #[test]
    fn the_anvil_trades_a_random_item_of_yours_for_the_one_you_pick() {
        let (mut g, _) = at_a(FeatureKind::Anvil, 0);
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "you need an item to give");
        let want = g.features[0].items[0].object_id.clone();
        assert_eq!(g.features[0].items.len(), 1, "the anvil offers one item");
        let other = ["match_box", "loaded_die"].into_iter().find(|id| *id != want).unwrap();
        items::give(player_mut(&mut g, "a"), other, 2);

        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.starts_with("The anvil took"), "{}", messages[0].text);
        assert_eq!(player(&g, "a").items.get(other), Some(&1), "one copy taken");
        assert_eq!(player(&g, "a").items.get(&want), Some(&1));

        // It never runs out, but it never takes the item you're asking for
        g.handle_command(&use_feature(0, 0), "a");
        assert_eq!(player(&g, "a").items.get(other), None);
        assert_eq!(player(&g, "a").items.get(&want), Some(&2));
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "only copies of the one you want left");
        assert!(!g.features[0].spent);
    }

    /// `a` stands at a training dummy that teaches `skill`, with `gold` to spend
    fn at_a_dummy(skill: Skill, gold: u32) -> GameState {
        let (mut g, _) = at_a(FeatureKind::Dummy, gold);
        g.features[0].items[0].object_id = skill.id().to_string();
        g
    }

    #[test]
    fn a_dwarf_starts_with_no_skill_and_the_skill_keys_do_nothing() {
        let mut g = two_dwarves();
        foe(&mut g, "top", "orc", 9, 1, 0);
        foe(&mut g, "bottom", "orc", 9, 3, 0);
        assert_eq!(player(&g, "a").skill, None);
        g.handle_command(&cmd("toss"), "a");
        g.handle_command(&slam("right"), "a");
        assert_eq!((pos(&g, "a"), pos(&g, "b")), ((5, 2), (4, 2)));
        assert!(g.players_acted_this_turn.is_empty());
    }

    #[test]
    fn a_training_dummy_teaches_its_skill_for_gold() {
        let price = game().room_features.dummy_price;
        let mut g = at_a_dummy(Skill::Slam, price + 5);
        let messages = g.handle_command(&use_feature(0, 0), "a");
        assert!(messages[0].text.contains("learned Shoulder slam"), "{}", messages[0].text);
        assert_eq!(player(&g, "a").skill, Some(Skill::Slam));
        assert_eq!(player(&g, "a").gold, 5);
    }

    #[test]
    fn a_training_dummy_teaches_once_and_is_then_used_up_like_a_chest() {
        let price = game().room_features.dummy_price;
        let (mut g, dummy) = at_a(FeatureKind::Dummy, price);
        g.features[0].items[0].object_id = Skill::Slam.id().to_string();
        g.add_player("b".into());
        player_mut(&mut g, "b").gold = price;
        g.handle_command(&use_feature(0, 0), "a");
        assert!(g.features[0].spent);
        assert!(g.dungeon.is_walkable(dummy.0, dummy.1), "it can be walked over now");

        // Your friend, next to it too, finds nothing left to learn
        let (b_x, b_y) = (dummy.0 + 1, dummy.1);
        player_mut(&mut g, "b").x = b_x;
        player_mut(&mut g, "b").y = b_y;
        assert!(g.handle_command(&use_feature(0, 0), "b").is_empty());
        assert_eq!(player(&g, "b").skill, None);
        assert_eq!(player(&g, "b").gold, price);
    }

    #[test]
    fn a_dwarf_short_of_gold_or_who_knows_the_skill_already_learns_nothing() {
        let price = game().room_features.dummy_price;
        let mut g = at_a_dummy(Skill::Toss, price - 1);
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty());
        assert_eq!(player(&g, "a").skill, None);
        teach(&mut g, "a", Skill::Toss);
        player_mut(&mut g, "a").gold = price;
        assert!(g.handle_command(&use_feature(0, 0), "a").is_empty(), "no paying for what you know");
        assert_eq!(player(&g, "a").gold, price);
        assert!(!g.features[0].spent, "still there for someone who needs it");
    }

    #[test]
    fn learning_a_skill_replaces_the_one_you_had() {
        let mut g = at_a_dummy(Skill::Toss, 100);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&use_feature(0, 0), "a");
        assert_eq!(player(&g, "a").skill, Some(Skill::Toss));
    }

    #[test]
    fn a_skill_goes_down_the_stairs_and_is_forgotten_when_the_run_starts_over() {
        let mut g = game();
        g.add_player("a".into());
        teach(&mut g, "a", Skill::Slam);
        g.descend(None);
        assert_eq!(player(&g, "a").skill, Some(Skill::Slam));
        g.new_run();
        assert_eq!(player(&g, "a").skill, None);
    }

    #[test]
    fn opening_a_mimic_wakes_it_and_it_bites() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.chests.push(Chest { id: "chest_t".into(), x, y: y + 1, object_id: "chest_wood".into(), is_open: false, mimic: true });
        g.dungeon.blocked.insert((x, y + 1));

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(messages.iter().any(|m| m.text == "The chest was a mimic!"), "{:?}", messages.iter().map(|m| &m.text).collect::<Vec<_>>());
        assert!(g.chests.is_empty(), "it's not a chest any more");
        let mimic = g.entities.iter().find(|e| e.object_id == "mimic").expect("a mimic stands there");
        assert_eq!((mimic.x, mimic.y), (x, y + 1));
        assert!(g.in_fight("a"));
        assert!(messages.iter().any(|m| m.attacker_id.as_deref() == Some(mimic.id.as_str())), "it bites at once");
    }

    #[test]
    fn a_mimic_drops_an_item_half_the_time() {
        let mimic = game().object_registry.get_object("mimic").cloned().expect("a mimic in the config");
        assert_eq!(mimic.item_drop_percent, Some(50));
    }

    #[test]
    fn about_one_chest_in_five_is_a_mimic_and_clients_cant_tell() {
        let mut g = game();
        let (mut chests, mut mimics) = (0, 0);
        for _ in 0..60 {
            g.new_run();
            chests += g.chests.len();
            mimics += g.chests.iter().filter(|c| c.mimic).count();
        }
        let share = mimics as f32 / chests as f32;
        assert!((0.1..=0.3).contains(&share), "{share} of chests are mimics");
        let sent = serde_json::to_string(&g.chests).unwrap();
        assert!(!sent.contains("mimic"), "{sent}");
    }

    #[test]
    fn no_chest_on_the_first_depth_is_a_mimic() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        for _ in 0..30 {
            let mut g = GameState::from_config(&config);
            g.add_player("a".into());
            assert!(g.chests.iter().all(|c| !c.mimic));
            for id in ["b", "c", "d"] {
                g.add_player(id.into());
            }
            assert!(g.chests.iter().all(|c| !c.mimic), "nor the chests a bigger party gets");
        }
    }

    #[test]
    fn the_test_rooms_show_every_feature_chest_monster_item_and_decor_in_the_config() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "1");
        g.add_player("a".into());
        g.add_player("b".into());
        for kind in FeatureKind::ALL {
            assert!(g.features.iter().any(|f| f.kind == kind), "no {kind:?}");
        }
        assert_eq!(g.chests.iter().filter(|c| c.mimic).count(), 1);
        assert_eq!(g.chests.iter().filter(|c| !c.mimic && !c.is_open).count(), 1);
        assert_eq!(g.chests.iter().filter(|c| c.is_open).count(), 1);
        let garden = GameState::sandbox(&config, "garden");
        let lies_in = |g: &GameState, id: &str| g.dungeon.tiles.iter().flatten().any(|t| t.tile_id == id);
        assert!(!lies_in(&g, "planet_tree") && !lies_in(&garden, "fungus"), "each location shows its own decor");
        for o in &config.game_objects {
            let shown = match o.object_type.as_str() {
                "character" if o.monster == Some(true) && o.id != "mimic" => g.entities.iter().any(|e| e.object_id == o.id),
                "consumable" | "item" | "gold" => g.consumables.iter().any(|c| c.object_id == o.id),
                "decor" if o.walkable || o.width.is_some() => lies_in(&g, &o.id) || lies_in(&garden, &o.id),
                _ => continue,
            };
            assert!(shown, "{} isn't on show", o.id);
        }
        let gold = g.consumables.iter().filter(|c| c.object_id == "gold").map(|c| c.amount).collect::<Vec<_>>();
        assert_eq!(gold, vec![1, 3, 5], "a coin, a small stack and a big stack");
        let start = g.dungeon.start();
        assert!(g.consumables.iter().all(|c| (c.x, c.y) != start), "nothing is picked up on arrival");
        assert!(player(&g, "b").gold >= 100 && player(&g, "b").items.len() >= 2, "each dwarf arrives equipped");
        assert!(g.stairs_position.is_some());
    }

    #[test]
    fn the_test_room_has_a_passage_with_a_cracked_wall_off_every_side_and_something_different_behind_each() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "1");
        g.add_player("a".into());
        assert_eq!(g.dungeon.secrets.len(), 4);
        let contents: HashSet<String> = g.dungeon.secrets.iter().filter_map(|s| s.contents.clone()).collect();
        assert_eq!(contents.len(), 4, "one of each: {contents:?}");
        let punches: HashSet<&str> = (0..4).map(|i| before_cracked_wall(&g, i).1).collect();
        assert_eq!(punches.len(), 4, "one off each side: {punches:?}");
    }

    #[test]
    fn monsters_in_the_test_room_stand_still_and_never_swing() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "1");
        g.add_player("a".into());
        let troll = g.entities.iter().position(|e| e.object_id == "troll").expect("a troll on show");
        let (tx, ty) = (g.entities[troll].x, g.entities[troll].y);
        let a = g.living_player("a").unwrap();
        (g.entities[a].x, g.entities[a].y) = (tx - 1, ty);
        for _ in 0..5 {
            g.handle_command(&cmd("wait"), "a");
        }
        assert_eq!((g.entities[troll].x, g.entities[troll].y), (tx, ty));
        assert_eq!(player(&g, "a").current_health, player(&g, "a").max_health, "nothing hit the dwarf");
    }

    #[test]
    fn a_monster_stunned_in_the_test_room_comes_round_after_a_round() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "1");
        g.add_player("a".into());
        let orc = g.entities.iter().position(|e| e.object_id == "orc").expect("an orc on show");
        let (ox, oy) = (g.entities[orc].x, g.entities[orc].y);
        let a = g.living_player("a").unwrap();
        (g.entities[a].x, g.entities[a].y) = (ox - 1, oy);
        g.entities[orc].statuses.stunned = true;
        g.handle_command(&cmd("wait"), "a");
        assert!(!g.entities[orc].statuses.stunned, "the stun lasted one round");
        assert!(g.monster_steps.iter().any(|s| s.kind == StepKind::Stunned && s.entity_id == g.entities[orc].id),
            "the turn it skipped is sent to be shown");
        assert_eq!((g.entities[orc].x, g.entities[orc].y), (ox, oy), "and the orc still stands still");
    }

    #[test]
    fn below_the_test_room_monsters_move_and_fight_again() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "1");
        g.add_player("a".into());
        g.descend(None);
        let monster = g.entities.iter().position(|e| e.controller == EntityController::AI && !e.asleep)
            .expect("an awake monster on depth 2");
        let (mx, my) = (g.entities[monster].x, g.entities[monster].y);
        let next_to = [(mx + 1, my), (mx - 1, my), (mx, my + 1), (mx, my - 1)].into_iter()
            .find(|&(x, y)| g.dungeon.is_walkable(x, y) && !g.entities.iter().any(|e| (e.x, e.y) == (x, y)))
            .expect("a free square beside it");
        let a = g.living_player("a").unwrap();
        (g.entities[a].x, g.entities[a].y) = next_to;
        g.entities[a].max_health = 10_000;
        g.entities[a].current_health = 10_000;
        for _ in 0..10 {
            g.handle_command(&cmd("wait"), "a");
        }
        assert!(player(&g, "a").current_health < 10_000, "the monster beside the dwarf swung");
    }

    #[test]
    fn a_fast_dwarf_sometimes_acts_twice_in_a_round() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 2, 2)]);
        lurker(&mut g, 7, 2);
        player_mut(&mut g, "a").speed = 150;
        let mut rounds_with_two = 0;
        for _ in 0..10 {
            let turn = g.current_turn;
            let mut actions = 0;
            while g.current_turn == turn {
                g.handle_command(&cmd("wait"), "a");
                actions += 1;
            }
            assert!((1..=2).contains(&actions));
            rounds_with_two += (actions == 2) as u32;
        }
        assert_eq!(rounds_with_two, 5, "speed 1.5: an extra action every other round");
    }

    /// A game with the levels from game_config.toml (1 to 3, with the boss on 3)
    fn levelled_game() -> GameState {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        GameState::new_with_levels(
            TileRegistry::load_from_config(&config),
            GameObjectRegistry::load_from_config(&config),
            config.levels.clone(),
            config.locations.clone(),
        )
    }

    fn confirm_stairs() -> PlayerCommand {
        serde_json::from_str(r#"{"action":"confirm_stairs"}"#).unwrap()
    }

    fn player<'a>(g: &'a GameState, id: &str) -> &'a Entity {
        g.entities.iter().find(|e| e.id == id).unwrap()
    }

    fn player_mut<'a>(g: &'a mut GameState, id: &str) -> &'a mut Entity {
        g.entities.iter_mut().find(|e| e.id == id).unwrap()
    }

    fn stand_on_stairs(g: &mut GameState, id: &str) {
        let (x, y) = g.stairs_position.expect("this level has stairs");
        let p = g.entities.iter_mut().find(|e| e.id == id).unwrap();
        p.x = x;
        p.y = y;
    }

    #[test]
    fn the_brass_gardener_first_shows_up_on_depth_5_and_the_pack_leader_on_depth_6() {
        let g = levelled_game();
        for (monster, first) in [("brass_gardener", 5), ("pack_leader", 6)] {
            let there = |depth: u32| g.level_config(depth).unwrap().allowed_monsters.iter().any(|m| m == monster);
            assert!((1..first).all(|depth| !there(depth)) && there(first), "{monster}");
        }
    }

    #[test]
    fn the_warchief_waits_on_depth_3_with_the_kings_garden_below_him() {
        let g = levelled_game();
        assert_eq!(g.level, 1);
        assert_eq!(g.final_level(), 6);
        assert_eq!(g.level_config(3).and_then(|l| l.boss.as_deref()), Some("orc_warchief"));
        for depth in [4, 5, 6] {
            assert_eq!(g.level_config(depth).map(|l| l.location.as_str()), Some("garden"));
        }
        assert!(g.level_name().is_some());
    }

    #[test]
    fn rats_come_from_the_first_depth_and_trolls_from_the_second_and_the_last_has_no_rats() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        let allows = |depth: u32, id: &str| {
            config.levels.iter().find(|l| l.level_number == depth).unwrap().allowed_monsters.iter().any(|m| m == id)
        };
        assert!(allows(1, "giant_rat") && !allows(1, "troll"));
        assert!(allows(2, "troll") && allows(3, "troll"));
        let rats_in_alcoves = |depth: u32| {
            config.levels.iter().find(|l| l.level_number == depth).unwrap().alcove_contents.iter().any(|c| c == "giant_rat")
        };
        assert!(!allows(3, "giant_rat") && !rats_in_alcoves(3), "the Warchief's Hall has no rats");
        for level in &config.levels {
            for id in &level.allowed_monsters {
                let monster = config.game_objects.iter().find(|o| &o.id == id);
                assert!(monster.is_some_and(|o| o.monster == Some(true)), "depth {} allows {id}, which is no monster", level.level_number);
            }
        }
    }

    #[test]
    fn a_monster_with_a_big_picture_still_takes_up_one_square() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let tree = g.object_registry.get_object("corrupt_tree").expect("the garden's tree").clone();
        assert!(tree.width > Some(1) && tree.height > Some(1), "its picture is bigger than its square");
        g.monsters_on_show = true;  // it stands still
        g.entities.push(Entity::from_object(&tree, "tree".into(), x, y + 2, EntityController::AI));
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (x, y + 1), "the square its picture rises over is free to stand on");
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(pos(&g, "a"), (x, y + 1), "the one it stands on isn't: that's a blow");
        assert!(g.entities.iter().any(|e| e.id == "tree" && e.current_health < e.max_health));
    }

    #[test]
    fn every_monsters_whole_picture_is_on_its_sheet() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        for o in config.game_objects.iter().filter(|o| o.monster == Some(true)) {
            let sheet = o.sprite_sheet.as_deref().unwrap_or("dungeon.png");
            let png = std::fs::read(format!("assets/{sheet}")).unwrap_or_else(|_| panic!("{} needs {sheet}", o.id));
            // A PNG says its size at the start: width, then height
            let squares = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) / 32;
            for s in o.get_sprites_vec() {
                assert!(s.x + o.width.unwrap_or(1) <= squares(16) && s.y + o.height.unwrap_or(1) <= squares(20), "{} runs off {sheet}", o.id);
            }
        }
    }

    #[test]
    fn one_dwarf_on_the_stairs_takes_the_whole_party_down() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 7;
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 33;
        g.run.kills = 4;
        let leader = player(&g, "a").name.clone();
        let version = g.map_version;
        stand_on_stairs(&mut g, "a");

        let messages = g.handle_command(&confirm_stairs(), "a");

        assert_eq!(g.level, 2);
        assert!(g.map_version > version, "a new map goes out");
        assert_eq!(g.descended_by, leader);
        assert!(messages[0].text.contains("depth 2"), "{}", messages[0].text);
        assert_eq!(player(&g, "a").gold, 7, "gold comes along");
        assert_eq!(player(&g, "b").current_health, 33, "health comes along");
        assert_eq!(g.run.kills, 4, "the run's totals carry on");
        let (a, b) = (player(&g, "a"), player(&g, "b"));
        assert!(a.x.abs_diff(b.x) + a.y.abs_diff(b.y) <= 2, "the party arrives together");
    }

    #[test]
    fn the_stairs_do_nothing_for_someone_not_on_them() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        stand_on_stairs(&mut g, "a");
        let messages = g.handle_command(&confirm_stairs(), "b");
        assert!(messages.is_empty());
        assert_eq!(g.level, 1);
    }

    #[test]
    fn a_fallen_dwarf_comes_back_on_the_next_level_with_half_health() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 0;
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        let b = player(&g, "b");
        assert_eq!(b.current_health, b.max_health / 2);
    }

    #[test]
    fn the_boss_has_no_stairs_on_his_depth_and_he_grows_with_the_party() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        for _ in 0..2 {
            stand_on_stairs(&mut g, "a");
            g.handle_command(&confirm_stairs(), "a");
        }
        assert_eq!(g.level, 3);
        assert_eq!(g.stairs_position, None);
        let boss = g.entities.iter().find(|e| e.id == BOSS_ID).expect("the boss is here");
        assert_eq!(boss.object_id, "orc_warchief");
        assert_eq!(boss.max_health, 80 * 2, "80 health per dwarf");
        assert_eq!(boss.current_health, boss.max_health);
    }

    fn monsters(g: &GameState) -> Vec<&Entity> {
        g.entities.iter().filter(|e| e.controller == EntityController::AI).collect()
    }

    /// The max health `m` has on its own, before any party scaling
    fn own_health(g: &GameState, m: &Entity) -> u32 {
        let object = g.object_registry.get_object(&m.object_id).unwrap();
        Entity::from_object(object, String::new(), 0, 0, EntityController::AI).max_health
    }

    #[test]
    fn a_second_dwarf_joining_brings_more_monsters_out_of_reach_tougher_ones_and_more_chests() {
        let mut g = levelled_game();
        g.add_player("a".into());
        let solo = monsters(&g).len();
        let solo_chests = g.chests.len();
        assert!(monsters(&g).iter().all(|m| m.max_health == own_health(&g, m)), "one dwarf meets them as they are");

        g.add_player("b".into());

        let party = g.party_scaling.clone();
        assert_eq!(monsters(&g).len(), party.monsters(solo, 2));
        assert_eq!(g.chests.len(), party.chests(solo_chests, 2));
        for chest in &g.chests {
            assert!(g.dungeon.blocked.contains(&(chest.x, chest.y)), "a closed chest is solid");
            assert!(!g.entities.iter().any(|e| (e.x, e.y) == (chest.x, chest.y)), "nobody stands in a chest");
        }
        assert!(monsters(&g).iter().all(|m| m.max_health == scale(own_health(&g, m), party.health_percent(2), 100)), "tougher");
        let dwarves = [player(&g, "a"), player(&g, "b")].map(|p| (p.x, p.y));
        for m in monsters(&g).iter().filter(|m| m.id.starts_with("party2_")) {
            assert!(dwarves.iter().all(|&(x, y)| m.x.abs_diff(x).max(m.y.abs_diff(y)) > AGGRO_RANGE), "{} spawned in reach", m.id);
        }
    }

    #[test]
    fn a_depth_can_say_how_many_monsters_a_second_dwarf_brings_there() {
        let mut g = levelled_game();
        g.levels[0].extra_monsters_percent = Some(0);
        g.levels[1].extra_monsters_percent = None;
        g.add_player("a".into());
        let (solo, solo_chests) = (monsters(&g).len(), g.chests.len());

        g.add_player("b".into());

        assert_eq!(monsters(&g).len(), solo, "nobody extra here");
        assert_eq!(g.chests.len(), g.party_scaling.chests(solo_chests, 2), "the rest still grows");
        assert!(monsters(&g).iter().all(|m| m.max_health == scale(own_health(&g, m), g.party_scaling.health_percent(2), 100)));

        g.descend(None);
        assert_eq!(monsters(&g).len(), g.party_scaling.monsters(g.solo_monsters, 2), "the next depth goes by the party's share");
    }

    #[test]
    fn nobody_arrives_on_any_depth_in_the_middle_of_a_fight() {
        for _ in 0..15 {
            let mut g = levelled_game();
            g.add_player("a".into());
            g.add_player("b".into());
            assert!(!g.in_fight("a") && !g.in_fight("b"), "depth 1");
            // Four land further from the start than two
            g.add_player("c".into());
            g.add_player("d".into());
            while g.level < g.final_level() {
                g.descend(None);
                assert!(["a", "b", "c", "d"].iter().all(|id| !g.in_fight(id)), "depth {}", g.level);
            }
        }
    }

    #[test]
    fn a_depth_can_say_how_much_tougher_its_monsters_get_for_a_second_dwarf() {
        let mut g = levelled_game();
        g.levels[0].extra_health_percent = Some(5);
        g.levels[1].extra_health_percent = None;
        g.add_player("a".into());
        g.add_player("b".into());
        assert!(monsters(&g).iter().all(|m| m.max_health == scale(own_health(&g, m), 105, 100)));

        g.descend(None);
        let party = g.party_scaling.health_percent(2);
        assert!(monsters(&g).iter().all(|m| m.max_health == scale(own_health(&g, m), party, 100)), "the next depth goes by the party's");
    }

    #[test]
    fn a_dwarf_leaving_and_another_joining_does_not_grow_the_depth_twice() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        let count = (monsters(&g).len(), g.chests.len());
        g.remove_player("b");
        assert_eq!((monsters(&g).len(), g.chests.len()), count, "leaving doesn't shrink it");
        g.add_player("c".into());
        assert_eq!((monsters(&g).len(), g.chests.len()), count);
    }

    #[test]
    fn a_new_depth_is_built_for_the_whole_party() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 2);
        assert_eq!(monsters(&g).len(), g.party_scaling.monsters(g.solo_monsters, 2));
        assert_eq!(g.chests.len(), g.party_scaling.chests(g.solo_chests, 2));
        assert!(monsters(&g).iter().all(|m| m.max_health == scale(own_health(&g, m), g.party_scaling.health_percent(2), 100)));
    }

    /// Two dwarves on depth 3 of a game that goes on below it, the boss nearly dead right below "a"
    fn boss_above_a_deeper_depth() -> GameState {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.descend(None);
        g.descend(None);
        let (x, y) = park_below_wall(&mut g, "a");
        g.entities.retain(|e| e.id != BOSS_ID);
        let boss = g.object_registry.get_object("orc_warchief").unwrap();
        let mut boss = Entity::from_object(boss, BOSS_ID.into(), x, y + 1, EntityController::AI);
        boss.current_health = 1;
        boss.defense = 0;
        g.entities.push(boss);
        g
    }

    #[test]
    fn a_boss_with_depths_below_him_opens_the_stairs_where_he_falls() {
        let mut g = boss_above_a_deeper_depth();
        assert_eq!(g.stairs_position, None, "no way past him");
        let (x, y) = (player(&g, "a").x, player(&g, "a").y);

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(messages.iter().any(|m| m.text.contains("fallen")));
        assert!(!g.victory, "there's more below");
        assert_eq!(g.stairs_position, Some((x, y + 1)));

        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 4);
    }

    #[test]
    fn the_warchief_leaves_three_items_beside_the_stairs() {
        for _ in 0..20 {
            let mut g = boss_above_a_deeper_depth();
            g.consumables.clear();
            g.handle_command(&cmd("move_down"), "a");

            let stairs = g.stairs_position.unwrap();
            let is_item = |c: &&Consumable| g.object_registry.get_object(&c.object_id).and_then(items::stats).is_some();
            assert_eq!(g.consumables.iter().filter(is_item).count(), 3);
            let spots: HashSet<(usize, usize)> = g.consumables.iter().map(|c| (c.x, c.y)).collect();
            assert_eq!(spots.len(), g.consumables.len(), "side by side");
            assert!(!spots.contains(&stairs), "the way down is in plain sight");
        }
    }

    #[test]
    fn everyone_starts_the_depth_below_a_boss_at_full_health() {
        let mut g = boss_above_a_deeper_depth();
        g.handle_command(&cmd("move_down"), "a");
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().current_health = 5;
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 0;

        g.descend(None);
        for id in ["a", "b"] {
            assert_eq!(player(&g, id).current_health, player(&g, id).max_health, "{id}");
        }
    }

    #[test]
    fn killing_a_boss_with_nothing_below_him_wins_and_the_game_waits_to_be_played_again() {
        let mut g = levelled_game();
        g.levels.retain(|l| l.level_number <= 3);
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        // Put the boss, nearly dead, right below the dwarf
        let (x, y) = park_below_wall(&mut g, "a");
        let boss = g.object_registry.get_object("orc_warchief").unwrap();
        let mut boss = Entity::from_object(boss, BOSS_ID.into(), x, y + 1, EntityController::AI);
        boss.current_health = 1;
        boss.defense = 0;
        g.entities.push(boss);

        let messages = g.handle_command(&cmd("move_down"), "a");
        assert!(g.victory);
        assert!(messages.iter().any(|m| m.text.contains("fallen")));
        assert!(g.run.kills >= 1);

        // Nothing moves while the victory screen is up...
        let before = (player(&g, "a").x, player(&g, "a").y);
        g.handle_command(&cmd("move_up"), "a");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!((player(&g, "a").x, player(&g, "a").y), before);

        // ...until someone plays again: level 1, full health, no gold, fresh totals
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().gold = 9;
        g.handle_command(&cmd("play_again"), "a");
        assert!(!g.victory);
        assert_eq!(g.level, 1);
        assert_eq!(g.run, RunStats::default());
        let a = player(&g, "a");
        assert_eq!((a.gold, a.current_health), (0, a.max_health));
    }

    #[test]
    fn play_again_does_nothing_mid_run() {
        let mut g = levelled_game();
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        g.handle_command(&cmd("play_again"), "a");
        assert_eq!(g.level, 2);
    }

    /// A lone dwarf, "a", who fell on depth 2 with 12 gold
    fn fallen_on_depth_2() -> GameState {
        let mut g = levelled_game();
        g.add_player("a".into());
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        player_mut(&mut g, "a").gold = 12;
        player_mut(&mut g, "a").current_health = 0;
        g
    }

    #[test]
    fn after_everyone_falls_the_game_waits_until_someone_plays_again() {
        let mut g = fallen_on_depth_2();
        for other in ["move_up", "wait", "confirm_stairs"] {
            assert!(g.handle_command(&cmd(other), "a").is_empty());
        }
        assert_eq!(g.level, 2, "the death screen stays until its button is pressed");

        let messages = g.handle_command(&cmd("play_again"), "a");
        assert!(messages.iter().any(|m| m.text.starts_with("Everyone fell")));
        assert_eq!(g.level, 1);
        assert_eq!(g.run, RunStats::default());
        assert_eq!(g.descended_by, None);
        let a = player(&g, "a");
        assert_eq!((a.gold, a.current_health), (0, a.max_health));
        assert!(g.stairs_position.is_some());
    }

    #[test]
    fn a_fallen_dwarf_cannot_start_over_while_a_friend_still_fights() {
        let mut g = fallen_on_depth_2();
        player_mut(&mut g, "a").current_health = 1;
        g.add_player("b".into());
        player_mut(&mut g, "a").current_health = 0;
        g.handle_command(&cmd("play_again"), "a");
        assert_eq!(g.level, 2);
        assert_eq!(g.beyond(), None, "the party may still get there");
    }

    #[test]
    fn a_party_that_falls_with_the_boss_has_won() {
        let mut g = fallen_on_depth_2();
        g.victory = true;
        assert_eq!(g.beyond(), None, "nothing was left to see");
        let messages = g.handle_command(&cmd("play_again"), "a");
        assert_eq!(messages[0].text, "A new journey into the dark begins.");
    }

    #[test]
    fn a_friend_who_joins_a_fallen_party_starts_a_new_run_with_them() {
        let mut g = fallen_on_depth_2();
        let index = g.add_player("b".into()).unwrap();
        assert_eq!(g.entities[index].id, "b");
        assert_eq!(g.level, 1);
        assert!(player(&g, "a").is_alive() && player(&g, "b").is_alive());
    }

    #[test]
    fn falling_on_the_same_depth_again_says_something_else_you_missed() {
        let mut g = levelled_game();
        g.add_player("a".into());
        for depth in 1..=g.final_level() {
            let mut said = Vec::new();
            for _run in 0..2 {
                while g.level < depth {
                    g.descend(None);
                }
                assert_eq!(g.beyond(), None, "nothing is given away while the dwarf stands");
                player_mut(&mut g, "a").current_health = 0;
                said.push(g.beyond().expect("a line for this depth"));
                g.handle_command(&cmd("play_again"), "a");
            }
            assert_ne!(said[0], said[1], "depth {depth}");
        }
    }

    #[test]
    fn a_monster_phase_counts_the_round_and_any_dwarf_who_falls() {
        let mut g = levelled_game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let orc = g.object_registry.get_object("orc").unwrap();
        let mut orc = Entity::from_object(orc, "orc_1".into(), x + 1, y + 1, EntityController::AI);  // next to where the dwarf steps
        orc.attack = 1000;
        orc.speed = 100;
        orc.energy = 0;
        g.entities.push(orc);
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().current_health = 1;
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.run.turns, 1);
        assert_eq!(g.run.falls, 1);
    }

    // ---- Dwarf levels ----

    fn kill_next_to(g: &mut GameState, killer: &str, monster: &str) -> Vec<GameMessage> {
        let (x, y) = park_below_wall(g, killer);
        let mut m = Entity::new("m_1".into(), x, y + 1, monster.into(), 1, EntityController::AI);
        m.speed = 0;  // it never gets to hit back
        g.entities.push(m);
        let messages = g.handle_command(&cmd("move_down"), killer);
        assert!(!g.entities.iter().find(|e| e.id == "m_1").unwrap().is_alive(), "the monster should die");
        messages
    }

    #[test]
    fn the_config_sets_monster_xp_and_the_level_curve() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        let xp = |id: &str| config.game_objects.iter().find(|o| o.id == id).unwrap().xp;
        assert_eq!((xp("goblin_slinger"), xp("orc")), (Some(2), Some(3)));
        assert_eq!(config.party, crate::config::PartyScaling::default(), "the code's defaults are the config's");
        assert_eq!(config.room_features, RoomFeatures::default(), "the code's defaults are the config's");
        assert_eq!(config.party.monsters(10, 2), 16, "1.6 times the monsters for two");
        assert_eq!(config.party.chests(4, 2), 7, "1.75 times the chests");
        assert_eq!(config.party.health_percent(2), 120);
        let p = &config.progression;
        assert_eq!((p.health_per_level, p.attack_per_level, p.heal_percent), (10, 1, 25));
        let curve: Vec<u32> = (1..=6).map(|l| p.xp_to_next(l)).collect();
        assert_eq!(curve, vec![5, 8, 12, 17, 26, 38]);
    }

    #[test]
    fn every_depth_is_in_a_location_built_from_objects_the_config_has() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        for depth in &config.levels {
            assert!(config.locations.iter().any(|l| l.id == depth.location),
                "depth {} is in {:?}, which isn't a location", depth.level_number, depth.location);
        }
        let has = |id: &String| config.game_objects.iter().any(|o| &o.id == id);
        for l in &config.locations {
            let one = [&l.wall, &l.wall_face, &l.wall_rim_north, &l.wall_rim_west, &l.wall_rim_east, &l.wall_shadow,
                &l.crack_face, &l.crack_top, &l.edge_north, &l.edge_south, &l.edge_west, &l.edge_east,
                &l.face_edge_west, &l.face_edge_east, &l.fungus, &l.fungus_sprig, &l.wall_glow];
            let lists = [&l.floors, &l.pillars, &l.giants, &l.trees, &l.bushes];
            let tile = |id: &String| config.game_objects.iter().any(|o| &o.id == id && o.object_type == "tile");
            assert!(tile(&l.wall) && !l.floors.is_empty() && l.floors.iter().all(tile), "{} needs a wall and a floor that are tiles", l.id);
            // A piece left out isn't there; one that's named has to exist
            for id in one.into_iter().filter(|id| !id.is_empty()).chain(lists.into_iter().flatten()) {
                assert!(has(id), "{} is built from {:?}, which no object is", l.id, id);
            }
        }
    }

    #[test]
    fn a_depth_in_another_location_is_cut_from_that_locations_rock_and_floor() {
        let mut config = crate::config::GameConfig::load("game_config.toml").unwrap();
        // The caves: the halls' pieces, but their own rock and floor
        for (from, to) in [("wall_dirt_top", "cave_rock"), ("floor_stone", "cave_floor")] {
            let mut object = config.game_objects.iter().find(|o| o.id == from).unwrap().clone();
            object.id = to.to_string();
            config.game_objects.push(object);
        }
        let mut caves = config.locations[0].clone();
        (caves.id, caves.wall, caves.floors) = ("caves".into(), "cave_rock".into(), vec!["cave_floor".into()]);
        config.locations.push(caves);
        config.levels.iter_mut().find(|l| l.level_number == 2).unwrap().location = "caves".into();

        let mut g = GameState::from_config(&config);
        let ground = |g: &GameState| -> HashSet<String> {
            let bare = ["wall_dirt_top", "floor_stone", "cave_rock", "cave_floor"];
            g.dungeon.tiles.iter().flatten().map(|t| t.tile_id.clone()).filter(|id| bare.contains(&id.as_str())).collect()
        };
        assert_eq!(g.location().id, "halls");
        assert_eq!(ground(&g), HashSet::from(["wall_dirt_top".to_string(), "floor_stone".to_string()]));
        g.descend(None);
        assert_eq!(g.location().id, "caves");
        assert_eq!(ground(&g), HashSet::from(["cave_rock".to_string(), "cave_floor".to_string()]));
    }

    #[test]
    fn dwarves_orcs_and_fire_carry_light_the_client_can_read() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        assert_eq!(config.lighting, crate::config::Lighting::default(), "the code's defaults are the config's");
        let is_colour = |c: &str| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit());
        for location in &config.locations {
            assert!(is_colour(&location.base_light), "{}'s base light should be #RRGGBB", location.id);
            assert!(is_colour(&location.void_color), "{}'s void colour should be #RRGGBB", location.id);
        }
        for id in ["player", "orc", "goblin_slinger", "orc_warchief", "fire_tile", "burning"] {
            let o = config.game_objects.iter().find(|o| o.id == id).unwrap();
            let colour = o.light_color.as_deref().unwrap_or_else(|| panic!("{} should give light", id));
            assert!(is_colour(colour), "{}'s light {} should be #RRGGBB", id, colour);
        }
        let rat = config.game_objects.iter().find(|o| o.id == "giant_rat").unwrap();
        assert!(rat.light_color.is_none(), "beasts carry no light");
    }

    #[test]
    fn a_fire_on_the_floor_lights_the_squares_around_it_not_just_its_own() {
        let config = crate::config::GameConfig::load("game_config.toml").unwrap();
        let fire = config.game_objects.iter().find(|o| o.id == "fire_tile").unwrap();
        let (radius, intensity) = (fire.light_radius.unwrap_or(2.0), fire.light_intensity.unwrap_or(1.0));
        // The lighting shader's falloff (webgl_lighting.js): full at the centre, gone at the radius
        let strength = |squares: f32| intensity * (1.0 - squares / radius).max(0.0).powi(2);
        assert!(strength(1.0) >= 0.5, "the next square should get a good share of the fire's light, got {}", strength(1.0));
        assert!(strength(2.0) > 0.1, "the square after that should still be warmed, got {}", strength(2.0));
    }

    #[test]
    fn a_kill_gives_its_xp_to_every_living_dwarf_but_not_the_fallen() {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.add_player("c".into());
        g.entities.iter_mut().find(|e| e.id == "c").unwrap().current_health = 0;
        kill_next_to(&mut g, "a", "orc");
        let xp = |id: &str| player(&g, id).xp;
        assert_eq!((xp("a"), xp("b"), xp("c")), (3, 3, 0));
    }

    #[test]
    fn a_level_up_raises_health_and_attack_and_heals_a_quarter() {
        let mut g = game();
        g.add_player("a".into());
        {
            let a = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
            a.xp = 4;  // one short of level 2
            a.current_health = 50;
        }
        let messages = kill_next_to(&mut g, "a", "orc");  // +3 XP: 7, level 2 needs 5
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp), (2, 2), "the XP past the level carries over");
        assert_eq!((a.max_health, a.attack), (110, 11));
        assert_eq!(a.current_health, 50 + 27, "25% of the new max health, rounded down");
        let up = messages.iter().find(|m| m.message_type == crate::message::MessageType::LevelUp).expect("a level-up message");
        assert_eq!((up.target_id.as_deref(), up.damage), (Some("a"), Some(2)));
        assert_eq!(up.target_pos, Some([a.x, a.y]));
    }

    #[test]
    fn a_level_up_never_heals_past_max_health() {
        let mut g = game();
        g.add_player("a".into());
        g.entities.iter_mut().find(|e| e.id == "a").unwrap().xp = 4;
        kill_next_to(&mut g, "a", "orc");
        let a = player(&g, "a");
        assert_eq!(a.current_health, a.max_health);
    }

    #[test]
    fn enough_xp_at_once_gains_several_levels() {
        let mut g = game();
        g.add_player("a".into());
        let messages = g.award_xp(5 + 8 + 12 + 1);
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp), (4, 1));
        assert_eq!((a.max_health, a.attack), (130, 13));
        assert_eq!(messages.len(), 3);
    }

    #[test]
    fn levels_carry_down_the_stairs_and_the_fallen_lose_only_their_progress() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.add_player("b".into());
        g.award_xp(5 + 2);  // both: level 2 with 2 XP toward 3
        g.entities.iter_mut().find(|e| e.id == "b").unwrap().current_health = 0;
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 2);
        let (a, b) = (player(&g, "a"), player(&g, "b"));
        assert_eq!((a.level, a.xp, a.max_health, a.attack), (2, 2, 110, 11));
        assert_eq!((b.level, b.xp, b.max_health, b.attack), (2, 0, 110, 11));
    }

    #[test]
    fn a_new_run_starts_every_dwarf_back_at_level_1() {
        let mut g = levelled_game();
        g.add_player("a".into());
        g.award_xp(30);
        g.new_run();
        let a = player(&g, "a");
        assert_eq!((a.level, a.xp, a.max_health, a.attack), (1, 0, 100, 10));
    }

    // Items (see docs/design/items.md)

    #[test]
    fn the_config_has_all_17_items_and_each_has_a_price_and_a_description() {
        let g = game();
        let items: Vec<_> = g.object_registry.get_all_objects().into_iter().filter(|o| items::stats(o).is_some()).collect();
        assert_eq!(items.len(), 17);
        for item in items {
            assert!(item.price.is_some(), "{} has no price", item.id);
            assert!(!items::stats(item).unwrap().description.is_empty(), "{} has no description", item.id);
        }
    }

    #[test]
    fn stepping_on_an_item_picks_it_up_and_copies_stack() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.consumables.push(Consumable::new(x, y + 1, "match_box".into()));
        g.consumables.push(Consumable::new(x, y + 1, "match_box".into()));
        let messages = g.handle_command(&cmd("move_down"), "a");
        assert_eq!(player(&g, "a").items.get("match_box"), Some(&2));
        assert!(g.consumables.is_empty());
        assert_eq!(messages.iter().filter(|m| m.effect.as_deref() == Some("item")).count(), 2);
        assert!(messages.last().unwrap().text.contains("(2 now)"), "{}", messages.last().unwrap().text);
    }

    #[test]
    fn a_chest_drops_an_item() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        g.chests.push(crate::chest::Chest { id: "c".into(), x, y: y + 1, object_id: "chest_wood".into(), is_open: false, mimic: false });
        g.handle_command(&cmd("move_down"), "a");
        let loot = g.consumables.iter().find(|c| (c.x, c.y) == (x, y + 1)).expect("something dropped");
        assert!(g.object_registry.get_object(&loot.object_id).and_then(items::stats).is_some(), "{}", loot.object_id);
    }

    #[test]
    fn the_smoking_sleepers_are_out_of_the_game_for_now_and_turn_up_nowhere() {
        let mut g = game();
        g.add_player("a".into());
        let sleepers = g.object_registry.get_object("smoking_sleepers").unwrap();
        assert!(items::retired(sleepers));
        // An uncommon among a handful turns up in a few percent of rolls, so 2000 would find it
        for _ in 0..2000 {
            assert_ne!(items::random_item(&g.object_registry).unwrap().id, "smoking_sleepers");
        }
        let room = (0..g.dungeon.rooms.len()).find(|&r| g.feature_spot(r).is_some()).expect("a room with space");
        let (x, y) = g.feature_spot(room).unwrap();
        for _ in 0..300 {
            for kind in [FeatureKind::Shop, FeatureKind::Anvil] {
                let offer = &g.add_feature(kind, x, y).expect("something to offer").items;
                assert!(offer.iter().all(|o| o.object_id != "smoking_sleepers"), "{kind:?}");
            }
            g.features.clear();
        }
    }

    #[test]
    fn items_carry_down_the_stairs_and_a_broken_canary_stays_broken() {
        let mut g = levelled_game();
        g.add_player("a".into());
        let p = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
        items::give(p, "canary", 2);
        assert!(items::break_one(p, &g.object_registry, items::Effect::CheatDeath));
        stand_on_stairs(&mut g, "a");
        g.handle_command(&confirm_stairs(), "a");
        assert_eq!(g.level, 2);
        assert_eq!(player(&g, "a").items.get("canary"), Some(&1));
        assert_eq!(player(&g, "a").broken_items.get("canary"), Some(&1));
    }

    #[test]
    fn a_new_run_starts_with_no_items() {
        let mut g = levelled_game();
        g.add_player("a".into());
        items::give(g.entities.iter_mut().find(|e| e.id == "a").unwrap(), "loaded_die", 3);
        g.new_run();
        assert!(player(&g, "a").items.is_empty());
    }

    #[test]
    fn smoking_sleepers_can_leave_the_tile_you_step_off_burning() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        // Ten pairs of sleepers: a 100% chance
        items::give(g.entities.iter_mut().find(|e| e.id == "a").unwrap(), "smoking_sleepers", 10);
        g.handle_command(&cmd("move_down"), "a");
        assert_eq!(g.fires.iter().map(|f| (f.x, f.y)).collect::<Vec<_>>(), vec![(x, y)]);
        // It burns down a round at a time: the end of this round took one
        assert_eq!(g.fires[0].rounds, 3);
    }

    #[test]
    fn a_monster_burning_to_death_gives_the_party_xp() {
        let mut g = game();
        g.add_player("a".into());
        let (x, y) = park_below_wall(&mut g, "a");
        let mut m = Entity::new("m_1".into(), x + 3, y + 3, "orc".into(), 2, EntityController::AI);
        m.attack = 1;
        m.speed = 0;
        m.statuses.burn = Some(items::Burn { damage: 5, rounds: 3, source: Some("a".into()) });
        g.entities.push(m);
        g.handle_command(&cmd("move_down"), "a");
        assert!(!g.entities.iter().find(|e| e.id == "m_1").unwrap().is_alive());
        assert_eq!(g.run.kills, 1);
        assert_eq!(player(&g, "a").xp, 3, "an orc's xp");
    }


    // --- Skills (docs/design/skills.md) ---

    /// A monster in the test hall that stands its ground: 1000 health, no defense, `attack`
    fn foe(g: &mut GameState, id: &str, object: &str, x: usize, y: usize, attack: i32) {
        let mut m = Entity::new(id.into(), x, y, object.into(), 1000, EntityController::AI);
        m.attack = attack;
        g.entities.push(m);
    }

    fn entity<'a>(g: &'a GameState, id: &str) -> &'a Entity {
        g.entities.iter().find(|e| e.id == id).unwrap()
    }

    fn slam(direction: &str) -> PlayerCommand {
        serde_json::from_str(&format!(r#"{{"action":"slam","direction":"{direction}"}}"#)).unwrap()
    }

    /// `id` has learned `skill`, as if from a training dummy
    fn teach(g: &mut GameState, id: &str, skill: Skill) {
        g.entities.iter_mut().find(|e| e.id == id).unwrap().skill = Some(skill);
    }

    /// Two dwarves side by side in the hall, a at (5, 2) and b at (4, 2)
    fn two_dwarves() -> GameState {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 4, 2)]);
        g
    }

    #[test]
    fn a_toss_lands_the_dwarf_next_to_the_biggest_crowd() {
        let mut g = two_dwarves();
        foe(&mut g, "lone", "orc", 1, 1, 0);
        foe(&mut g, "top", "orc", 9, 1, 0);
        foe(&mut g, "bottom", "orc", 9, 3, 0);
        teach(&mut g, "a", Skill::Toss);
        g.handle_command(&cmd("toss"), "a");
        // (8, 2) and (9, 2) both stand next to the pair; (8, 2) is nearer
        assert_eq!(pos(&g, "b"), (8, 2));
        assert_eq!(pos(&g, "a"), (5, 2), "the thrower stays put");
        for id in ["top", "bottom"] {
            assert!(entity(&g, id).is_hurt(), "{id} took the landing");
            assert!(entity(&g, id).statuses.stunned, "{id} is stunned");
        }
        assert!(!entity(&g, "lone").is_hurt());
        assert_eq!(player(&g, "a").cooldowns.toss, g.skills.toss_cooldown);
    }

    #[test]
    fn a_dwarf_next_to_you_is_thrown_before_a_monster() {
        let mut g = two_dwarves();
        foe(&mut g, "beside", "orc", 5, 1, 0);
        foe(&mut g, "top", "orc", 9, 1, 0);
        foe(&mut g, "bottom", "orc", 9, 3, 0);
        teach(&mut g, "a", Skill::Toss);
        g.handle_command(&cmd("toss"), "a");
        assert_eq!(pos(&g, "beside"), (5, 1));
        assert_ne!(pos(&g, "b"), (4, 2), "the dwarf flew");
    }

    #[test]
    fn solo_a_toss_throws_the_monster_next_to_you_and_it_takes_the_landing_too() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "rat", "giant_rat", 6, 2, 0);
        foe(&mut g, "top", "orc", 9, 1, 0);
        foe(&mut g, "bottom", "orc", 9, 3, 0);
        teach(&mut g, "a", Skill::Toss);
        let messages = g.handle_command(&cmd("toss"), "a");
        assert_eq!(pos(&g, "rat"), (8, 2));
        for id in ["rat", "top", "bottom"] {
            assert!(entity(&g, id).is_hurt(), "{id} took the landing");
            let hit = messages.iter().find(|m| m.target_id.as_deref() == Some(id) && m.damage.is_some()).expect("a hit");
            assert_eq!(hit.effect.as_deref(), Some("landing"), "{id}'s hit is the landing, not a swing from the dwarf");
        }
    }

    #[test]
    fn trolls_and_sleeping_monsters_are_not_thrown() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "troll", "troll", 6, 2, 0);
        foe(&mut g, "sleeper", "orc", 4, 2, 0);
        g.entities.last_mut().unwrap().asleep = true;
        foe(&mut g, "far", "orc", 9, 1, 0);
        teach(&mut g, "a", Skill::Toss);
        g.handle_command(&cmd("toss"), "a");
        assert_eq!((pos(&g, "troll"), pos(&g, "sleeper")), ((6, 2), (4, 2)));
        assert!(g.players_acted_this_turn.is_empty(), "nothing thrown, the turn isn't used");
        assert_eq!(player(&g, "a").cooldowns.toss, 0);
    }

    #[test]
    fn a_toss_with_no_monster_in_reach_does_not_use_the_turn() {
        let mut g = two_dwarves();
        foe(&mut g, "far", "orc", 11, 2, 0);
        teach(&mut g, "a", Skill::Toss);
        g.handle_command(&cmd("toss"), "a");
        assert_eq!(pos(&g, "b"), (4, 2));
        assert_eq!((g.free_moves, player(&g, "a").cooldowns.toss), (0, 0), "not even a step");
    }

    #[test]
    fn monsters_hit_by_a_landing_dwarf_lose_their_next_action() {
        let mut g = two_dwarves();
        foe(&mut g, "top", "orc", 8, 1, 5);
        foe(&mut g, "bottom", "orc", 8, 3, 5);
        teach(&mut g, "a", Skill::Toss);
        g.handle_command(&cmd("toss"), "a");
        assert_eq!(pos(&g, "b"), (7, 2));
        assert!(!g.players_acted_this_turn.contains("b"), "the thrown dwarf still has their move");
        g.handle_command(&cmd("wait"), "b");
        for id in ["top", "bottom"] {
            assert_eq!(pos(&g, id), if id == "top" { (8, 1) } else { (8, 3) }, "{id} lost its action");
            assert!(!entity(&g, id).statuses.stunned, "the stun is used up");
            assert!(g.monster_steps.iter().any(|s| s.kind == StepKind::Stunned && s.entity_id == id),
                "{id}'s skipped turn is sent, so players see it");
        }
    }

    #[test]
    fn a_slammed_orc_is_rammed_along_for_the_rest_of_the_charge() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 2, 2)]);
        foe(&mut g, "orc", "orc", 5, 2, 0);
        g.entities.last_mut().unwrap().speed = 0;  // it stays where the slam left it
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        // Two squares to reach it, then the other two of the charge with it in front
        assert_eq!(pos(&g, "orc"), (7, 2));
        assert_eq!(pos(&g, "a"), (6, 2), "the dwarf ends right behind it");
        assert!(entity(&g, "orc").is_hurt());
        assert!(!entity(&g, "orc").statuses.stunned, "nothing stopped it");
    }

    #[test]
    fn an_orc_right_next_to_you_is_rammed_the_whole_charge() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 2, 2)]);
        foe(&mut g, "orc", "orc", 3, 2, 0);
        g.entities.last_mut().unwrap().speed = 0;
        teach(&mut g, "a", Skill::Slam);
        let messages = g.handle_command(&slam("right"), "a");
        let reach = g.skills.slam_reach as usize;
        assert_eq!((pos(&g, "a"), pos(&g, "orc")), ((2 + reach, 2), (3 + reach, 2)));
        assert!(g.monster_steps.iter().any(|s| s.kind == StepKind::Ram), "the dwarf's run behind it is sent to be played");
        let hit = messages.iter().find(|m| m.target_id.as_deref() == Some("orc") && m.damage.is_some()).expect("a hit");
        assert_eq!(hit.effect.as_deref(), Some("ram"), "a hit by running into it, not a swing");
    }

    #[test]
    fn an_orc_slammed_into_a_wall_loses_its_next_action() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 34, 2)]);
        foe(&mut g, "orc", "orc", 36, 2, 5);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert_eq!((pos(&g, "a"), pos(&g, "orc")), ((37, 2), (38, 2)), "rammed until the wall stopped them both");
        // Solo, the slam was the round: the orc's turn has come and gone
        assert_eq!(pos(&g, "orc"), (38, 2), "stunned, it didn't step up to the dwarf");
        assert_eq!(player(&g, "a").current_health, player(&g, "a").max_health);
        assert!(!entity(&g, "orc").statuses.stunned);
    }

    #[test]
    fn an_orc_slammed_into_a_dwarf_is_stunned_and_the_dwarf_is_unhurt() {
        let mut g = two_dwarves();
        hall(&mut g, &[("a", 2, 2), ("b", 5, 2)]);
        foe(&mut g, "orc", "orc", 4, 2, 0);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert_eq!((pos(&g, "a"), pos(&g, "orc")), ((3, 2), (4, 2)));
        assert!(entity(&g, "orc").statuses.stunned);
        assert_eq!(player(&g, "b").current_health, player(&g, "b").max_health);
    }

    #[test]
    fn an_orc_slammed_into_another_is_stunned_and_the_other_is_not() {
        // b holds up the round, so the stun is still there to see
        let mut g = two_dwarves();
        hall(&mut g, &[("a", 2, 2), ("b", 2, 1)]);
        foe(&mut g, "front", "orc", 4, 2, 0);
        foe(&mut g, "back", "orc", 5, 2, 0);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert_eq!((pos(&g, "front"), pos(&g, "back")), ((4, 2), (5, 2)));
        assert!(entity(&g, "front").statuses.stunned);
        assert!(!entity(&g, "back").statuses.stunned && !entity(&g, "back").is_hurt());
    }

    #[test]
    fn a_slammed_troll_is_stunned_but_not_shoved() {
        let mut g = two_dwarves();
        hall(&mut g, &[("a", 2, 2), ("b", 2, 1)]);
        foe(&mut g, "troll", "troll", 5, 2, 0);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert_eq!((pos(&g, "a"), pos(&g, "troll")), ((4, 2), (5, 2)), "it stopped the dwarf dead");
        assert!(entity(&g, "troll").is_hurt() && entity(&g, "troll").statuses.stunned);
    }

    #[test]
    fn with_nobody_in_the_way_a_slam_is_a_dash() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 2, 2)]);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert_eq!(pos(&g, "a"), (2 + g.skills.slam_reach as usize, 2));
    }

    #[test]
    fn slamming_into_a_wall_next_to_you_does_not_use_the_turn() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 1, 2)]);
        lurker(&mut g, 4, 3);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("left"), "a");
        assert_eq!(pos(&g, "a"), (1, 2));
        assert!(g.players_acted_this_turn.is_empty());
        assert_eq!(player(&g, "a").cooldowns.slam, 0);
    }

    #[test]
    fn a_skill_waits_out_its_cooldown_in_fight_rounds_and_walking_about_does_not_count() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 2, 2)]);
        lurker(&mut g, 7, 3);
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");  // a dash to (6, 2), in the fight
        let after_use = player(&g, "a").cooldowns.slam;
        assert_eq!(after_use, g.skills.slam_cooldown - 1, "the round it was used in counts");
        g.handle_command(&slam("left"), "a");
        assert_eq!(pos(&g, "a"), (6, 2), "not ready yet");
        for _ in 0..after_use {
            g.handle_command(&cmd("wait"), "a");
        }
        g.handle_command(&slam("left"), "a");
        assert_eq!(pos(&g, "a"), (2, 2), "ready again");
        // Walking about between fights doesn't bring it back any sooner
        hall(&mut g, &[("a", 20, 2)]);
        g.entities.retain(|e| e.controller == EntityController::Player);
        let cooling = player(&g, "a").cooldowns.slam;
        assert!(cooling > 0);
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(player(&g, "a").cooldowns.slam, cooling);
    }


    // --- What some monsters do besides swing (ranged_reach, charge_reach) ---

    fn hurt(g: &GameState, id: &str) -> bool {
        player(g, id).current_health < player(g, id).max_health
    }

    #[test]
    fn a_goblin_slinger_hits_a_dwarf_four_squares_away_in_a_straight_line() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "slinger", "goblin_slinger", 9, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        assert!(hurt(&g, "a"), "the stone hit");
        assert_eq!(pos(&g, "slinger"), (9, 2), "it threw from where it stood");
        assert!(g.monster_steps.iter().any(|s| s.kind == StepKind::Shoot && s.to == [5, 2]), "the throw is sent to be played");
    }

    #[test]
    fn a_goblin_slinger_throws_along_a_diagonal_too() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 1)]);
        foe(&mut g, "slinger", "goblin_slinger", 7, 3, 6);
        g.handle_command(&cmd("wait"), "a");
        assert!(hurt(&g, "a"));
    }

    #[test]
    fn a_goblin_slinger_cannot_throw_past_someone_in_the_way() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "blocker", "orc", 7, 2, 0);
        g.entities.last_mut().unwrap().speed = 0;
        foe(&mut g, "slinger", "goblin_slinger", 9, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        assert!(!hurt(&g, "a"), "the orc took the line of fire");
        assert_ne!(pos(&g, "slinger"), (9, 2), "so it went looking for another");
    }

    #[test]
    fn a_goblin_slinger_steps_back_from_a_dwarf_next_to_it() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "slinger", "goblin_slinger", 6, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "slinger"), (7, 2), "out of reach of a swing");
        assert!(!hurt(&g, "a"));
    }

    #[test]
    fn a_goblin_slinger_caught_after_stepping_back_stands_and_fights() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "slinger", "goblin_slinger", 6, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "slinger"), (7, 2), "it hops back once");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "slinger"), (7, 2), "caught, it doesn't hop again");
        assert!(hurt(&g, "a"), "it swings instead");
        let health = entity(&g, "slinger").current_health;
        g.handle_command(&cmd("move_right"), "a");
        assert!(entity(&g, "slinger").current_health < health, "so the dwarf gets a blow in");
        assert_eq!(pos(&g, "slinger"), (7, 2), "and it keeps fighting");
    }

    #[test]
    fn a_goblin_slinger_that_got_away_can_step_back_again() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "slinger", "goblin_slinger", 6, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "slinger"), (7, 2), "with nobody next to it, it threw instead");
        g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "slinger"), (8, 2), "a new chase, a new hop");
    }

    #[test]
    fn a_cornered_goblin_slinger_fights() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 37, 1)]);
        foe(&mut g, "slinger", "goblin_slinger", 38, 1, 6);
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "slinger"), (38, 1));
        assert!(hurt(&g, "a"), "with nowhere to go it swings");
    }

    /// `object` uses its skill `percent` of the time it could, whatever the config says
    fn skill_chance(g: &mut GameState, object: &str, percent: u32) {
        let mut config = crate::config::GameConfig::load("game_config.toml").unwrap();
        config.game_objects.iter_mut().find(|o| o.id == object).unwrap().skill_chance_percent = Some(percent);
        g.object_registry = GameObjectRegistry::load_from_config(&config);
    }

    /// Every monster uses its skill each time it could
    fn always_use_skills(g: &mut GameState) {
        let mut config = crate::config::GameConfig::load("game_config.toml").unwrap();
        config.game_objects.iter_mut().for_each(|o| o.skill_chance_percent = None);
        g.object_registry = GameObjectRegistry::load_from_config(&config);
    }

    /// Dwarf "a" on (5, 2) and the Warchief four squares away in a straight line, who always charges
    /// when he can. He has just lined up.
    fn warchief_lined_up() -> GameState {
        let mut g = game();
        g.add_player("a".into());
        g.add_player("b".into());
        hall(&mut g, &[("a", 5, 2), ("b", 30, 2)]);
        skill_chance(&mut g, "orc_warchief", 100);
        foe(&mut g, "boss", "orc_warchief", 9, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        g
    }

    fn boss_steps(g: &GameState) -> Vec<StepKind> {
        g.monster_steps.iter().filter(|s| s.entity_id == "boss").map(|s| s.kind).collect()
    }

    #[test]
    fn the_warchief_marks_the_row_he_will_charge_down_before_he_does() {
        let g = warchief_lined_up();
        let row = vec![(8, 2), (7, 2), (6, 2), (5, 2)];
        assert_eq!(entity(&g, "boss").warned, Some(Warning::Charge { squares: row.clone() }));
        let update = crate::api::game_state_to_update(&g, false);
        assert_eq!(update.entities.iter().find(|e| e.id == "boss").unwrap().warning, Some(Warning::Charge { squares: row }), "everyone can see it");
        assert_eq!(boss_steps(&g), [StepKind::Warn]);
        assert_eq!(pos(&g, "boss"), (9, 2), "he hasn't moved yet");
        assert!(!hurt(&g, "a"));
    }

    #[test]
    fn a_dwarf_who_stays_on_the_warchiefs_row_is_run_down_the_very_next_round() {
        for energy in [0, 50, 90] {
            let mut g = warchief_lined_up();
            g.entities.iter_mut().find(|e| e.id == "boss").unwrap().energy = energy;
            g.monster_steps.clear();
            g.handle_command(&cmd("wait"), "a");
            assert_eq!(pos(&g, "boss"), (6, 2), "energy {energy}: he ran up to the dwarf");
            assert!(hurt(&g, "a"));
            assert_eq!(boss_steps(&g), [StepKind::Charge, StepKind::Attack]);
            assert!(entity(&g, "boss").warned.is_none());
        }
    }

    #[test]
    fn a_dwarf_who_steps_aside_lets_the_warchief_thunder_past() {
        let mut g = warchief_lined_up();
        g.monster_steps.clear();
        g.handle_command(&cmd("move_up"), "a");
        assert_eq!(pos(&g, "a"), (5, 1));
        assert!(!hurt(&g, "a"));
        assert_eq!(pos(&g, "boss"), (5, 2), "he ran the whole row");
        assert_eq!(boss_steps(&g), [StepKind::Charge]);
    }

    #[test]
    fn backing_up_along_the_warchiefs_row_does_not_get_a_dwarf_away_from_him() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        skill_chance(&mut g, "orc_warchief", 100);
        foe(&mut g, "boss", "orc_warchief", 8, 2, 6);
        g.handle_command(&cmd("wait"), "a");
        g.handle_command(&cmd("move_left"), "a");
        assert_eq!((pos(&g, "a"), pos(&g, "boss")), ((4, 2), (5, 2)));
        assert!(hurt(&g, "a"));
    }

    #[test]
    fn a_friend_who_steps_onto_the_row_takes_the_warchiefs_charge_instead() {
        let mut g = warchief_lined_up();
        let b = g.entities.iter_mut().find(|e| e.id == "b").unwrap();
        (b.x, b.y) = (7, 1);
        g.handle_command(&cmd("move_down"), "b");
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "boss"), (8, 2));
        assert!(hurt(&g, "b") && !hurt(&g, "a"));
    }

    #[test]
    fn another_monster_on_the_row_stops_the_warchief_and_is_not_hurt() {
        let mut g = warchief_lined_up();
        foe(&mut g, "orc", "orc", 7, 2, 0);
        g.entities.last_mut().unwrap().speed = 0;
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(pos(&g, "boss"), (8, 2));
        assert!(!hurt(&g, "a"));
        assert_eq!(entity(&g, "orc").current_health, 1000);
    }

    #[test]
    fn a_warchief_slammed_silly_forgets_to_charge() {
        let mut g = warchief_lined_up();
        teach(&mut g, "a", Skill::Slam);
        g.handle_command(&slam("right"), "a");
        assert!(entity(&g, "boss").warned.is_none());
        assert!(!hurt(&g, "a"));
    }

    #[test]
    fn the_warchiefs_charge_hits_harder_than_his_swing() {
        let warchief = game().object_registry.get_object("orc_warchief").unwrap().clone();
        assert!(warchief.charge_power_percent.unwrap() > 100);
        let mut g = warchief_lined_up();
        let boss = g.entities.iter_mut().find(|e| e.id == "boss").unwrap();
        (boss.attack, boss.attack_spread_percent, boss.crit_chance_percent) = (20, 0, 0);
        let (before, defense) = (player(&g, "a").current_health, player(&g, "a").defense);
        g.handle_command(&cmd("wait"), "a");
        let expected = 20 * warchief.charge_power_percent.unwrap() as i32 / 100 - defense;
        assert_eq!((before - player(&g, "a").current_health) as i32, expected);
    }

    #[test]
    fn the_warchief_does_not_always_charge_when_he_could() {
        let mut lined_up = 0;
        for _ in 0..200 {
            let mut g = game();
            g.add_player("a".into());
            hall(&mut g, &[("a", 5, 2)]);
            foe(&mut g, "boss", "orc_warchief", 9, 2, 6);
            g.handle_command(&cmd("wait"), "a");
            if entity(&g, "boss").warned.is_some() {
                lined_up += 1;
            } else {
                assert_eq!(pos(&g, "boss"), (8, 2), "he walks up instead");
            }
        }
        assert!((20..180).contains(&lined_up), "{lined_up} of 200");
    }

    #[test]
    fn the_warchief_does_not_charge_at_an_angle() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 1)]);
        skill_chance(&mut g, "orc_warchief", 100);
        foe(&mut g, "boss", "orc_warchief", 8, 3, 6);
        g.handle_command(&cmd("wait"), "a");
        let (x, y) = pos(&g, "boss");
        assert_eq!(x.abs_diff(8) + y.abs_diff(3), 1, "an ordinary step");
        assert!(!hurt(&g, "a"));
    }

    fn chopped(messages: &[GameMessage]) -> bool {
        messages.iter().any(|m| m.effect.as_deref() == Some("chop"))
    }

    #[test]
    fn an_orc_butchers_ready_chop_leaves_a_dwarf_bleeding() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "butcher", "orc_butcher", 6, 2, 6);
        let messages = g.handle_command(&cmd("wait"), "a");
        assert!(chopped(&messages));
        let bleed = player(&g, "a").statuses.bleed.clone().expect("bleeding");
        let butcher = g.object_registry.get_object("orc_butcher").unwrap();
        assert_eq!((Some(bleed.stacks), Some(bleed.damage_per_stack)),
            (butcher.chop_bleed_stacks, butcher.chop_bleed_damage), "the config's chop");
        assert_eq!(bleed.source.as_deref(), Some("butcher"));
    }

    #[test]
    fn an_orc_butcher_rests_between_chops_but_nobody_can_count_to_the_next_one() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "butcher", "orc_butcher", 6, 2, 4);
        let cooldown = g.object_registry.get_object("orc_butcher").unwrap().chop_cooldown.unwrap() as usize;
        let mut chops = Vec::new();
        for round in 0..300 {
            let a = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
            a.current_health = a.max_health;
            if chopped(&g.handle_command(&cmd("wait"), "a")) {
                chops.push(round);
            }
        }
        assert_eq!(chops[0], 0, "ready from the start");
        let gaps: HashSet<usize> = chops.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|&gap| gap >= cooldown), "it swings plainly in between: {gaps:?}");
        assert!(gaps.len() > 2, "and the wait changes from chop to chop: {gaps:?}");
    }

    #[test]
    fn a_butchers_cleaver_glints_for_the_dwarves_turn_before_the_chop() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "butcher", "orc_butcher", 6, 2, 4);
        let ready = |g: &GameState| crate::api::game_state_to_update(g, false).entities.iter()
            .find(|e| e.id == "butcher").unwrap().chop_ready;
        assert!(ready(&g), "ready from the start");
        let mut glinted = Vec::new();
        for _ in 0..30 {
            let a = g.entities.iter_mut().find(|e| e.id == "a").unwrap();
            a.current_health = a.max_health;
            let was_ready = ready(&g);
            glinted.push((was_ready, chopped(&g.handle_command(&cmd("wait"), "a"))));
        }
        assert!(glinted.iter().all(|&(was_ready, chop)| was_ready == chop), "it chops exactly when it glinted: {glinted:?}");
    }

    #[test]
    fn a_plain_orc_never_chops() {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        foe(&mut g, "orc", "orc", 6, 2, 4);
        for _ in 0..4 {
            assert!(!chopped(&g.handle_command(&cmd("wait"), "a")));
        }
        assert!(player(&g, "a").statuses.bleed.is_none());
    }

    // --- The King's Garden's monsters (see ai/special.rs) ---

    /// The hall with dwarf "a" at (5, 2) and a garden monster in it. Every monster uses its special
    /// move each time it could, so a test can count on it.
    fn garden_fight(object: &str, x: usize, y: usize) -> GameState {
        let mut g = game();
        g.add_player("a".into());
        hall(&mut g, &[("a", 5, 2)]);
        always_use_skills(&mut g);
        foe(&mut g, "m", object, x, y, 6);
        g.entities.last_mut().unwrap().speed = Entity::from_object(
            g.object_registry.get_object(object).unwrap(), "x".into(), 0, 0, EntityController::AI).speed;
        g
    }

    fn set_health(g: &mut GameState, id: &str, health: u32) {
        let e = g.entities.iter_mut().find(|e| e.id == id).unwrap();
        (e.max_health, e.current_health) = (health, health);
    }

    /// Almost an action's worth, so even a slow monster acts next round
    fn set_energy(g: &mut GameState, id: &str, energy: u32) {
        g.entities.iter_mut().find(|e| e.id == id).unwrap().energy = energy;
    }

    fn kinds(g: &GameState) -> Vec<StepKind> {
        g.monster_steps.iter().filter(|s| s.entity_id == "m").map(|s| s.kind).collect()
    }

    /// The monster steps of one round in which "a" does `action`
    fn round(g: &mut GameState, action: &str) -> Vec<StepKind> {
        g.monster_steps.clear();
        g.handle_command(&cmd(action), "a");
        kinds(g)
    }

    #[test]
    fn a_corrupt_tree_marks_the_dwarfs_square_and_the_one_on_each_side_before_it_swings() {
        let mut g = garden_fight("corrupt_tree", 6, 2);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn]);
        assert!(!hurt(&g, "a"), "a warning hurts nobody");
        assert_eq!(entity(&g, "m").warned, Some(Warning::Sweep { squares: vec![(5, 2), (5, 3), (5, 1)] }));
    }

    #[test]
    fn a_corrupt_trees_trunk_hits_everyone_on_the_marks_the_very_next_round() {
        let mut g = garden_fight("corrupt_tree", 6, 2);
        g.add_player("b".into());
        g.entities.retain(|e| e.id == "a" || e.id == "b" || e.id == "m");
        let b = g.living_player("b").unwrap();
        (g.entities[b].x, g.entities[b].y) = (5, 3);
        g.handle_command(&cmd("wait"), "a");
        g.handle_command(&cmd("wait"), "b");
        assert!(entity(&g, "m").warned.is_some());
        g.monster_steps.clear();
        g.handle_command(&cmd("wait"), "a");
        g.handle_command(&cmd("wait"), "b");
        assert_eq!(kinds(&g), [StepKind::Sweep], "slow as it is, it never keeps them waiting");
        assert!(hurt(&g, "a") && hurt(&g, "b"));
        assert!(entity(&g, "m").warned.is_none());
    }

    #[test]
    fn a_dwarf_who_steps_off_the_marks_is_missed() {
        let mut g = garden_fight("corrupt_tree", 6, 2);
        round(&mut g, "wait");
        assert_eq!(round(&mut g, "move_left"), [StepKind::Sweep], "the trunk comes down all the same");
        assert!(!hurt(&g, "a"));
    }

    #[test]
    fn a_corrupt_trees_sweep_hits_twice_as_hard_as_its_plain_blow() {
        let mut g = garden_fight("corrupt_tree", 6, 2);
        set_health(&mut g, "a", 1000);
        let tree = g.entities.last_mut().unwrap();
        (tree.attack, tree.attack_spread_percent, tree.crit_chance_percent, tree.speed) = (20, 0, 0, 100);
        let mut lost = Vec::new();
        for turn in 0..3 {
            if turn == 2 {
                skill_chance(&mut g, "corrupt_tree", 0);
            }
            let before = player(&g, "a").current_health;
            g.handle_command(&cmd("wait"), "a");
            lost.push(before - player(&g, "a").current_health);
        }
        let defense = player(&g, "a").defense as u32;
        assert_eq!(lost, [0, 40 - defense, 20 - defense], "a warning, the sweep, a plain blow");
    }

    #[test]
    fn a_stunned_monster_forgets_what_it_warned_of() {
        for object in ["corrupt_tree", "werewolf", "pack_leader", "brass_gardener"] {
            let mut g = garden_fight(object, 6, 2);
            teach(&mut g, "a", Skill::Slam);
            // A wall of a troll behind it, so the slam stuns it
            foe(&mut g, "wall", "troll", 7, 2, 0);
            g.entities.last_mut().unwrap().speed = 0;
            set_energy(&mut g, "m", 99);
            round(&mut g, "wait");
            assert!(entity(&g, "m").warned.is_some());
            g.monster_steps.clear();
            g.handle_command(&slam("right"), "a");
            assert!(entity(&g, "m").warned.is_none());
            assert!(!kinds(&g).iter().any(|k| matches!(k, StepKind::Sweep | StepKind::Attack | StepKind::Cut)), "{object}: {:?}", kinds(&g));
            assert!(!hurt(&g, "a"));
        }
    }

    #[test]
    fn a_werewolf_howls_and_next_round_hits_three_times() {
        let mut g = garden_fight("werewolf", 6, 2);
        set_health(&mut g, "a", 1000);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn]);
        assert_eq!(entity(&g, "m").warned, Some(Warning::Rage));
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack; 3]);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn], "and it may howl again right after");
    }

    #[test]
    fn nobody_can_count_the_turns_to_a_garden_monsters_next_special_move() {
        for (object, x) in [("corrupt_tree", 6), ("werewolf", 6), ("pack_leader", 6), ("spiky_flower", 8), ("brass_gardener", 8)] {
            let mut g = garden_fight(object, x, 2);
            let chance = crate::config::GameConfig::load("game_config.toml").unwrap()
                .game_objects.iter().find(|o| o.id == object).unwrap().skill_chance_percent;
            skill_chance(&mut g, object, chance.expect("it holds back some of the time"));
            set_health(&mut g, "a", 1_000_000);
            // One action a round, so a round is one of its turns
            g.entities.last_mut().unwrap().speed = 100;
            let mut moves = Vec::new();
            for turn in 0..300 {
                // Back where they started, as a charge runs past the dwarf and a flower's row wilts
                let m = g.entities.iter_mut().find(|e| e.id == "m").unwrap();
                (m.x, m.y) = (x, 2);
                g.dungeon.brambles.clear();
                if round(&mut g, "wait").iter().any(|k| [StepKind::Warn, StepKind::Grow].contains(k)) {
                    moves.push(turn);
                }
            }
            let gaps: HashSet<usize> = moves.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gaps.len() > 2, "{object}'s wait changes: {gaps:?}");
        }
    }

    #[test]
    fn a_dwarf_who_steps_away_from_a_raging_werewolf_lets_it_howl_for_nothing() {
        let mut g = garden_fight("werewolf", 6, 2);
        round(&mut g, "wait");
        assert_eq!(round(&mut g, "move_left"), [StepKind::Move], "it comes after them");
        assert!(!hurt(&g, "a"));
        skill_chance(&mut g, "werewolf", 0);
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack], "and has calmed down");
    }

    /// A pack leader "m" beside dwarf "a", and a werewolf "wolf" at (x, y) that has just raged
    fn pack(x: usize, y: usize) -> GameState {
        let mut g = garden_fight("pack_leader", 6, 2);
        set_health(&mut g, "a", 1000);
        foe(&mut g, "wolf", "werewolf", x, y, 6);
        let wolf = g.entities.last_mut().unwrap();
        (wolf.speed, wolf.cooldowns.special) = (100, 9);
        g
    }

    /// So they're still where they were put when the howl comes
    fn hold_still(g: &mut GameState, ids: &[&str]) {
        for e in g.entities.iter_mut().filter(|e| ids.contains(&e.id.as_str())) {
            (e.speed, e.energy) = (0, 0);
        }
    }

    fn steps_of(g: &GameState, id: &str) -> Vec<StepKind> {
        g.monster_steps.iter().filter(|s| s.entity_id == id).map(|s| s.kind).collect()
    }

    #[test]
    fn a_pack_leaders_howl_sends_the_werewolves_near_it_into_a_rage_too() {
        let mut g = pack(4, 2);
        round(&mut g, "wait");
        assert_eq!(entity(&g, "m").warned, Some(Warning::Rage));
        assert_eq!(entity(&g, "wolf").warned, Some(Warning::Rage), "you can see it coming");
        assert_eq!(steps_of(&g, "wolf"), [StepKind::Attack, StepKind::Warn], "never a howl and the rage in one round");
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack; 3]);
        assert_eq!(steps_of(&g, "wolf"), [StepKind::Attack; 3]);
        skill_chance(&mut g, "pack_leader", 0);
        g.entities.iter_mut().find(|e| e.id == "wolf").unwrap().cooldowns.special = 9;
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack]);
        assert_eq!(steps_of(&g, "wolf"), [StepKind::Attack], "then they've both calmed down");
    }

    #[test]
    fn a_pack_leader_howls_from_the_back_once_a_dwarf_is_next_to_one_of_its_wolves() {
        let mut g = pack(4, 2);
        let leader = g.entities.iter_mut().find(|e| e.id == "m").unwrap();
        (leader.x, leader.y) = (8, 2);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn]);
        assert_eq!(entity(&g, "wolf").warned, Some(Warning::Rage));
    }

    #[test]
    fn a_pack_leaders_howl_does_not_reach_wolves_too_far_away_or_other_monsters() {
        let mut g = pack(12, 2);
        foe(&mut g, "tree", "corrupt_tree", 7, 2, 0);
        hold_still(&mut g, &["tree", "wolf"]);
        round(&mut g, "wait");
        assert!(entity(&g, "m").warned.is_some());
        assert!(entity(&g, "wolf").warned.is_none() && entity(&g, "tree").warned.is_none());
    }

    #[test]
    fn a_pack_leader_roused_by_another_does_not_pass_the_howl_on() {
        let mut g = pack(16, 2);
        foe(&mut g, "second", "pack_leader", 11, 2, 0);
        hold_still(&mut g, &["second", "wolf"]);
        // Whichever of them comes first in the round
        for _ in 0..2 {
            round(&mut g, "wait");
            assert_eq!(entity(&g, "second").warned, Some(Warning::Rage));
            assert!(entity(&g, "wolf").warned.is_none(), "it's too far from the one who howled");
            for e in g.entities.iter_mut() {
                e.warned = None;
                e.cooldowns.special = 0;
            }
            g.entities.reverse();
        }
    }

    #[test]
    fn a_werewolf_seeing_stars_does_not_hear_the_pack_leader() {
        // Whether it has an action to lose this round or not
        for speed in [100, 0] {
            let mut g = pack(4, 2);
            let wolf = g.entities.iter_mut().find(|e| e.id == "wolf").unwrap();
            (wolf.statuses.stunned, wolf.speed, wolf.energy) = (true, speed, 0);
            round(&mut g, "wait");
            assert!(entity(&g, "m").warned.is_some());
            assert!(entity(&g, "wolf").warned.is_none(), "speed {speed}");
        }
    }

    #[test]
    fn a_werewolf_without_a_leader_howls_for_itself_alone() {
        let mut g = garden_fight("werewolf", 6, 2);
        foe(&mut g, "wolf", "werewolf", 7, 2, 6);
        g.entities.last_mut().unwrap().cooldowns.special = 9;
        round(&mut g, "wait");
        assert!(entity(&g, "m").warned.is_some() && entity(&g, "wolf").warned.is_none());
    }

    #[test]
    fn stepping_away_from_the_whole_pack_lets_it_howl_for_nothing() {
        let mut g = pack(5, 1);
        round(&mut g, "wait");
        let before = player(&g, "a").current_health;
        round(&mut g, "move_left");
        assert_eq!(pos(&g, "a"), (4, 2));
        assert_eq!(player(&g, "a").current_health, before);
        assert!(entity(&g, "wolf").warned.is_none(), "it has calmed down");
    }

    #[test]
    fn a_hound_bites_and_is_gone_before_the_dwarf_can_hit_back() {
        let mut g = garden_fight("hound", 6, 2);
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack, StepKind::Run]);
        assert!(hurt(&g, "a"));
        assert_eq!(pos(&g, "m"), (7, 2), "out of reach");
        assert_eq!(round(&mut g, "wait"), [StepKind::Move], "a turn with one action only brings it back");
        assert_eq!(pos(&g, "m"), (6, 2), "where the dwarf gets a blow in first");
    }

    #[test]
    fn a_cornered_hound_stands_and_fights() {
        let mut g = garden_fight("hound", 38, 2);
        let a = g.living_player("a").unwrap();
        (g.entities[a].x, g.entities[a].y) = (37, 2);
        set_health(&mut g, "a", 1000);
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack; 2]);
        assert!(entity(&g, "m").cornered);
        assert_eq!(pos(&g, "m"), (38, 2));
    }

    #[test]
    fn a_spiky_flower_grows_brambles_between_it_and_the_dwarf_and_spits_over_them() {
        let mut g = garden_fight("spiky_flower", 8, 2);
        assert_eq!(round(&mut g, "wait"), [StepKind::Grow]);
        let grown: Vec<_> = g.dungeon.brambles.iter().map(|b| (b.x, b.y)).collect();
        assert_eq!(grown, [(7, 2), (7, 3), (7, 1)], "a row in front of it");
        assert!(grown.iter().all(|&(x, y)| !g.dungeon.is_walkable(x, y)), "nobody walks through");
        assert_eq!(round(&mut g, "wait"), [StepKind::Shoot]);
        assert!(hurt(&g, "a"));
    }

    #[test]
    fn brambles_wilt_after_three_of_the_dwarfs_turns() {
        let mut g = garden_fight("spiky_flower", 8, 2);
        round(&mut g, "wait");
        for turn in 1..=3 {
            assert_eq!(g.dungeon.brambles.len(), 3, "still there for turn {turn}");
            round(&mut g, "wait");
        }
        assert!(g.dungeon.brambles.is_empty());
        assert!(g.dungeon.is_walkable(7, 2));
    }

    #[test]
    fn brambles_you_cut_do_not_grow_back_before_they_would_have_wilted() {
        let mut g = garden_fight("spiky_flower", 8, 2);
        // One action a round, so a round is one of its turns
        g.entities.last_mut().unwrap().speed = 100;
        assert_eq!(round(&mut g, "wait"), [StepKind::Grow]);
        g.dungeon.brambles.clear();
        for turn in 1..=3 {
            assert_eq!(round(&mut g, "wait"), [StepKind::Shoot], "turn {turn} after it grew them");
        }
        assert_eq!(round(&mut g, "wait"), [StepKind::Grow]);
    }

    #[test]
    fn cutting_a_bramble_takes_the_turn_and_opens_the_way() {
        let mut g = garden_fight("spiky_flower", 8, 2);
        round(&mut g, "wait");
        round(&mut g, "move_right");
        assert_eq!(pos(&g, "a"), (6, 2));
        let turn = g.current_turn;
        let messages = g.handle_command(&cmd("move_right"), "a");
        assert_eq!(pos(&g, "a"), (6, 2), "the cut is the move");
        assert_eq!(g.current_turn, turn + 1);
        assert!(messages.iter().any(|m| m.effect.as_deref() == Some("hack") && m.target_pos == Some([7, 2])));
        assert!(g.dungeon.is_walkable(7, 2));
    }

    #[test]
    fn a_spiky_flower_grows_no_brambles_through_a_wall_or_over_loot() {
        let mut g = garden_fight("spiky_flower", 8, 2);
        g.consumables.push(Consumable::new(7, 2, "lesser_potion".into()));
        assert_eq!(round(&mut g, "wait"), [StepKind::Shoot], "loot in the way: it just spits");
        let mut g = garden_fight("spiky_flower", 8, 2);
        for y in 1..4 {
            g.dungeon.tiles[y][6].walkable = false;
        }
        round(&mut g, "wait");
        assert!(g.dungeon.brambles.is_empty(), "it can't see the dwarf");
    }

    #[test]
    fn a_spiky_flower_with_a_dwarf_beside_it_hits_them_instead_of_backing_off() {
        let mut g = garden_fight("spiky_flower", 6, 2);
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack]);
        assert_eq!(pos(&g, "m"), (6, 2));
    }

    /// These squares of the dwarf's row of the hall
    fn row_of(squares: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
        squares.map(|x| (x, 2)).collect()
    }

    #[test]
    fn a_brass_gardener_marks_a_row_past_the_dwarf_before_it_charges() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        set_energy(&mut g, "m", 99);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn]);
        assert!(!hurt(&g, "a"), "a warning hurts nobody");
        assert_eq!(entity(&g, "m").warned, Some(Warning::Cut { squares: row_of((2..=7).rev()) }), "six squares");
    }

    #[test]
    fn a_brass_gardener_charges_down_its_row_the_very_next_round_at_double_damage() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        set_health(&mut g, "a", 1000);
        set_energy(&mut g, "m", 99);
        let gardener = g.entities.iter_mut().find(|e| e.id == "m").unwrap();
        (gardener.attack, gardener.attack_spread_percent, gardener.crit_chance_percent) = (20, 0, 0);
        round(&mut g, "wait");
        assert_eq!(round(&mut g, "wait"), [StepKind::Cut], "slow as it is, it never keeps them waiting");
        assert_eq!(1000 - player(&g, "a").current_health, 40 - player(&g, "a").defense as u32);
        assert_eq!(pos(&g, "m"), (2, 2), "on past the dwarf to the end of the row");
    }

    #[test]
    fn a_dwarf_who_steps_out_of_the_brass_gardeners_row_is_missed_but_not_one_who_backs_up_along_it() {
        for (step, is_hit) in [("move_up", false), ("move_left", true)] {
            let mut g = garden_fight("brass_gardener", 8, 2);
            set_energy(&mut g, "m", 99);
            round(&mut g, "wait");
            assert_eq!(round(&mut g, step), [StepKind::Cut]);
            assert_eq!(hurt(&g, "a"), is_hit, "{step}");
        }
    }

    #[test]
    fn a_brass_gardener_cuts_the_monsters_in_its_row_too() {
        let mut g = garden_fight("brass_gardener", 9, 2);
        foe(&mut g, "hound", "hound", 7, 2, 0);
        g.entities.last_mut().unwrap().speed = 0;
        set_health(&mut g, "hound", 1);
        set_energy(&mut g, "m", 99);
        let (kills, xp) = (g.run.kills, player(&g, "a").xp);
        round(&mut g, "wait");
        assert!(entity(&g, "m").warned.is_some(), "a hound in the way doesn't put it off");
        round(&mut g, "move_up");
        assert!(!entity(&g, "hound").is_alive());
        assert_eq!(g.run.kills, kills + 1, "it counts for the dwarves");
        assert!(player(&g, "a").xp > xp || player(&g, "a").level > 1);
        assert!(!hurt(&g, "a"));
    }

    #[test]
    fn a_brass_gardeners_row_stops_at_a_pillar() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        g.dungeon.tiles[2][4].walkable = false;
        set_energy(&mut g, "m", 99);
        round(&mut g, "wait");
        assert_eq!(entity(&g, "m").warned, Some(Warning::Cut { squares: row_of((5..=7).rev()) }));
        round(&mut g, "move_up");
        assert_eq!(pos(&g, "m"), (5, 2), "and so does the charge");
    }

    #[test]
    fn a_brass_gardener_stops_short_of_a_chest_that_came_with_a_friend_after_its_warning() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        set_energy(&mut g, "m", 99);
        round(&mut g, "wait");
        g.dungeon.blocked.insert((4, 2));
        round(&mut g, "move_up");
        assert_eq!(pos(&g, "m"), (5, 2));
    }

    #[test]
    fn a_dwarf_behind_a_pillar_is_safe_from_a_brass_gardener() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        g.dungeon.tiles[2][6].walkable = false;
        set_energy(&mut g, "m", 99);
        round(&mut g, "wait");
        assert!(entity(&g, "m").warned.is_none());
    }

    #[test]
    fn a_brass_gardener_is_jammed_for_one_round_after_its_charge() {
        let mut g = garden_fight("brass_gardener", 6, 2);
        set_health(&mut g, "a", 1000);
        // Nowhere to run past the dwarf: it stays right beside them
        for x in 1..5 {
            g.dungeon.tiles[2][x].walkable = false;
        }
        set_energy(&mut g, "m", 99);
        assert_eq!(round(&mut g, "wait"), [StepKind::Warn]);
        assert_eq!(round(&mut g, "wait"), [StepKind::Cut]);
        assert_eq!(pos(&g, "m"), (6, 2), "no room past the dwarf");
        assert!(entity(&g, "m").jammed);
        assert_eq!(round(&mut g, "wait"), [], "a free turn for the dwarf");
        assert!(!entity(&g, "m").jammed);
        skill_chance(&mut g, "brass_gardener", 0);
        assert_eq!(round(&mut g, "wait"), [StepKind::Attack], "then it's back, slow as it is");
    }

    #[test]
    fn a_brass_gardener_trims_the_brambles_in_its_row() {
        let mut g = garden_fight("brass_gardener", 8, 2);
        g.dungeon.brambles.push(crate::dungeon::Bramble { x: 7, y: 2, rounds: 9 });
        set_energy(&mut g, "m", 99);
        round(&mut g, "wait");
        round(&mut g, "move_up");
        assert!(g.dungeon.brambles.is_empty());
        assert_eq!(pos(&g, "m"), (2, 2));
    }

    #[test]
    fn a_brass_gardener_leaves_a_dwarf_who_is_not_in_a_fight_with_it_alone() {
        let mut g = garden_fight("brass_gardener", 11, 2);
        assert!(!g.in_fight("a"), "six squares is out of its sight");
        set_energy(&mut g, "m", 99);
        round(&mut g, "wait");
        assert!(entity(&g, "m").warned.is_none());
    }

    #[test]
    fn a_monster_you_hit_in_the_test_room_fights_back() {
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut g = GameState::sandbox(&config, "garden");
        g.add_player("a".into());
        always_use_skills(&mut g);
        let wolf = g.entities.iter().position(|e| e.object_id == "werewolf").expect("a werewolf on show");
        let (x, y) = (g.entities[wolf].x, g.entities[wolf].y);
        let a = g.living_player("a").unwrap();
        (g.entities[a].x, g.entities[a].y) = (x - 1, y);
        g.handle_command(&cmd("wait"), "a");
        assert!(g.entities[wolf].warned.is_none(), "it only stands there to be looked at");
        g.entities[wolf].current_health -= 1;
        g.handle_command(&cmd("wait"), "a");
        assert_eq!(g.entities[wolf].warned, Some(Warning::Rage));
    }
}
