//! The balance simulator: bots play whole runs through the same GameState the server uses,
//! with the real game_config.toml, and a report sums the runs up.
//!
//!     cargo run --release -- sim                       # 1000 solo runs
//!     cargo run --release -- sim --runs 5000 --players 2
//!     cargo run --release -- sim --give glass_of_milk:5  # start every dwarf with 5 milks
//!     cargo run --release -- sim --csv runs.csv         # one row per run, for a spreadsheet
//!     cargo run --release -- sim --skip anvil,shrine    # the bot leaves those features alone
//!     cargo run --release -- sim --no-skills            # the bot never tosses or slams
//!     cargo run --release -- sim --miss-warnings 50     # it doesn't notice half of the monsters' warnings
//!     cargo run --release -- sim --config other.toml    # try numbers without editing the real file
//!     cargo run --release -- sim --save-winners w.jsonl # keep the dwarves who beat the next boss
//!     cargo run --release -- sim --from w.jsonl         # start with them, on the depth after
//!
//! The bot plays like a careful, unhurried player: it picks up everything, opens every chest,
//! punches through the cracked walls it notices (about 3 in 4, see `noticed`), hunts every
//! monster it can reach, drinks potions when hurt, uses the room features once the
//! depth is clear (see `feature_to_use`), then takes the stairs. Hurt once the boss is dead, it
//! goes straight down, since the depth below heals everyone. It steps out of the way of a move a
//! monster warned of, every time unless told to miss some. It never flees and doesn't use
//! corridors on purpose, so read its numbers as "how the settings compare", not as how a
//! person would do.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::ai::AGGRO_RANGE;
use crate::config::{GameConfig, LevelConfig};
use crate::dungeon::squares_between;
use crate::entity::{Entity, EntityController, Skill, Warning};
use crate::feature::FeatureKind;
use crate::game_object::GameObjectRegistry;
use crate::game_state::GameState;
use crate::items;
use crate::message::{Direction, GameMessage, PlayerCommand};

/// The share of cracked walls the bot notices and punches through: a careful player spots most
/// hidden alcoves, not all of them
const NOTICE_CRACKS_PERCENT: u64 = 75;
/// Give up on a run after this many bot actions in all (a bot stuck somewhere)
const MAX_ACTIONS: u32 = 40_000;
/// After this many actions on one depth, stop hunting and head for the stairs
const DEPTH_PATIENCE: u32 = 6_000;
/// Go for a potion below this share of max health, and don't waste one above it
const DRINK_BELOW_PERCENT: u32 = 60;
/// Loot this many squares from the stairs a boss left is what he dropped, worth a hurt bot's steps
const SPOILS_REACH: usize = 4;
/// Gambling-machine pulls that count as shopping when we price a depth (see `Economy`). The
/// first two cost less together than a common item; from the third on it's a real gamble.
const PRICED_PULLS: u32 = 2;

pub struct Options {
    pub runs: usize,
    pub players: usize,
    pub threads: usize,
    pub give: Vec<(String, u32)>,
    pub csv: Option<String>,
    pub config: String,
    /// Feature kinds the bot never uses, to measure what each one is worth
    pub skip: Vec<FeatureKind>,
    /// The bot never tosses or slams, to measure what the skills are worth
    pub no_skills: bool,
    /// How many of the monsters' warnings, in percent, the bot doesn't see coming, like a person
    pub miss_warnings: u32,
    /// Write the dwarves of every won run here (see `Party`)
    pub save_winners: Option<String>,
    /// The depth whose stairs down to it end a run as a win when we save winners: the one below the
    /// first boss, or the next one if no boss is left; or None to play until the game itself is won
    pub goal: Option<u32>,
    /// Start the runs with the dwarves saved in this file, instead of new ones on depth 1
    pub from: Option<String>,
}

/// A party that beat a depth's boss, as it arrives on the depth below: health, level, stats,
/// items, gold and skill. A file of them holds one party to a line, as JSON, and lets us test the
/// depths after a boss with the dwarves who really get there.
#[derive(Clone, Serialize, Deserialize)]
struct Party {
    /// The depth they arrive on
    depth: u32,
    dwarves: Vec<Entity>,
}

impl Party {
    fn load(path: &str) -> Result<Vec<Party>, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("can't read {path}: {e}"))?;
        let parties = text.lines().enumerate()
            .map(|(i, line)| serde_json::from_str(line).map_err(|e| format!("{path}, line {}: {e}", i + 1)))
            .collect::<Result<Vec<Party>, String>>()?;
        let first = parties.first().ok_or(format!("{path} has no parties in it"))?;
        if parties.iter().any(|p| p.depth != first.depth || p.dwarves.len() != first.dwarves.len()) {
            return Err(format!("{path} mixes parties of different sizes or depths"));
        }
        Ok(parties)
    }

    fn save(path: &str, parties: &[&Party]) -> Result<(), String> {
        let lines: String = parties.iter()
            .map(|p| serde_json::to_string(p).expect("a party is plain data") + "\n")
            .collect();
        std::fs::write(path, lines).map_err(|e| format!("can't write {path}: {e}"))
    }
}

impl Options {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut o = Options {
            runs: 1000,
            players: 1,
            threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
            give: Vec::new(),
            csv: None,
            config: "game_config.toml".into(),
            skip: Vec::new(),
            no_skills: false,
            miss_warnings: 0,
            save_winners: None,
            goal: None,
            from: None,
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = || it.next().cloned().ok_or(format!("{a} needs a value"));
            match a.as_str() {
                "--runs" => o.runs = value()?.parse().map_err(|_| "--runs takes a number")?,
                "--players" => o.players = value()?.parse().map_err(|_| "--players takes a number")?,
                "--threads" => o.threads = value()?.parse().map_err(|_| "--threads takes a number")?,
                "--csv" => o.csv = Some(value()?),
                "--config" => o.config = value()?,
                "--no-skills" => o.no_skills = true,
                "--miss-warnings" => o.miss_warnings = value()?.parse().map_err(|_| "--miss-warnings takes a percentage")?,
                "--save-winners" => o.save_winners = Some(value()?),
                "--from" => o.from = Some(value()?),
                "--skip" => {
                    for name in value()?.split(',') {
                        let kind = FeatureKind::ALL.into_iter().find(|k| k.object_type() == name)
                            .ok_or(format!("--skip: {name} is not one of shop, gamble, shrine, anvil, dummy, wardrum"))?;
                        o.skip.push(kind);
                    }
                }
                "--give" => {
                    for part in value()?.split(',') {
                        let (id, n) = part.split_once(':').unwrap_or((part, "1"));
                        o.give.push((id.to_string(), n.parse().map_err(|_| format!("bad count in {part}"))?));
                    }
                }
                other => return Err(format!("unknown option {other}")),
            }
        }
        o.players = o.players.max(1);
        o.threads = o.threads.max(1);
        Ok(o)
    }
}

/// How the party stood when it left a depth (or died on it)
#[derive(Clone, Default)]
struct DepthEnd {
    depth: u32,
    /// Average health of the living dwarves, as a share of their max
    health_percent: f64,
    level: f64,
    items: f64,
    /// Rounds spent on this depth
    rounds: u32,
    kills: u32,
}

/// A depth's gold against its prices, as the party finds it on arrival. `gold` is what there
/// is to pick up, on average: the piles lying about, what the monsters and mimics carry. It
/// leaves out the prospector's pan, which the report counts on its own. `prices` is what it
/// costs to buy everything once: one item from each vending machine (its offer's average
/// price), each gambling machine's first `PRICED_PULLS` pulls and each training dummy's skill.
#[derive(Clone, Default)]
struct Economy {
    depth: u32,
    gold: f64,
    prices: f64,
}

#[derive(Clone, Default)]
struct Run {
    won: bool,
    timed_out: bool,
    depth: u32,
    rounds: u32,
    kills: u32,
    depths: Vec<DepthEnd>,
    economy: Vec<Economy>,
    /// Damage the dwarves dealt, by source: "blow", "crit" (crit blows), or an item's effect
    dealt: BTreeMap<String, u64>,
    /// Damage the dwarves took from blows
    taken: u64,
    spills: u32,
    canary_saves: u32,
    item_heal: u64,
    potions: u32,
    /// Moves each monster warned of and then made, and how many of those hit a dwarf
    warned: BTreeMap<String, (u32, u32)>,
    /// What landed the killing blow on the last dwarf to fall
    killer: Option<String>,
    items: BTreeMap<String, u32>,
    gold_earned: u32,
    bought: u32,
    /// Uses of each kind of room feature that went through (a pull, a prayer, a trade)
    used: BTreeMap<&'static str, u32>,
    gamble_wins: u32,
    /// Blows the dwarves swung, and how many of them with 2 or more monsters around
    blows: u32,
    crowd_blows: u32,
    /// Steps away from a monster to lead it over the sleepers' fire (see `kite`)
    kite_steps: u32,
    /// Steps out into open floor to be surrounded (see `seek_crowd`)
    crowd_steps: u32,
    /// Skills the bot used (see `use_skill`)
    tosses: u32,
    slams: u32,
    /// Hidden alcoves on the depths the party left by the stairs, and how many it opened
    secrets_there: u32,
    secrets_opened: u32,
    /// The dwarves as they arrive below the boss, if they won and we save them
    winners: Option<Party>,
}

