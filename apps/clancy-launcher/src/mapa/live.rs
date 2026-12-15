//! Live position and progress from the `whereabouts: camera` and `game event` lines in
//! Clancy's `play.log`. The map page asks [`Live::snapshot`] for the latest state.
//!
//! The game's world units map to the map's units (Open GTA 6 Map, 1024 a side) as
//! `x = (16384 - wx) / 32`, `y = (16384 + wy) / 32`: checked against three places found in the
//! game (a card on the Badger tower, the tower itself and the Christmas House), within a unit.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{Pos2, pos2};

/// How long the path behind the player is kept, to find what a late counter was about.
const TRAIL: Duration = Duration::from_secs(180);

/// A counter of the game that went up: the name it has in the log and its new value.
#[derive(Clone, Debug, PartialEq)]
pub enum Rise {
    /// `HERO_STAT_n` (a percentage of a collection).
    Stat(String, f64),
    /// An achievement's percentage.
    Achievement(String, u32),
}

#[derive(Default)]
struct Shared {
    file: Option<PathBuf>,
    pos: Option<(Pos2, Instant)>,
    trail: VecDeque<(Pos2, Instant)>,
    stats: std::collections::HashMap<String, f64>,
    achievements: std::collections::HashMap<String, u32>,
    rises: Vec<(Rise, Instant)>,
    /// Goes up with each new game (a new log, or Play again).
    session: u64,
}

/// What the map page needs, read once a frame.
pub struct Snapshot {
    pub file: Option<PathBuf>,
    /// Where the player is (map units) and how many seconds ago it was seen.
    pub pos: Option<(Pos2, f32)>,
    pub trail: Vec<Pos2>,
    pub stats: Vec<(String, f64)>,
    pub achievements: Vec<(String, u32)>,
    /// Changes when a new game starts.
    pub session: u64,
}

#[derive(Clone, Default)]
pub struct Live(Arc<Mutex<Shared>>);

pub fn to_map(wx: f32, wy: f32) -> Pos2 {
    pos2((16384.0 - wx) / 32.0, (16384.0 + wy) / 32.0)
}

/// The logs a Mixed build may write to: VODKA's own folder in AppData, and a portable folder
/// beside the launcher (the person points to it once, in `extra`).
pub fn candidates(extra: Option<&PathBuf>) -> Vec<PathBuf> {
    if let Some(log) = crate::mapa::util::play_log() {
        return vec![log];
    }
    let mut v = Vec::new();
    if let Some(e) = extra {
        v.push(if e.is_dir() { e.join("logs").join("launcher.log") } else { e.clone() });
        if e.is_dir() {
            v.push(e.join("launcher.log"));
        }
    }
    if let Some(app) = std::env::var_os("APPDATA") {
        for id in ["app.skuza.vodka", "app.vglalala.vodka-rdna"] {
            v.push(PathBuf::from(&app).join(id).join("logs").join("launcher.log"));
        }
    }
    v
}

fn newest(c: &[PathBuf]) -> Option<PathBuf> {
    c.iter()
        .filter_map(|p| Some((std::fs::metadata(p).ok()?.modified().ok()?, p)))
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p.clone())
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let i = line.find(key)? + key.len();
    let rest = &line[i..];
    Some(rest.split([' ', ',', '}']).next().unwrap_or(rest).trim_matches('"'))
}

impl Shared {
    /// The counters of the log's last session so far, with no rises and no position.
    fn catch_up(&mut self, bytes: &[u8]) {
        self.new_session();
        let text = String::from_utf8_lossy(bytes);
        let from = text.rfind("] Play •").map_or(0, |i| text[..i].rfind('\n').map_or(0, |n| n + 1));
        for line in text[from..].lines() {
            if line.contains("game event") || line.contains("] Play •") {
                self.line(line);
            }
        }
        self.rises.clear();
        self.trail.clear();
        self.pos = None;
    }

    /// A new game: no position, and the counters' next values are the save's, not rises.
    fn new_session(&mut self) {
        self.session += 1;
        self.stats.clear();
        self.achievements.clear();
        self.rises.clear();
        self.trail.clear();
        self.pos = None;
    }

