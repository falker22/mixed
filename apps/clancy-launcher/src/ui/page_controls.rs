//! The Controls page. Mixed: the keys in three groups — the layer's own
//! shortcuts (Da Mixed, `mixed-keys.ini` beside the settings), the
//! game's functions (the native controls' `truekeys.ini`) and the pad
//! (its scheme is the game's; remapping its buttons is a declared
//! second phase). A conflict is declared before anything is applied,
//! with Trocar (swap) or Cancelar, across the groups too: a game
//! function on F9 and the HUD are the same key, and the page says so.

use super::*;

use clancy_core::mixed_keys::{self, Chord};
use keymap::{KeyConflict, KeyTarget, SwapPlan};

/// A key group's heading inside the Keys section.
fn group_head(ui: &mut egui::Ui, s: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(s.to_uppercase()).font(strong()).color(c::FOCUS));
    ui.add_space(4.0);
}

impl App {
    pub(super) fn page_controls(&mut self, ui: &mut egui::Ui) {
        head(ui, self.t("grp_input"), true);
        let native = play::native_keys_active(&self.s);
        self.picker_card(ui, "input", "input", if native { "input_native" } else { "input_note" }, !native);
        self.toggle_card(ui, "first_person", "first_person", "first_person_note", true);
        head(ui, self.t("grp_keys"), false);
        ui.add(egui::Label::new(RichText::new(self.t("keys_note")).font(desc()).color(c::SUB)).wrap());
        ui.add_space(8.0);
        self.key_editor(ui, native);
        head(ui, self.t("grp_mouse"), false);
        self.picker_card(ui, "mouse_sens", "sens", "", true);
        self.toggle_card(ui, "invert_y", "invert", "invert_note", true);
        head(ui, self.t("grp_pad"), false);
        // Under SDL the DualSense's trigger effects and light bar are not sent: the switch is off there.
        let sdl = self.s.on("sdl_pads");
        self.toggle_card(ui, "ds_triggers", "triggers", if sdl { "triggers_sdl" } else { "triggers_note" }, !sdl);
        let was = self.s.on("sdl_pads");
        self.toggle_card(ui, "sdl_pads", "sdl", "sdl_note", true);
        // Turned on with SDL3 not here: fetched at once (as the status row's Get would).
        if !was && self.s.on("sdl_pads") && !play::has_sdl(self.root.layer.as_ref()) && self.task.is_none() && self.root.layer.is_some() {
            self.start_task(Work::Deps(vec![deps::Set::Sdl]));
        }
        if let Some(task) = &self.task
            && let Work::Deps(_) = task.work
        {
            let p = task.progress.lock().map(|p| p.clone()).unwrap_or_default();
            banner(ui, &format!("… {p}"), false);
        }
        banner(ui, self.t("pad_note"), false);
        self.game_options(ui, true);
    }