/// One bot move
enum Act {
    Step(i32, i32),
    /// Use room feature number `feature` (the first), choosing `slot` (the second) where it
    /// offers items
    Use(usize, usize),
    Stairs,
    /// Stay put for a turn of a fight
    Wait,
    /// Throw whoever stands next to us at the biggest crowd in reach
    Toss,
    /// Shoulder slam in direction (dx, dy)
    Slam(i32, i32),
}

pub fn main(args: &[String]) {
    let mut opts = match Options::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}\nusage: sim [--runs N] [--players N] [--threads N] [--give item:copies,...] [--skip shop,gamble,shrine,anvil,dummy,wardrum] [--config file] [--csv file] [--save-winners file] [--from file]");
            std::process::exit(2);
        }
    };
    let config = match GameConfig::load(&opts.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("can't load {}: {e}", opts.config);
            std::process::exit(1);
        }
    };
    let parties = match opts.from.as_deref().map(Party::load).transpose() {
        Ok(p) => p.unwrap_or_default(),
        Err(e) => {
            eprintln!("--from: {e}");
            std::process::exit(2);
        }
    };
    let config = if opts.save_winners.is_some() {
        let start = parties.first().map_or(1, |p| p.depth);
        match with_a_depth_to_reach(config, start) {
            Some((config, below)) => {
                opts.goal = Some(below);
                config
            }
            None => {
                eprintln!("--save-winners: {} has no depth {start}", opts.config);
                std::process::exit(2);
            }
        }
    } else {
        config
    };
    let registry = GameObjectRegistry::load_from_config(&config);
    for (id, _) in &opts.give {
        if registry.get_object(id).and_then(items::stats).is_none() {
            eprintln!("--give: {id} is not an item");
            std::process::exit(2);
        }
    }

    if let Some(p) = parties.first() {
        if !config.levels.iter().any(|l| l.level_number == p.depth) {
            eprintln!("--from: these dwarves are on their way to depth {}, which {} doesn't have", p.depth, opts.config);
            std::process::exit(2);
        }
        opts.players = p.dwarves.len();
    }

    let started = Instant::now();
    let per_thread = opts.runs.div_ceil(opts.threads);
    let runs: Vec<Run> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..opts.threads)
            .map(|t| {
                let n = per_thread.min(opts.runs.saturating_sub(t * per_thread));
                let (config, opts, parties) = (&config, &opts, &parties);
                // Every saved party gets its turn, so two configs are tried by the same dwarves
                let party = move |i: usize| parties.get((t * per_thread + i) % parties.len().max(1));
                s.spawn(move || (0..n).map(|i| play(config, opts, party(i))).collect::<Vec<_>>())
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("a sim thread panicked")).collect()
    });
    let secs = started.elapsed().as_secs_f64();

    print!("{}", report(&runs, &opts, &config, secs));
    if let Some(path) = &opts.csv {
        match std::fs::write(path, csv(&runs, &config)) {
            Ok(()) => println!("\nwrote {} runs to {path}", runs.len()),
            Err(e) => eprintln!("can't write {path}: {e}"),
        }
    }
    if let Some(path) = &opts.save_winners {
        let winners: Vec<&Party> = runs.iter().filter_map(|r| r.winners.as_ref()).collect();
        match Party::save(path, &winners) {
            Ok(()) => println!("\nsaved {} winning parties to {path}", winners.len()),
            Err(e) => eprintln!("{e}"),
        }
    }
}

/// `config` with somewhere to go once the dwarves have beaten what they're here to beat: the first
/// boss from depth `start` on, or `start` itself if no boss is left. That's a bare copy of the depth
/// they beat, if the config has none below it yet. Arriving there is the runs' goal, so it comes back
/// too. None if there's no depth `start`.
fn with_a_depth_to_reach(mut config: GameConfig, start: u32) -> Option<(GameConfig, u32)> {
    let beaten = config.levels.iter()
        .filter(|l| l.boss.is_some() && l.level_number >= start)
        .min_by_key(|l| l.level_number)
        .or_else(|| config.levels.iter().find(|l| l.level_number == start))?
        .clone();
    let below = beaten.level_number + 1;
    if !config.levels.iter().any(|l| l.level_number == below) {
        config.levels.push(LevelConfig { level_number: below, boss: None, ..beaten });
    }
    Some((config, below))
}

/// A game the way the server makes one, with `opts.players` bot dwarves on depth 1, or with
/// `party` coming down the stairs to where they were headed
fn new_game(config: &GameConfig, opts: &Options, party: Option<&Party>) -> GameState {
    let mut g = GameState::from_config(config);
    if let Some(party) = party {
        g.level = party.depth - 1;
        g.entities = party.dwarves.clone();
        g.descend(None);
    } else {
        for p in 0..opts.players {
            g.add_player(format!("bot{p}"));
        }
    }
    for e in g.entities.iter_mut().filter(|e| e.controller == EntityController::Player) {
        for (item, copies) in &opts.give {
            items::give(e, item, *copies);
        }
    }
    g
}

/// One whole run, from depth 1 (or where `party` starts) to a win, a wipe or MAX_ACTIONS
fn play(config: &GameConfig, opts: &Options, party: Option<&Party>) -> Run {
    let mut g = new_game(config, opts, party);
    let mut run = Run { depth: g.level, economy: vec![economy(&g)], ..Default::default() };
    let mut actions = 0u32;
    let mut on_depth = 0u32;
    let (mut depth_rounds, mut depth_kills) = (g.run.turns, g.run.kills);
    let mut secrets_on_arrival = g.dungeon.secrets.len();

    let over = |g: &GameState| g.victory || g.are_all_players_dead() || Some(g.level) == opts.goal;
    while !over(&g) {
        if actions >= MAX_ACTIONS {
            run.timed_out = true;
            if std::env::var("SIM_DEBUG").is_ok() {
                eprintln!("{}", stuck_report(&g));
            }
            break;
        }
        let mut acted = false;
        for p in 0..opts.players {
            let id = format!("bot{p}");
            let Some(act) = choose(&g, &id, on_depth >= DEPTH_PATIENCE, opts) else { continue };
            let depth_before = g.level;
            let before = (g.current_turn, g.level, g.entities.len(), fingerprint(&g));
            let party = party_snapshot(&g, depth_before, g.run.turns - depth_rounds, g.run.kills - depth_kills);
            let secrets_left = g.dungeon.secrets.len();
            count_step(&g, &mut run, &id, &act);
            let warned = warned_monsters(&g);
            let messages = match act {
                Act::Step(dx, dy) => g.handle_command(&step_command(dx, dy), &id),
                Act::Use(feature, slot) => use_feature(&mut g, &mut run, &id, feature, slot),
                Act::Stairs => g.handle_command(&PlayerCommand::ConfirmStairs, &id),
                Act::Wait => g.handle_command(&PlayerCommand::Wait { exploring: false }, &id),
                Act::Toss => {
                    run.tosses += 1;
                    g.handle_command(&PlayerCommand::Toss, &id)
                }
                Act::Slam(dx, dy) => {
                    run.slams += 1;
                    g.handle_command(&PlayerCommand::Slam { direction: direction(dx, dy) }, &id)
                }
            };
            // A dwarf in a fight with nowhere to step (teammates all around) waits instead, so
            // the round can go on
            let messages = if matches!(act, Act::Step(..)) && g.current_turn == before.0 && fingerprint(&g) == before.3
                && g.in_fight(&id) && !g.players_acted_this_turn.contains(&id) {
                g.handle_command(&PlayerCommand::Wait { exploring: false }, &id)
            } else {
                messages
            };
            tally(&mut run, &g, &messages);
            // The next depth's monsters go by the same IDs
            if g.level == depth_before {
                count_warned_moves(&mut run, &g, &warned, &messages);
            }
            actions += 1;
            on_depth += 1;
            if (g.current_turn, g.level, g.entities.len(), fingerprint(&g)) != before {
                acted = true;
            }
            if g.level != depth_before {
                run.depths.push(party);
                run.depth = g.level;
                run.economy.push(economy(&g));
                on_depth = 0;
                (depth_rounds, depth_kills) = (g.run.turns, g.run.kills);
                run.secrets_there += secrets_on_arrival as u32;
                run.secrets_opened += (secrets_on_arrival - secrets_left) as u32;
                secrets_on_arrival = g.dungeon.secrets.len();
            }
            if over(&g) {
                break;
            }
        }
        if !acted {
            // Nobody could do anything useful: count it, so a stuck run still ends
            actions += 1;
            on_depth += 1;
        }
    }

    run.won = g.victory || Some(g.level) == opts.goal;
    if run.won && opts.save_winners.is_some() {
        run.winners = Some(Party { depth: g.level, dwarves: players(&g).cloned().collect() });
    }
    run.rounds = g.run.turns;
    run.kills = g.run.kills;
    run.depths.push(party_snapshot(&g, g.level, g.run.turns - depth_rounds, g.run.kills - depth_kills));
    for e in players(&g) {
        run.gold_earned += e.gold;
        for (item, n) in &e.items {
            *run.items.entry(item.clone()).or_default() += n;
        }
    }
    run
}