    fn line(&mut self, line: &str) {
        let now = Instant::now();
        if line.contains("whereabouts: camera") {
            if let (Some(x), Some(y)) = (field(line, " x=").and_then(|v| v.parse().ok()), field(line, " y=").and_then(|v| v.parse().ok())) {
                let p = to_map(x, y);
                self.pos = Some((p, now));
                self.trail.push_back((p, now));
            }
        } else if line.contains("game event") {
            let pos = line.find("position=").map(|i| &line[i + 9..]).and_then(|r| {
                let mut it = r.split([',', ' ']).filter_map(|v| v.parse::<f32>().ok());
                Some(to_map(it.next()?, it.next()?))
            });
            if let Some(p) = pos {
                self.pos = Some((p, now));
                self.trail.push_back((p, now));
            }
            let name = field(line, "name=").unwrap_or_default().to_owned();
            if name == "AchievementUpdate" {
                let id = field(line, "\"AchievementId\":").unwrap_or_default().to_owned();
                if let Some(pct) = field(line, "\"PercentComplete\":").and_then(|v| v.parse::<u32>().ok()) {
                    // The first value of a session is where the save stands, not a rise.
                    if let Some(old) = self.achievements.insert(id.clone(), pct)
                        && pct > old
                    {
                        self.rises.push((Rise::Achievement(id, pct), now));
                    }
                }
            } else if name.starts_with("HERO_STAT")
                && let Some(v) = line.find("measurements={").and_then(|i| line[i..].split(':').nth(1)).and_then(|v| v.trim_end_matches(['}', ' ']).split([' ', '}']).next()?.parse::<f64>().ok())
                && let Some(old) = self.stats.insert(name.clone(), v)
                && v > old + 1e-6
            {
                self.rises.push((Rise::Stat(name, v), now));
            }
        } else if line.contains("] Play •") {
            // A new session: its first counters are the save's, not rises.
            self.new_session();
        }
        while self.trail.front().is_some_and(|(_, t)| t.elapsed() > TRAIL) {
            self.trail.pop_front();
        }
    }
}

impl Live {
    /// Follows the newest log among `candidates`, from its end, until the program closes.
    pub fn start(extra: Option<PathBuf>, ctx: eframe::egui::Context) -> Live {
        let live = Live::default();
        let shared = live.0.clone();
        std::thread::spawn(move || {
            let mut open: Option<(PathBuf, File, u64)> = None;
            let mut carry = Vec::new();
            let mut looked = Instant::now() - Duration::from_secs(10);
            loop {
                std::thread::sleep(Duration::from_millis(200));
                if looked.elapsed() > Duration::from_secs(3) {
                    looked = Instant::now();
                    let want = newest(&candidates(extra.as_ref()));
                    if want.as_ref() != open.as_ref().map(|o| &o.0)
                        && let Some(p) = want
                        && let Ok(mut f) = File::open(&p)
                    {
                        let Ok(end) = f.seek(SeekFrom::End(0)) else { continue };
                        // Opened while a game is on: what its session has sent so far is read
                        // quietly, so the next rise of a counter is seen as one (not as the
                        // save's starting value).
                        let Ok(start) = f.seek(SeekFrom::Start(end.saturating_sub(8 << 20))) else { continue };
                        let mut history = Vec::new();
                        let Ok(read) = (&mut f).take(end - start).read_to_end(&mut history) else { continue };
                        let complete = history.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
                        let mut s = shared.lock().unwrap();
                        s.catch_up(&history[..complete]);
                        s.file = Some(p.clone());
                        drop(s);
                        carry.clear();
                        carry.extend_from_slice(&history[complete..]);
                        open = Some((p, f, start + read as u64));
                    }
                }
                let Some((_, f, at)) = open.as_mut() else { continue };
                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                if len < *at {
                    // Started over (a new log, a new session): read it from the top, the
                    // counters' first values taken again as where the save is.
                    *at = 0;
                    carry.clear();
                    shared.lock().unwrap().new_session();
                }
                if len == *at {
                    continue;
                }
                if f.seek(SeekFrom::Start(*at)).is_err() {
                    continue;
                }
                let mut buf = Vec::new();
                let Ok(read) = f.take(8 << 20).read_to_end(&mut buf) else { continue };
                *at += read as u64;
                carry.extend_from_slice(&buf);
                let mut s = shared.lock().unwrap();
                if let Some(last) = carry.iter().rposition(|&b| b == b'\n') {
                    for line in carry[..last].split(|&b| b == b'\n') {
                        s.line(&String::from_utf8_lossy(line));
                    }
                    carry.drain(..=last);
                }
                drop(s);
                ctx.request_repaint();
            }
        });
        live
    }

