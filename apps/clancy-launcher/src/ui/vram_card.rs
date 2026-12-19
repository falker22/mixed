//! Mixed: the VRAM estimator's card in Configurar PC, and its line in
//! the preset dialog. The model is [`crate::vram`], pure and anchored
//! on real logs; this is only its face: the verdict, the range against
//! the card's estimated budget, the summary beside it with the items
//! changed from the closest preset dotted, "see changes" always there,
//! and the adjust-to-fit button applying its cuts through the settings
//! themselves.

use super::*;
use crate::vram::{self, Estimate, Inputs, Verdict};

/// One item where the current combination differs from a preset.
pub(super) struct DiffItem {
    key: String,
    name: String,
    from: String,
    to: String,
}

impl App {
    pub(super) fn gb(&self, value: f64) -> String {
        self.num(&format!("{value:.1}"))
    }

    /// The game's distance and population options as its file has them,
    /// read again at most once a second (the card is drawn every frame;
    /// the file changes under F10 while the game runs).
    fn vram_game_values(&mut self) -> Vec<(String, String)> {
        let dir = self.s.get("game_dir").to_owned();
        let fresh = self.vram_game.as_ref().is_some_and(|(at, held, _)| {
            *held == dir && at.elapsed() < std::time::Duration::from_secs(1)
        });
        if !fresh {
            let keys = [
                "object_detail_distance",
                "texture_distance_all",
                "grass_lod",
                "crowd_density",
                "traffic_density",
            ];
            let text = self
                .root
                .layer
                .as_ref()
                .and_then(|l| options::Files::of(l, &dir))
                .map(|f| options::read_text(&f.settings))
                .unwrap_or_default();
            let values = keys
                .iter()
                .filter_map(|k| options::value_in(&text, k).map(|v| ((*k).to_owned(), v)))
                .collect();
            self.vram_game = Some((std::time::Instant::now(), dir, values));
        }
        self.vram_game
            .as_ref()
            .map(|(_, _, v)| v.clone())
            .unwrap_or_default()
    }