/// The gold to find on the depth the party just reached, and its prices: see `Economy`
fn economy(g: &GameState) -> Economy {
    let carries = |id: &str| g.object_registry.get_object(id).map_or(0.0, |o| {
        let min = o.gold_min.unwrap_or(0);
        (min + o.gold_max.unwrap_or(min).max(min)) as f64 / 2.0 * g.gold_percent() as f64 / 100.0
    });
    let piles: u32 = g.consumables.iter().map(|c| c.amount).sum();
    let monsters: f64 = g.entities.iter()
        .filter(|e| e.controller == EntityController::AI && e.is_alive())
        .map(|e| carries(&e.object_id))
        .sum();
    let mimics = g.chests.iter().filter(|c| c.mimic && !c.is_open).count() as f64 * carries("mimic");
    let prices = g.features.iter().map(|f| {
        let offer = f.items.iter().map(|i| i.price as f64);
        match f.kind {
            FeatureKind::Shop => offer.sum::<f64>() / f.items.len().max(1) as f64,
            FeatureKind::Dummy => offer.sum(),
            FeatureKind::Gamble => (0..PRICED_PULLS).map(|i| (f.price << i) as f64).sum(),
            FeatureKind::Shrine | FeatureKind::Anvil | FeatureKind::Wardrum => 0.0,
        }
    }).sum();
    Economy { depth: g.level, gold: piles as f64 + monsters + mimics, prices }
}

/// The monsters that have warned of a move they make next round
fn warned_monsters(g: &GameState) -> Vec<String> {
    g.entities.iter().filter(|e| e.is_alive() && e.warned.is_some()).map(|e| e.id.clone()).collect()
}

/// Of the monsters that had `warned`, count those that have now made their move, and whether it hit
/// a dwarf. One that was stunned or killed first, or is still waiting, made none.
fn count_warned_moves(run: &mut Run, g: &GameState, warned: &[String], messages: &[GameMessage]) {
    for monster in g.entities.iter().filter(|e| warned.contains(&e.id) && e.is_alive() && e.warned.is_none() && !e.statuses.stunned) {
        let hit = messages.iter().any(|m| m.attacker_id.as_ref() == Some(&monster.id)
            && players(g).any(|p| m.target_id.as_ref() == Some(&p.id)));
        let (made, landed) = run.warned.entry(monster.display_name(&g.object_registry)).or_default();
        *made += 1;
        *landed += hit as u32;
    }
}

/// Count a blow (a step into a monster) and whether it was swung in a crowd, or a step the
/// item tactics chose
fn count_step(g: &GameState, run: &mut Run, id: &str, act: &Act) {
    let (&Act::Step(dx, dy), Some(me)) = (act, players(g).find(|e| e.id == id && e.is_alive())) else { return };
    let (Some(x), Some(y)) = (me.x.checked_add_signed(dx as isize), me.y.checked_add_signed(dy as isize)) else { return };
    let same = |tactic: Option<Act>| matches!(tactic, Some(Act::Step(a, b)) if (a, b) == (dx, dy));
    if g.entities.iter().any(|e| e.controller == EntityController::AI && e.is_alive() && (e.x, e.y) == (x, y)) {
        run.blows += 1;
        if monsters_around(g, me.x, me.y).count() >= 2 {
            run.crowd_blows += 1;
        }
    } else if same(kite(g, me, me.current_health * 100 < me.max_health * DRINK_BELOW_PERCENT)) {
        run.kite_steps += 1;
    } else if same(seek_crowd(g, me)) {
        run.crowd_steps += 1;
    }
}

/// The bot uses feature `feature`, and the run counts it: gold spent counts as gold found
fn use_feature(g: &mut GameState, run: &mut Run, id: &str, feature: usize, slot: usize) -> Vec<GameMessage> {
    let f = &g.features[feature];
    let kind = f.kind;
    let gold_paid = match kind {
        FeatureKind::Shop => f.items.get(slot).map_or(0, |i| i.price),
        FeatureKind::Gamble => f.price,
        FeatureKind::Dummy => f.items.get(slot).map_or(0, |i| i.price),
        FeatureKind::Shrine | FeatureKind::Anvil | FeatureKind::Wardrum => 0,
    };
    let held = |g: &GameState| players(g).find(|e| e.id == id).map_or(0, |e| e.items.values().sum::<u32>());
    let items_before = held(g);
    let messages = g.handle_command(&PlayerCommand::UseFeature { feature, slot }, id);
    if !messages.is_empty() {
        *run.used.entry(kind.object_type()).or_default() += 1;
        run.gold_earned += gold_paid;
        if kind == FeatureKind::Shop {
            run.bought += 1;
        }
        if kind == FeatureKind::Gamble && held(g) > items_before {
            run.gamble_wins += 1;
        }
    }
    messages
}

/// Where a stuck run stands, for SIM_DEBUG=1
fn stuck_report(g: &GameState) -> String {
    let mut s = format!("STUCK on depth {}, round {}, stairs {:?}\n", g.level, g.current_turn, g.stairs_position);
    for e in g.entities.iter().filter(|e| e.is_alive()) {
        let _ = writeln!(s, "  {:?} {} at ({}, {}) hp {}/{}", e.controller, e.id, e.x, e.y, e.current_health, e.max_health);
    }
    let _ = writeln!(s, "  closed chests {:?}", g.chests.iter().filter(|c| !c.is_open).map(|c| (c.x, c.y)).collect::<Vec<_>>());
    let _ = writeln!(s, "  loot {:?}", g.consumables.iter().map(|c| (c.x, c.y, c.object_id.as_str())).collect::<Vec<_>>());
    let _ = writeln!(s, "  features {:?}", g.features.iter().map(|f| (f.kind, f.x, f.y, f.spent)).collect::<Vec<_>>());
    for id in g.entities.iter().filter(|e| e.controller == EntityController::Player && e.is_alive()).map(|e| e.id.clone()) {
        let _ = writeln!(s, "  {id}: in fight {}, acted {}, choice {}", g.in_fight(&id), g.players_acted_this_turn.contains(&id),
            match use_skill(g, &id).or_else(|| choose_with(g, &id, true, &[], false)) {
                Some(Act::Step(dx, dy)) => format!("step {dx},{dy}"),
                Some(Act::Use(f, i)) => format!("use {i} at {f}"),
                Some(Act::Stairs) => "stairs".into(),
                Some(Act::Wait) => "wait".into(),
                Some(Act::Toss) => "toss".into(),
                Some(Act::Slam(dx, dy)) => format!("slam {dx},{dy}"),
                None => "none".into(),
            });
    }
    s
}

fn players(g: &GameState) -> impl Iterator<Item = &Entity> {
    g.entities.iter().filter(|e| e.controller == EntityController::Player)
}

fn party_snapshot(g: &GameState, depth: u32, rounds: u32, kills: u32) -> DepthEnd {
    let all: Vec<_> = players(g).collect();
    let alive: Vec<_> = all.iter().filter(|e| e.is_alive()).collect();
    let n = all.len().max(1) as f64;
    DepthEnd {
        depth,
        health_percent: if alive.is_empty() {
            0.0
        } else {
            alive.iter().map(|e| 100.0 * e.current_health as f64 / e.max_health.max(1) as f64).sum::<f64>() / alive.len() as f64
        },
        level: all.iter().map(|e| e.level as f64).sum::<f64>() / n,
        items: all.iter().map(|e| e.items.values().sum::<u32>() as f64).sum::<f64>() / n,
        rounds,
        kills,
    }
}

/// Something that changes whenever a bot does anything at all (moves, opens, buys)
fn fingerprint(g: &GameState) -> (Vec<(usize, usize)>, usize, usize, usize, usize) {
    (
        g.entities.iter().map(|e| (e.x, e.y)).collect(),
        g.consumables.len(),
        g.chests.iter().filter(|c| c.is_open).count(),
        g.features.iter().filter(|f| f.spent).count(),
        g.dungeon.brambles.len(),
    )
}

fn direction(dx: i32, dy: i32) -> Direction {
    match (dx, dy) {
        (0, -1) => Direction::Up,
        (0, 1) => Direction::Down,
        (-1, 0) => Direction::Left,
        _ => Direction::Right,
    }
}

fn step_command(dx: i32, dy: i32) -> PlayerCommand {
    match (dx, dy) {
        (0, -1) => PlayerCommand::MoveUp { exploring: false },
        (0, 1) => PlayerCommand::MoveDown { exploring: false },
        (-1, 0) => PlayerCommand::MoveLeft { exploring: false },
        _ => PlayerCommand::MoveRight { exploring: false },
    }
}

