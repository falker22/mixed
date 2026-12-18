//! The five pages the side bar shows, made of the older pages' parts: Home (the game folder,
//! the suggestion, updates and the status), Graphics (the window and the picture), Controls,
//! Mods (since 1.9; F10's own options are at the end of Graphics and Controls) and Support (logs, saves, the cache,
//! the GPU timeout, the launcher, and the advanced options behind a switch).

use super::*;

impl App {
    pub(super) fn page_home(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        ui.label(RichText::new(if self.ok() { self.t("hero_ready") } else { self.t("hero_missing") }).font(head_font(30.0)).color(c::WHITE));
        ui.label(RichText::new(format!("Mixed · Clancy {} · {}", self.root.version, if pt_br { "os ajustes são salvos sozinhos." } else { "your settings save themselves." })).font(body()).color(c::SUB));
        ui.add_space(24.0);
        self.reco_card(ui);
        ui.add_space(18.0);
        self.preset_cards(ui);
        ui.add_space(24.0);
        let mut all = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(if pt_br { "AJUSTES RÁPIDOS" } else { "QUICK SETTINGS" }).font(cond(10.5)).extra_letter_spacing(2.0).color(c::SUB));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let link = ui.add(egui::Label::new(RichText::new(if pt_br { "Todos os ajustes  →" } else { "All settings  →" }).font(strong()).color(c::TEXT)).sense(Sense::click()));
                all = link.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
            });
        });
        if all {
            self.page = PAGES.iter().position(|p| p.0 == "graphics").unwrap_or(self.page);
        }
        ui.add_space(4.0);
        rule(ui);
        self.picker_card(ui, "console", "console", "console_note", true);
        self.picker_card(ui, "resolution", "resolution", "resolution_note", true);
        self.upscaler_row(ui);
        self.framegen_row(ui);
        {
            // The cap, with a short note (the long one stays on the settings page).
            let (values, labels) = self.choices("frame_rate");
            let mut cur = self.s.get("frame_rate").to_owned();
            let mut changed = false;
            card(ui, self.t("rate"), if pt_br { "O máximo de quadros por segundo." } else { "The most frames a second." }, true, |ui| {
                changed = picker(ui, "frame_rate", &values, &labels, &mut cur, 250.0);
            });
            if changed {
                self.s.set("frame_rate", cur);
            }
        }
        ui.add_space(22.0);
        self.last_game(ui);
        ui.add_space(18.0);
        egui::CollapsingHeader::new(RichText::new(self.t("game_folder")).font(strong()).color(c::SUB)).default_open(self.s.get("game_dir").is_empty()).show(ui, |ui| self.game_folder(ui));
        ui.add_space(14.0);
        self.facts(ui);
    }

    /// "Your last game": the build's log read back in a few lines, and every log of that game
    /// put together in one file on the Desktop, to send.
    fn last_game(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        ui.label(RichText::new(if pt_br { "ÚLTIMO JOGO" } else { "LAST GAME" }).font(cond(10.5)).extra_letter_spacing(2.0).color(c::SUB));
        ui.add_space(4.0);
        rule(ui);
        ui.add_space(8.0);
        let log = crate::mapa::util::play_log().filter(|p| p.is_file());
        let mut analyze = false;
        let mut bundle = false;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(log.is_some(), |ui| {
                analyze = outline_button(ui, if pt_br { "Analisar meu último jogo" } else { "Analyze my last game" }, c::ACCENT).clicked();
                ui.add_space(8.0);
                bundle = outline_button(ui, if pt_br { "Juntar logs para enviar" } else { "Bundle the logs to send" }, c::SUB)
                    .on_hover_text(if pt_br { "Junta o resumo, o play-out.log e o play.log num arquivo só, na Área de Trabalho" } else { "Puts the summary, play-out.log and play.log in one file on the Desktop" })
                    .clicked();
            });
            if log.is_none() {
                ui.label(RichText::new(if pt_br { "Ainda não há log: jogue uma vez pela Mixed." } else { "No log yet: play once through Mixed." }).font(desc()).color(c::DIM));
            }
        });
        if let Some(log) = &log {
            if analyze {
                match std::fs::read_to_string(log) {
                    Ok(t) => self.last_report = Some(crate::report::summary(&crate::report::analyze(&crate::report::plain(&t)), !pt_br)),
                    Err(e) => self.say(format!("{e}"), Kind::Error),
                }
            }
            if bundle {
                match crate::report::bundle(log, !pt_br) {
                    Ok(p) => {
                        self.say(if pt_br { format!("Pronto: {}", p.display()) } else { format!("Done: {}", p.display()) }, Kind::Info);
                        if let Some(dir) = p.parent() {
                            crate::paths::open(&dir.display().to_string());
                        }
                    }
                    Err(e) => self.say(format!("{e}"), Kind::Error),
                }
            }
        }
        if let Some(lines) = &self.last_report {
            ui.add_space(8.0);
            egui::Frame::new().fill(c::FIELD).corner_radius(12).inner_margin(14).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for l in lines {
                    ui.label(RichText::new(l).font(body()).color(c::TEXT));
                }
            });
        }
    }

    /// "Recommended for your PC": what the suggestion sets, in one line, and Apply.
    fn reco_card(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        let line = match &self.hw {
            Some(hw) => {
                let mut parts = vec![hw.gpu.clone()];
                if hw.threads > 0 {
                    parts.push(format!("{} {}", (hw.threads / 2).max(1), if pt_br { "núcleos" } else { "cores" }));
                }
                let mut head = parts.join(" · ");
                let picks: Vec<String> = system::recommendation(hw)
                    .into_iter()
                    .filter(|(k, v)| matches!(*k, "console" | "resolution" | "upscaler" | "frame_generation" | "frame_rate") && v != "off")
                    .map(|(k, v)| {
                        let label = self.label_of(k, &v);
                        if k == "frame_rate" { format!("{} {label}", if pt_br { "limite de" } else { "cap" }) } else { label }
                    })
                    .collect();
                if !picks.is_empty() {
                    head.push_str(" · ");
                    head.push_str(&picks.join(", "));
                }
                head
            }
            None => self.t("reco_wait").to_owned(),
        };
        let mut apply = false;
        egui::Frame::new()
            .fill(Color32::from_rgb(18, 22, 46))
            .stroke(Stroke::new(1.0, c::GOOD.gamma_multiply(0.55)))
            .corner_radius(16)
            .inner_margin(egui::Margin { left: 22, right: 22, top: 18, bottom: 18 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::Sides::new().shrink_left().spacing(24.0).show(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("\u{2728}").font(FontId::new(pt(20.0), egui::FontFamily::Proportional)).color(c::WARN));
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.label(RichText::new(if pt_br { "Recomendado para o seu PC" } else { "Recommended for your PC" }).font(head_font(14.0)).color(c::GOOD));
                                ui.add(egui::Label::new(RichText::new(&line).font(body()).color(c::SUB)).wrap());
                            });
                        });
                    },
                    |ui| {
                        ui.add_enabled_ui(self.hw.is_some(), |ui| {
                            apply = outline_button(ui, if pt_br { "Aplicar" } else { "Apply" }, c::GOOD).clicked();
                        });
                    },
                );
            });
        if apply {
            self.recommend(false, false);
        }
    }

    /// Mixed: the quality presets as cards on Home — one click, and the profile's own dialog
    /// lists every change before anything is applied. The recommended card is calculated from
    /// this PC's hardware; no card promises a frame rate, only the cap the profile sets.
    fn preset_cards(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        ui.label(RichText::new(if pt_br { "PRESET DE QUALIDADE" } else { "QUALITY PRESET" }).font(cond(10.5)).extra_letter_spacing(2.0).color(c::SUB));
        ui.add_space(8.0);
        // (eyebrow, name, note, profile; None is the recommendation for this PC)
        let cards: [(&str, String, String, Option<system::Profile>); 6] = [
            (if pt_br { "LEVE" } else { "LIGHT" }, self.t("prof_light").to_owned(), if pt_br { "Series S · limite de 30 FPS".into() } else { "Series S · 30 FPS cap".into() }, Some(system::Profile::Light)),
            ("SERIES S", "Series S (XSS)".into(), if pt_br { "Qualidade · limite de 60 FPS".into() } else { "Quality · 60 FPS cap".into() }, Some(system::Profile::SeriesS)),
            ("SERIES X", "Series X (XSX)".into(), if pt_br { "Detalhe mais longe · limite de 60 FPS".into() } else { "Farther detail · 60 FPS cap".into() }, Some(system::Profile::SeriesX)),
            ("PS5 PRO", self.t("prof_ps5pro").to_owned(), if pt_br { "Opções do PS5 Pro · limite de 60 FPS".into() } else { "PS5 Pro options · 60 FPS cap".into() }, Some(system::Profile::Ps5Pro)),
            (
                if pt_br { "RECOMENDADO" } else { "RECOMMENDED" },
                if pt_br { "Para este PC".into() } else { "For this PC".into() },
                self.hw.as_ref().map_or_else(|| self.t("reco_wait").to_owned(), |hw| hw.gpu.clone()),
                None,
            ),
            (if pt_br { "MÁXIMO" } else { "MAXIMUM" }, if pt_br { "Cinemático".into() } else { "Cinematic".into() }, if pt_br { "Detalhe máximo · limite de 60 FPS".into() } else { "Most detail · 60 FPS cap".into() }, Some(system::Profile::High)),
        ];
        let gap = 10.0;
        let w = ((ui.available_width() - gap * 5.0) / 6.0).max(120.0);
        let mut picked: Option<Option<system::Profile>> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (eyebrow, name, note, profile) in &cards {
                // Selected: every launcher choice of the profile already stands as it sets it.
                let selected = match (profile, &self.hw) {
                    (Some(which), Some(hw)) => system::profile(hw, *which).0.iter().all(|(k, v)| self.s.get(k) == v),
                    _ => false,
                };
                let recommended = profile.is_none();
                let (r, resp) = ui.allocate_exact_size(vec2(w, 104.0), Sense::click());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(14), if recommended { Color32::from_rgb(15, 43, 51) } else { c::CARD });
                let line = if selected { c::ACCENT } else if recommended { c::GOOD } else if resp.hovered() { c::FIELD_LINE } else { c::CARD_LINE };
                p.rect_stroke(r, CornerRadius::same(14), Stroke::new(if selected || recommended { 1.5 } else { 1.0 }, line), StrokeKind::Inside);
                if selected {
                    p.circle_filled(pos2(r.right() - 14.0, r.top() + 14.0), 4.0, c::ACCENT);
                }
                paint_text(ui, pos2(r.left() + 14.0, r.top() + 20.0), Align2::LEFT_CENTER, eyebrow, cond(9.0), if recommended { c::GOOD } else { c::SUB });
                paint_text(ui, pos2(r.left() + 14.0, r.top() + 46.0), Align2::LEFT_CENTER, name, head_font(13.0), c::TEXT);
                // The note, wrapped inside the card.
                let job = egui::text::LayoutJob::simple(note.clone(), desc(), c::SUB, w - 28.0);
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                p.galley(pos2(r.left() + 14.0, r.top() + 62.0), galley, c::SUB);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && self.hw.is_some() {
                    picked = Some(*profile);
                }
            }
        });
        match picked {
            Some(Some(which)) => self.profile(which),
            Some(None) => self.recommend(false, false),
            None => {}
        }
    }

    /// The upscaler as the mockup has it: who (off, FSR, DLSS) in pills, how much in a list.
    fn upscaler_row(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        let (values, _) = self.choices("upscaler");
        let cur = self.s.get("upscaler").to_owned();
        let (maker, mode) = match cur.split_once(' ') {
            Some((m, rest)) if m == "fsr" || m == "dlss" => (m.to_owned(), rest.to_owned()),
            _ => ("off".to_owned(), "quality".to_owned()),
        };
        let mut makers = vec![("off".to_owned(), if pt_br { "Desligado" } else { "Off" }.to_owned())];
        for (m, l) in [("fsr", "FSR"), ("dlss", "DLSS")] {
            if values.iter().any(|v| v.starts_with(&format!("{m} "))) {
                makers.push((m.to_owned(), l.to_owned()));
            }
        }
        let modes: [(&str, &str, &str); 6] = [
            ("native", "Nativo", "Native"),
            ("ultra quality", "Ultra qualidade", "Ultra quality"),
            ("quality", "Qualidade", "Quality"),
            ("balanced", "Equilibrado", "Balanced"),
            ("performance", "Desempenho", "Performance"),
            ("ultra performance", "Ultra desempenho", "Ultra performance"),
        ];
        let (mvals, mlabels): (Vec<String>, Vec<String>) = modes.iter().map(|(v, p, e)| ((*v).to_owned(), (if pt_br { *p } else { *e }).to_owned())).unzip();
        let (kv, kl): (Vec<String>, Vec<String>) = makers.into_iter().unzip();
        let mut new_maker = maker.clone();
        let mut new_mode = mode.clone();
        let note = if pt_br { "Desenha numa resolução menor e amplia a imagem." } else { "Draws smaller and scales the picture up." };
        card(ui, self.t("upscaler"), note, true, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(new_maker != "off", |ui| {
                    picker(ui, "upscaler_mode", &mvals, &mlabels, &mut new_mode, 170.0);
                });
                ui.add_space(6.0);
                segmented(ui, "upscaler_maker", &kv, &kl, &mut new_maker);
            });
        });
        let want = if new_maker == "off" { "game taa".to_owned() } else { format!("{new_maker} {new_mode}") };
        if want != cur && values.contains(&want) {
            self.s.set("upscaler", want);
        }
    }

    /// Frame generation as the mockup has it: how many (off, 2x, 3x, 4x) and whose, both in pills.
    fn framegen_row(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        let (values, _) = self.choices("frame_generation");
        let cur = self.s.get("frame_generation").to_owned();
        let (maker, times) = cur.split_once(' ').map_or(("".to_owned(), "off".to_owned()), |(m, n)| (m.to_owned(), n.to_owned()));
        let names = [("fsr", "FSR"), ("mvfg", "MVFG"), ("xess", "XeSS"), ("dlss", "DLSS")];
        let mut tv = vec!["off".to_owned()];
        let mut tl = vec![if pt_br { "Desligado" } else { "Off" }.to_owned()];
        for n in ["2x", "3x", "4x"] {
            if values.iter().any(|v| v.ends_with(&format!(" {n}"))) {
                tv.push(n.to_owned());
                tl.push(n.replace('x', "×"));
            }
        }
        let mut new_times = times.clone();
        let mut new_maker = maker.clone();
        let shown_times = new_times.clone();
        let (mv, ml): (Vec<String>, Vec<String>) = names
            .iter()
            .filter(|(m, _)| values.iter().any(|v| v.starts_with(&format!("{m} "))))
            .map(|(m, l)| ((*m).to_owned(), (*l).to_owned()))
            .unzip();
        let note = if pt_br { "Cria quadros extras entre os desenhados." } else { "Makes extra frames between the drawn ones." };
        card(ui, self.t("framegen"), note, true, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(shown_times != "off", |ui| {
                    segmented(ui, "framegen_maker", &mv, &ml, &mut new_maker);
                });
                ui.add_space(6.0);
                segmented(ui, "framegen_times", &tv, &tl, &mut new_times);
            });
        });
        let want = if new_times == "off" {
            "off".to_owned()
        } else {
            // The maker kept where it makes that many, else the first that does.
            let fits = |m: &str| values.contains(&format!("{m} {new_times}"));
            let m = if fits(&new_maker) { new_maker.clone() } else { mv.iter().find(|m| fits(m)).cloned().unwrap_or_default() };
            let t = if values.contains(&format!("{m} {new_times}")) { new_times.clone() } else { "2x".to_owned() };
            format!("{m} {t}")
        };
        if want != cur && values.contains(&want) {
            self.s.set("frame_generation", want);
        }
    }

    /// Home's top: the brand's block, charcoal going into deep red, the mark faded behind, with
    /// the state, the version, the PC's facts and the shortcuts.
    fn hero(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let top = ui.cursor().top();
        // The block's place in the paint order, before what is laid out on it.
        let back = ui.painter().add(egui::Shape::Noop);
        let inner = egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 24, bottom: 22 }).show(ui, |ui| {
            ui.set_width(width - 56.0);
            let ok = self.ok();
            let title = if ok { self.t("hero_ready") } else { self.t("hero_missing") };
            ui.label(RichText::new(title).font(cond(24.0)).color(c::TEXT));
            let sub = format!("Mixed · Clancy {} · {}", self.root.version, if self.lang == Lang::Pt { "Seus ajustes são salvos automaticamente." } else { "Your settings are saved automatically." });
            ui.label(RichText::new(sub).font(desc()).color(if matches!(self.check, Check::New(_)) { c::ACCENT } else { c::SUB }));
            ui.add_space(14.0);
            self.facts(ui);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let busy = self.preparing.is_some() || self.task.is_some();
                if ui.add_enabled_ui(!busy, |ui| button(ui, self.t("t_prepare"), false, 0.0, 34.0)).inner.on_hover_text(self.t("t_prepare_note")).clicked() {
                    self.prepare_shaders();
                }
                if button(ui, self.t("tab_support"), false, 0.0, 34.0).clicked() {
                    self.page = PAGES.iter().position(|p| p.0 == "support").unwrap_or(0);
                }
            });
        });
        // Behind what was laid out: the block and the mark.
        let rect = Rect::from_min_max(pos2(ui.min_rect().left(), top), pos2(ui.min_rect().left() + width, inner.response.rect.bottom()));
        let mut shapes = Vec::new();
        let mut mesh = egui::Mesh::default();
        let (left, right) = (Color32::from_rgb(44, 18, 61), Color32::from_rgb(19, 13, 39));
        mesh.colored_vertex(rect.left_top(), left);
        mesh.colored_vertex(rect.right_top(), right);
        mesh.colored_vertex(rect.right_bottom(), right);
        mesh.colored_vertex(rect.left_bottom(), left);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        shapes.push(egui::Shape::mesh(mesh));
        shapes.push(egui::Shape::rect_filled(Rect::from_min_size(rect.left_top(), vec2(3.0, rect.height())), 0.0, c::ACCENT));
        ui.painter().set(back, egui::Shape::Vec(shapes));
        ui.add_space(8.0);
    }

    /// The PC's facts, a line of them each behind a dot.
    fn facts(&mut self, ui: &mut egui::Ui) {
        let mut facts: Vec<(Color32, String)> = Vec::new();
        if let Some(hw) = &self.hw {
            facts.push((c::GOOD, format!("{}  \u{00B7}  {:.0} GB", hw.gpu, hw.vram_gb)));
            facts.push((c::GOOD, format!("{:.0} GB RAM", hw.ram_gb)));
            facts.push((c::SUB, format!("{}x{}  {} Hz", hw.screen_w, hw.screen_h, hw.hz)));
            if let Some(d) = &hw.driver {
                let old = d.age_days() > system::DRIVER_OLD_DAYS;
                facts.push((if old { c::WARN } else { c::GOOD }, format!("{} {}", self.t("hero_driver"), d.month_year())));
            }
        }
        facts.push((c::SUB, self.label_of("console", self.s.get("console"))));
        // One wrapping line: each fact a coloured dot and its words, kept together.
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        for (n, (dot, f)) in facts.iter().enumerate() {
            let gap = if n == 0 { "" } else { "      " };
            job.append(&format!("{gap}\u{25CF} "), 0.0, egui::TextFormat { font_id: small(), color: *dot, ..Default::default() });
            job.append(&f.replace(' ', "\u{00A0}"), 0.0, egui::TextFormat { font_id: small(), color: c::SUB, ..Default::default() });
        }
        ui.label(job);
        ui.add_space(10.0);
    }

    /// Mixed: Configurar PC — Simple first (profile, console, resolution, upscaler, frame
    /// generation, frame cap), everything else behind Advanced, and a search (Ctrl+F) that
    /// filters every setting by name across both, the game's own options included. Advanced
    /// is exactly the page as it was: nothing was lost in the split.
    pub(super) fn page_graphics(&mut self, ui: &mut egui::Ui) {
        let pt_br = self.lang == Lang::Pt;
        ui.horizontal(|ui| {
            for (advanced, label) in [(false, if pt_br { "Simples" } else { "Simple" }), (true, if pt_br { "Avançado" } else { "Advanced" })] {
                let sel = self.gfx_advanced == advanced && self.gfx_search.trim().is_empty();
                let b = egui::Button::new(RichText::new(label).font(strong()).color(if sel { Color32::from_rgb(8, 34, 42) } else { c::SUB }))
                    .fill(if sel { c::GOOD } else { c::FIELD })
                    .stroke(Stroke::new(1.0, if sel { c::GOOD } else { c::FIELD_LINE }))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(vec2(110.0, 36.0));
                if ui.add(b).clicked() {
                    self.gfx_advanced = advanced;
                    self.gfx_search.clear();
                }
                ui.add_space(4.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if pt_br { "Buscar ajuste…  Ctrl+F" } else { "Search settings…  Ctrl+F" };
                let field = ui.add_sized(vec2(260.0, 36.0), egui::TextEdit::singleline(&mut self.gfx_search).hint_text(hint).font(body()).margin(vec2(12.0, 8.0)));
                if std::mem::take(&mut self.gfx_focus) {
                    field.request_focus();
                }
            });
        });
        ui.add_space(10.0);
        let query = self.gfx_search.trim().to_lowercase();
        if !query.is_empty() {
            self.graphics_search(ui, &query);
            return;
        }
        if !self.gfx_advanced {
            self.profile_card(ui);
            self.picker_card(ui, "console", "console", "console_note", true);
            self.picker_card(ui, "resolution", "resolution", "resolution_note", true);
            self.upscaler_row(ui);
            self.framegen_row(ui);
            let (values, labels) = self.choices("frame_rate");
            let mut cur = self.s.get("frame_rate").to_owned();
            let mut changed = false;
            card(ui, self.t("rate"), self.t("rate_note"), true, |ui| {
                changed = picker(ui, "frame_rate", &values, &labels, &mut cur, 250.0);
            });
            if changed {
                self.s.set("frame_rate", cur);
            }
            self.picker_card(ui, "language", "game_language", "game_language_note", true);
            self.picker_card(ui, "prompts", "prompts", "prompts_note", true);
            self.toggle_card(ui, "skip_intro", "skip_intro", "skip_intro_note", true);
            ui.add_space(14.0);
            egui::CollapsingHeader::new(RichText::new(self.t("game_folder")).font(strong()).color(c::SUB)).default_open(self.s.get("game_dir").is_empty()).show(ui, |ui| self.game_folder(ui));
            return;
        }
        self.page_game(ui);
        self.profile_card(ui);
        self.page_display(ui);
        ui.add_space(12.0);
        self.page_quality(ui);
        self.distances(ui);
        self.game_options(ui, false);
    }

    /// The search's results: the launcher's settings whose name or note carries the query,
    /// then the game's own options that do. The same rows as the tabs show, so a setting
    /// found here is changed here.
    fn graphics_search(&mut self, ui: &mut egui::Ui, query: &str) {
        let pt_br = self.lang == Lang::Pt;
        // (key, title key, note key, toggle?)
        let entries: [(&str, &str, &str, bool); 19] = [
            ("console", "console", "console_note", false),
            ("language", "game_language", "game_language_note", false),
            ("prompts", "prompts", "prompts_note", false),
            ("skip_intro", "skip_intro", "skip_intro_note", true),
            ("window_mode", "window", "window_note", false),
            ("monitor", "monitor", "monitor_note", false),
            ("resolution", "resolution", "resolution_note", false),
            ("screen_size", "screen", "screen_note", true),
            ("vsync", "vsync", "vsync_note", true),
            ("even_pacing", "pacing", "pacing_note", true),
            ("hdr", "hdr", "hdr_note", true),
            ("fsr_version", "fsr_version", "fsr_version_note", false),
            ("sharpening", "sharpening", "sharpening_note", false),
            ("texture_detail", "texture", "texture_note", false),
            ("stream_budget", "budget", "budget_note", false),
            ("texture_upgrades", "upgrades", "upgrades_note", false),
            ("quality_ps5pro", "ps5pro", "ps5pro_note", true),
            ("quality_ultra", "ultra", "ultra_note", true),
            ("frame_rate", "rate", "rate_note", false),
        ];
        let hits = |title: &str, note: &str| title.to_lowercase().contains(query) || note.to_lowercase().contains(query);
        let mut found = 0;
        if hits(self.t("upscaler"), self.t("upscaler_note")) {
            self.upscaler_row(ui);
            found += 1;
        }
        if hits(self.t("framegen"), self.t("framegen_note")) {
            self.framegen_row(ui);
            found += 1;
        }
        for (key, title, note, toggle) in entries {
            if hits(self.t(title), self.t(note)) {
                found += 1;
                if toggle {
                    self.toggle_card(ui, key, title, note, true);
                } else {
                    self.picker_card(ui, key, title, note, true);
                }
            }
        }
        found += self.game_options_search(ui, query);
        if found == 0 {
            banner(ui, if pt_br { "Nenhum ajuste com esse nome." } else { "No setting by that name." }, false);
        }
    }

    /// Mods (1.9: the game's options moved to Graphics and Controls).
    pub(super) fn page_game_mods(&mut self, ui: &mut egui::Ui) {
        self.page_mods(ui);
    }

    pub(super) fn page_support(&mut self, ui: &mut egui::Ui) {
        head(ui, self.t("grp_launcher_lang"), true);
        self.language_row(ui);
        ui.add_space(12.0);
        self.page_tools(ui);
        // Shown in full (1.9; behind a switch before, which players did not find), and before the
        // supporters, whose whole list is long.
        head(ui, self.t("tab_advanced"), false);
        banner(ui, self.t("adv_show_note"), false);
        self.page_advanced(ui);
        ui.add_space(12.0);
    }
}