    /// The estimate's inputs from the choices as they stand.
    pub(super) fn vram_inputs(&mut self) -> Inputs {
        let game = self.vram_game_values();
        let game_num = |key: &str, default: f64| {
            game.iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.parse().ok())
                .unwrap_or(default)
        };
        let population = |key: &str| {
            game.iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| {
                    v.trim()
                        .strip_suffix('%')
                        .and_then(|v| v.parse::<f64>().ok())
                })
                .unwrap_or(100.0)
                / 100.0
        };
        // The output size: the resolution chosen, else the screen's own
        // (the game's default), else the anchored 1440p.
        let size = play::resolution_of(self.s.get("resolution"), self.s.get("monitor"))
            .and_then(|r| {
                r.split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            })
            .or_else(|| {
                self.hw
                    .as_ref()
                    .filter(|h| h.screen_w > 0 && h.screen_h > 0)
                    .map(|h| (h.screen_w, h.screen_h))
            })
            .unwrap_or((2560, 1440));
        let upscaler = self.s.get("upscaler").to_owned();
        Inputs {
            out_w: size.0,
            out_h: size.1,
            maker: upscaler.split(' ').next().unwrap_or("fsr").to_owned(),
            mode: vram::Mode::of(&upscaler),
            texture_levels_down: match self.s.get("texture_detail") {
                "1 level down" => 1,
                "2 levels down" => 2,
                _ => 0,
            },
            stream_budget_mb: self.s.get("stream_budget").trim().parse().ok(),
            series_s: self.s.get("console") == "series-s",
            quality_ultra: self.s.on("quality_ultra"),
            quality_ps5pro: self.s.on("quality_ps5pro"),
            detail_distance: game_num("object_detail_distance", 1.0),
            texture_distance: game_num("texture_distance_all", 1.0),
            grass_lod: game_num("grass_lod", 1.0),
            population: (population("crowd_density") + population("traffic_density")) / 2.0,
            frame_generation: self
                .s
                .get("frame_generation")
                .rsplit(' ')
                .next()
                .and_then(|v| v.strip_suffix('x'))
                .and_then(|v| v.parse().ok())
                .unwrap_or(1),
            nr: self.s.on("mx_nr"),
            nr_scale: self
                .s
                .get("mx_nr_scale")
                .trim()
                .parse::<f64>()
                .map_or(0.75, |v| v / 100.0),
            sun_shadows: match self.s.get("mx_sun_shadows") {
                "mixed" => 4096,
                "ultra" => 8192,
                _ => 0,
            },
        }
    }

    /// A setting's name as the pages show it.
    fn vram_name(&self, key: &str) -> String {
        self.t(match key {
            "upscaler" => "upscaler",
            "texture_detail" => "texture",
            "stream_budget" => "budget",
            "console" => "console",
            "quality_ultra" => "ultra",
            "quality_ps5pro" => "ps5pro",
            "frame_generation" => "framegen",
            "resolution" => "resolution",
            "frame_rate" => "rate",
            "sharpening" => "sharpening",
            "object_detail_distance" => "dist_render",
            "texture_distance_all" => "dist_textures",
            "grass_lod" => "dist_grass",
            "crowd_density" => "dens_crowd",
            "traffic_density" => "dens_traffic",
            "mx_nr" => "mx_nr",
            "mx_sun_shadows" => "mx_sun_shadows",
            _ => "texture",
        })
        .to_owned()
    }

    /// A setting's value as shown.
    fn vram_shown(&self, key: &str, value: &str) -> String {
        match key {
            "quality_ultra" | "quality_ps5pro" | "mx_nr" | "hdr" | "pipelines_all" => {
                self.t(if value == "on" { "on" } else { "off" }).to_owned()
            }
            "object_detail_distance" | "texture_distance_all" | "grass_lod" | "sharpening" => {
                self.num(value)
            }
            "crowd_density" | "traffic_density" => value.to_owned(),
            _ => self.label_of(key, value),
        }
    }

    /// The preset the current combination is closest to, and the items
    /// where it differs from that preset (the ones the preset itself
    /// sets: a choice no preset names, the resolution among them, is
    /// not an item changed from it). No difference is the preset
    /// itself; any difference is Personalizada, with the changed items
    /// dotted in the summary. The PS5 Pro profile's game options are
    /// one line in its dialog and are not diffed item by item here.
    pub(super) fn vram_nearest_preset(&mut self) -> Option<(String, Vec<DiffItem>)> {
        let hw = self.hw.clone()?;
        let game = self.vram_game_values();
        let current = |key: &str, game_key: bool| -> String {
            if game_key {
                let default = if key.ends_with("_density") {
                    "100%"
                } else {
                    "1"
                };
                game.iter()
                    .find(|(k, _)| k == key)
                    .map_or_else(|| default.to_owned(), |(_, v)| v.clone())
            } else {
                self.s.get(key).to_owned()
            }
        };
        let mut candidates: Vec<(
            String,
            Vec<(&'static str, String)>,
            Vec<(&'static str, String)>,
        )> = Vec::new();
        for (which, name) in [
            (system::Profile::Light, self.t("prof_light").to_owned()),
            (system::Profile::SeriesS, "Series S".to_owned()),
            (system::Profile::SeriesX, "Series X".to_owned()),
            (system::Profile::Ps5Pro, self.t("prof_ps5pro").to_owned()),
            (
                system::Profile::BeyondConsole,
                self.t("prof_beyond").to_owned(),
            ),
            (
                system::Profile::Balanced,
                self.t("prof_balanced").to_owned(),
            ),
            (system::Profile::High, self.t("prof_high").to_owned()),
        ] {
            let (ours, game) = system::profile(&hw, which);
            candidates.push((name, ours, game));
        }
        candidates.push((
            self.t("prof_reco").to_owned(),
            system::recommendation(&hw),
            system::recommendation_game(&hw),
        ));
        let mut best: Option<(String, Vec<DiffItem>)> = None;
        for (name, ours, game) in candidates {
            let mut diff = Vec::new();
            for (key, want, game_key) in ours
                .iter()
                .map(|(k, v)| (*k, v, false))
                .chain(game.iter().map(|(k, v)| (*k, v, true)))
            {
                if key == system::PS5_PRO_KEY {
                    continue;
                }
                let now = current(key, game_key);
                if now != *want {
                    diff.push(DiffItem {
                        key: key.to_owned(),
                        name: self.vram_name(key),
                        from: self.vram_shown(key, want),
                        to: self.vram_shown(key, &now),
                    });
                }
            }
            if best
                .as_ref()
                .is_none_or(|(_, held)| diff.len() < held.len())
            {
                best = Some((name, diff));
            }
        }
        best
    }

    /// The estimate's line for a preset dialog: what the combination
    /// would estimate once `ours` and `game` are applied over the
    /// choices as they stand.
    pub(super) fn vram_dialog_line(
        &mut self,
        ours: &[(&'static str, String)],
        game: &[(&'static str, String)],
    ) -> (String, bool) {
        let mut inputs = self.vram_inputs();
        for (key, value) in ours.iter().chain(game.iter()) {
            if *key == system::PS5_PRO_KEY {
                inputs.quality_ps5pro = true;
            } else {
                inputs = vram::apply(&inputs, key, value);
            }
        }
        let estimate = vram::estimate(&inputs);
        match self.hw.as_ref().and_then(|hw| {
            // Windows' current budget first; the declared share of the
            // total only where DXGI does not answer.
            system::vram_budget_gb()
                .or_else(|| vram::budget_gb(hw.vram_gb))
                .map(|b| (b, hw.gpu.clone()))
        }) {
            Some((budget, gpu)) => {
                let verdict = vram::verdict(estimate, budget);
                let word = self.t(match verdict {
                    Verdict::Fits => "vram_verdict_fits",
                    Verdict::Tight => "vram_verdict_tight",
                    Verdict::Overflows => "vram_verdict_overflows",
                });
                (
                    fmt(
                        self.t("vram_dialog"),
                        &[
                            &self.gb(estimate.low_gb),
                            &self.gb(estimate.high_gb),
                            &self.gb(budget),
                            &gpu,
                            word,
                        ],
                    ),
                    verdict == Verdict::Overflows,
                )
            }
            None => (
                fmt(
                    self.t("vram_dialog_unknown"),
                    &[&self.gb(estimate.low_gb), &self.gb(estimate.high_gb)],
                ),
                false,
            ),
        }
    }

    /// A trim's cuts applied through the settings themselves: the
    /// launcher's own choices set, the game's distance options written
    /// as a profile writes them, and a quality switch turned off
    /// putting the game's options back as its own switch does.
    fn vram_apply_trim(&mut self, trim: &vram::Trim) {
        let was_ultra = self.s.on("quality_ultra");
        let was_pro = self.s.on("quality_ps5pro");
        let mut game: Vec<(&'static str, String)> = Vec::new();
        for change in &trim.changes {
            if change.game {
                game.push((change.key, change.value.clone()));
            } else {
                self.s.set(change.key, change.value.clone());
            }
        }
        if was_ultra
            && !self.s.on("quality_ultra")
            && let Some(layer) = &self.root.layer
            && let Err(e) = play::ultra_off(layer, self.s.get("game_dir"))
        {
            self.say(format!("{}: {e}", self.t("opt_not_written")), Kind::Warning);
        }
        if was_pro
            && !self.s.on("quality_ps5pro")
            && let Some(layer) = &self.root.layer
            && let Err(e) = play::ps5pro_off(layer, self.s.get("game_dir"))
        {
            self.say(format!("{}: {e}", self.t("opt_not_written")), Kind::Warning);
        }
        self.write_game_options(&game);
        self.vram_game = None;
    }

    /// The fixed card at the top of Configurar PC: the verdict and the
    /// range on the left, the summary of the choices that matter
    /// beside it on the right.
    pub(super) fn vram_card(&mut self, ui: &mut egui::Ui) {
        let inputs = self.vram_inputs();
        let estimate: Estimate = vram::estimate(&inputs);
        let card = self
            .hw
            .as_ref()
            .filter(|hw| hw.vram_gb > 0.0)
            .map(|hw| (hw.gpu.clone(), hw.vram_gb));
        // Windows' current budget where DXGI answers it; the declared
        // share of the card's total only as the fallback.
        let current_budget = system::vram_budget_gb();
        let budget = current_budget.or_else(|| card.as_ref().and_then(|(_, total)| vram::budget_gb(*total)));
        let verdict = budget.map(|b| vram::verdict(estimate, b));
        let trim = budget.map(|b| vram::trim(&inputs, b));
        let nearest = self.vram_nearest_preset();
        let changed: Vec<String> = nearest
            .as_ref()
            .map(|(_, diff)| diff.iter().map(|d| d.key.clone()).collect())
            .unwrap_or_default();
        let dotted = |keys: &[&str]| keys.iter().any(|k| changed.iter().any(|c| c == k));

        // Everything the card says, made before it is drawn.
        let (title_before, title_word, title_after, verdict_color) = match (&card, verdict) {
            (Some((gpu, _)), Some(v)) => {
                let word = self.t(match v {
                    Verdict::Fits => "vram_verdict_fits",
                    Verdict::Tight => "vram_verdict_tight",
                    Verdict::Overflows => "vram_verdict_overflows",
                });
                let template = self.t("vram_title").replace("{1}", gpu);
                let (before, after) = template.split_once("{0}").unwrap_or((&template, ""));
                let color = match v {
                    Verdict::Fits => c::GOOD,
                    Verdict::Tight => c::WARN,
                    Verdict::Overflows => c::BAD,
                };
                (before.to_owned(), word.to_owned(), after.to_owned(), color)
            }
            _ => (
                self.t("vram_title_unknown").to_owned(),
                String::new(),
                String::new(),
                c::TEXT,
            ),
        };
        let range_line = format!(
            "VRAM {}–{} GB",
            self.gb(estimate.low_gb),
            self.gb(estimate.high_gb)
        );
        let budget_line = match (budget, &card) {
            (Some(b), Some((_, total))) if current_budget.is_some() => {
                fmt(self.t("vram_budget_current"), &[&self.gb(b), &self.gb(*total)])
            }
            (Some(b), Some((_, total))) => {
                fmt(self.t("vram_budget"), &[&self.gb(b), &self.gb(*total)])
            }
            _ => self.t("vram_unknown_note").to_owned(),
        };
        let note = verdict.map(|v| {
            self.t(match v {
                Verdict::Fits => "vram_note_fits",
                Verdict::Tight => "vram_note_tight",
                Verdict::Overflows => "vram_note_overflows",
            })
            .to_owned()
        });
        let anchor = self.t("vram_anchor").to_owned();
        let summary_title = self.t("vram_summary").to_owned();
        let preset_line = nearest.as_ref().map(|(name, diff)| {
            if diff.is_empty() {
                (fmt(self.t("vram_preset_is"), &[name]), c::GOOD)
            } else {
                (
                    format!(
                        "{} · {}",
                        self.t("vram_custom"),
                        fmt(self.t("vram_nearest"), &[name])
                    ),
                    c::ACCENT,
                )
            }
        });
        let quality = if inputs.quality_ultra {
            self.t("ultra").to_owned()
        } else if inputs.quality_ps5pro {
            self.t("ps5pro").to_owned()
        } else {
            self.label_of("console", self.s.get("console"))
        };
        let nr_line = if inputs.nr {
            format!("{} {}%", self.t("on"), (inputs.nr_scale * 100.0).round())
        } else {
            self.t("off").to_owned()
        };
        // (name, value, changed from the preset)
        let summary: Vec<(String, String, bool)> = vec![
            (
                self.t("resolution").to_owned(),
                format!("{} × {}", inputs.out_w, inputs.out_h),
                dotted(&["resolution"]),
            ),
            (
                self.t("upscaler").to_owned(),
                self.label_of("upscaler", self.s.get("upscaler")),
                dotted(&["upscaler"]),
            ),
            (
                self.t("texture").to_owned(),
                self.label_of("texture_detail", self.s.get("texture_detail")),
                dotted(&["texture_detail"]),
            ),
            (
                format!("{} / {}", self.t("dist_render"), self.t("dist_textures")),
                format!(
                    "{} / {}",
                    self.num(&format!("{}", inputs.detail_distance)),
                    self.num(&format!("{}", inputs.texture_distance))
                ),
                dotted(&["object_detail_distance", "texture_distance_all"]),
            ),
            (
                self.t("vram_quality").to_owned(),
                quality,
                dotted(&["quality_ultra", "quality_ps5pro"]),
            ),
            (
                self.t("framegen").to_owned(),
                self.label_of("frame_generation", self.s.get("frame_generation")),
                dotted(&["frame_generation"]),
            ),
            ("Neural Rendering".to_owned(), nr_line, dotted(&["mx_nr"])),
            (
                self.t("mx_sun_shadows").to_owned(),
                self.label_of("mx_sun_shadows", self.s.get("mx_sun_shadows")),
                dotted(&["mx_sun_shadows"]),
            ),
            (
                self.t("console").to_owned(),
                self.label_of("console", self.s.get("console")),
                dotted(&["console"]),
            ),
        ];
        let diff_lines: Vec<String> = nearest
            .as_ref()
            .map(|(_, diff)| {
                diff.iter()
                    .map(|d| format!("{}: {}  ->  {}", d.name, d.from, d.to))
                    .collect()
            })
            .unwrap_or_default();
        let changes_label = if self.vram_show_changes {
            self.t("vram_changes_hide").to_owned()
        } else {
            fmt(self.t("vram_changes"), &[&diff_lines.len().to_string()])
        };
        let legend = format!("\u{25CF} {}", self.t("vram_changed"));
        let any_dot = summary.iter().any(|(_, _, d)| *d);
        let trim_label = self.t("vram_trim").to_owned();
        let trim_hover = trim.as_ref().map(|trim| {
            let mut hover = self.t("vram_trim_note").to_owned();
            for change in &trim.changes {
                hover.push_str(&format!(
                    "\n{}: {}",
                    self.vram_name(change.key),
                    self.vram_shown(change.key, &change.value)
                ));
            }
            hover
        });
        let can_trim = trim.as_ref().is_some_and(|t| !t.changes.is_empty());
        let already = (verdict == Some(Verdict::Fits)).then(|| self.t("vram_already").to_owned());
        let best_effort = trim
            .as_ref()
            .is_some_and(|t| !t.fits && !t.changes.is_empty())
            .then(|| self.t("vram_trim_best").to_owned());
        // The bar's scale: the budget's mark inside it, the range's top too.
        let scale = budget.map_or(estimate.high_gb * 1.1, |b| {
            (b * 1.15).max(estimate.high_gb * 1.05)
        });
        let fill_to = (estimate.high_gb / scale).clamp(0.0, 1.0) as f32;
        let solid_to = (estimate.low_gb / scale).clamp(0.0, 1.0) as f32;
        let limit_at = budget.map(|b| (b / scale).clamp(0.0, 1.0) as f32);
        let show_changes = self.vram_show_changes;

        let mut trim_clicked = false;
        let mut toggle_changes = false;
        egui::Frame::new()
            .fill(c::CARD)
            .stroke(Stroke::new(1.0, c::CARD_LINE))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(18)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let right_w = 300.0_f32.min(ui.available_width() * 0.38);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - right_w - 24.0).max(280.0));
                        // The title, its verdict word in the verdict's colour.
                        let mut job = egui::text::LayoutJob::default();
                        job.wrap.max_width = ui.available_width();
                        let format = |color| egui::TextFormat {
                            font_id: head_font(14.0),
                            color,
                            ..Default::default()
                        };
                        job.append(&title_before, 0.0, format(c::TEXT));
                        if !title_word.is_empty() {
                            job.append(&title_word, 0.0, format(verdict_color));
                            job.append(&title_after, 0.0, format(c::TEXT));
                        }
                        ui.label(job);
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(&range_line)
                                .font(head_font(18.0))
                                .color(c::TEXT),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&budget_line).font(desc()).color(c::SUB),
                            )
                            .wrap(),
                        );
                        ui.add_space(8.0);
                        // The range against the budget: solid to its low end,
                        // lighter to its high end, the budget a white mark.
                        let (bar, _) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(bar, CornerRadius::same(5), c::FIELD);
                        let mut light = bar;
                        light.set_right(bar.left() + bar.width() * fill_to);
                        p.rect_filled(
                            light,
                            CornerRadius::same(5),
                            verdict_color.gamma_multiply(0.45),
                        );
                        let mut solid = bar;
                        solid.set_right(bar.left() + bar.width() * solid_to);
                        p.rect_filled(solid, CornerRadius::same(5), verdict_color);
                        if let Some(at) = limit_at {
                            let x = bar.left() + bar.width() * at;
                            p.vline(
                                x,
                                bar.top() - 4.0..=bar.bottom() + 4.0,
                                Stroke::new(2.0, c::WHITE),
                            );
                        }
                        ui.add_space(8.0);
                        if let Some(note) = &note {
                            ui.add(
                                egui::Label::new(RichText::new(note).font(desc()).color(c::TEXT))
                                    .wrap(),
                            );
                        }
                        ui.add(
                            egui::Label::new(RichText::new(&anchor).font(desc()).color(c::SUB))
                                .wrap(),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            let clicked = ui
                                .add_enabled_ui(can_trim, |ui| {
                                    button(ui, &trim_label, true, 0.0, 36.0)
                                })
                                .inner;
                            let clicked = match &trim_hover {
                                Some(hover) if can_trim => clicked.on_hover_text(hover),
                                _ => clicked,
                            };
                            trim_clicked = clicked.clicked();
                            if let Some(already) = &already {
                                ui.label(RichText::new(already).font(desc()).color(c::GOOD));
                            }
                        });
                        if let Some(best) = &best_effort {
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(RichText::new(best).font(desc()).color(c::WARN))
                                    .wrap(),
                            );
                        }
                    });
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        ui.set_width(right_w);
                        ui.label(RichText::new(&summary_title).font(strong()).color(c::TEXT));
                        if let Some((line, color)) = &preset_line {
                            ui.add(
                                egui::Label::new(RichText::new(line).font(desc()).color(*color))
                                    .wrap(),
                            );
                        }
                        ui.add_space(6.0);
                        for (name, value, dot) in &summary {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(if *dot { "\u{25CF}" } else { " " })
                                        .font(small())
                                        .color(c::ACCENT),
                                );
                                ui.label(RichText::new(name).font(desc()).color(c::SUB));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(value).font(desc()).color(c::TEXT));
                                });
                            });
                        }
                        if any_dot {
                            ui.add_space(4.0);
                            ui.label(RichText::new(&legend).font(small()).color(c::DIM));
                        }
                        if !diff_lines.is_empty() {
                            ui.add_space(8.0);
                            let b = egui::Button::new(
                                RichText::new(&changes_label).font(strong()).color(c::TEXT),
                            )
                            .fill(c::FIELD)
                            .stroke(Stroke::new(1.0, c::FIELD_LINE))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(vec2(0.0, 32.0));
                            toggle_changes = ui.add(b).clicked();
                            if show_changes {
                                ui.add_space(6.0);
                                for line in &diff_lines {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(line).font(desc()).color(c::SUB),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        }
                    });
                });
            });
        ui.add_space(14.0);
        if toggle_changes {
            self.vram_show_changes = !self.vram_show_changes;
        }
        if trim_clicked && let Some(trim) = &trim {
            let trim = trim.clone();
            self.vram_apply_trim(&trim);
        }
    }
}