/// Add up what the messages from one action say happened
fn tally(run: &mut Run, g: &GameState, messages: &[GameMessage]) {
    let is_player = |id: &Option<String>| {
        id.as_deref().is_some_and(|id| g.entities.iter().any(|e| e.id == id && e.controller == EntityController::Player))
    };
    for m in messages {
        let effect = m.effect.as_deref();
        match effect {
            Some("spilled") => run.spills += 1,
            Some("canary") => run.canary_saves += 1,
            Some("heal") => run.item_heal += m.damage.unwrap_or(0) as u64,
            _ => {}
        }
        let Some(damage) = m.damage else { continue };
        if m.attacker_id.is_some() && matches!(effect, None | Some("landing" | "ram")) {
            // A blow (a toss's landing and a slam's ram are blows too)
            if is_player(&m.attacker_id) && !is_player(&m.target_id) {
                let key = if m.is_crit == Some(true) { "crit" } else { "blow" };
                *run.dealt.entry(key.into()).or_default() += damage as u64;
            } else if is_player(&m.target_id) {
                run.taken += damage as u64;
                if m.target_died == Some(true) {
                    run.killer = m.attacker.clone();
                }
            }
        } else if let Some(kind) = effect {
            if ["burn", "bleed", "blast", "zap", "thorns"].contains(&kind) && !is_player(&m.target_id) {
                *run.dealt.entry(kind.into()).or_default() += damage as u64;
            }
            // A dwarf can bleed out from a butcher's chop
            if kind == "bleed" && is_player(&m.target_id) && m.target_died == Some(true) {
                run.killer = Some("Bleeding".into());
            }
        } else if m.text.contains(" healed ") {
            run.potions += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------
// The bot

/// What `id` does next, or None if they're dead or can't do anything right now (they took
/// their fight move this round and wait for the others). `hurry`: stop hunting, go down.
fn choose(g: &GameState, id: &str, hurry: bool, opts: &Options) -> Option<Act> {
    let me = g.entities.iter().find(|e| e.id == id && e.is_alive())?;
    let sees_it = opts.miss_warnings == 0 || !items::roll(opts.miss_warnings as f32, 0);
    if sees_it && !(g.in_fight(id) && g.players_acted_this_turn.contains(id)) {
        // Out of the way of what a monster warned of comes first, unless we can stun it out of it
        if let Some(act) = stun_the_threat(g, me).filter(|_| !opts.no_skills).or_else(|| dodge(g, me)) {
            return Some(act);
        }
    }
    if !opts.no_skills {
        if let Some(skill) = use_skill(g, id) {
            return Some(skill);
        }
    }
    // Walk around potions we don't need yet; if that leaves nothing to do, walk over them
    choose_with(g, id, hurry, &opts.skip, true).or_else(|| choose_with(g, id, hurry, &opts.skip, false))
}

fn choose_with(g: &GameState, id: &str, hurry: bool, skip: &[FeatureKind], save_potions: bool) -> Option<Act> {
    let me = g.entities.iter().find(|e| e.id == id && e.is_alive())?;
    if g.in_fight(id) && g.players_acted_this_turn.contains(id) {
        return None;
    }
    let (px, py) = (me.x, me.y);
    let hurt = me.current_health * 100 < me.max_health * DRINK_BELOW_PERCENT;
    // A gardener with its shears stuck can't hit back, so it comes before the weakest
    let monsters: Vec<(usize, usize, u32)> = g.entities.iter()
        .filter(|e| e.controller == EntityController::AI && e.is_alive())
        .map(|e| (e.x, e.y, if e.jammed { 0 } else { e.current_health }))
        .collect();

    // Items that want the fight played a certain way
    if let Some(step) = kite(g, me, hurt).or_else(|| seek_crowd(g, me)).or_else(|| keep_a_way_out(g, me)) {
        return Some(step);
    }

    // In reach of a monster: hit the weakest one next to us
    if let Some(&(mx, my, _)) = monsters.iter()
        .filter(|&&(mx, my, _)| mx.abs_diff(px) + my.abs_diff(py) == 1)
        .min_by_key(|&&(_, _, hp)| hp)
    {
        return Some(Act::Step(mx as i32 - px as i32, my as i32 - py as i32));
    }

    // Standing next to a shop with enough gold, once the depth's other business is done
    let potions: HashSet<(usize, usize)> = g.consumables.iter()
        .filter(|c| c.amount == 0 && g.object_registry.get_object(&c.object_id).is_some_and(|o| o.healing_power.is_some()))
        .map(|c| (c.x, c.y))
        .collect();
    let nothing = HashSet::new();
    let paths = Paths::from(g, (px, py), if hurt || !save_potions { &nothing } else { &potions });

    let fighting = g.in_fight(id);
    let loot: Vec<(usize, usize)> = g.consumables.iter()
        .filter(|c| c.amount > 0 || g.object_registry.get_object(&c.object_id).and_then(items::stats).is_some())
        .map(|c| (c.x, c.y))
        .collect();
    let chests: Vec<(usize, usize)> = g.chests.iter().filter(|c| !c.is_open).map(|c| (c.x, c.y)).collect();
    let monster_spots: Vec<(usize, usize)> = monsters.iter().map(|&(x, y, _)| (x, y)).collect();

    // In a fight, the fight comes first: close in (the monsters come to us anyway)
    if fighting {
        if hurt {
            if let Some(step) = paths.toward(&potions.iter().copied().collect::<Vec<_>>(), 3) {
                return Some(step);
            }
        }
        if let Some(step) = paths.toward(&monster_spots, usize::MAX) {
            // Let a gardener come to us rather than meet it in a corridor
            let walks_into_it = matches!(step, Act::Step(dx, dy) if boxed_in(g, me, ((px as i32 + dx) as usize, (py as i32 + dy) as usize)));
            return Some(if walks_into_it { Act::Wait } else { step });
        }
        // Brambles in the way with no way round: cut through
        let brambles: Vec<(usize, usize)> = g.dungeon.brambles.iter().map(|b| (b.x, b.y)).collect();
        if let Some(cut) = paths.toward(&brambles, usize::MAX) {
            return Some(cut);
        }
        // Can't reach the monster that keeps us in the fight: any legal step uses the turn
        return paths.any_step();
    }

    if hurt {
        // The boss is dead and the depth below him heals everyone: leave the rest of the depth and go
        if let Some(stairs) = g.stairs_position.filter(|_| g.boss_name().is_some()) {
            // But not without what he dropped
            let spoils: Vec<_> = loot.iter().copied()
                .filter(|&(x, y)| x.abs_diff(stairs.0) + y.abs_diff(stairs.1) <= SPOILS_REACH)
                .collect();
            if let Some(step) = paths.toward(&spoils, usize::MAX) {
                return Some(step);
            }
            if (px, py) == stairs {
                return Some(Act::Stairs);
            }
            if let Some(step) = paths.toward(&[stairs], usize::MAX) {
                return Some(step);
            }
        }
        if let Some(step) = paths.toward(&potions.iter().copied().collect::<Vec<_>>(), usize::MAX) {
            return Some(step);
        }
    }
    if let Some(step) = paths.toward(&loot, usize::MAX) {
        return Some(step);
    }
    if !hurry {
        if let Some(step) = paths.toward(&chests, usize::MAX) {
            return Some(step);
        }
        // A cracked wall it has noticed: walking into it punches through
        let cracks: Vec<(usize, usize)> = g.dungeon.secrets.iter().map(|s| s.wall).filter(|&w| noticed(g, w)).collect();
        if let Some(step) = paths.toward(&cracks, usize::MAX) {
            return Some(step);
        }
        if let Some(step) = paths.toward(&crowds(g, me, &monster_spots), usize::MAX)
            .or_else(|| paths.toward(&monster_spots, usize::MAX))
        {
            return Some(step);
        }
    }
    // Room features, once the depth is clear: use one we stand next to, or walk to the nearest
    let usable: Vec<(usize, usize)> = g.features.iter().enumerate()
        .filter(|(_, f)| !skip.contains(&f.kind))
        .filter_map(|(i, f)| Some((i, feature_slot(g, f, me)?)))
        .collect();
    if let Some(&(feature, slot)) = usable.iter().find(|&&(i, _)| g.features[i].is_next_to(px, py)) {
        return Some(Act::Use(feature, slot));
    }
    let beside: Vec<(usize, usize)> = usable.iter()
        .flat_map(|&(i, _)| {
            let f = &g.features[i];
            DIRS.iter().filter_map(|&(dx, dy)| Some((f.x.checked_add_signed(dx as isize)?, f.y.checked_add_signed(dy as isize)?)))
        })
        .collect();
    if let Some(step) = paths.toward(&beside, usize::MAX) {
        return Some(step);
    }
    if let Some(stairs) = g.stairs_position {
        if (px, py) == stairs {
            return Some(Act::Stairs);
        }
        if let Some(step) = paths.toward(&[stairs], usize::MAX) {
            return Some(step);
        }
    }
    // Nothing left to do that we can reach (a hurried bot with no stairs: hunt after all)
    paths.toward(&monster_spots, usize::MAX).or_else(|| paths.toward(&chests, usize::MAX))
}

/// Whether the bot has noticed the cracked wall at `wall` on this depth: about
/// NOTICE_CRACKS_PERCENT of them. Fixed for each wall, so it doesn't change its mind between steps.
fn noticed(g: &GameState, wall: (usize, usize)) -> bool {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (wall, g.level).hash(&mut h);
    h.finish() % 100 < NOTICE_CRACKS_PERCENT
}

/// A skill worth using now, in a fight: a toss that lands among two or more monsters, or a
/// slam that stuns one. Out of a fight the bot just walks.
fn use_skill(g: &GameState, id: &str) -> Option<Act> {
    if !g.in_fight(id) {
        return None;
    }
    let idx = g.entities.iter().position(|e| e.id == id && e.is_alive())?;
    let me = &g.entities[idx];
    if me.skill == Some(Skill::Toss) && me.cooldowns.toss == 0 && g.toss_crowd(idx).is_some_and(|crowd| crowd >= 2) {
        return Some(Act::Toss);
    }
    if me.skill == Some(Skill::Slam) && me.cooldowns.slam == 0 {
        if let Some(&(dx, dy)) = DIRS.iter().find(|&&d| g.slam_would_stun(idx, d)) {
            return Some(Act::Slam(dx, dy));
        }
    }
    None
}

/// Pray only at this share of max health or more: the shrine takes 40% of current health
const PRAY_ABOVE_PERCENT: u32 = 75;
/// Beat a wardrum only at this share of max health or more: it brings a whole group at once
const DRUM_ABOVE_PERCENT: u32 = 60;
/// A copy in a stack is worth this much more than a lone one, to the bot
const STACK_BONUS: f64 = 1.5;

/// Living monsters within one square of (x, y), diagonals too: the ones that count as
/// "around you" for back to the wall
fn monsters_around(g: &GameState, x: usize, y: usize) -> impl Iterator<Item = &Entity> {
    g.entities.iter().filter(move |e| e.controller == EntityController::AI && e.is_alive()
        && e.x.abs_diff(x) <= 1 && e.y.abs_diff(y) <= 1)
}

/// (x, y) is floor nobody stands on
fn free(g: &GameState, x: usize, y: usize) -> bool {
    g.dungeon.is_walkable(x, y) && !g.entities.iter().any(|e| e.is_alive() && (e.x, e.y) == (x, y))
}

/// The free squares one step from (x, y), with the step that reaches each
fn free_steps(g: &GameState, x: usize, y: usize) -> impl Iterator<Item = ((usize, usize), (i32, i32))> + '_ {
    DIRS.iter().filter_map(move |&(dx, dy)| {
        let s = (x.checked_add_signed(dx as isize)?, y.checked_add_signed(dy as isize)?);
        free(g, s.0, s.1).then_some((s, (dx, dy)))
    })
}

/// Whether a brass gardener ready to charge could do it down a row that (x, y) offers `me` no way
/// out of: a corridor, or a gap between two others
fn boxed_in(g: &GameState, me: &Entity, (x, y): (usize, usize)) -> bool {
    let cuts = |e: &Entity| g.object_registry.get_object(&e.object_id).is_some_and(|o| o.cut_cooldown.is_some());
    let ready = |e: &&Entity| e.is_alive() && !e.asleep && !e.jammed && e.warned.is_none() && e.cooldowns.special == 0;
    g.entities.iter().filter(ready).filter(|e| cuts(e)).any(|e| {
        let gap = (e.x.abs_diff(x), e.y.abs_diff(y));
        let in_line = (gap.0 == 0) != (gap.1 == 0) && gap.0 + gap.1 <= AGGRO_RANGE;
        let sides = if gap.0 == 0 { [(x.wrapping_sub(1), y), (x + 1, y)] } else { [(x, y.wrapping_sub(1)), (x, y + 1)] };
        in_line
            && squares_between((e.x, e.y), (x, y)).into_iter().all(|(x, y)| g.dungeon.is_open(x, y))
            && !sides.into_iter().any(|side| side == (me.x, me.y) || free(g, side.0, side.1))
    })
}

/// Where a gardener's charge would leave us nowhere to go, one step to where it wouldn't
fn keep_a_way_out(g: &GameState, me: &Entity) -> Option<Act> {
    if !boxed_in(g, me, (me.x, me.y)) {
        return None;
    }
    free_steps(g, me.x, me.y)
        .filter(|&(s, _)| !boxed_in(g, me, s))
        .min_by_key(|&((x, y), _)| monsters_around(g, x, y).count())
        .map(|(_, (dx, dy))| Act::Step(dx, dy))
}

/// Whether the move this monster warned of will hit whoever stands at (x, y)
fn will_hit(monster: &Entity, (x, y): (usize, usize)) -> bool {
    monster.is_alive() && match &monster.warned {
        Some(Warning::Sweep { squares } | Warning::Cut { squares } | Warning::Charge { squares }) => squares.contains(&(x, y)),
        Some(Warning::Rage) => monster.x.abs_diff(x) + monster.y.abs_diff(y) == 1,
        None => false,
    }
}

/// Slam into the monster that's about to hit us, if that stuns it: it forgets its move. Only if it's
/// the only one that will: a slam ends right beside it.
fn stun_the_threat(g: &GameState, me: &Entity) -> Option<Act> {
    if me.skill != Some(Skill::Slam) || me.cooldowns.slam > 0 || !g.in_fight(&me.id) {
        return None;
    }
    let mut threats = g.entities.iter().filter(|e| will_hit(e, (me.x, me.y)));
    let (threat, None) = (threats.next()?, threats.next()) else { return None };
    let idx = g.entities.iter().position(|e| e.id == me.id)?;
    let gap = |e: &Entity| (e.x as i32 - me.x as i32, e.y as i32 - me.y as i32);
    let along = |(gx, gy): (i32, i32), (dx, dy): (i32, i32)| gx * dy == gy * dx && gx * dx + gy * dy > 0;
    DIRS.iter()
        .find(|&&d| along(gap(threat), d) && g.slam_would_stun(idx, d)
            // Nobody stands between us, or they'd take the slam instead
            && !g.entities.iter().any(|e| e.is_alive() && e.id != threat.id && along(gap(e), d)
                && gap(e).0.abs() + gap(e).1.abs() < gap(threat).0.abs() + gap(threat).1.abs()))
        .map(|&(dx, dy)| Act::Slam(dx, dy))
}

/// Step off the marks of a corrupt tree, a brass gardener or the Warchief, or away from a raging werewolf next to
/// us, onto a square none of them will hit. None if nothing is coming or there's nowhere to go: then we may as well swing.
fn dodge(g: &GameState, me: &Entity) -> Option<Act> {
    let hit_at = |x: usize, y: usize| g.entities.iter().any(|e| will_hit(e, (x, y)));
    if !hit_at(me.x, me.y) {
        return None;
    }
    free_steps(g, me.x, me.y)
        .filter(|&((x, y), _)| !hit_at(x, y))
        .min_by_key(|&((x, y), _)| monsters_around(g, x, y).count())
        .map(|(_, (dx, dy))| Act::Step(dx, dy))
}

/// The smoking sleepers light the square you step off. With a monster next to us that isn't
/// burning yet, step away so it follows over the flames, unless it's faster than us (it
/// would get free blows), it throws (it stays put and throws at our back), or we're hurt. Steps
/// to a free square no monster is next to.
fn kite(g: &GameState, me: &Entity, hurt: bool) -> Option<Act> {
    items::held(me, &g.object_registry, items::Effect::FireTrail)?;
    if hurt {
        return None;
    }
    let around: Vec<_> = monsters_around(g, me.x, me.y).collect();
    let unlit = around.iter().any(|m| m.statuses.burn.is_none());
    let throws = around.iter().any(|m| g.object_registry.get_object(&m.object_id).and_then(|o| o.ranged_reach).is_some());
    if !unlit || throws || around.iter().any(|m| m.effective_speed() > me.effective_speed()) {
        return None;
    }
    let nearest = |(x, y): (usize, usize)| g.entities.iter()
        .filter(|e| e.controller == EntityController::AI && e.is_alive())
        .map(|e| e.x.abs_diff(x) + e.y.abs_diff(y))
        .min()
        .unwrap_or(usize::MAX);
    free_steps(g, me.x, me.y)
        .filter(|&(s, _)| monsters_around(g, s.0, s.1).next().is_none())
        .max_by_key(|&(s, _)| nearest(s))
        .map(|(_, (dx, dy))| Act::Step(dx, dy))
}

/// With back to the wall, hunt monsters that have company within 3 squares first, so the
/// fight starts with a crowd. Empty without the item.
fn crowds(g: &GameState, me: &Entity, spots: &[(usize, usize)]) -> Vec<(usize, usize)> {
    if items::held(me, &g.object_registry, items::Effect::Surrounded).is_none() {
        return Vec::new();
    }
    spots.iter().copied()
        .filter(|&(x, y)| spots.iter().any(|&(ox, oy)| (ox, oy) != (x, y) && ox.abs_diff(x) + oy.abs_diff(y) <= 3))
        .collect()
}

/// Back to the wall pays only with 2 or more monsters around us. Fighting fewer than that in
/// a corridor or a doorway while more are coming, step out to where there's more open floor
/// around us, so they can gather.
fn seek_crowd(g: &GameState, me: &Entity) -> Option<Act> {
    items::held(me, &g.object_registry, items::Effect::Surrounded)?;
    let around = monsters_around(g, me.x, me.y).count();
    let coming = g.entities.iter().filter(|e| e.controller == EntityController::AI && e.is_alive() && !e.asleep)
        .filter(|e| e.x.abs_diff(me.x).max(e.y.abs_diff(me.y)) > 1 && e.x.abs_diff(me.x) + e.y.abs_diff(me.y) <= 5)
        .count();
    if around >= 2 || around + coming < 2 {
        return None;
    }
    let open = |x: usize, y: usize| (x.saturating_sub(1)..=x + 1)
        .flat_map(|nx| (y.saturating_sub(1)..=y + 1).map(move |ny| (nx, ny)))
        .filter(|&(nx, ny)| (nx, ny) != (x, y) && g.dungeon.is_walkable(nx, ny))
        .count();
    let here = open(me.x, me.y);
    if here >= 6 {
        return None;
    }
    free_steps(g, me.x, me.y)
        .map(|(s, step)| (open(s.0, s.1), step))
        .filter(|&(n, _)| n > here)
        .max_by_key(|&(n, _)| n)
        .map(|(_, (dx, dy))| Act::Step(dx, dy))
}

/// Whether the bot wants to use feature `f` now, and which slot. Like a careful player:
/// - vending machine: the dearest item it can afford
/// - gambling machine: pull while an item from it costs, on average, no more than one from a
///   vending machine (its price doubles each time)
/// - shrine: pray only when nearly healthy, since it costs a share of current health
/// - wardrum: beat it only when healthy enough for a whole group (every monster in reach is
///   dead by then: the bot fights before it shops)
/// - anvil: trade only for an item clearly worth more than what the anvil may take (see
///   `worth`), counting the stacks it may break
/// - training dummy: learn its skill with none yet; alone, swap Toss for Slam, since a toss
///   needs a crowd next to you that a lone dwarf rarely has
fn feature_slot(g: &GameState, f: &crate::feature::Feature, me: &Entity) -> Option<usize> {
    if f.spent {
        return None;
    }
    match f.kind {
        FeatureKind::Shop => f.items.iter().enumerate()
            .filter(|(_, i)| i.price <= me.gold)
            .max_by_key(|(_, i)| i.price)
            .map(|(slot, _)| slot),
        FeatureKind::Gamble => {
            let win = g.room_features.gamble_win_percent.max(1);
            (f.price <= me.gold && f.price * 100 / win <= mean_item_price(g)).then_some(0)
        }
        FeatureKind::Shrine => (me.current_health * 100 >= me.max_health * PRAY_ABOVE_PERCENT).then_some(0),
        FeatureKind::Wardrum => (me.current_health * 100 >= me.max_health * DRUM_ABOVE_PERCENT).then_some(0),
        FeatureKind::Anvil => f.items.iter().enumerate()
            .filter_map(|(slot, offer)| {
                // The anvil takes one of the other kinds we hold, each as likely; a copy taken
                // from a stack costs the stack too
                let held = |id: &str| me.items.get(id).copied().unwrap_or(0);
                let in_stack = |id: &str, n: u32| worth(g, id) * if n > 1 { STACK_BONUS } else { 1.0 };
                let others: Vec<f64> = me.items.iter()
                    .filter(|(id, n)| **id != offer.object_id && **n > 0)
                    .map(|(id, n)| in_stack(id, *n))
                    .collect();
                if others.is_empty() {
                    return None;
                }
                let may_lose = others.iter().sum::<f64>() / others.len() as f64;
                let gain = in_stack(&offer.object_id, held(&offer.object_id) + 1);
                (gain >= may_lose + 1.0).then_some((slot, gain))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(slot, _)| slot),
        FeatureKind::Dummy => {
            let offer = f.items.first()?;
            let teaches = Skill::from_id(&offer.object_id)?;
            let alone = players(g).count() == 1;
            let wanted = match me.skill {
                None => true,
                Some(Skill::Toss) => alone && teaches == Skill::Slam,
                Some(Skill::Slam) => false,
            };
            (wanted && offer.price <= me.gold).then_some(0)
        }
    }
}

/// What an item costs at a vending machine, on average over all the items
fn mean_item_price(g: &GameState) -> u32 {
    let prices: Vec<u32> = g.object_registry.get_all_objects().into_iter()
        .filter(|o| items::in_play(o))
        .filter_map(|o| o.price)
        .collect();
    prices.iter().sum::<u32>() / prices.len().max(1) as u32
}

/// How much the bot values an item, roughly: by rarity, and a gold item at half a common (the
/// bot has little to spend gold on)
fn worth(g: &GameState, id: &str) -> f64 {
    let Some(stats) = g.object_registry.get_object(id).and_then(items::stats) else { return 0.0 };
    if stats.effect == items::Effect::GoldOnKill {
        return 0.5;
    }
    match stats.rarity {
        items::Rarity::Common => 1.0,
        items::Rarity::Uncommon => 2.0,
        items::Rarity::Rare => 3.0,
    }
}

/// Shortest walks from one square to every square it can reach, walking around walls, closed
/// chests, shops, everyone else and `avoid`. A blocked square (a monster, a chest) counts as
/// reached when a square next to it is: you bump into it from there.
struct Paths {
    width: usize,
    from: (usize, usize),
    /// For each reached walkable square: how far, and which first step leads there
    seen: Vec<Option<(usize, (i32, i32))>>,
}

const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

impl Paths {
    fn from(g: &GameState, from: (usize, usize), avoid: &HashSet<(usize, usize)>) -> Self {
        let (w, h) = (g.dungeon.width, g.dungeon.height);
        let mut occupied = vec![false; w * h];
        for e in g.entities.iter().filter(|e| e.is_alive()) {
            if e.x < w && e.y < h {
                occupied[e.y * w + e.x] = true;
            }
        }
        let mut seen: Vec<Option<(usize, (i32, i32))>> = vec![None; w * h];
        seen[from.1 * w + from.0] = Some((0, (0, 0)));
        let mut queue = VecDeque::from([from]);
        while let Some((x, y)) = queue.pop_front() {
            let (d, first) = seen[y * w + x].unwrap();
            for (dx, dy) in DIRS {
                let (Some(nx), Some(ny)) = (x.checked_add_signed(dx as isize), y.checked_add_signed(dy as isize)) else { continue };
                if nx >= w || ny >= h || seen[ny * w + nx].is_some() {
                    continue;
                }
                if !g.dungeon.is_walkable(nx, ny) || occupied[ny * w + nx] || avoid.contains(&(nx, ny)) {
                    continue;
                }
                seen[ny * w + nx] = Some((d + 1, if d == 0 { (dx, dy) } else { first }));
                queue.push_back((nx, ny));
            }
        }
        Paths { width: w, from, seen }
    }

    /// The first step toward the nearest of `targets` no more than `max` steps away
    fn toward(&self, targets: &[(usize, usize)], max: usize) -> Option<Act> {
        let mut best: Option<(usize, (i32, i32))> = None;
        for &(tx, ty) in targets {
            if (tx, ty) == self.from {
                continue;
            }
            let reach = self.at(tx, ty).or_else(|| {
                // Not walkable itself: reach it by bumping in from a neighbour
                DIRS.iter()
                    .filter_map(|&(dx, dy)| {
                        let (nx, ny) = (tx.checked_add_signed(-dx as isize)?, ty.checked_add_signed(-dy as isize)?);
                        let (d, first) = if (nx, ny) == self.from { (0, (dx, dy)) } else { self.at(nx, ny)? };
                        Some((d + 1, first))
                    })
                    .min_by_key(|&(d, _)| d)
            });
            if let Some((d, first)) = reach {
                if d <= max && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, first));
                }
            }
        }
        best.map(|(_, (dx, dy))| Act::Step(dx, dy))
    }

    fn at(&self, x: usize, y: usize) -> Option<(usize, (i32, i32))> {
        let i = y.checked_mul(self.width)?.checked_add(x)?;
        self.seen.get(i).copied().flatten().filter(|&(d, _)| d > 0)
    }

    /// Any step at all onto a square we can walk to
    fn any_step(&self) -> Option<Act> {
        let (x, y) = self.from;
        DIRS.iter()
            .find(|&&(dx, dy)| {
                let (Some(nx), Some(ny)) = (x.checked_add_signed(dx as isize), y.checked_add_signed(dy as isize)) else { return false };
                self.at(nx, ny).is_some()
            })
            .map(|&(dx, dy)| Act::Step(dx, dy))
    }
}

