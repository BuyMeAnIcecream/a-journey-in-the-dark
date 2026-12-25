//! Records every run, so we can see how people really play: where they die, what they buy,
//! how long a depth takes, when they give up. Each run is one gzipped file of JSON lines in
//! RUNS_DIR: the full state after every change (the same update the players got), every
//! command with who sent it, and who came and went, each with the milliseconds since the run
//! began. That is enough to replay a run step by step. With RUNS_DIR unset nothing is recorded.
//! The README's "Run recordings" section has the format and how to download them.
//!
//! A dwarf whose player switched recording off (the note in the page's corner) is never in a
//! recording: while they are in the game nothing is written, and a run they join or switch
//! off in the middle of is thrown away, since it would have them in it.
//!
//! Each dwarf's line also carries the random ID their browser made for itself (`visitor`), so
//! runs from the same browser can be told apart from a stranger's, across rooms and days. It is
//! only a random string the page keeps in its own storage: no IP, account or device goes in.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use axum::extract::Path as UrlPath;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};

use crate::entity::EntityController;
use crate::game_state::GameState;

/// A finished run's file, and one still being written
const FINISHED: &str = ".jsonl.gz";
const WRITING: &str = ".jsonl.gz.part";

static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Read RUNS_DIR as the server starts: make the folder, and close any recordings a crash left
/// open. A folder we can't use turns recording off rather than keeping anyone from playing.
pub fn init() {
    let dir = std::env::var_os("RUNS_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    let dir = dir.filter(|d| match fs::create_dir_all(d) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("[RUNS] Can't use RUNS_DIR {}: {e}. Recording nothing.", d.display());
            false
        }
    });
    if let Some(d) = &dir {
        recover_unfinished(d);
        eprintln!("[RUNS] Recording runs to {}", d.display());
    }
    let _ = DIR.set(dir);
}

fn dir() -> Option<&'static Path> {
    DIR.get().and_then(|d| d.as_deref())
}

/// One room's recordings: the run being written, if any, who asked not to be recorded, and
/// which browser each dwarf plays from.
pub struct Recorder {
    room: String,
    said_no: HashSet<String>,
    visitors: HashMap<String, String>,
    open: Option<Recording>,
    /// A write failed (a full disk, most likely): this room records nothing more, rather than
    /// start a new file on every move that would fail the same way
    broken: bool,
}

impl Recorder {
    /// A recorder for a new room, or None when recording is off
    pub fn for_room(room: &str) -> Option<Self> {
        dir().map(|_| Self { room: room.to_string(), said_no: HashSet::new(), visitors: HashMap::new(), open: None, broken: false })
    }
}

/// A player said whether their runs may be recorded (when joining, or with the switch).
pub fn set_consent(game: &mut GameState, player_id: &str, yes: bool) {
    let Some(rec) = game.recorder.as_mut() else { return };
    if yes {
        rec.said_no.remove(player_id);
    } else {
        rec.said_no.insert(player_id.to_string());
    }
    keep_or_open(game, true);
}

/// The browser a player connected from, if it sent its ID. A browser that switched recording
/// off sends none.
pub fn set_visitor(game: &mut GameState, player_id: &str, visitor: Option<String>) {
    let Some(rec) = game.recorder.as_mut() else { return };
    match visitor {
        Some(v) => rec.visitors.insert(player_id.to_string(), v),
        None => rec.visitors.remove(player_id),
    };
}

/// Someone joined, came back, lost their connection or left: `kind` says which.
pub fn event(game: &mut GameState, kind: &str, player_id: &str) {
    keep_or_open(game, false);
    let mut line = json!({ "t": kind, "player": player_id });
    if let Some(v) = game.recorder.as_ref().and_then(|r| r.visitors.get(player_id)) {
        line["visitor"] = json!(v);
    }
    write(game, line);
}

/// A player's command, as they sent it, before the game applies it.
pub fn command(game: &mut GameState, player_id: &str, raw: &str) {
    keep_or_open(game, true);
    let cmd: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    write(game, json!({ "t": "cmd", "player": player_id, "cmd": cmd }));
}

/// The update that just went out to the room. A win or a wipe ends the run's file; the next
/// run starts a new one.
pub fn state(game: &mut GameState, update_json: &str) {
    keep_or_open(game, false);
    write_state(game, update_json);
    if game.victory {
        close(game, "won");
    } else if game.are_all_players_dead() {
        close(game, "wiped");
    }
}

