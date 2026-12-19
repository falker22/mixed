//! The Advanced page.

use super::*;

impl App {
    pub(super) fn page_advanced(&mut self, ui: &mut egui::Ui) {
        head(ui, self.t("grp_debug"), false);
        self.toggle_card(ui, "perf_panel", "perf", "perf_note", true);
        self.toggle_card(ui, "metrics", "metrics", "metrics_note", true);
        head(ui, self.t("grp_audio"), false);
        self.picker_card(ui, "audio_lock", "audio_lock", "audio_lock_note", true);
        head(ui, self.t("grp_weather"), false);
        self.toggle_card(ui, "weather_fix", "weather", "weather_note", true);
        self.toggle_card(ui, "rain_fix", "rain", "rain_note", true);
        head(ui, self.t("grp_rt"), false);
        // A card the layer uses no micromaps on: the switch grey and off, saying why; what was
        // chosen stays saved. Not told without the Agility SDK, whose runtime reports the tier.
        if self.hw.as_ref().is_some_and(|h| h.omm == Some(false)) && play::has_agility(self.root.layer.as_ref()) {
            let (on, off) = (self.t("on"), self.t("off"));
            card(ui, self.t("rt_omm"), self.t("rt_omm_no"), false, |ui| {
                toggle(ui, &mut false, on, off);
            });
        } else {
            self.toggle_card(ui, "rt_omm", "rt_omm", "rt_omm_note", true);
        }
        head(ui, self.t("grp_pipelines"), false);
        // Off and greyed out on a card under 10 GB: over a gigabyte more of its memory.
        let small = self.hw.as_ref().is_some_and(system::holds_few_pipelines);
        if small {
            self.s.set("pipelines_all", "off");
        }
        self.toggle_card(ui, "pipelines_all", "all_pipes", "all_pipes_note", !small);
        if small {
            banner(ui, self.t("all_pipes_small"), false);
        }
        self.picker_card(ui, "pipeline_wait", "wait", "wait_note", true);
        head(ui, self.t("grp_cpu"), false);
        self.toggle_card(ui, "priority", "prio", "prio_note", true);
        self.toggle_card(ui, "mmcss", "mmcss", "mmcss_note", true);
        head(ui, self.t("grp_mixed_opt"), false);
        banner(ui, self.t("mixed_opt_note"), false);
        self.toggle_card(ui, "mx_cpu_tuned", "mx_cpu_tuned", "mx_cpu_tuned_note", true);
        self.toggle_card(ui, "mx_geometry_whole", "mx_geometry_whole", "mx_geometry_whole_note", true);
        self.toggle_card(ui, "mx_sendprep", "mx_sendprep", "mx_sendprep_note", true);
        self.toggle_card(ui, "mx_card_slabs", "mx_card_slabs", "mx_card_slabs_note", true);
        self.toggle_card(ui, "mx_defer", "mx_defer", "mx_defer_note", true);
        self.toggle_card(ui, "mx_defer_boost", "mx_defer_boost", "mx_defer_boost_note", true);
        self.toggle_card(ui, "mx_join", "mx_join", "mx_join_note", true);
        self.toggle_card(ui, "mx_guided", "mx_guided", "mx_guided_note", true);
        self.toggle_card(ui, "mx_heavy", "mx_heavy", "mx_heavy_note", true);
        self.toggle_card(ui, "mx_situation", "mx_situation", "mx_situation_note", true);
        self.toggle_card(ui, "mx_vram_guardrail", "mx_vram_guardrail", "mx_vram_guardrail_note", true);
        self.toggle_card(ui, "mx_prefetch", "mx_prefetch", "mx_prefetch_note", true);
        self.toggle_card(ui, "mx_region_waits", "mx_region_waits", "mx_region_waits_note", true);
        self.toggle_card(ui, "mx_taken_guard", "mx_taken_guard", "mx_taken_guard_note", true);
        self.toggle_card(ui, "mx_radar", "mx_radar", "mx_radar_note", true);
        self.toggle_card(ui, "mx_jsav_find", "mx_jsav_find", "mx_jsav_find_note", true);
        // Mixed: AMD's own pieces only for the shown AMD vendor (the
        // saved toggles are kept either way).
        if self.vendor_shown() == "amd" {
            self.toggle_card(ui, "mx_rayregen", "mx_rayregen", "mx_rayregen_note", true);
        }
        self.toggle_card(ui, "mx_prio_cap", "mx_prio_cap", "mx_prio_cap_note", true);
        if self.vendor_shown() == "amd" {
            self.toggle_card(ui, "mx_root_amd", "mx_root_amd", "mx_root_amd_note", true);
        }
        self.toggle_card(ui, "mx_root_static", "mx_root_static", "mx_root_static_note", true);
        self.toggle_card(ui, "mx_bcpack_fast", "mx_bcpack_fast", "mx_bcpack_fast_note", true);
        self.toggle_card(ui, "mx_measure", "mx_measure", "mx_measure_note", true);
        self.toggle_card(ui, "mx_texheap", "mx_texheap", "mx_texheap_note", true);
        self.toggle_card(ui, "mx_rt_compact", "mx_rt_compact", "mx_rt_compact_note", true);
        self.toggle_card(ui, "mx_low_ram", "mx_low_ram", "mx_low_ram_note", true);
        self.toggle_card(ui, "mx_vignette_off", "mx_vignette_off", "mx_vignette_off_note", true);
        self.toggle_card(ui, "mx_aniso16", "mx_aniso16", "mx_aniso16_note", true);
        self.picker_card(ui, "mx_sun_shadows", "mx_sun_shadows", "mx_sun_shadows_note", true);
        if self.vendor_shown() == "amd" {
        head(ui, self.t("grp_nr"), false);
        self.toggle_card(ui, "mx_nr", "mx_nr", "mx_nr_note", true);
        self.picker_card(ui, "mx_nr_scale", "mx_nr_scale", "mx_nr_scale_note", self.s.on("mx_nr"));
        // The optional package's state, as found: the handshake itself is the
        // game's, at Play, and the pass is not wired yet either way.
        let state = match self.root.layer.as_ref().map(play::nr_package) {
            Some((play::NrPackage::Ready, _)) => "mx_nr_ready",
            Some((play::NrPackage::NoModel, _)) => "mx_nr_no_model",
            Some((play::NrPackage::NoBackend, _)) => "mx_nr_no_backend",
            _ => "mx_nr_missing",
        };
        banner(ui, self.t(state), false);
        // Mixed: the package piece by piece, and its preparer. No direct download exists from
        // an official source (see crate::nrpkg), so the buttons build the nr structure, open
        // it, and lead to the official pages; the model is only ever the user's own extraction.
        if let Some(layer) = self.root.layer.clone() {
            // The folder exists before the player goes looking for it:
            // opening this section creates nr\dlssnr-amd\shaders (and
            // the README) once, pulling in loose pieces beside it.
            if !crate::nrpkg::dir_for(&layer.home, &layer.bin).join("dlssnr-amd").is_dir() {
                let _ = crate::nrpkg::prepare(&layer.home, &layer.bin);
            }
            let pieces = crate::nrpkg::inspect(&layer.home, &layer.bin);
            let (ok, missing) = (self.t("mx_nr_piece_ok"), self.t("mx_nr_piece_missing"));
            let runtime = pieces.runtime.map_or_else(|| missing.to_owned(), |n| format!("{ok} ({n})"));
            let shaders = if pieces.shaders > 0 { format!("{ok} ({})", pieces.shaders) } else { missing.to_owned() };
            let model = pieces.model.map_or_else(|| missing.to_owned(), |n| format!("{ok} ({n})"));
            banner(ui, &fmt(self.t("mx_nr_pieces"), &[&runtime, &shaders, &model]), !pieces.complete());
            // Mixed: the user's own nvngx_dlssnr.dll, imported by copy after a
            // version check (310.8.x/310.9.x); the model extraction itself is
            // the official tool's, declared in the guide and README-NR.txt.
            match &pieces.imported_dll {
                Some(v) => banner(ui, &fmt(self.t("mx_nr_imported"), &[v]), pieces.model.is_none()),
                None => banner(ui, self.t("mx_nr_not_imported"), false),
            }
            banner(ui, self.t("mx_nr_guide"), false);
            ui.horizontal_wrapped(|ui| {
                if button(ui, self.t("mx_nr_download"), true, 0.0, 32.0).clicked() {
                    // Creates nr\dlssnr-amd first, then the official
                    // page: the runtime download is the installer's,
                    // and the model is never downloaded (guide above).
                    let _ = crate::nrpkg::prepare(&layer.home, &layer.bin);
                    paths::open(crate::nrpkg::OPENNR_INSTALLER_RELEASES);
                }
                if button(ui, self.t("mx_nr_prepare"), false, 0.0, 32.0).clicked() {
                    match crate::nrpkg::prepare(&layer.home, &layer.bin) {
                        Ok((dir, moved)) => self.say(fmt(self.t("mx_nr_prepared"), &[&dir.display().to_string(), &moved.len().to_string()]), Kind::Info),
                        Err(e) => self.say(fmt(self.t("mx_nr_prepare_failed"), &[&format!("{e:#}")]), Kind::Warning),
                    }
                }
                if button(ui, self.t("mx_nr_import"), false, 0.0, 32.0).clicked() && self.folder_rx.is_none() {
                    // Pick the folder holding the user's own nvngx_dlssnr.dll;
                    // the import validates and copies it (see crate::nrpkg).
                    let (tx, rx) = channel();
                    let (title, start) = (self.t("mx_nr_import").to_owned(), layer.home.display().to_string());
                    std::thread::spawn(move || {
                        let _ = tx.send(paths::pick_folder(&title, &start, false));
                    });
                    self.folder_rx = Some((rx, "nr_import"));
                }
                if button(ui, self.t("mx_nr_open_folder"), false, 0.0, 32.0).clicked() {
                    // nr\dlssnr-amd itself, created on the way.
                    let dir = crate::nrpkg::prepare(&layer.home, &layer.bin)
                        .map(|(dir, _)| dir.join("dlssnr-amd"))
                        .unwrap_or_else(|_| pieces.dir.join("dlssnr-amd"));
                    paths::open(&dir.display().to_string());
                }
                if button(ui, self.t("mx_nr_official"), false, 0.0, 32.0).clicked() {
                    paths::open(crate::nrpkg::MOCHIZUKI_RELEASES);
                }
                if button(ui, self.t("mx_nr_opennr"), false, 0.0, 32.0).clicked() {
                    paths::open(crate::nrpkg::OPENNR_INSTALLER_RELEASES);
                }
                if button(ui, self.t("mx_nr_lmxxf"), false, 0.0, 32.0).clicked() {
                    paths::open(crate::nrpkg::LMXXF_REPO);
                }
            });
            ui.add_space(4.0);
        }
        }
        head(ui, self.t("grp_store"), false);
        self.toggle_card(ui, "store_ultimate", "store_ultimate", "store_ultimate_note", true);
        self.toggle_card(ui, "store_vice_city", "store_vice_city", "store_vice_city_note", true);
        let mut store_owned = self.s.get("store_owned").to_owned();
        let mut store_focused = false;
        egui::Frame::new()
            .fill(c::CARD)
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(self.t("store_owned_title")).font(title_font()));
                ui.add(egui::Label::new(RichText::new(self.t("store_owned_note")).font(desc()).color(c::SUB)).wrap());
                ui.add_space(6.0);
                let resp = ui.add_sized(
                    vec2(ui.available_width(), 32.0),
                    egui::TextEdit::singleline(&mut store_owned)
                        .hint_text(self.t("store_owned_hint"))
                        .font(body())
                        .align(Align2::LEFT_CENTER)
                        .margin(vec2(10.0, 6.0)),
                );
                store_focused = resp.has_focus();
            });
        ui.add_space(4.0);
        self.s.set("store_owned", if store_focused { store_owned.as_str() } else { store_owned.trim() });
        head(ui, self.t("grp_extra"), false);
        let mut extra = self.s.get("extra").to_owned();
        egui::Frame::new().fill(c::CARD).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(self.t("extra_title")).font(title_font()));
            ui.add(egui::Label::new(RichText::new(self.t("extra")).font(desc()).color(c::SUB)).wrap());
            ui.add_space(6.0);
            ui.add_sized(vec2(ui.available_width(), 32.0), egui::TextEdit::singleline(&mut extra).font(body()).align(Align2::LEFT_CENTER).margin(vec2(10.0, 6.0)));
        });
        self.s.set("extra", extra.trim());
    }

    /// Where the shader cache lives: Clancy's own `cache` folder by default, or one chosen (another
    /// drive with room, a faster one). Typed or picked; Default goes back to Clancy's folder.
    pub(super) fn cache_folder_card(&mut self, ui: &mut egui::Ui, bw: f32) {
        let Some(layer) = self.root.layer.clone() else { return };
        let mut dir = paths::cache_dir(&layer.home, self.s.get("cache_dir")).display().to_string();
        let (mut browse, mut default, mut typed) = (false, false, None);
        egui::Frame::new().fill(c::CARD).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(self.t("cache_folder")).font(title_font()));
            ui.add(egui::Label::new(RichText::new(self.t("cache_folder_note")).font(desc()).color(c::SUB)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let field = ui.available_width() - 2.0 * bw - 20.0;
                let edit = ui.add_sized(vec2(field, 32.0), egui::TextEdit::singleline(&mut dir).font(body()).align(Align2::LEFT_CENTER).margin(vec2(10.0, 6.0)));
                browse = button(ui, self.t("browse"), false, bw, 32.0).clicked();
                default = button(ui, self.t("b_default"), false, bw, 32.0).clicked();
                // A typed folder counts when the field is left: no moving, as a typed path may be
                // half written.
                if edit.lost_focus() && !dir.trim().is_empty() {
                    typed = Some(PathBuf::from(dir.trim().trim_end_matches('\\')));
                }
            });
        });
        ui.add_space(4.0);
        if let Some(t) = typed
            && t != paths::cache_dir(&layer.home, self.s.get("cache_dir"))
        {
            self.cache_folder_chosen(t);
        }
        if browse && self.folder_rx.is_none() {
            let (tx, rx) = channel();
            let (title, start) = (self.t("cache_folder_note").to_owned(), dir.clone());
            std::thread::spawn(move || {
                let _ = tx.send(paths::pick_folder(&title, &start, true));
            });
            self.folder_rx = Some((rx, "cache_dir"));
        }
        if default {
            self.cache_folder_chosen(layer.home.join("cache"));
        }
    }

    /// Where the title's data lives (saves, its settings): Clancy's own `data` folder by default, or
    /// one chosen, which every Clancy folder may share (a new version plays on the same saves, no
    /// import). Picked or typed; Default goes back to Clancy's folder.
    pub(super) fn data_folder_card(&mut self, ui: &mut egui::Ui, bw: f32) {
        let Some(layer) = self.root.layer.clone() else { return };
        let mut dir = layer.data.display().to_string();
        let (mut browse, mut default, mut typed) = (false, false, None);
        egui::Frame::new().fill(c::CARD).corner_radius(CornerRadius::ZERO).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(self.t("data_folder")).font(title_font()));
            ui.add(egui::Label::new(RichText::new(self.t("data_folder_note")).font(desc()).color(c::SUB)).wrap());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let field = ui.available_width() - 2.0 * bw - 20.0;
                let edit = ui.add_sized(vec2(field, 32.0), egui::TextEdit::singleline(&mut dir).font(body()).align(Align2::LEFT_CENTER).margin(vec2(10.0, 6.0)));
                browse = button(ui, self.t("browse"), false, bw, 32.0).clicked();
                default = button(ui, self.t("b_default"), false, bw, 32.0).clicked();
                if edit.lost_focus() && !dir.trim().is_empty() {
                    typed = Some(PathBuf::from(dir.trim().trim_end_matches('\\')));
                }
            });
        });
        ui.add_space(4.0);
        if let Some(t) = typed
            && t != layer.data
        {
            self.data_folder_chosen(t);
        }
        if browse && self.folder_rx.is_none() {
            let (tx, rx) = channel();
            let (title, start) = (self.t("data_folder_note").to_owned(), dir.clone());
            std::thread::spawn(move || {
                let _ = tx.send(paths::pick_folder(&title, &start, true));
            });
            self.folder_rx = Some((rx, "data_dir"));
        }
        if default {
            self.data_folder_chosen(layer.home.join("data"));
        }
    }

    /// A folder chosen for the title's data ([`Self::data_folder_card`]): another Clancy folder or
    /// its `data` folder is taken as its `data` folder. Its saves are used where it has any; where
    /// it has none and these do, copying these there is offered (nothing is moved or deleted).
    pub(super) fn data_folder_chosen(&mut self, picked: PathBuf) {
        let Some(layer) = self.root.layer.clone() else { return };
        if paths::game_running() {
            self.say(self.t("m_close_game"), Kind::Warning);
            return;
        }
        let id = paths::title_id(self.s.get("game_dir"));
        let to = data_of(&picked, id.as_deref());
        let from = layer.data.clone();
        if to == from {
            return;
        }
        if paths::nested(&from, &to) {
            self.say(self.t("m_data_nested"), Kind::Warning);
            return;
        }
        let own = layer.home.join("data");
        self.s.set("data_dir", if to == own { String::new() } else { to.display().to_string() });
        self.root.with_data(self.s.get("data_dir"));
        self.last_crash = None;
        let (there, newest) = services::saves_in(&to);
        let (here, _) = services::saves_in(&from);
        if there > 0 {
            let when = newest.map_or_else(String::new, |t| {
                paths::local_time(t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
            });
            self.say(fmt(self.t("m_data_using"), &[&to.display().to_string(), &there.to_string(), &when]), Kind::Info);
        } else if here > 0 {
            let ask = fmt(self.t("m_data_copy"), &[&here.to_string(), &to.display().to_string()]);
            self.ask(ask, Kind::Question, Then::CopyData(from, to));
        } else {
            self.say(fmt(self.t("m_data_set"), &[&to.display().to_string()]), Kind::Info);
        }
    }

    /// A new folder for the shader cache: kept, and what the old one holds offered to move there
    /// (a cache left behind means every shader compiled again).
    pub(super) fn cache_folder_chosen(&mut self, to: PathBuf) {
        let Some(layer) = self.root.layer.clone() else { return };
        let from = paths::cache_dir(&layer.home, self.s.get("cache_dir"));
        if paths::nested(&from, &to) && from != to {
            self.say(self.t("m_cache_nested"), Kind::Warning);
            return;
        }
        if to == layer.home.join("cache") {
            self.s.set("cache_dir", "");
        } else {
            self.s.set("cache_dir", to.display().to_string().trim_end_matches('\\'));
        }
        self.cache_sizes = None;
        let mb = paths::folder_mb(&from);
        if from != to && mb > 0 {
            let ask = fmt(self.t("m_cache_move"), &[&mb.to_string(), &to.display().to_string()]);
            self.ask(ask, Kind::Question, Then::MoveCache(from, to));
        }
    }

}