// ---------------------------------------------------------------------------------------
// The report

fn pct(n: usize, of: usize) -> f64 {
    100.0 * n as f64 / of.max(1) as f64
}

fn mean(xs: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = xs.fold((0.0, 0usize), |(s, n), x| (s + x, n + 1));
    if n == 0 { 0.0 } else { sum / n as f64 }
}

fn report(runs: &[Run], opts: &Options, config: &GameConfig, secs: f64) -> String {
    let mut out = String::new();
    let n = runs.len();
    let wins = runs.iter().filter(|r| r.won).count();
    let timeouts = runs.iter().filter(|r| r.timed_out).count();
    let p = wins as f64 / n.max(1) as f64;
    let margin = 196.0 * (p * (1.0 - p) / n.max(1) as f64).sqrt();
    let final_depth = opts.goal.map(|below| below - 1)
        .or(config.levels.iter().map(|l| l.level_number).max())
        .unwrap_or(1);

    let _ = writeln!(out, "{n} runs, {} player(s){}{} in {secs:.1}s",
        opts.players,
        opts.from.as_ref().map_or(String::new(), |f| format!(", starting from {f}")),
        if opts.give.is_empty() { String::new() } else {
            format!(", starting with {}", opts.give.iter().map(|(i, c)| format!("{c}x {i}")).collect::<Vec<_>>().join(", "))
        });
    let _ = writeln!(out, "\nOutcome");
    let _ = writeln!(out, "  won              {:5.1}%  (± {margin:.1})", 100.0 * p);
    let first_depth = runs.iter().filter_map(|r| r.depths.first()).map(|e| e.depth).min().unwrap_or(1);
    for d in first_depth..=final_depth {
        let died = runs.iter().filter(|r| !r.won && !r.timed_out && r.depth == d).count();
        let _ = writeln!(out, "  died on depth {d}  {:5.1}%", pct(died, n));
    }
    if timeouts > 0 {
        let _ = writeln!(out, "  bot got stuck    {:5.1}%", pct(timeouts, n));
    }

    let _ = writeln!(out, "\nLeaving each depth (runs that got that far; the last row is where runs ended)");
    let _ = writeln!(out, "  depth  runs   health  level  items  rounds  kills");
    for d in 1..=final_depth {
        let left: Vec<&DepthEnd> = runs.iter()
            .filter_map(|r| r.depths.iter().find(|e| e.depth == d && (r.depth > d || r.won)))
            .collect();
        if left.is_empty() {
            continue;
        }
        let _ = writeln!(out, "  {d:5}  {:5}  {:5.0}%  {:5.1}  {:5.1}  {:6.0}  {:5.1}",
            left.len(),
            mean(left.iter().map(|e| e.health_percent)),
            mean(left.iter().map(|e| e.level)),
            mean(left.iter().map(|e| e.items)),
            mean(left.iter().map(|e| e.rounds as f64)),
            mean(left.iter().map(|e| e.kills as f64)));
    }

    let registry = GameObjectRegistry::load_from_config(config);
    let _ = write!(out, "{}", economy_report(runs, &registry, final_depth));

    let total: u64 = runs.iter().flat_map(|r| r.dealt.values()).sum();
    let mut by_source: BTreeMap<&str, u64> = BTreeMap::new();
    for r in runs {
        for (k, v) in &r.dealt {
            *by_source.entry(k).or_default() += v;
        }
    }
    let mut sources: Vec<_> = by_source.into_iter().collect();
    sources.sort_by(|a, b| b.1.cmp(&a.1));
    let _ = writeln!(out, "\nDamage the dwarves dealt, by source (blows include item bonuses)");
    for (k, v) in sources {
        let _ = writeln!(out, "  {k:8} {:5.1}%", 100.0 * v as f64 / total.max(1) as f64);
    }

    let per = |f: &dyn Fn(&Run) -> f64| mean(runs.iter().map(f));
    let _ = writeln!(out, "\nPer run");
    let _ = writeln!(out, "  rounds {:.0}, kills {:.1}, damage taken {:.0}", per(&|r| r.rounds as f64), per(&|r| r.kills as f64), per(&|r| r.taken as f64));
    let _ = writeln!(out, "  potions drunk {:.1}, healed by items {:.0}, blows spilled {:.1}, canary saves {:.2}",
        per(&|r| r.potions as f64), per(&|r| r.item_heal as f64), per(&|r| r.spills as f64), per(&|r| r.canary_saves as f64));
    let _ = writeln!(out, "  gold found {:.0}, items bought {:.2}, items held at the end {:.1}",
        per(&|r| r.gold_earned as f64), per(&|r| r.bought as f64), per(&|r| r.items.values().sum::<u32>() as f64));
    let blows: u32 = runs.iter().map(|r| r.blows).sum();
    let _ = writeln!(out, "  blows {:.0}, {:.1}% of them with 2+ monsters around; kiting steps {:.1}, steps into the open {:.1}",
        per(&|r| r.blows as f64), pct(runs.iter().map(|r| r.crowd_blows as usize).sum(), blows as usize),
        per(&|r| r.kite_steps as f64), per(&|r| r.crowd_steps as f64));
    let (there, opened) = (runs.iter().map(|r| r.secrets_there as usize).sum(), runs.iter().map(|r| r.secrets_opened as usize).sum());
    let _ = writeln!(out, "  hidden alcoves opened on the depths left by the stairs: {:.0}% ({:.1} of {:.1} a run)",
        pct(opened, there), per(&|r| r.secrets_opened as f64), per(&|r| r.secrets_there as f64));
    let _ = writeln!(out, "  tosses {:.1}, slams {:.1}{}", per(&|r| r.tosses as f64), per(&|r| r.slams as f64),
        if opts.no_skills { " (skills off)" } else { "" });
    let used = |kind: &str| per(&|r| r.used.get(kind).copied().unwrap_or(0) as f64);
    let _ = writeln!(out, "  gambling pulls {:.2} (items won {:.2}), prayers {:.2}, anvil trades {:.2}, skills learned {:.2}, wardrums beaten {:.2}{}",
        used("gamble"), per(&|r| r.gamble_wins as f64), used("shrine"), used("anvil"), used("dummy"), used("wardrum"),
        if opts.skip.is_empty() { String::new() } else {
            format!(" (skipping {})", opts.skip.iter().map(|k| k.object_type()).collect::<Vec<_>>().join(", "))
        });

    let mut warned: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
    for (name, (made, landed)) in runs.iter().flat_map(|r| &r.warned) {
        let all = warned.entry(name).or_default();
        *all = (all.0 + made, all.1 + landed);
    }
    if !warned.is_empty() {
        let _ = writeln!(out, "\nMoves monsters warned of and made (a run), and how many hit a dwarf");
    }
    for (name, (made, landed)) in warned {
        let _ = writeln!(out, "  {name:16} {:5.2}  {:3.0}%", made as f64 / n as f64, pct(landed as usize, made as usize));
    }
    let mut killers: BTreeMap<String, usize> = BTreeMap::new();
    for r in runs.iter().filter(|r| !r.won && !r.timed_out) {
        *killers.entry(r.killer.clone().unwrap_or_else(|| "something else".into())).or_default() += 1;
    }
    if !killers.is_empty() {
        let deaths = killers.values().sum::<usize>();
        let mut k: Vec<_> = killers.into_iter().collect();
        k.sort_by(|a, b| b.1.cmp(&a.1));
        let _ = writeln!(out, "\nWhat killed the party");
        for (name, c) in k {
            let _ = writeln!(out, "  {name:16} {:5.1}%", pct(c, deaths));
        }
    }

    // Win rate by item held at the end, for items in at least 30 runs
    let mut item_rows: Vec<(String, usize, f64, f64)> = Vec::new();
    for obj in registry.get_all_objects().into_iter().filter(|o| items::stats(o).is_some()) {
        let with: Vec<&Run> = runs.iter().filter(|r| r.items.contains_key(&obj.id)).collect();
        if with.len() >= 30 {
            let win = pct(with.iter().filter(|r| r.won).count(), with.len());
            let copies = mean(with.iter().map(|r| r.items[&obj.id] as f64));
            item_rows.push((obj.name.clone(), with.len(), win, copies));
        }
    }
    if !item_rows.is_empty() {
        item_rows.sort_by(|a, b| b.2.total_cmp(&a.2));
        let _ = writeln!(out, "\nWin rate of runs that ended holding the item (a hint, not proof: runs that");
        let _ = writeln!(out, "go deeper find more items; use --give to measure an item properly)");
        let _ = writeln!(out, "  {:20} {:>5}  {:>5}  {:>6}", "item", "runs", "won", "copies");
        for (name, c, win, copies) in item_rows {
            let _ = writeln!(out, "  {name:20} {c:5}  {win:4.0}%  {copies:6.1}");
        }
    }
    out
}