    /// A layer shortcut's name on the page.
    fn layer_label(&self, i: usize) -> &'static str {
        self.t(["keys_layer_menu", "keys_layer_hud", "keys_layer_nr", "keys_layer_nr_scale"][i])
    }

    /// Where `mixed-keys.ini` is: beside the title's `settings.ini`,
    /// where the engine reads it (`mixed_keys::init_beside`).
    fn layer_path(&self) -> Option<PathBuf> {
        let layer = self.root.layer.as_ref()?;
        options::Files::of(layer, self.s.get("game_dir")).map(|f| f.settings.with_file_name(mixed_keys::FILE_NAME))
    }

    /// The layer chords as the file gives them (the defaults where
    /// there is no file yet), and what was wrong in it, if anything.
    fn read_layer(&self) -> (Option<PathBuf>, [Chord; 4], Vec<String>) {
        let path = self.layer_path();
        let parsed = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| mixed_keys::parse(&text));
        match parsed {
            Some(parsed) => (path, parsed.chords, parsed.warnings),
            None => (path, mixed_keys::defaults(), Vec::new()),
        }
    }

    /// The layer chords written to `mixed-keys.ini`, through a new file
    /// put in its place, as the engine saves its own files. The running
    /// game re-reads it by its mtime, within a second.
    fn write_layer(&mut self, path: &Path, chords: [Chord; 4]) -> bool {
        let new = path.with_extension("ini.new");
        let done = std::fs::write(&new, mixed_keys::render(chords)).and_then(|()| std::fs::rename(&new, path));
        match done {
            Ok(()) => true,
            Err(e) => {
                self.key_note = format!("{}: {e}", path.display());
                false
            }
        }
    }

    /// The three key groups, with search, declared conflicts and
    /// restoring defaults per group and overall.
    fn key_editor(&mut self, ui: &mut egui::Ui, native: bool) {
        let game_ini = PathBuf::from(self.s.get("game_dir").trim()).join(nativekeys::INI);
        let game_text = native.then(|| std::fs::read_to_string(&game_ini).ok()).flatten();
        let (layer_path, chords, warnings) = self.read_layer();
        let game = game_text.as_deref().map(|text| (game_ini.as_path(), text));

        // Waiting for a key: read from Windows, once the click that
        // started it is let go; Esc, or leaving the window, gives up.
        if let Some((target, armed)) = self.key_wait {
            ui.ctx().request_repaint();
            let down = |vk: u16| keymap::os_down(vk);
            if !ui.ctx().input(|i| i.focused) {
                self.key_wait = None;
            } else if !armed {
                if !keymap::any_down(&down) {
                    self.key_wait = Some((target, true));
                }
            } else {
                match target {
                    KeyTarget::Layer(i) => {
                        if let Some(chord) = keymap::pressed_layer(&down) {
                            self.key_wait = None;
                            if chord.vk != 0x1B {
                                self.propose_layer(i, chord, chords, layer_path.as_deref(), game);
                            }
                            ui.ctx().request_repaint();
                            return;
                        }
                    }
                    KeyTarget::Game(n) => {
                        if let Some(key) = keymap::pressed(&down) {
                            self.key_wait = None;
                            if key != "Esc" {
                                self.propose_game(n, key, chords, game);
                            }
                            ui.ctx().request_repaint();
                            return;
                        }
                    }
                }
            }
        }
        let waiting = self.key_wait.map(|(target, _)| target);
        let query = self.key_search.trim().to_lowercase();
        let matches = |label: &str, cap: &str| {
            query.is_empty() || label.to_lowercase().contains(&query) || cap.to_lowercase().contains(&query)
        };

        // Search and restoring everything.
        ui.horizontal(|ui| {
            let hint = self.t("keys_search");
            ui.add_sized(vec2(280.0, 32.0), egui::TextEdit::singleline(&mut self.key_search).hint_text(hint).font(body()).margin(vec2(10.0, 6.0)));
            ui.add_space(10.0);
            if button(ui, self.t("keys_default_all"), false, 0.0, 32.0).clicked() {
                self.key_wait = None;
                self.key_conflict = None;
                let mut done = true;
                if let Some(path) = &layer_path {
                    done = self.write_layer(path, mixed_keys::defaults());
                }
                if let Some((ini, text)) = game {
                    done = std::fs::write(ini, keymap::defaults(text)).is_ok() && done;
                }
                if done {
                    self.key_note = self.t("keys_defaulted").to_owned();
                }
            }
            let note = if waiting.is_some() { self.t("keys_waiting").to_owned() } else { self.key_note.clone() };
            ui.label(RichText::new(note).font(desc()).color(if waiting.is_some() { c::ACCENT } else { c::SUB }));
        });

        // A conflict declared, waiting for its answer.
        if let Some(conflict) = self.key_conflict.clone() {
            ui.add_space(8.0);
            let cap = keymap::chord_cap(conflict.chord);
            let text = if conflict.swap.is_some() {
                fmt(self.t("keys_conflict"), &[&cap, &conflict.owner])
            } else {
                fmt(self.t("keys_conflict_fixed"), &[&cap, &conflict.owner])
            };
            banner(ui, &text, true);
            ui.horizontal(|ui| {
                if conflict.swap.is_some() && button(ui, self.t("keys_swap"), true, 0.0, 32.0).clicked() {
                    self.key_conflict = None;
                    self.apply_conflict(&conflict, chords, layer_path.as_deref(), game);
                }
                if button(ui, self.t("keys_cancel"), false, 0.0, 32.0).clicked() {
                    self.key_conflict = None;
                }
            });
        }
        if let Some(warning) = warnings.first() {
            banner(ui, &fmt(self.t("keys_file_warning"), &[warning]), true);
        }

        // Da Mixed: the layer's own shortcuts.
        group_head(ui, self.t("keys_grp_mixed"));
        if layer_path.is_none() {
            banner(ui, self.t("keys_layer_unknown"), true);
        }
        let mut clicked = None;
        let mut reset_one = None;
        for (i, def) in mixed_keys::ACTIONS.iter().enumerate() {
            let label = self.layer_label(i);
            let cap = keymap::chord_cap(chords[i]);
            if !matches(label, &cap) {
                continue;
            }
            let changed = chords[i] != def.default;
            let r = ui.horizontal(|ui| {
                ui.set_height(34.0);
                if changed {
                    ui.label(RichText::new("●").font(desc()).color(c::WARN));
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new(label).font(body()).color(c::TEXT));
                    ui.label(RichText::new(self.t(["keys_layer_menu_note", "keys_layer_hud_note", "keys_layer_nr_note", "keys_layer_nr_scale_note"][i])).font(desc()).color(c::SUB));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.0);
                    let shown = if waiting == Some(KeyTarget::Layer(i)) { "…".to_owned() } else { cap.clone() };
                    if keycap(ui, &shown, waiting == Some(KeyTarget::Layer(i)), layer_path.is_some()).clicked() && layer_path.is_some() {
                        clicked = Some(KeyTarget::Layer(i));
                    }
                    if changed && button(ui, self.t("keys_reset_one"), false, 0.0, 26.0).clicked() {
                        reset_one = Some(i);
                    }
                });
            });
            let rect = r.response.rect;
            ui.painter().hline(rect.left()..=rect.right() - 10.0, rect.bottom() + 0.5, Stroke::new(1.0, c::LINE));
        }
        if let Some(i) = reset_one {
            self.propose_layer(i, mixed_keys::ACTIONS[i].default, chords, layer_path.as_deref(), game);
        }
        ui.add_space(8.0);
        if button(ui, self.t("keys_default"), false, 0.0, 32.0).clicked()
            && let Some(path) = &layer_path
        {
            self.key_wait = None;
            self.key_conflict = None;
            if self.write_layer(path, mixed_keys::defaults()) {
                self.key_note = self.t("keys_defaulted").to_owned();
            }
        }

        // Do jogo: the native controls' functions.
        group_head(ui, self.t("keys_grp_game"));
        match game {
            Some((ini, text)) => {
                let shown: Vec<usize> = keymap::FUNCTIONS
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| {
                        let now = keymap::current(text, f);
                        matches(self.t(&format!("kb_{}", f.id)), now.map_or_else(String::new, keymap::cap).as_str())
                    })
                    .map(|(n, _)| n)
                    .collect();
                let half = shown.len().div_ceil(2);
                ui.columns(2, |cols| {
                    for (col, ui) in cols.iter_mut().enumerate() {
                        for &n in shown.iter().skip(col * half).take(half) {
                            let f = &keymap::FUNCTIONS[n];
                            let now = keymap::current(text, f);
                            let r = ui.horizontal(|ui| {
                                ui.set_height(34.0);
                                if now.is_some_and(|key| key != f.key) {
                                    ui.label(RichText::new("●").font(desc()).color(c::WARN));
                                }
                                ui.label(RichText::new(self.t(&format!("kb_{}", f.id))).font(body()).color(c::TEXT));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(10.0);
                                    let shown_cap = if waiting == Some(KeyTarget::Game(n)) {
                                        "…".to_owned()
                                    } else {
                                        now.map_or_else(|| "—".to_owned(), keymap::cap)
                                    };
                                    if keycap(ui, &shown_cap, waiting == Some(KeyTarget::Game(n)), now.is_some()).clicked() {
                                        clicked = Some(KeyTarget::Game(n));
                                    }
                                });
                            });
                            let rect = r.response.rect;
                            ui.painter().hline(rect.left()..=rect.right() - 10.0, rect.bottom() + 0.5, Stroke::new(1.0, c::LINE));
                        }
                    }
                });
                ui.add_space(8.0);
                if button(ui, self.t("keys_default"), false, 0.0, 32.0).clicked() {
                    self.key_wait = None;
                    self.key_conflict = None;
                    self.key_note = match std::fs::write(ini, keymap::defaults(text)) {
                        Ok(()) => self.t("keys_defaulted").to_owned(),
                        Err(e) => format!("{}: {e}", ini.display()),
                    };
                }
            }
            None if native => {
                banner(ui, &fmt(self.t("keys_unread"), &[&game_ini.display().to_string()]), true);
            }
            None => {
                banner(ui, self.t("keys_game_off"), false);
            }
        }

        // Controle (pad): the game's scheme; button remapping is phase 2.
        group_head(ui, self.t("keys_grp_pad"));
        if matches(self.t("keys_pad_scheme"), "pad") {
            ui.horizontal(|ui| {
                ui.set_height(34.0);
                ui.label(RichText::new(self.t("keys_pad_scheme")).font(body()).color(c::TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(10.0);
                    let _ = keycap(ui, "—", false, false);
                });
            });
            ui.add(egui::Label::new(RichText::new(self.t("keys_pad_phase2")).font(desc()).color(c::SUB)).wrap());
        }

        if let Some(target) = clicked {
            self.key_conflict = None;
            self.key_wait = if waiting == Some(target) { None } else { Some((target, false)) };
        }
    }

    /// A layer shortcut given `chord`: applied at once, or declared as
    /// a conflict where another row already has it.
    fn propose_layer(&mut self, i: usize, chord: Chord, chords: [Chord; 4], layer_path: Option<&Path>, game: Option<(&Path, &str)>) {
        if chords[i] == chord {
            return;
        }
        if let Some(fixed) = chord.reserved() {
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Layer(i),
                chord,
                owner: fixed.to_owned(),
                swap: None,
            });
            return;
        }
        if let Some(other) = (0..4).find(|&j| j != i && chords[j] == chord) {
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Layer(i),
                chord,
                owner: self.layer_label(other).to_owned(),
                swap: Some(SwapPlan::LayerLayer { other }),
            });
            return;
        }
        // A plain chord on a game function's key: the two would fire
        // together, so it is a conflict like any other.
        if chord.is_plain()
            && let Some((_, text)) = game
            && let Some(name) = mixed_keys::key_name(chord.vk)
            && let Some(n) = keymap::FUNCTIONS.iter().position(|f| keymap::current(text, f) == Some(name))
        {
            let game_to = self.game_key_for(i, n, chords, text);
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Layer(i),
                chord,
                owner: self.t(&format!("kb_{}", keymap::FUNCTIONS[n].id)).to_owned(),
                swap: game_to.map(|game_to| SwapPlan::LayerGame { game: n, game_to }),
            });
            return;
        }
        let Some(path) = layer_path else { return };
        let mut next = chords;
        next[i] = chord;
        if self.write_layer(path, next) {
            self.key_note = fmt(self.t("keys_layer_moved"), &[self.layer_label(i), &keymap::chord_cap(chord)]);
        }
    }

    /// Where game function `n` goes when layer shortcut `i` takes its
    /// key: the shortcut's old plain key where that is free, else the
    /// function's default, else the first free key. `None` where no
    /// key is free (the swap is then refused, declared).
    fn game_key_for(&self, i: usize, n: usize, chords: [Chord; 4], text: &str) -> Option<String> {
        let taken: Vec<&str> = keymap::FUNCTIONS.iter().filter_map(|f| keymap::current(text, f)).collect();
        let layer_plain: Vec<&str> = chords
            .iter()
            .enumerate()
            .filter(|(j, c)| *j != i && c.is_plain())
            .filter_map(|(_, c)| mixed_keys::key_name(c.vk))
            .collect();
        let free = |name: &str| {
            !taken.contains(&name)
                && !layer_plain.contains(&name)
                && keymap::vk_of(name).is_some_and(|vk| Chord::plain(vk as u8).reserved().is_none())
        };
        let old = chords[i];
        if old.is_plain()
            && let Some(name) = mixed_keys::key_name(old.vk)
            && free(name)
        {
            return Some(name.to_owned());
        }
        let default = keymap::FUNCTIONS[n].key;
        if free(default) {
            return Some(default.to_owned());
        }
        keymap::KEYS.iter().map(|(name, _)| *name).find(|name| free(name)).map(str::to_owned)
    }

    /// A game function given `key`: applied at once (the two keys swap
    /// everything they do), or declared as a conflict where a layer
    /// shortcut or another function already has it.
    fn propose_game(&mut self, n: usize, key: &str, chords: [Chord; 4], game: Option<(&Path, &str)>) {
        let Some((ini, text)) = game else { return };
        let Some(now) = keymap::current(text, &keymap::FUNCTIONS[n]) else { return };
        if now == key {
            return;
        }
        if let Some(vk) = keymap::vk_of(key)
            && let Some(fixed) = Chord::plain(vk as u8).reserved()
        {
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Game(n),
                chord: Chord::plain(vk as u8),
                owner: fixed.to_owned(),
                swap: None,
            });
            return;
        }
        if let Some(layer) = (0..4).find(|&j| chords[j].is_plain() && mixed_keys::key_name(chords[j].vk) == Some(key)) {
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Game(n),
                chord: chords[layer],
                owner: self.layer_label(layer).to_owned(),
                swap: Some(SwapPlan::GameLayer { layer }),
            });
            return;
        }
        if let Some(other) = keymap::FUNCTIONS
            .iter()
            .enumerate()
            .find(|(m, f)| *m != n && keymap::current(text, f) == Some(key))
            .map(|(m, _)| m)
        {
            self.key_conflict = Some(KeyConflict {
                target: KeyTarget::Game(n),
                chord: Chord::plain(keymap::vk_of(key).unwrap_or(0) as u8),
                owner: self.t(&format!("kb_{}", keymap::FUNCTIONS[other].id)).to_owned(),
                swap: Some(SwapPlan::GameGame),
            });
            return;
        }
        self.rebind_game(ini, text, n, key);
    }

    /// Function `n` moved to `key` in `ini`: its key and `key` swap
    /// everything they do, in every state.
    fn rebind_game(&mut self, ini: &Path, text: &str, n: usize, key: &str) {
        let f = &keymap::FUNCTIONS[n];
        let Some(now) = keymap::current(text, f) else { return };
        if now == key {
            return;
        }
        let swapped = keymap::swap_in(text, now, key);
        self.key_note = match std::fs::write(ini, swapped) {
            Ok(()) => fmt(self.t("keys_moved"), &[self.t(&format!("kb_{}", f.id)), &keymap::cap(key), &keymap::cap(now)]),
            Err(e) => format!("{}: {e}", ini.display()),
        };
    }

    /// Trocar: the declared conflict's swap, across whichever groups.
    fn apply_conflict(&mut self, conflict: &KeyConflict, chords: [Chord; 4], layer_path: Option<&Path>, game: Option<(&Path, &str)>) {
        match (&conflict.target, &conflict.swap) {
            (KeyTarget::Layer(i), Some(SwapPlan::LayerLayer { other })) => {
                let Some(path) = layer_path else { return };
                let mut next = chords;
                next.swap(*i, *other);
                if self.write_layer(path, next) {
                    self.key_note = fmt(self.t("keys_layer_moved"), &[self.layer_label(*i), &keymap::chord_cap(conflict.chord)]);
                }
            }
            (KeyTarget::Game(n), Some(SwapPlan::GameGame)) => {
                let (Some((ini, text)), Some(name)) = (game, mixed_keys::key_name(conflict.chord.vk)) else { return };
                self.rebind_game(ini, text, *n, name);
            }
            (KeyTarget::Game(n), Some(SwapPlan::GameLayer { layer })) => {
                let (Some(path), Some((ini, text)), Some(name)) = (layer_path, game, mixed_keys::key_name(conflict.chord.vk)) else { return };
                let Some(now) = keymap::current(text, &keymap::FUNCTIONS[*n]).map(str::to_owned) else { return };
                let Some(vk) = keymap::vk_of(&now) else { return };
                let mut next = chords;
                next[*layer] = Chord::plain(vk as u8);
                if self.write_layer(path, next) {
                    self.rebind_game(ini, text, *n, name);
                }
            }
            (KeyTarget::Layer(i), Some(SwapPlan::LayerGame { game: n, game_to })) => {
                let (Some(path), Some((ini, text))) = (layer_path, game) else { return };
                let mut next = chords;
                next[*i] = conflict.chord;
                if self.write_layer(path, next) {
                    // The function moves to game_to; its old key is the
                    // shortcut's now, and swap_in trades the rest.
                    self.rebind_game(ini, text, *n, game_to);
                }
            }
            _ => {}
        }
    }
}