/// The data folder a folder picked for it stands for: a Clancy folder (its `data`), a data folder
/// (holding the title's folder), the title's folder (its parent), else the folder itself (a new one).
fn data_of(picked: &std::path::Path, title: Option<&str>) -> PathBuf {
    let picked = PathBuf::from(picked.display().to_string().trim().trim_end_matches('\\'));
    let Some(title) = title else { return picked };
    if picked.join(title).is_dir() {
        picked
    } else if picked.join("data").join(title).is_dir() {
        picked.join("data")
    } else if picked.file_name().is_some_and(|n| n.eq_ignore_ascii_case(title)) {
        picked.parent().map_or(picked.clone(), std::path::Path::to_path_buf)
    } else if picked.join("bin").join("clancy.exe").is_file() {
        picked.join("data")
    } else {
        picked
    }
}

#[cfg(test)]
mod data_folder_tests {
    use super::data_of;
    use std::path::PathBuf;

    #[test]
    fn a_picked_folder_stands_for_the_data_folder_it_holds_or_is() {
        let d = std::env::temp_dir().join(format!("clancy-data-of-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let install = d.join("Clancy-1.9.1");
        std::fs::create_dir_all(install.join("data").join("7952987A").join("saves")).unwrap();
        std::fs::create_dir_all(install.join("bin")).unwrap();
        std::fs::write(install.join("bin").join("clancy.exe"), "").unwrap();
        let data = install.join("data");
        let t = Some("7952987A");
        assert_eq!(data_of(&install, t), data);
        assert_eq!(data_of(&data, t), data);
        assert_eq!(data_of(&data.join("7952987A"), t), data);
        assert_eq!(data_of(&PathBuf::from(format!("{}\\", data.display())), t), data);
        // A new empty folder: itself; an install with no data yet: its data folder.
        let empty = d.join("Saves");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(data_of(&empty, t), empty);
        let fresh = d.join("Clancy-1.9.2");
        std::fs::create_dir_all(fresh.join("bin")).unwrap();
        std::fs::write(fresh.join("bin").join("clancy.exe"), "").unwrap();
        assert_eq!(data_of(&fresh, t), fresh.join("data"));
        // No game folder chosen yet: the folder as picked.
        assert_eq!(data_of(&install, None), install);
        let _ = std::fs::remove_dir_all(&d);
    }
}