/// How much of each depth the gold buys (see `Economy`), and what one more prospector's pan
/// adds to that: a nugget for every kill on the depth, out of the runs that cleared it
fn economy_report(runs: &[Run], registry: &GameObjectRegistry, final_depth: u32) -> String {
    let mut out = String::new();
    let pan = registry.get_all_objects().into_iter()
        .filter_map(items::stats)
        .find(|s| s.effect == items::Effect::GoldOnKill)
        .map_or(0.0, |s| s.per_stack.unwrap_or(s.amount) as f64);
    let _ = writeln!(out, "\nGold on each depth, on arrival (without the pan), against the price of buying everything once");
    let _ = writeln!(out, "  (an item from each vending machine, {PRICED_PULLS} gambling pulls each, each dummy's skill)");
    let _ = writeln!(out, "  depth  gold  prices  can buy  one more pan");
    for d in 1..=final_depth {
        let here: Vec<&Economy> = runs.iter().flat_map(|r| r.economy.iter().filter(|e| e.depth == d)).collect();
        if here.is_empty() {
            continue;
        }
        let gold = mean(here.iter().map(|e| e.gold));
        let prices = mean(here.iter().map(|e| e.prices));
        let kills = mean(runs.iter()
            .filter_map(|r| r.depths.iter().find(|e| e.depth == d && (r.depth > d || r.won)))
            .map(|e| e.kills as f64));
        let share = |g: f64| 100.0 * g / prices.max(1.0);
        let _ = writeln!(out, "  {d:5}  {gold:4.0}  {prices:6.0}  {:6.0}%  {:+10.0}%", share(gold), share(kills * pan));
    }
    out
}

