//! The Mods page.

use super::*;

impl App {
    /// The mods `clancy.exe` loads from its mods folders, each with its switch (a mod turned off
    /// is renamed to `.off`), the switch for all of them, and the folder.
    /// Runtimes only (OptiScaler, native keys): mods moved to their own
    /// tab in build 27.
    pub(super) fn page_runtimes(&mut self, ui: &mut egui::Ui) {
        self.page_mods_split(ui, true);
    }

    /// The separate Mods section: the mods folders, each mod's switch
    /// and Homestead, visible without digging through Runtimes.
    pub(super) fn page_mods_only(&mut self, ui: &mut egui::Ui) {
        self.page_mods_split(ui, false);
    }

    fn page_mods_split(&mut self, ui: &mut egui::Ui, runtimes: bool) {
        let Some(layer) = self.root.layer.clone() else {
            banner(ui, self.t("m_no_layer"), true);
            return;
        };
        let view = match &self.mods_view {
            Some(v) => v.clone(),
            None => {
                let dirs = mods::dirs(&layer);
                let list = mods::list(&dirs);
                let log = std::fs::read(layer.home.join("logs").join("play.log")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let v = ModsView { failures: mods::failures(&log), loaded: mods::loaded(&log), dirs, list, opti: optiscaler::state(&layer.bin) };
                self.mods_view = Some(v.clone());
                v
            }
        };
        if runtimes {
            self.optiscaler_cards(ui, &layer, &view.opti);
            self.native_keys_card(ui);
            return;
        }
        head(ui, self.t("grp_mods"), true);
        self.toggle_card(ui, "mods", "mods_load", "mods_load_note", true);
        // Homestead first: it is the mod Fernando asked to switch here.
        self.homestead_card(ui, &layer, &view);
        let keys = ["b_open", "b_refresh"];
        let bw = keys.iter().map(|k| ui.fonts_mut(|f| f.layout_no_wrap(self.t(k).to_owned(), body(), c::TEXT).size().x) + 36.0).fold(100.0, f32::max);
        let folders: Vec<String> = view.dirs.iter().map(|d| d.display().to_string()).collect();
        let note = fmt(self.t("mods_folders_note"), &[&folders.join("\n")]);
        let mut act = "";
        card(ui, self.t("mods_folders"), &note, true, |ui| {
            if button(ui, self.t("b_open"), false, bw, 32.0).clicked() {
                act = "open";
            }
            if button(ui, self.t("b_refresh"), false, bw, 32.0).clicked() {
                act = "refresh";
            }
        });
        banner(ui, self.t("mods_trust"), true);
        banner(ui, self.t("mods_rc"), true);
        if view.list.is_empty() {
            banner(ui, self.t("mods_none"), false);
        }
        let (on_word, off_word) = (self.t("on"), self.t("off"));
        let mut flip: Option<(usize, bool)> = None;
        for (i, m) in view.list.iter().enumerate() {
            let kb = paths::thousands(m.size.div_ceil(1024), self.lang.thousands());
            let mut note = format!("{}  ·  {kb} KB", m.dir.display());
            if let Some(t) = m.modified {
                note = format!("{note}  ·  {}", paths::local_time(t));
            }
            if let Some(first) = &m.shadowed_by {
                note = format!("{note}\n{}", fmt(self.t("mod_shadowed"), &[&first.display().to_string()]));
            } else if let Some(f) = mods::failure_of(m, &view.failures) {
                note = format!("{note}\n{}", fmt(self.t("mod_failed"), &[&f.code.to_string()]));
            } else if mods::did_load(m, &view.loaded) {
                note = format!("{note}\n{}", self.t("mod_loaded"));
            } else if m.on {
                note = format!("{note}\n{}", self.t("mod_unseen"));
            }
            let mut on = m.on;
            card(ui, &m.name, &note, true, |ui| {
                if toggle(ui, &mut on, on_word, off_word) {
                    flip = Some((i, on));
                }
            });
        }
        match act {
            "open" => {
                let dir = mods::main_dir(&layer);
                let _ = std::fs::create_dir_all(&dir);
                paths::open(&dir.display().to_string());
            }
            "refresh" => self.mods_view = None,
            _ => {}
        }
        if let Some((i, on)) = flip
            && let Some(m) = view.list.get(i)
        {
            if paths::game_running() {
                self.say(self.t("m_close_game"), Kind::Warning);
            } else if on
                && let Err(e) = play::backup_saves(&layer.data, &layer.home.join("backups"), &paths::stamp_now())
            {
                // No backup, no new mod: an experimental mod can write the save.
                self.say(fmt(self.t("m_mod_backup"), &[&e.to_string()]), Kind::Warning);
            } else if let Err(e) = mods::set_on(m, on) {
                self.say(fmt(self.t("m_mod_rename"), &[&m.path().display().to_string(), &e.to_string()]), Kind::Warning);
            }
            self.mods_view = None;
        }
    }

    /// Homestead: one switch. Turning it on backs the saves up first,
    /// then downloads the official release ZIP (seven/homestead,
    /// SHA-256 checked against its SHA256SUMS.txt; see
    /// `crate::homestead`) into the main mods folder — or simply turns
    /// an installed copy back on. Turning it off renames the DLL to
    /// `.off`, like any mod. Compatibility on Mixed/AMD is declared,
    /// not proven, in the note.
    fn homestead_card(&mut self, ui: &mut egui::Ui, layer: &paths::Layer, view: &ModsView) {
        let mut roots = vec![layer.home.clone(), layer.bin.clone()];
        roots.extend(view.dirs.iter().cloned());
        let found = mods::homestead(&view.list, &roots);
        head(ui, self.t("homestead_title"), false);
        let busy = matches!(self.task.as_ref().map(|t| &t.work), Some(Work::Homestead(_)));
        let (on_word, off_word) = (self.t("on"), self.t("off"));
        let mut on = found.mod_file.as_ref().is_some_and(|m| m.on);
        let mut flip = false;
        let note = fmt(self.t("homestead_note"), &[crate::homestead::VERSION]);
        card(ui, "Homestead", &note, !busy && self.task.is_none(), |ui| {
            if toggle(ui, &mut on, on_word, off_word) {
                flip = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.hyperlink_to(
                RichText::new(format!("seven/homestead {} (oficial / official)", crate::homestead::VERSION))
                    .font(small())
                    .color(c::SUB),
                crate::homestead::PAGE,
            );
        });
        if busy {
            if let Some(task) = &self.task {
                let p = task.progress.lock().map(|p| p.clone()).unwrap_or_default();
                banner(ui, &format!("\u{2026} {p}"), false);
            }
            return;
        }
        if !flip {
            return;
        }
        if paths::game_running() {
            self.say(self.t("m_close_game"), Kind::Warning);
            return;
        }
        if !on {
            if let Some(m) = &found.mod_file
                && let Err(e) = mods::set_on(m, false)
            {
                self.say(fmt(self.t("m_mod_rename"), &[&m.path().display().to_string(), &e.to_string()]), Kind::Warning);
            }
            self.mods_view = None;
            return;
        }
        // No backup, no Homestead: it writes the save.
        if let Err(e) = play::backup_saves(&layer.data, &layer.home.join("backups"), &paths::stamp_now()) {
            self.say(fmt(self.t("m_mod_backup"), &[&e.to_string()]), Kind::Warning);
            return;
        }
        self.s.set("mods", "on");
        match &found.mod_file {
            // Already installed whole, just off: no download needed. A
            // DLL whose Homestead folder is gone is reinstalled instead.
            Some(m) if m.dir.join("Homestead").is_dir() => {
                if let Err(e) = mods::set_on(m, true) {
                    self.say(fmt(self.t("m_mod_rename"), &[&m.path().display().to_string(), &e.to_string()]), Kind::Warning);
                }
                self.mods_view = None;
            }
            _ => self.start_task(Work::Homestead(mods::main_dir(layer))),
        }
    }

    /// OptiScaler for frame generation on RTX 20 and 30 cards, and MFG Unlocker with it: each a
    /// switch that downloads and installs it into `bin` (asked first), or removes what the
    /// launcher installed. Off on a card that is not NVIDIA's (Streamline is NVIDIA's), unless
    /// installed: it can always be turned off.
    pub(super) fn optiscaler_cards(&mut self, ui: &mut egui::Ui, layer: &paths::Layer, st: &optiscaler::State) {
        use optiscaler::Part;
        // Mixed: NVIDIA's tools only for the shown NVIDIA vendor,
        // unless installed (it can always be turned off). Turning it
        // on still follows the real card, below.
        if self.vendor_shown() != "nvidia" && st.manifest.optiscaler.is_none() && st.manifest.unlocker.is_none() {
            return;
        }
        head(ui, self.t("grp_fg_tools"), true);
        let busy = self.task.is_some();
        let (on_word, off_word) = (self.t("on"), self.t("off"));
        let installed = st.manifest.optiscaler.is_some();
        let mut state = match &st.manifest.optiscaler {
            Some(v) if st.changed.is_empty() => fmt(self.t("os_state_on"), &[v]),
            Some(v) => fmt(self.t("os_state_changed"), &[v, &st.changed.join(", ")]),
            None if !st.foreign.is_empty() => fmt(self.t("os_state_foreign"), &[&st.foreign.join(", ")]),
            None => self.t("os_state_none").to_owned(),
        };
        if installed && !play::has_streamline(Some(layer)) {
            state = format!("{state}. {}", self.t("os_no_streamline"));
        }
        let note = format!("{}\n{state}", self.t(if self.vendor_shown() == "nvidia" { "os_note" } else { "os_note_other" }));
        let mut os_on = installed;
        let mut click: Option<(Part, bool)> = None;
        card(ui, self.t("os_title"), &note, (self.has_nvidia || installed) && !busy, |ui| {
            if toggle(ui, &mut os_on, on_word, off_word) {
                click = Some((Part::OptiScaler, os_on));
            }
        });
        let unlocker = st.manifest.unlocker.is_some();
        let mfg_state = match &st.manifest.unlocker {
            Some(v) => fmt(self.t("mfg_state_on"), &[v]),
            None if !st.foreign_unlocker.is_empty() => self.t("mfg_state_foreign").to_owned(),
            None => self.t("os_state_none").to_owned(),
        };
        let mfg_note = format!("{}\n{mfg_state}", fmt(self.t("mfg_note"), &[optiscaler::UNLOCKER_VERSION]));
        let mut mfg_on = unlocker;
        card(ui, self.t("mfg_title"), &mfg_note, (installed || unlocker) && !busy, |ui| {
            if toggle(ui, &mut mfg_on, on_word, off_word) {
                click = Some((Part::Unlocker, mfg_on));
            }
        });
        if let Some(task) = &self.task
            && let Work::OptiScaler(..) = task.work
        {
            let p = task.progress.lock().map(|p| p.clone()).unwrap_or_default();
            banner(ui, &format!("… {p}"), false);
        }
        let Some((part, on)) = click else { return };
        if paths::game_running() {
            self.say(self.t("m_close_game"), Kind::Warning);
            return;
        }
        let bin = layer.bin.display().to_string();
        let foreign = match part {
            Part::OptiScaler => &st.foreign,
            Part::Unlocker => &st.foreign_unlocker,
        };
        if on && !foreign.is_empty() {
            self.say(fmt(self.t("m_os_foreign"), &[&foreign.join(", "), &bin]), Kind::Warning);
        } else if on {
            let ask = match part {
                Part::OptiScaler => fmt(self.t("m_os_get"), &[optiscaler::VERSION, &(optiscaler::SIZE >> 20).to_string(), &bin, optiscaler::PAGE]),
                Part::Unlocker => fmt(self.t("m_mfg_get"), &[optiscaler::UNLOCKER_VERSION, &(optiscaler::UNLOCKER_SIZE >> 20).max(1).to_string(), &bin, optiscaler::UNLOCKER_PAGE]),
            };
            self.ask(ask, Kind::Question, Then::OptiScaler(part));
        } else {
            match optiscaler::remove(&layer.bin, part) {
                Ok(r) => {
                    let removed = if r.removed.is_empty() { "-".to_owned() } else { r.removed.join(", ") };
                    let mut text = fmt(self.t("m_os_removed"), &[&bin, &removed]);
                    if !r.kept.is_empty() {
                        text = format!("{text}\n\n{}", fmt(self.t("m_os_kept"), &[&r.kept.join(", ")]));
                    }
                    self.say(text, Kind::Info);
                }
                Err(e) => self.say(fmt(self.t("m_os_failed"), &[&format!("{e:#}")]), Kind::Warning),
            }
            self.mods_view = None;
        }
    }


    /// The native keyboard and mouse controls, an optional mod for keyboard and mouse players
    /// (with them the game does not switch to a controller): set up or taken out by the switch.
    fn native_keys_card(&mut self, ui: &mut egui::Ui) {
        head(ui, self.t("grp_native_keys"), false);
        let was = self.s.on("native_keys");
        self.toggle_card(ui, "native_keys", "native_keys", "native_keys_note", self.task.is_none() && self.ok());
        if was != self.s.on("native_keys") && self.task.is_none() {
            self.keys_tried = true;
            self.start_task(Work::NativeKeys(self.s.on("native_keys"), false));
        }
        ui.horizontal(|ui| {
            ui.add_space(2.0);
            ui.hyperlink_to(RichText::new(format!("truekeys {} (GPL-3.0)", nativekeys::VERSION)).font(small()).color(c::SUB), nativekeys::PAGE);
        });
        if let Some(task) = &self.task
            && let Work::NativeKeys(..) = task.work
        {
            let p = task.progress.lock().map(|p| p.clone()).unwrap_or_default();
            banner(ui, &format!("… {p}"), false);
        }
    }
}