impl App {
    /// Support's top supporters: rank, name, message and amount, then the way to support the
    /// project.
    fn donors_section(&mut self, ui: &mut egui::Ui) {
        head(ui, self.t("donors_top"), false);
        let resp = ui.vertical(|ui| {
            if self.donors.0.is_empty() {
                ui.label(RichText::new(self.t("donors_none")).font(desc()).color(c::SUB));
            }
            for (n, d) in self.donors.0.iter().enumerate() {
                // A row: the medal and the name with the message, the amount held at the right
                // edge (a column down the list).
                let r = egui::Frame::new().inner_margin(egui::Margin::symmetric(2, 9)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::Sides::new().shrink_left().spacing(20.0).show(
                        ui,
                        |ui| {
                            let (m, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                            ui.painter().circle_filled(m.center(), 13.0, medal_colour(n));
                            let ink = if n < 3 { Color32::from_rgb(0x1A, 0x18, 0x1B) } else { c::TEXT };
                            paint_text(ui, m.center(), Align2::CENTER_CENTER, &(n + 1).to_string(), cond(11.0), ink);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(RichText::new(&d.name).font(title_font()).color(c::TEXT));
                                if !d.message.is_empty() {
                                    ui.add(egui::Label::new(RichText::new(format!("\u{201c}{}\u{201d}", d.message)).font(desc()).color(c::SUB)).truncate());
                                }
                            });
                        },
                        |ui| {
                            ui.label(RichText::new(donors::reais(d.cents)).font(strong()).color(if n < 3 { medal_colour(n) } else { c::TEXT }));
                        },
                    );
                });
                let rect = r.response.rect;
                ui.painter().hline(rect.x_range(), rect.bottom() + 0.5, Stroke::new(1.0, c::LINE));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if button(ui, self.t("b_donate"), true, 0.0, 34.0).clicked() {
                    paths::open(paths::DONATE_URL);
                }
                ui.add_space(8.0);
                ui.label(RichText::new(self.t("donors_note")).font(desc()).color(c::SUB));
            });
        });
        if std::mem::take(&mut self.scroll_to_donors) {
            resp.response.scroll_to_me(Some(Align::Min));
        }
    }
}

