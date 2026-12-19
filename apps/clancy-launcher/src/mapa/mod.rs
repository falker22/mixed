//! Map of Leonida and live progress read from the Clancy game log.
#![allow(dead_code)]

macro_rules! tr {
    ($pt:literal, $en:literal $(,)?) => {
        if crate::mapa::util::en() { $en } else { $pt }
    };
}

macro_rules! trf {
    ($pt:literal, $en:literal $($args:tt)*) => {
        if crate::mapa::util::en() { format!($en $($args)*) } else { format!($pt $($args)*) }
    };
}

pub mod achievements;
pub mod gameach;
mod page_achievements;
pub mod save;
pub mod savepins;
pub mod atlas;
pub mod gtavimap;
pub mod icons;
pub mod json;
pub mod live;
pub mod map;
pub mod mapview;
pub mod missable;
pub mod radar;
pub mod route;
pub mod tradu;

#[derive(Default)]
pub struct Hub {
    pub mapv: mapview::State,
    messages: Vec<(bool, String, std::time::Instant)>,
    achievement_filter: usize,
    /// Filter of the game list: all, unlocked, locked, secret.
    game_ach_filter: usize,
    /// The group shown on the Achievements page ("" for all).
    achievement_group: String,
    unlocked: std::collections::BTreeMap<String, String>,
    achievements_loaded: bool,
    /// The game's own achievements: best percentage seen per id (see [`gameach`]).
    game_ach: gameach::State,
    game_ach_loaded: bool,
    /// The game session the values below belong to; a new one is a fresh initial sync.
    game_ach_session: Option<u64>,
    /// What this session has reported per id, so its first word on an id (the initial
    /// sync) is told apart from an unlock happening live.
    game_ach_seen: std::collections::BTreeMap<u32, u32>,
    /// Timestamps of pickups made in this session (for streak achievements).
    pub(super) recent_pickups: Vec<std::time::Instant>,
    /// Queue of newly unlocked achievements to show as a glowing toast (also over the game).
    pub(super) achievement_toasts: Vec<(achievements::Ach, std::time::Instant)>,
    /// What the game's own save says was picked up, when it could be read.
    /// The source of truth beside the proximity progress; `None` until the
    /// first read lands or when no save/parameters are available.
    pub save_truth: Option<save::SaveTruth>,
    save_checked: Option<std::time::Instant>,
    /// The save's taken hashes matched to map pins, precomputed whenever
    /// the atlas or the save changes (see [`savepins`]). A pin is taken
    /// when the save says so or it was ticked by hand (`map.taken`):
    /// manual marks are a correction on top, never an override — unticking
    /// a manual mark does not erase what the save says.
    pub save_pins: savepins::Matched,
    /// What `save_pins` was computed from: the atlas identity and the
    /// save's taken hashes, so an unchanged pair is not rematched.
    save_pins_for: Option<(usize, std::collections::HashSet<u32>)>,
    /// Mixed: the in-game radar's list as last written, and when it was
    /// last looked at (every two seconds).
    radar_written: Option<String>,
    radar_checked: Option<std::time::Instant>,
    /// Whether the in-game radar toggle (`mx_radar`) is on, as last told
    /// to [`Hub::update`]; the map panel only reports it, the toggle
    /// itself stays in Configurar PC.
    pub(super) radar_on: bool,
}

impl Hub {
    pub fn update(&mut self, ctx: &eframe::egui::Context, english: bool, radar_on: bool) {
        util::set_en(english);
        self.ensure_map_data(ctx, false);
        if self.mapv.live.is_none() {
            self.mapv.live = Some(live::Live::start(None, ctx.clone()));
        }
        self.refresh_save_truth();
        self.sync_save_pins();
        self.radar_on = radar_on;
        // Mixed: the radar's list is written only while its toggle is on:
        // off means no file is touched at all.
        if radar_on {
            self.write_radar();
        }
        self.live_rises();
        self.live_watch(ctx);
        self.sync_game_achievements();
        self.sync_achievements();
    }

