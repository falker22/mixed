//! The Map page, from the Build Hub (Mixed): the map of Leonida with the points of Open GTA 6 Map
//! (CC BY 4.0) and the collectibles' exact places from GTAVIMap, the player's place and the
//! game's counters read from `play.log` while the game runs (the `whereabouts: camera` and
//! `game event` lines), what was found ticked and kept in `<root>\\mapa`.
#![allow(dead_code)]

/// The text in the window's language: `tr!("português", "English")`.
macro_rules! tr {
    ($pt:literal, $en:literal $(,)?) => {
        if crate::mapa::util::en() { $en } else { $pt }
    };
}

/// `format!` in the window's language.
macro_rules! trf {
    ($pt:literal, $en:literal $($a:tt)*) => {
        if crate::mapa::util::en() { format!($en $($a)*) } else { format!($pt $($a)*) }
    };
}

pub mod achievements;
pub mod atlas;
pub mod gtavimap;
pub mod json;
pub mod live;
pub mod map;
pub mod mapview;

use std::path::PathBuf;

/// What the map page keeps between frames, and the messages it shows.
#[derive(Default)]
pub struct Hub {
    pub mapv: mapview::State,
    messages: Vec<(bool, String, std::time::Instant)>,
}

impl Hub {
    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.messages.push((ok, text.into(), std::time::Instant::now()));
        if self.messages.len() > 5 {
            self.messages.remove(0);
        }
    }

    /// The page: the messages of the last seconds, then the map.
    pub fn page(&mut self, ui: &mut eframe::egui::Ui, english: bool) {
        util::set_en(english);
        self.messages.retain(|m| m.2.elapsed().as_secs() < 8);
        for (ok, text, _) in &self.messages {
            let colour = if *ok { eframe::egui::Color32::from_rgb(120, 200, 140) } else { eframe::egui::Color32::from_rgb(220, 90, 80) };
            ui.colored_label(colour, text);
        }
        self.page_map(ui);
    }
}

pub mod config {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static DATA: OnceLock<PathBuf> = OnceLock::new();

    /// Where the map keeps its files (`<root>`, the folder with `bin`), set once at the start.
    pub fn set_data_dir(dir: PathBuf) {
        let _ = DATA.set(dir);
    }

    pub fn data_dir() -> PathBuf {
        DATA.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("clancy"))
    }
}

pub mod util {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    static EN: AtomicBool = AtomicBool::new(false);
    static LOG: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

    pub fn en() -> bool {
        EN.load(Relaxed)
    }

    pub fn set_en(en: bool) {
        EN.store(en, Relaxed);
    }

    /// The game's log the live map follows (`<home>\\logs\\play.log`).
    pub fn set_play_log(path: std::path::PathBuf) {
        *LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
    }

    pub fn play_log() -> Option<std::path::PathBuf> {
        LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// A folder, file or `https://` address, opened with the program Windows has for it.
    pub fn open(target: &str) {
        crate::paths::open(target);
    }

    /// A time stamp for file names (UTC), `2026-12-13_21-05-09`.
    pub fn stamp() -> String {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (days, rest) = (secs / 86_400, secs % 86_400);
        let z = days as i64 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
    }
}

#[allow(unused_imports)]
use PathBuf as _;