    pub fn snapshot(&self) -> Snapshot {
        let s = self.0.lock().unwrap();
        let mut stats: Vec<_> = s.stats.iter().map(|(k, v)| (k.clone(), *v)).collect();
        stats.sort_by(|a, b| a.0.cmp(&b.0));
        let mut achievements: Vec<_> = s.achievements.iter().map(|(k, v)| (k.clone(), *v)).collect();
        achievements.sort_by_key(|a| a.0.parse::<u32>().unwrap_or(u32::MAX));
        Snapshot {
            file: s.file.clone(),
            pos: s.pos.map(|(p, t)| (p, t.elapsed().as_secs_f32())),
            trail: s.trail.iter().map(|(p, _)| *p).collect(),
            stats,
            achievements,
            session: s.session,
        }
    }

    /// The counters that went up since the last call, with the path of the last three minutes.
    pub fn take_rises(&self) -> (Vec<Rise>, Vec<Pos2>) {
        let mut s = self.0.lock().unwrap();
        let rises = s.rises.drain(..).map(|(r, _)| r).collect();
        (rises, s.trail.iter().map(|(p, _)| *p).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_found_in_the_game_land_on_their_pins() {
        // Thelma's card (map 429.4, 700.5) and the Christmas House (425.3, 704.1).
        let p = to_map(2647.0, 6033.7);
        assert!((p.x - 429.4).abs() < 1.5 && (p.y - 700.5).abs() < 1.5, "{p:?}");
        let p = to_map(2753.1, 6147.2);
        assert!((p.x - 425.3).abs() < 1.5 && (p.y - 704.1).abs() < 1.5, "{p:?}");
    }

    #[test]
    fn reads_the_lines_and_counts_only_rises() {
        let mut s = Shared::default();
        s.line("[stderr] 2026 INFO larp_gpu::whereabouts: whereabouts: camera x=2658.9 y=6061.5 z=-40.9");
        assert!(s.pos.is_some());
        s.line(r#"[stderr] x INFO larp_hle::modules::xgame: game event name=HERO_STAT_2 count=1 dimensions={} measurements={"HeroStat2":2.70701} position=unknown"#);
        s.line(r#"[stderr] x INFO larp_hle::modules::xgame: game event name=AchievementUpdate count=6 dimensions={"AchievementId":"30","PercentComplete":1} measurements= position=2608.9,6041.8,-1.9 (0 s ago)"#);
        assert!(s.rises.is_empty());
        s.line(r#"[stderr] x INFO larp_hle::modules::xgame: game event name=HERO_STAT_2 count=2 dimensions={} measurements={"HeroStat2":2.86624} position=2647.0,6033.7,-40.4 (0 s ago)"#);
        s.line(r#"[stderr] x INFO larp_hle::modules::xgame: game event name=AchievementUpdate count=7 dimensions={"AchievementId":"30","PercentComplete":2} measurements= position=2753.1,6147.2,-4.6 (0 s ago)"#);
        assert_eq!(s.rises.iter().map(|r| r.0.clone()).collect::<Vec<_>>(), vec![Rise::Stat("HERO_STAT_2".into(), 2.86624), Rise::Achievement("30".into(), 2)]);
    }
    #[test]
    fn opened_mid_session_sees_the_next_rise() {
        let log = concat!(
            "[launcher] Play • C:\\vodka.exe\n",
            r#"[stderr] x INFO xgame: game event name=AchievementUpdate count=1 dimensions={"AchievementId":"30","PercentComplete":2} measurements= position=unknown"#, "\n",
            r#"[stderr] x INFO xgame: game event name=AchievementUpdate count=2 dimensions={"AchievementId":"30","PercentComplete":3} measurements= position=3378.2,6835.2,-3.5 (0 s ago)"#, "\n",
        );
        let mut s = Shared::default();
        s.catch_up(log.as_bytes());
        assert!(s.rises.is_empty() && s.pos.is_none());
        s.line(r#"[stderr] x INFO xgame: game event name=AchievementUpdate count=3 dimensions={"AchievementId":"30","PercentComplete":4} measurements= position=2938.4,6436.9,-4.5 (0 s ago)"#);
        assert_eq!(s.rises.iter().map(|r| r.0.clone()).collect::<Vec<_>>(), vec![Rise::Achievement("30".into(), 4)]);
    }

    #[test]
    fn a_new_play_drops_the_previous_position_and_progress() {
        let mut state = Shared::default();
        state.line("INFO clancy_gpu::whereabouts: whereabouts: camera x=2658.9 y=6061.5 z=-40.9");
        state.line(r#"[stderr] INFO clancy_hle::modules::xgame: game event name=AchievementUpdate count=1 dimensions={"AchievementId":"30","PercentComplete":2} measurements= position=unknown"#);
        assert!(state.pos.is_some() && !state.achievements.is_empty());

        state.line("[launcher] Play • clancy.exe");
        assert!(state.pos.is_none() && state.trail.is_empty() && state.achievements.is_empty());
    }
}