    /// Re-read the autosave at most every few seconds, and only decode it
    /// again when the file changed. Reading is best-effort: any failure
    /// keeps the previous truth (or none) and the proximity behaviour.
    ///
    /// Hashes newly taken since the previous read of the same save are
    /// announced one by one ("✔ Marcado: …"). The first read announces
    /// nothing — everything in it was picked up before the launcher was
    /// watching — and neither does a different save file appearing.
    fn refresh_save_truth(&mut self) {
        if self.save_checked.is_some_and(|t| t.elapsed().as_secs() < 5) {
            return;
        }
        self.save_checked = Some(std::time::Instant::now());
        if let Ok(Some(truth)) = save::read_latest(&config::data_dir()) {
            let changed = self.save_truth.as_ref().is_none_or(|old| {
                old.path != truth.path || old.modified != truth.modified || old.taken != truth.taken
            });
            if changed {
                let fresh = match &self.save_truth {
                    Some(old) if old.path == truth.path => savepins::new_hashes(&old.taken, &truth.taken),
                    _ => Vec::new(),
                };
                self.save_truth = Some(truth);
                // A handful of new pickups between reads is playing; a jump
                // of dozens is another save state, not a streak.
                if fresh.len() <= 5 {
                    for _ in &fresh {
                        self.record_pickup();
                    }
                }
                let atlas = self.mapv.atlas.clone();
                for hash in fresh {
                    let name = savepins::name_for(hash, atlas.as_deref());
                    self.say(true, trf!("✔ Marcado: {name}", "✔ Marked: {name}"));
                }
            }
        }
    }

    /// Rematch the save's hashes to pins when the atlas or the save changed
    /// since the last match; a no-op otherwise, so callers may ask freely.
    pub(super) fn sync_save_pins(&mut self) {
        let atlas_at = self.mapv.atlas.as_ref().map_or(0, |a| std::sync::Arc::as_ptr(a) as usize);
        let taken = self.save_truth.as_ref().map(|s| s.taken.clone()).unwrap_or_default();
        if self.save_pins_for.as_ref().is_some_and(|(at, was)| *at == atlas_at && *was == taken) {
            return;
        }
        self.save_pins = match &self.mapv.atlas {
            Some(atlas) => savepins::match_pins(atlas, &taken),
            None => savepins::Matched::default(),
        };
        self.save_pins_for = Some((atlas_at, taken));
    }

    /// Mixed: writes the in-game radar's list (`radar`) when it changed,
    /// at most every two seconds.
    fn write_radar(&mut self) {
        if self.radar_checked.is_some_and(|t| t.elapsed().as_secs() < 2) {
            return;
        }
        self.radar_checked = Some(std::time::Instant::now());
        let Some(atlas) = self.mapv.atlas.clone() else {
            return;
        };
        // Religado ao mapa novo: the radar follows the map's layers and
        // hiding (wrong/Ultimate/unconfirmed), and taken pins are out.
        // The panel's momentary filters (hide collected, only what can be
        // lost, search) do not narrow the radar: checking the map must not
        // silently empty the in-game list.
        let m = &self.mapv.map;
        let text = radar::text(
            &atlas,
            |l| {
                !m.hidden.contains(&l.kind)
                    && !m.wrong.contains(&l.id)
                    && !(m.standard && l.ultimate)
                    && !(m.only_checked && l.community)
            },
            |id| self.is_taken(id),
        );
        if self.radar_written.as_deref() == Some(text.as_str()) {
            return;
        }
        // A failed write is tried again at the next look.
        if crate::atomic::write_atomic(&radar::path(), &text).is_ok() {
            self.radar_written = Some(text);
        }
    }

    /// Whether a pin counts as taken: the save says so, or it was ticked
    /// by hand. (The person's own points have no save side; they keep
    /// reading `map.taken` directly.)
    pub(super) fn is_taken(&self, id: &str) -> bool {
        self.save_pins.contains(id) || self.mapv.map.taken.contains(id)
    }

