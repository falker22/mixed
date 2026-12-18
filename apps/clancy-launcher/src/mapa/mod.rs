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
mod page_achievements;
pub mod save;
pub mod atlas;
pub mod gtavimap;
pub mod icons;
pub mod json;
pub mod live;
pub mod map;
pub mod mapview;
pub mod tradu;

#[derive(Default)]
pub struct Hub {
    pub mapv: mapview::State,
    messages: Vec<(bool, String, std::time::Instant)>,
    achievement_filter: usize,
    /// The group shown on the Achievements page ("" for all).
    achievement_group: String,
    unlocked: std::collections::BTreeMap<String, String>,
    achievements_loaded: bool,
    /// Timestamps of pickups made in this session (for streak achievements).
    pub(super) recent_pickups: Vec<std::time::Instant>,
    /// Queue of newly unlocked achievements to show as a glowing toast (also over the game).
    pub(super) achievement_toasts: Vec<(achievements::Ach, std::time::Instant)>,
    /// What the game's own save says was picked up, when it could be read.
    /// The source of truth beside the proximity progress; `None` until the
    /// first read lands or when no save/parameters are available.
    pub save_truth: Option<save::SaveTruth>,
    save_checked: Option<std::time::Instant>,
}

impl Hub {
    pub fn update(&mut self, ctx: &eframe::egui::Context, english: bool) {
        util::set_en(english);
        self.ensure_map_data(ctx, false);
        if self.mapv.live.is_none() {
            self.mapv.live = Some(live::Live::start(None, ctx.clone()));
        }
        self.refresh_save_truth();
        self.live_rises();
        self.live_watch(ctx);
        self.sync_achievements();
    }

    /// Re-read the autosave at most every few seconds, and only decode it
    /// again when the file changed. Reading is best-effort: any failure
    /// keeps the previous truth (or none) and the proximity behaviour.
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
                self.save_truth = Some(truth);
            }
        }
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