/// Nobody is left playing, and the game may wait an hour for them: let go of the run's file
/// until something happens again, so a busy evening's waiting games don't use up every file the
/// server may have open.
pub fn rest(game: &mut GameState) {
    with_open(game, Recording::rest);
}

/// Finish the run's file now: everyone left, or the server is stopping.
pub fn close(game: &mut GameState, reason: &str) {
    let Some(open) = game.recorder.as_mut().and_then(|r| r.open.take()) else { return };
    let end = json!({ "t": "end", "reason": reason, "depth": game.level, "run": game.run });
    if let Err(e) = open.finish(end) {
        eprintln!("[RUNS] Could not finish a recording: {e}");
    }
}

/// A run is recorded while it is going on and nobody in it said no.
///
/// Someone who said no and then left stays counted as a no until the next command or consent
/// change (`forget_who_left`): their leaving, and the "left the game" update that names them,
/// must not be the first lines of a new file.
fn keep_or_open(game: &mut GameState, forget_who_left: bool) {
    let Some(mut rec) = game.recorder.take() else { return };
    let players: HashSet<&str> = game.entities.iter()
        .filter(|e| e.controller == EntityController::Player)
        .map(|e| e.id.as_str())
        .collect();
    if forget_who_left {
        rec.said_no.retain(|p| players.contains(p.as_str()));
        rec.visitors.retain(|p, _| players.contains(p.as_str()));
    }
    if !rec.said_no.is_empty() {
        if let Some(open) = rec.open.take() {
            open.discard();
        }
    } else if rec.open.is_none() && !rec.broken && !players.is_empty() && !game.victory && !game.are_all_players_dead() {
        rec.open = Recording::start(&rec.room, &rec.visitors, game);
        rec.broken = rec.open.is_none();
    }
    game.recorder = Some(rec);
}

fn write(game: &mut GameState, line: Value) {
    with_open(game, |open| open.line(line));
}

fn write_state(game: &mut GameState, update_json: &str) {
    with_open(game, |open| open.state(update_json));
}

/// Write to the open file, if there is one. A file we can't write to is dropped, so a full
/// disk loses recordings, never the game.
fn with_open(game: &mut GameState, f: impl FnOnce(&mut Recording) -> io::Result<()>) {
    let Some(rec) = game.recorder.as_mut() else { return };
    let Some(open) = rec.open.as_mut() else { return };
    if let Err(e) = f(open) {
        eprintln!("[RUNS] Could not write to {}: {e}. Recording nothing more in room {}.", open.path.display(), rec.room);
        rec.open = None;
        rec.broken = true;
    }
}

/// One run's file while it is being written
struct Recording {
    /// None while the file is let go of (see `rest`)
    out: Option<GzEncoder<File>>,
    path: PathBuf,
    started: Instant,
}

impl Recording {
    /// A new file for the run `game` is playing, starting with what the room is, which browser
    /// each dwarf already in it plays from, and the whole state, map included, so the file can
    /// be read on its own.
    fn start(room: &str, visitors: &HashMap<String, String>, game: &GameState) -> Option<Self> {
        let dir = dir()?;
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let name = format!("{}-{}-{}", at.as_secs(), room, crate::api::random_token().get(..6).unwrap_or(""));
        let path = dir.join(format!("{name}{WRITING}"));
        let file = match File::create(&path) {
            Ok(file) => file,
            Err(e) => {
                eprintln!("[RUNS] Could not create {}: {e}", path.display());
                return None;
            }
        };
        let mut rec = Self { out: Some(GzEncoder::new(file, Compression::default())), path, started: Instant::now() };
        let start = json!({
            "t": "start", "at": at.as_millis() as u64, "build": crate::api::version(),
            "room": room, "capacity": game.capacity, "sandbox": game.sandbox,
            "visitors": game.entities.iter()
                .filter(|e| e.controller == EntityController::Player)
                .filter_map(|e| Some((e.id.clone(), json!(visitors.get(&e.id)?))))
                .collect::<serde_json::Map<_, _>>(),
        });
        let full = crate::api::full_state_json(game).unwrap_or_default();
        match rec.line(start).and_then(|()| rec.state(&full)) {
            Ok(()) => Some(rec),
            Err(e) => {
                eprintln!("[RUNS] Could not write to {}: {e}", rec.path.display());
                rec.discard();
                None
            }
        }
    }

    fn ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn line(&mut self, mut line: Value) -> io::Result<()> {
        line["ms"] = json!(self.ms());
        let out = self.writer()?;
        serde_json::to_writer(&mut *out, &line)?;
        end_line(out)
    }

