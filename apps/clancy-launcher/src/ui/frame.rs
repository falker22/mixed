//! The window's frame: the side bar (the mark, the pages, the supporters) and the footer (the status and PLAY).

use super::*;

impl App {
    pub(super) fn toggle_card(&mut self, ui: &mut egui::Ui, key: &str, title: &str, note: &str, enabled: bool) {
        let (on, off) = (self.t("on"), self.t("off"));
        let mut v = self.s.on(key);
        card(ui, self.t(title), if note.is_empty() { "" } else { self.t(note) }, enabled, |ui| {
            if toggle(ui, &mut v, on, off) {}
        });
        self.s.set(key, if v { "on" } else { "off" });
    }

    pub(super) fn picker_card(&mut self, ui: &mut egui::Ui, key: &str, title: &str, note: &str, enabled: bool) -> bool {
        let (values, labels) = self.choices(key);
        let mut cur = self.s.get(key).to_owned();
        let mut changed = false;
        // Steps of one number (sensitivity, a budget, sharpening) are a slider.
        let steps = slider_steps(&values);
        let default_word = self.t("b_default");
        card(ui, self.t(title), if note.is_empty() { "" } else { self.t(note) }, enabled, |ui| {
            changed = match &steps {
                Some(steps) => step_slider(ui, &values, &labels, steps, &mut cur, default_word),
                None => picker(ui, key, &values, &labels, &mut cur, 250.0),
            };
        });
        if changed || !values.contains(&cur) {
            // An unknown value (an older one, a DLSS choice on another card) is the first.
            if !values.contains(&cur) && !values.is_empty() {
                cur = values[0].clone();
            }
            self.s.set(key, cur);
        }
        changed
    }

    /// The launcher's language, a row of the Support page.
    pub(super) fn language_row(&mut self, ui: &mut egui::Ui) {
        let mut lang_value = self.lang.code().to_owned();
        let langs: Vec<String> = Lang::ALL.iter().map(|l| l.code().to_owned()).collect();
        let names: Vec<String> = Lang::ALL.iter().map(|l| l.name().to_owned()).collect();
        let mut changed = false;
        card(ui, self.t("lang_title"), self.t("lang_tip"), true, |ui| {
            changed = picker(ui, "ui_language", &langs, &names, &mut lang_value, 220.0);
        });
        if changed {
            self.s.set("ui_language", lang_value.as_str());
            self.lang = App::lang_of(&lang_value);
            if matches!(self.lang, Lang::ZhCn | Lang::ZhTw) {
                fonts(ui.ctx(), true);
            }
            self.lang_arg = None;
        }
    }