fn csv(runs: &[Run], config: &GameConfig) -> String {
    let registry = GameObjectRegistry::load_from_config(config);
    let item_ids: Vec<String> = registry.get_all_objects().into_iter()
        .filter(|o| items::stats(o).is_some())
        .map(|o| o.id.clone())
        .collect();
    let sources = ["blow", "crit", "burn", "bleed", "blast", "zap", "thorns"];
    let mut out = String::from("won,timed_out,depth,rounds,kills,taken,potions,item_heal,spills,canary_saves,gold,bought,killer");
    for s in sources {
        let _ = write!(out, ",dealt_{s}");
    }
    let depths: Vec<u32> = config.levels.iter().map(|l| l.level_number).collect();
    for d in &depths {
        let _ = write!(out, ",d{d}_health,d{d}_level,d{d}_items,d{d}_rounds");
    }
    for id in &item_ids {
        let _ = write!(out, ",{id}");
    }
    out.push('\n');
    for r in runs {
        let _ = write!(out, "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.won, r.timed_out, r.depth, r.rounds, r.kills, r.taken, r.potions, r.item_heal, r.spills,
            r.canary_saves, r.gold_earned, r.bought, r.killer.clone().unwrap_or_default());
        for s in sources {
            let _ = write!(out, ",{}", r.dealt.get(s).copied().unwrap_or(0));
        }
        for &d in &depths {
            match r.depths.iter().find(|e| e.depth == d) {
                Some(e) => { let _ = write!(out, ",{:.0},{:.1},{:.1},{}", e.health_percent, e.level, e.items, e.rounds); }
                None => out.push_str(",,,,"),
            }
        }
        for id in &item_ids {
            let _ = write!(out, ",{}", r.items.get(id).copied().unwrap_or(0));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everyone we keep from one depth to try the next with
    const SAVED: [&str; 6] = [
        "sim/depth_4_solo.jsonl", "sim/depth_4_pair.jsonl",
        "sim/depth_5_solo.jsonl", "sim/depth_5_pair.jsonl",
        "sim/depth_6_solo.jsonl", "sim/depth_6_pair.jsonl",
    ];

    fn options(args: &[&str]) -> Options {
        Options::parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()).unwrap()
    }

    fn real_config() -> GameConfig {
        GameConfig::load("game_config.toml").unwrap()
    }

    #[test]
    fn saved_dwarves_start_on_the_depth_they_got_to_as_they_were() {
        for path in SAVED {
            let parties = Party::load(path).unwrap();
            let party = parties.iter().find(|p| p.dwarves.iter().all(|d| d.is_alive())).unwrap();
            let g = new_game(&real_config(), &options(&[]), Some(party));

            assert!(path.contains(&format!("depth_{}", g.level)), "{path} starts on depth {}", g.level);
            assert_eq!(players(&g).count(), party.dwarves.len());
            for (now, saved) in players(&g).zip(&party.dwarves) {
                let stats = |e: &Entity| (e.level, e.xp, e.attack, e.max_health, e.current_health, e.gold, e.skill, e.items.clone());
                assert_eq!(stats(now), stats(saved));
            }
            assert!(g.entities.iter().any(|e| e.controller == EntityController::AI), "monsters wait for them");
        }
    }

    #[test]
    fn saving_winners_aims_for_the_first_boss_below_where_they_start() {
        let two_bosses = || {
            let mut config = real_config();
            config.levels.iter_mut().find(|l| l.level_number == 4).unwrap().boss = Some("orc_warchief".into());
            config
        };
        assert_eq!(with_a_depth_to_reach(two_bosses(), 1).unwrap().1, 4);
        let (longer, goal) = with_a_depth_to_reach(two_bosses(), 4).unwrap();
        assert_eq!(goal, 5, "not depth 4, where they already are");
        assert!(longer.levels.iter().any(|l| l.level_number == 5 && l.boss.is_none()));
    }

    #[test]
    fn with_no_boss_left_saving_winners_aims_for_the_next_depth() {
        assert_eq!(with_a_depth_to_reach(real_config(), 4).unwrap().1, 5);
        let mut config = real_config();
        config.levels.retain(|l| l.level_number <= 4);
        let (longer, goal) = with_a_depth_to_reach(config, 4).unwrap();
        assert_eq!(goal, 5);
        assert!(longer.levels.iter().any(|l| l.level_number == 5), "somewhere to arrive");
        assert!(with_a_depth_to_reach(real_config(), 40).is_none());
    }

    #[test]
    fn every_item_the_saved_dwarves_carry_is_still_in_the_game() {
        let registry = GameObjectRegistry::load_from_config(&GameConfig::load("game_config.toml").unwrap());
        for path in SAVED {
            for id in Party::load(path).unwrap().iter().flat_map(|p| &p.dwarves).flat_map(|d| d.items.keys()) {
                assert!(registry.get_object(id).and_then(items::stats).is_some(), "{path} has {id}: save the dwarves again");
            }
        }
    }

    /// A bot alone with a brass gardener that has its charge ready, on bare floor 9 squares by 5
    /// with a corridor off its left side at y = 3, both `at` where they're put
    fn duel(bot: (usize, usize), gardener: (usize, usize)) -> GameState {
        let mut g = new_game(&real_config(), &options(&[]), None);
        g.entities.retain(|e| e.controller == EntityController::Player);
        (g.chests, g.consumables, g.features) = Default::default();
        g.dungeon.blocked.clear();
        g.dungeon.brambles.clear();
        for (y, row) in g.dungeon.tiles.iter_mut().enumerate() {
            for (x, tile) in row.iter_mut().enumerate() {
                tile.walkable = (10..19).contains(&x) && (1..6).contains(&y) || (1..10).contains(&x) && y == 3;
            }
        }
        (g.entities[0].x, g.entities[0].y) = bot;
        let object = g.object_registry.get_object("brass_gardener").unwrap().clone();
        g.entities.push(Entity::from_object(&object, "gardener".into(), gardener.0, gardener.1, EntityController::AI));
        g
    }

    fn step_of(g: &GameState) -> Option<(i32, i32)> {
        match choose(g, "bot0", false, &options(&[])) {
            Some(Act::Step(dx, dy)) => Some((dx, dy)),
            _ => None,
        }
    }

    #[test]
    fn a_bot_steps_sideways_out_of_a_brass_gardeners_row() {
        let mut g = duel((14, 3), (16, 3));
        g.entities[1].warned = Some(Warning::Cut { squares: (10..16).rev().map(|x| (x, 3)).collect() });
        assert!(matches!(step_of(&g), Some((0, 1 | -1))), "not along the row");
    }

    #[test]
    fn a_bot_who_can_slam_stuns_the_gardener_before_it_charges() {
        let mut g = duel((14, 3), (16, 3));
        g.entities[1].warned = Some(Warning::Cut { squares: (10..16).rev().map(|x| (x, 3)).collect() });
        g.entities[0].skill = Some(Skill::Slam);
        assert!(matches!(choose(&g, "bot0", false, &options(&[])), Some(Act::Slam(1, 0))));
    }

    #[test]
    fn a_bot_steps_away_from_a_raging_pack_and_not_from_one_wolf_to_the_next() {
        let mut g = duel((14, 3), (15, 3));
        let wolf = g.object_registry.get_object("werewolf").unwrap().clone();
        for (i, (x, y)) in [(13, 2), (13, 4), (14, 5)].into_iter().enumerate() {
            g.entities.push(Entity::from_object(&wolf, format!("wolf{i}"), x, y, EntityController::AI));
        }
        for wolf in &mut g.entities[1..] {
            wolf.warned = Some(Warning::Rage);
        }
        assert_eq!(step_of(&g), Some((1, 0)), "a wolf waits beside every square we could go to, so we may as well swing");
        g.entities.pop();
        g.entities.pop();
        assert_eq!(step_of(&g), Some((0, 1)), "the one side no wolf reaches");
    }

    #[test]
    fn a_bot_does_not_meet_a_brass_gardener_in_a_corridor() {
        let g = duel((9, 3), (13, 3));
        assert_eq!(step_of(&g), Some((1, 0)), "out onto the floor, where there's a way aside");
        let g = duel((10, 3), (6, 3));
        assert!(matches!(choose(&g, "bot0", false, &options(&[])), Some(Act::Wait)), "it can come to us");
    }

    #[test]
    fn a_bot_goes_for_a_brass_gardener_while_its_shears_are_stuck() {
        let mut g = duel((14, 3), (15, 3));
        let hound = g.object_registry.get_object("hound").unwrap().clone();
        g.entities.push(Entity::from_object(&hound, "hound".into(), 13, 3, EntityController::AI));
        assert_eq!(step_of(&g), Some((-1, 0)), "the weaker one first");
        g.entities[1].jammed = true;
        assert_eq!(step_of(&g), Some((1, 0)));
    }

    #[test]
    fn a_hurt_bot_goes_straight_down_once_the_boss_is_dead_and_a_healthy_one_clears_up_first() {
        let opts = options(&[]);
        for (health_percent, goes_down) in [(30, true), (100, false)] {
            let mut g = new_game(&real_config(), &opts, None);
            g.descend(None);
            g.descend(None);
            g.entities.retain(|e| e.controller == EntityController::Player);  // the boss too
            let me = &mut g.entities[0];
            me.current_health = me.max_health * health_percent / 100;
            g.consumables.clear();
            // Standing on the stairs, with the depth's chests still closed
            g.stairs_position = Some((me.x, me.y));
            assert!(g.chests.iter().any(|c| !c.is_open));

            let act = choose(&g, "bot0", false, &opts);
            assert_eq!(matches!(act, Some(Act::Stairs)), goes_down, "at {health_percent}% health");
        }
    }
}