/// The pages' ids of the launcher before 1.8.5 (`last_tab` in `launcher.ini`), as the page now
/// holding each.
pub(super) fn page_of_old(id: &str) -> Option<&'static str> {
    Some(match id {
        "game" => "home",
        "display" | "quality" => "graphics",
        "controls" => "controls",
        "options" | "mods" => "game_mods",
        "advanced" | "tools" => "support",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_old_page_opens_the_page_that_holds_it_now() {
        for old in ["game", "display", "quality", "controls", "options", "advanced", "mods", "tools"] {
            let new = page_of_old(old).expect(old);
            assert!(PAGES.iter().any(|p| p.0 == new), "{old} -> {new}");
        }
        assert_eq!(page_of_old("graphics"), None);
    }

    #[test]
    fn lists_of_number_steps_become_sliders() {
        let list = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
        // A field of view: the default, then 80 to 120 in fives.
        assert_eq!(slider_steps(&list(&["default", "80", "85", "90", "95", "100"])), Some(vec![1, 2, 3, 4, 5]));
        assert_eq!(slider_steps(&list(&["0.5", "0.75", "1", "1.25"])), Some(vec![0, 1, 2, 3]));
        // Percentages (the crowd and traffic): their default, then 25 to 100 %.
        assert_eq!(slider_steps(&list(&["default", "25%", "50%", "75%", "100%"])), Some(vec![1, 2, 3, 4]));
        // Too few numbers, words among them, or out of order: a list.
        assert_eq!(slider_steps(&list(&["default", "30", "60", "120"])), None);
        assert_eq!(slider_steps(&list(&["off", "on", "1", "2", "3", "4"])), None);
        assert_eq!(slider_steps(&list(&["80", "100", "90", "110"])), None);
        assert_eq!(slider_steps(&list(&["windowed", "borderless"])), None);
    }
}