    /// Mixed: the top bar — the mark and BUILD at the left, the seven pages as pills, the
    /// version at the right. Pills shrink their padding before they would overflow a narrow
    /// window (1024 is the minimum), and the labels truncate last.
    pub(super) fn nav(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        super::art::vertical(ui.painter(), rect, Color32::from_rgb(28, 12, 44), Color32::from_rgb(12, 14, 36));
        ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, c::LINE));
        super::art::gradient_word(ui.painter(), pos2(rect.left() + 24.0, rect.center().y - 2.0), "MIXED", super::theme::logo(26.0));
        let badge = Rect::from_min_size(pos2(rect.left() + 168.0, rect.center().y - 11.0), vec2(62.0, 22.0));
        ui.painter().rect_stroke(badge, 5, Stroke::new(1.0, c::GOOD), StrokeKind::Inside);
        paint_text(ui, badge.center(), Align2::CENTER_CENTER, "B U I L D", small(), c::GOOD);
        // Measure every label, then share what is left of the bar between the pills.
        let font = FontId::new(pt(12.0), eframe::egui::FontFamily::Name("semibold".into()));
        let labels: Vec<f32> = PAGES.iter().map(|p| ui.fonts_mut(|f| f.layout_no_wrap(self.t(p.1).to_owned(), font.clone(), c::TEXT).size().x)).collect();
        let version = format!("Mixed {}", self.root.mixed_version);
        let version_w = ui.fonts_mut(|f| f.layout_no_wrap(version.clone(), small(), c::SUB).size().x) + 28.0;
        let left = rect.left() + 248.0;
        // Mixed: the pills use the bar instead of huddling at the left with a void before
        // the version (Fernando's print). Spare room first widens the pills (padding only,
        // capped so they stay pills), then spreads the gaps between them (also capped);
        // whatever is still left on a very wide window centres the group. A narrow window
        // squeezes exactly as before. Same pills, same identity — no mockup needed.
        let gaps = PAGES.len() as f32 - 1.0;
        let avail = (rect.right() - version_w - left).max(0.0);
        let natural: f32 = labels.iter().map(|w| w + 34.0).sum();
        let room = (avail - 8.0 * gaps).max(0.0);
        let squeeze = if natural > 0.0 { (room / natural).min(1.55) } else { 1.0 };
        let spare = (avail - natural * squeeze - 8.0 * gaps).max(0.0);
        let gap = 8.0 + (spare / gaps).min(36.0);
        let leftover = (avail - natural * squeeze - gap * gaps).max(0.0);
        let mut x = left + leftover / 2.0;
        for (n, (_, key, glyph)) in PAGES.iter().enumerate() {
            let w = (labels[n] + 34.0) * squeeze;
            let r = Rect::from_min_size(pos2(x, rect.center().y - 21.0), vec2(w, 42.0));
            x += w + gap;
            let resp = ui.interact(r, ui.scope_id().with(("nav", n)), Sense::click()).on_hover_text(fmt(self.t("nav_tip"), &[&format!("Ctrl+{}", n + 1)]));
            if resp.clicked() {
                self.page = n;
            }
            let sel = self.page == n;
            let p = ui.painter();
            if sel {
                super::theme::gradient_round(p, r, 10.0, c::ACCENT, Color32::from_rgb(255, 94, 122));
            } else if resp.hovered() {
                p.rect_filled(r, CornerRadius::same(10), c::NAV_HOVER);
                p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, c::CARD_LINE), StrokeKind::Inside);
            } else {
                p.rect_filled(r, CornerRadius::same(10), c::CARD);
                p.rect_stroke(r, CornerRadius::same(10), Stroke::new(1.0, c::CARD_LINE), StrokeKind::Inside);
            }
            if PAGES[n].0 == "support" && matches!(self.check, Check::New(_)) {
                p.circle_filled(pos2(r.right() - 9.0, r.top() + 9.0), 4.0, c::ACCENT);
            }
            // Glyph and label centred together; the glyph drops out when squeezed hard.
            let show_glyph = squeeze > 0.72;
            let total = labels[n] + if show_glyph { 22.0 } else { 0.0 };
            let start = r.center().x - total / 2.0;
            if show_glyph {
                paint_text(ui, pos2(start + 7.0, r.center().y), Align2::CENTER_CENTER, &glyph.to_string(), icon(11.0), if sel { c::WHITE } else { c::SUB });
            }
            let label_x = start + if show_glyph { 22.0 } else { 0.0 };
            paint_text(ui, pos2(label_x, r.center().y), Align2::LEFT_CENTER, self.t(key), font.clone(), if sel { c::WHITE } else if resp.hovered() { c::TEXT } else { c::NAV_TEXT });
        }
        paint_text(ui, pos2(rect.right() - 16.0, rect.center().y), Align2::RIGHT_CENTER, &version, small(), c::SUB);
    }
    pub(super) fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, nav_w: f32) {
        let rect = ui.max_rect();
        ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, c::LINE));
        // While this folder's game runs, PLAY ends it instead (after a question).
        let ending = !self.running.1.is_empty();
        // Mixed: after a click, "Opening..." until the game's process is there (or 30 s).
        if ending || !self.dialogs.is_empty() || self.opening.is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(30)) {
            self.opening = None;
        }
        let opening = self.opening.is_some();
        if opening {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        let play_label = if ending {
            self.t("end_game")
        } else if opening {
            self.t("play_opening")
        } else {
            self.t("play")
        };
        let play_w = (ui.fonts_mut(|f| f.layout_no_wrap(play_label.to_owned(), cond(17.0), c::TEXT).size().x) + 90.0).max(180.0);
        let play_rect = Rect::from_min_size(pos2(rect.right() - 24.0 - play_w, rect.center().y - 23.0), vec2(play_w, 46.0));
        let enabled = self.root.layer.is_some() && self.task.is_none();
        let mut clicked = false;
        let home = false;
        if !home { ui.scope_builder(egui::UiBuilder::new().max_rect(play_rect), |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(play_w, 46.0), Sense::click());
                let on = ui.is_enabled();
                let fill = if !on {
                    c::OFF
                } else if ending {
                    if resp.is_pointer_button_down_on() {
                        c::FIELD_DOWN
                    } else if resp.hovered() {
                        c::FIELD_HOVER
                    } else {
                        c::FIELD
                    }
                } else if resp.is_pointer_button_down_on() {
                    c::ACCENT_DOWN
                } else if resp.hovered() {
                    c::ACCENT_HOVER
                } else {
                    c::ACCENT
                };
                if on && !ending {
                    // Mixed: the gradient shows the press (darker), the hover (lighter) and the
                    // wait while the game opens (dimmed).
                    let shade = |col: Color32, k: f32| Color32::from_rgb((col.r() as f32 * k).min(255.0) as u8, (col.g() as f32 * k).min(255.0) as u8, (col.b() as f32 * k).min(255.0) as u8);
                    let k = if opening || resp.is_pointer_button_down_on() { 0.72 } else if resp.hovered() { 1.12 } else { 1.0 };
                    super::theme::gradient_round(ui.painter(), r, 14.0, shade(c::ACCENT, k), shade(Color32::from_rgb(255, 133, 61), k));
                } else { ui.painter().rect_filled(r, CornerRadius::same(14), fill); }
                if ending {
                    ui.painter().rect_stroke(r, CornerRadius::same(14), Stroke::new(1.0, c::BAD), StrokeKind::Inside);
                }
                if resp.has_focus() {
                    ui.painter().rect_stroke(r.shrink(3.0), CornerRadius::same(11), Stroke::new(1.5, c::WHITE), StrokeKind::Inside);
                }
                let tw = ui.fonts_mut(|f| f.layout_no_wrap(play_label.to_owned(), cond(17.0), c::TEXT).size().x);
                let left = r.center().x - (13.0 + 12.0 + tw) / 2.0;
                let cy = r.center().y;
                let h = 13.0 * 0.58;
                let color = if on { c::WHITE } else { c::DIM };
                if ending {
                    // A stop square in place of the play triangle.
                    ui.painter().rect_filled(Rect::from_center_size(pos2(left + 6.5, cy), vec2(12.0, 12.0)), CornerRadius::same(1), c::BAD);
                } else {
                    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(left, cy - h), pos2(left + 13.0, cy), pos2(left, cy + h)], color, Stroke::NONE));
                }
                paint_text(ui, pos2(left + 25.0, cy), Align2::LEFT_CENTER, play_label, cond(17.0), color);
                let r = resp;
                clicked = r.on_hover_text(self.t(if ending { "end_game_tip" } else { "play_tip" })).clicked();
            });
        }); }
        // The Enter keycap left of PLAY.
        let kw = ui.fonts_mut(|f| f.layout_no_wrap("Enter".to_owned(), small(), c::SUB).size().x) + 16.0;
        let key = Rect::from_min_size(pos2(play_rect.left() - 12.0 - kw, rect.center().y - 11.0), vec2(kw, 22.0));
        // The status on the left: ready, or what is missing (a click shows Home's status).
        let ok = self.ok();
        let status = if ok { self.t("ready") } else { self.t("missing") };
        let sr = paint_text(ui, pos2(rect.left() + 32.0 + 16.0, rect.center().y), Align2::LEFT_CENTER, status, strong(), if ok { c::TEXT } else { c::ACCENT });
        ui.painter().circle_filled(pos2(rect.left() + 32.0 + 4.0, rect.center().y), 4.5, if ok { c::GOOD } else { c::ACCENT });
        let sresp = ui.interact(sr.expand(6.0), ui.scope_id().with("status"), Sense::click());
        if !ok && sresp.on_hover_text(self.t("missing_tip")).clicked() {
            self.page = 0;
        }
        let prepare = Rect::from_min_size(pos2(play_rect.left() - 190.0, rect.center().y - 20.0), vec2(176.0, 40.0));
        if prepare.left() > sr.right() + 20.0 {
            let ready = self.root.layer.is_some() && self.task.is_none() && self.preparing.is_none();
            let response = ui.scope_builder(egui::UiBuilder::new().max_rect(prepare), |ui| {
                ui.add_enabled(ready, egui::Button::new(RichText::new(format!("\u{2B21}  {}", self.t("t_prepare"))).font(strong())).fill(Color32::TRANSPARENT).min_size(prepare.size()))
            });
            if response.inner.clicked() {
                self.prepare_shaders();
            }
        }
        let _ = key;
        let _ = nav_w;
        if clicked && ending {
            self.ask(self.t("m_end_game"), Kind::Question, Then::EndOnly(self.running.1.clone()));
        } else if clicked && !opening {
            self.opening = Some(std::time::Instant::now());
            self.play(ctx, 0);
        }
    }

    // ---- pages ----

}