    /// The update is already JSON: it goes in as it is, not parsed and written again
    fn state(&mut self, update_json: &str) -> io::Result<()> {
        let ms = self.ms();
        let out = self.writer()?;
        write!(out, r#"{{"t":"state","ms":{ms},"update":{update_json}}}"#)?;
        end_line(out)
    }

    /// The open file, opened again if it was let go of. What comes next is a second gzip stream
    /// after the first; gzip tools read the two as one file.
    fn writer(&mut self) -> io::Result<&mut GzEncoder<File>> {
        if self.out.is_none() {
            let file = OpenOptions::new().append(true).open(&self.path)?;
            self.out = Some(GzEncoder::new(file, Compression::default()));
        }
        self.out.as_mut().ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn rest(&mut self) -> io::Result<()> {
        self.out.take().map_or(Ok(()), |out| out.finish().map(drop))
    }

    fn finish(mut self, end: Value) -> io::Result<()> {
        self.line(end)?;
        self.rest()?;
        fs::rename(&self.path, finished_path(&self.path))
    }

    fn discard(self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Every line reaches the disk whole, so a server that dies mid-run still leaves a file that
/// reads up to its last moment (see `recover_unfinished`)
fn end_line(out: &mut GzEncoder<File>) -> io::Result<()> {
    out.write_all(b"\n")?;
    out.flush()
}

/// `x.jsonl.gz.part` -> `x.jsonl.gz`
fn finished_path(path: &Path) -> PathBuf {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    path.with_file_name(name.replace(WRITING, FINISHED))
}

/// Files the last server left half written, because it crashed or was killed: keep every
/// whole line, add an end saying so, and close them properly so gzip tools read them.
fn recover_unfinished(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        if path.to_str().is_some_and(|p| p.ends_with(WRITING)) {
            match recover(&path) {
                Ok(()) => eprintln!("[RUNS] Closed a recording the last server left open: {}", path.display()),
                Err(e) => eprintln!("[RUNS] Could not recover {}: {e}", path.display()),
            }
        }
    }
}

fn recover(path: &Path) -> io::Result<()> {
    let mut input = BufReader::new(MultiGzDecoder::new(File::open(path)?));
    let mut out = GzEncoder::new(File::create(finished_path(path))?, Compression::default());
    let mut line = String::new();
    // The stream ends early, so reading stops at an error: everything before it is good
    while matches!(input.read_line(&mut line), Ok(n) if n > 0) && line.ends_with('\n') {
        out.write_all(line.as_bytes())?;
        line.clear();
    }
    serde_json::to_writer(&mut out, &json!({ "t": "end", "reason": "server stopped without warning" }))?;
    out.write_all(b"\n")?;
    out.finish()?;
    fs::remove_file(path)
}

// ---- Downloading the recordings ----

/// The downloads answer only with `Authorization: Bearer <RUNS_KEY>`. Without a RUNS_KEY (or
/// with recording off) they don't exist.
fn check_key(headers: &HeaderMap) -> Result<&'static Path, StatusCode> {
    static KEY: OnceLock<Option<String>> = OnceLock::new();
    let key = KEY.get_or_init(|| std::env::var("RUNS_KEY").ok().filter(|k| !k.is_empty()));
    let (Some(dir), Some(key)) = (dir(), key) else { return Err(StatusCode::NOT_FOUND) };
    let given = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or_default();
    if same_secret(given.as_bytes(), format!("Bearer {key}").as_bytes()) {
        Ok(dir)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

/// Compares every byte whatever the first difference, so timing doesn't give the key away
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// A finished recording's plain file name: nothing that could reach outside the folder
fn valid_name(name: &str) -> bool {
    name.strip_suffix(FINISHED)
        .is_some_and(|stem| !stem.is_empty() && stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// `GET /api/runs`: the finished recordings, oldest first, one per line: name, tab, bytes.
pub async fn list(headers: HeaderMap) -> Response {
    let dir = match check_key(&headers) {
        Ok(dir) => dir,
        Err(status) => return status.into_response(),
    };
    let mut runs: Vec<(String, u64)> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len())))
        .filter(|(name, _)| valid_name(name))
        .collect();
    runs.sort();
    let body: String = runs.iter().map(|(name, bytes)| format!("{name}\t{bytes}\n")).collect();
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], body).into_response()
}

/// `GET /api/runs/<name>`: one finished recording, gzipped as it is on disk.
pub async fn download(UrlPath(name): UrlPath<String>, headers: HeaderMap) -> Response {
    let dir = match check_key(&headers) {
        Ok(dir) => dir,
        Err(status) => return status.into_response(),
    };
    if !valid_name(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(dir.join(&name)).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/gzip")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Tests record into one folder of their own, each in a room of its own
    fn game_in(room: &str) -> GameState {
        DIR.get_or_init(|| {
            let dir = std::env::temp_dir().join(format!("ajitd-runs-test-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Some(dir)
        });
        let config = crate::config::GameConfig::load("game_config.toml").expect("game_config.toml");
        let mut game = GameState::from_config(&config);
        game.recorder = Recorder::for_room(room);
        game
    }

    fn join(game: &mut GameState, token: &str, may_record: bool) -> String {
        let player = match game.join(token).unwrap() {
            crate::game_state::JoinOutcome::New { player_id, .. } => player_id,
            other => panic!("expected a new player, got {other:?}"),
        };
        set_consent(game, &player, may_record);
        event(game, "join", &player);
        player
    }

    fn broadcast(game: &mut GameState) {
        let json = crate::api::full_state_json(game).unwrap();
        state(game, &json);
    }

    /// The room's files: (finished, still being written)
    fn files(room: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let all: Vec<PathBuf> = fs::read_dir(dir().unwrap()).unwrap().flatten().map(|e| e.path())
            .filter(|p| p.to_str().unwrap().contains(&format!("-{room}-")))
            .collect();
        all.into_iter().partition(|p| p.to_str().unwrap().ends_with(FINISHED))
    }

    fn kinds(path: &Path) -> Vec<String> {
        let mut text = String::new();
        MultiGzDecoder::new(File::open(path).unwrap()).read_to_string(&mut text).unwrap();
        text.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["t"].as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_run_is_recorded_from_the_first_dwarf_in_until_everyone_leaves() {
        let mut game = game_in("RECA");
        let player = join(&mut game, "token-a-0000000000", true);
        command(&mut game, &player, r#"{"action":"move_up"}"#);
        broadcast(&mut game);
        close(&mut game, "everyone left");

        let (finished, writing) = files("RECA");
        assert!(writing.is_empty());
        assert_eq!(kinds(&finished[0]), ["start", "state", "join", "cmd", "state", "end"]);
    }

    fn lines(path: &Path) -> Vec<Value> {
        let mut text = String::new();
        MultiGzDecoder::new(File::open(path).unwrap()).read_to_string(&mut text).unwrap();
        text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn every_runs_file_says_which_browser_each_dwarf_plays_from() {
        let mut game = game_in("RECV");
        let player = match game.join("token-v-0000000000").unwrap() {
            crate::game_state::JoinOutcome::New { player_id, .. } => player_id,
            other => panic!("expected a new player, got {other:?}"),
        };
        set_visitor(&mut game, &player, Some("browser-one-0000000".into()));
        set_consent(&mut game, &player, true);
        event(&mut game, "join", &player);
        game.victory = true;
        broadcast(&mut game);

        // The next run in the room never sees them join, so its first line names the browser
        game.new_run();
        broadcast(&mut game);
        close(&mut game, "everyone left");

        // Both files start in the same second, so their names don't say which came first
        let runs: Vec<Vec<Value>> = files("RECV").0.iter().map(|p| lines(p)).collect();
        assert_eq!(runs.len(), 2);
        for run in &runs {
            assert_eq!(run[0]["visitors"][&player], "browser-one-0000000");
        }
        let join = runs.iter().flatten().find(|l| l["t"] == "join").unwrap();
        assert_eq!(join["visitor"], "browser-one-0000000");
    }

    #[test]
    fn a_run_you_come_back_to_goes_on_in_the_same_file() {
        let mut game = game_in("RECR");
        let player = join(&mut game, "token-r-0000000000", true);
        event(&mut game, "disconnect", &player);
        rest(&mut game);
        assert!(game.recorder.as_ref().unwrap().open.as_ref().unwrap().out.is_none(), "the file isn't held open");

        event(&mut game, "rejoin", &player);
        close(&mut game, "everyone left");
        let (finished, writing) = files("RECR");
        assert!(writing.is_empty());
        assert_eq!(finished.len(), 1);
        assert_eq!(kinds(&finished[0]), ["start", "state", "join", "disconnect", "rejoin", "end"]);
    }

    #[test]
    fn a_win_ends_the_runs_file_and_the_next_run_gets_its_own() {
        let mut game = game_in("RECB");
        join(&mut game, "token-b-0000000000", true);
        game.victory = true;
        broadcast(&mut game);
        let (finished, writing) = files("RECB");
        assert!(writing.is_empty(), "nothing left open after the win");
        assert_eq!(finished.len(), 1);

        game.new_run();
        broadcast(&mut game);
        assert_eq!(files("RECB").1.len(), 1, "the new run is being recorded");
    }

    #[test]
    fn a_dwarf_who_said_no_throws_away_the_run_they_are_in() {
        let mut game = game_in("RECC");
        join(&mut game, "token-c-0000000000", true);
        broadcast(&mut game);
        assert_eq!(files("RECC").1.len(), 1);

        let friend = join(&mut game, "token-c-1111111111", false);
        broadcast(&mut game);
        assert_eq!(files("RECC"), (vec![], vec![]), "nothing kept while they're in the game");

        // They change their mind: recording starts again, from now
        set_consent(&mut game, &friend, true);
        assert_eq!(files("RECC").1.len(), 1);
    }

    #[test]
    fn a_dwarf_who_said_no_is_not_in_the_file_their_leaving_starts() {
        let mut game = game_in("RECD");
        let stays = join(&mut game, "token-d-0000000000", true);
        let leaves = join(&mut game, "token-d-1111111111", false);
        broadcast(&mut game);

        game.remove_player(&leaves);
        event(&mut game, "left", &leaves);
        broadcast(&mut game);
        assert_eq!(files("RECD"), (vec![], vec![]), "their leaving isn't recorded");

        // The next move starts a file, without them
        command(&mut game, &stays, r#"{"action":"wait"}"#);
        close(&mut game, "everyone left");
        let (finished, _) = files("RECD");
        let mut text = String::new();
        MultiGzDecoder::new(File::open(&finished[0]).unwrap()).read_to_string(&mut text).unwrap();
        assert!(!text.contains(&format!("\"{leaves}\"")));
    }

    #[test]
    fn a_room_whose_file_cant_be_written_stops_recording() {
        let mut game = game_in("RECE");
        let player = join(&mut game, "token-e-0000000000", true);
        // The disk fills up: the file can't be written to any more
        let read_only = File::open("Cargo.toml").unwrap();
        game.recorder.as_mut().unwrap().open.as_mut().unwrap().out = Some(GzEncoder::new(read_only, Compression::default()));
        command(&mut game, &player, r#"{"action":"wait"}"#);
        for _ in 0..3 {
            command(&mut game, &player, r#"{"action":"wait"}"#);
            broadcast(&mut game);
        }
        assert_eq!(files("RECE").1.len(), 1, "no new file per move, only the one that failed");
    }

    #[test]
    fn only_plain_finished_recordings_can_be_downloaded() {
        assert!(valid_name("1766071812-K7MQX-ab12cd.jsonl.gz"));
        assert!(!valid_name("1766071812-K7MQX-ab12cd.jsonl.gz.part"));
        assert!(!valid_name("../secrets.jsonl.gz"));
        assert!(!valid_name("a/b.jsonl.gz"));
        assert!(!valid_name(".jsonl.gz"));
    }

    #[test]
    fn the_key_must_match_exactly() {
        assert!(same_secret(b"Bearer abc", b"Bearer abc"));
        assert!(!same_secret(b"Bearer abd", b"Bearer abc"));
        assert!(!same_secret(b"Bearer ab", b"Bearer abc"));
    }

    #[test]
    fn a_recording_a_crash_left_open_keeps_its_whole_lines() {
        let dir = std::env::temp_dir().join(format!("ajitd-runs-{}", crate::api::random_token()));
        fs::create_dir_all(&dir).unwrap();
        let part = dir.join(format!("1-TEST-abcdef{WRITING}"));
        // Written the way a recording is, then cut off without gzip's ending
        let mut out = GzEncoder::new(File::create(&part).unwrap(), Compression::default());
        out.write_all(b"{\"t\":\"start\"}\n{\"t\":\"cmd\"}\n").unwrap();
        out.flush().unwrap();
        // Dropping it would write the ending, which a crash never gets to
        std::mem::forget(out);

        recover_unfinished(&dir);

        let mut text = String::new();
        MultiGzDecoder::new(File::open(dir.join(format!("1-TEST-abcdef{FINISHED}"))).unwrap()).read_to_string(&mut text).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[..2], [r#"{"t":"start"}"#, r#"{"t":"cmd"}"#]);
        assert!(lines[2].contains("server stopped without warning"));
        assert!(!part.exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