    /// Manual ∪ save, as the achievements count it.
    pub(super) fn effective_taken(&self) -> std::collections::BTreeSet<String> {
        self.mapv.map.taken.iter().cloned().chain(self.save_pins.ids.iter().cloned()).collect()
    }

    /// Records a new pickup in this session (for streak achievements).
    pub(super) fn record_pickup(&mut self) {
        let now = std::time::Instant::now();
        self.recent_pickups.push(now);
        self.recent_pickups.retain(|t| t.elapsed().as_secs() <= 1800);
    }

    pub fn notifications(&mut self, ctx: &eframe::egui::Context) {
        self.ask_popup(ctx);
        self.achievement_popup(ctx);
        self.messages.retain(|message| message.2.elapsed().as_secs() < 8);
        // Below the "did you pick it up?" card when it is open.
        let y = if self.mapv.asking() { 290.0 } else if !self.achievement_toasts.is_empty() { 132.0 } else { 24.0 };
        if let Some((ok, text, _)) = self.messages.last() {
            eframe::egui::Area::new(eframe::egui::Id::unique("mixed-notification"))
                .anchor(eframe::egui::Align2::RIGHT_TOP, [-30.0, y])
                .show(ctx, |ui| {
                    eframe::egui::Frame::new().fill(eframe::egui::Color32::from_rgb(28, 16, 46))
                        .stroke(eframe::egui::Stroke::new(1.0, if *ok { eframe::egui::Color32::from_rgb(255, 205, 76) } else { eframe::egui::Color32::from_rgb(237, 61, 103) }))
                        .corner_radius(14).inner_margin(18).show(ui, |ui| {
                            ui.set_max_width(360.0);
                            ui.label(eframe::egui::RichText::new(text).size(17.0).strong());
                        });
                });
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn say(&mut self, ok: bool, text: impl Into<String>) {
        self.messages.push((ok, text.into(), std::time::Instant::now()));
        if self.messages.len() > 5 {
            self.messages.remove(0);
        }
    }

    pub fn page(&mut self, ui: &mut eframe::egui::Ui, english: bool) {
        use eframe::egui::Color32;

        util::set_en(english);
        self.messages.retain(|(_, _, at)| at.elapsed().as_secs() < 8);
        for (ok, text, _) in &self.messages {
            let colour = if *ok { Color32::from_rgb(120, 200, 140) } else { Color32::from_rgb(220, 90, 80) };
            ui.colored_label(colour, text);
        }
        self.page_map(ui);
    }
}

pub mod config {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static DATA: OnceLock<PathBuf> = OnceLock::new();

    pub fn set_data_dir(dir: PathBuf) {
        let _ = DATA.set(dir);
    }

    pub fn data_dir() -> PathBuf {
        DATA.get().cloned().unwrap_or_else(|| std::env::temp_dir().join("clancy"))
    }
}

pub mod util {
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    static EN: AtomicBool = AtomicBool::new(false);
    static LOG: OnceLock<PathBuf> = OnceLock::new();

    pub fn en() -> bool {
        EN.load(Relaxed)
    }

    pub fn set_en(en: bool) {
        EN.store(en, Relaxed);
    }

    pub fn set_play_log(path: PathBuf) {
        let _ = LOG.set(path);
    }

    pub fn play_log() -> Option<PathBuf> {
        LOG.get().cloned()
    }

    pub fn open(target: &str) {
        crate::paths::open(target);
    }

    /// UTC timestamp for exported filenames.
    pub fn stamp() -> String {
        use windows_sys::Win32::System::SystemInformation::GetSystemTime;

        // SAFETY: GetSystemTime writes a SYSTEMTIME to the supplied pointer.
        let time = unsafe {
            let mut time = std::mem::zeroed();
            GetSystemTime(&mut time);
            time
        };
        format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
            time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond,
        )
    }
}
