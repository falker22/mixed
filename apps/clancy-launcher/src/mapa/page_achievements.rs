use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke, pos2, vec2};

use super::{Hub, achievements};

impl Hub {
    pub(super) fn sync_achievements(&mut self) {
        let Some(atlas) = self.mapv.atlas.clone() else { return };
        if !self.achievements_loaded {
            self.unlocked = achievements::load().unwrap_or_default();
            self.achievements_loaded = true;
        }
        let list = achievements::list(&atlas, &self.mapv.map.taken, self.mapv.map.standard);
        let fresh = achievements::newly_reached(&list, &mut self.unlocked, &achievements::today());
        if fresh.is_empty() { return; }
        if let Err(error) = achievements::save(&self.unlocked) {
            self.say(false, error.to_string());
        }
        for item in fresh {
            self.say(true, trf!("Conquista desbloqueada · {} · +{}", "Achievement unlocked · {} · +{}", item.title, item.points));
        }
    }

    pub fn page_achievements(&mut self, ui: &mut egui::Ui, english: bool) {
        super::util::set_en(english);
        self.ensure_map_data(ui.ctx(), true);
        self.take_loaded(ui.ctx());
        self.live_rises();
        self.reset_window(ui.ctx());
        let Some(atlas) = self.mapv.atlas.clone() else {
            ui.spinner();
            ui.label(tr!("Carregando as coleções do mapa…", "Loading map collections…"));
            return;
        };
        self.sync_achievements();
        let list = achievements::list(&atlas, &self.mapv.map.taken, self.mapv.map.standard);
        let count = list.iter().filter(|a| self.unlocked.contains_key(&a.id)).count();
        let points: u32 = list.iter().filter(|a| self.unlocked.contains_key(&a.id)).map(|a| a.points).sum();
        let total: u32 = list.iter().map(|a| a.points).sum();
        let today = achievements::today();
        let today_pts: u32 = list.iter().filter(|a| self.unlocked.get(&a.id).is_some_and(|d| *d == today)).map(|a| a.points).sum();
        // The last reached: the latest day, the most points that day.
        let last = list
            .iter()
            .filter_map(|a| self.unlocked.get(&a.id).map(|d| (d.clone(), a.points, a)))
            .max_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)))
            .map(|(_, _, a)| a.clone());

        // The header: the title, and the last achievement as the toast showed it.
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(tr!("Conquistas", "Achievements")).font(font("head", 34.0)).color(WHITE));
                ui.label(RichText::new(tr!("Feitas a partir dos itens do mapa · marcadas sozinhas enquanto você joga", "Made from the map's items · ticked by themselves while you play")).font(font("", 14.5)).color(SUB));
            });
            if let Some(a) = &last {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(22, 12, 30))
                        .stroke(Stroke::new(1.5, GOLD.gamma_multiply(0.8)))
                        .corner_radius(18)
                        .inner_margin(egui::Margin { left: 16, right: 22, top: 12, bottom: 12 })
                        .show(ui, |ui| {
                            ui.scope_builder(egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
                                medal(ui, 52.0, "🏆", true);
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(RichText::new(format!("{} · +{}", tr!("CONQUISTA DESBLOQUEADA", "ACHIEVEMENT UNLOCKED"), a.points)).font(font("bold", 11.0)).extra_letter_spacing(2.5).color(GOLD));
                                    ui.label(RichText::new(&a.title).font(font("head", 18.0)).color(WHITE));
                                    ui.label(RichText::new(&a.what).font(font("", 13.0)).color(SUB));
                                });
                            });
                        });
                });
            }
        });
        ui.add_space(22.0);

        // Level, unlocked and points.
        let (level, next, next_at, from) = level_of(points);
        let w = ui.available_width();
        let gap = 18.0;
        let level_w = (w - 2.0 * gap - 8.0) * 0.4;
        let small_w = (w - 2.0 * gap - 8.0 - level_w) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            stat_frame(ui, level_w, true, |ui| {
                ui.horizontal(|ui| {
                    medal(ui, 84.0, "🌅", true);
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(tr!("NÍVEL", "LEVEL")).font(font("bold", 11.0)).extra_letter_spacing(3.0).color(LABEL));
                        ui.label(RichText::new(level).font(font("head", 26.0)).color(WHITE));
                        ui.add_space(4.0);
                        let frac = if next_at > from { (points - from) as f32 / (next_at - from) as f32 } else { 1.0 };
                        bar(ui, ui.available_width(), frac);
                        ui.add_space(4.0);
                        let text = match next {
                            Some(n) => trf!("{} / {} pontos para \"{}\"", "{} / {} points to \"{}\"", points, next_at, n),
                            None => tr!("O nível mais alto", "The highest level").to_string(),
                        };
                        ui.label(RichText::new(text).font(font("", 13.0)).color(SUB));
                    });
                });
            });
            stat_frame(ui, small_w, false, |ui| {
                ui.label(RichText::new(tr!("DESBLOQUEADAS", "UNLOCKED")).font(font("bold", 11.0)).extra_letter_spacing(3.0).color(LABEL));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(count.to_string()).font(font("head", 34.0)).color(WHITE));
                    ui.label(RichText::new(trf!("de {}", "of {}", list.len())).font(font("", 17.0)).color(SUB));
                });
                bar(ui, ui.available_width(), count as f32 / list.len().max(1) as f32);
            });
            stat_frame(ui, small_w, false, |ui| {
                ui.label(RichText::new(tr!("PONTOS", "POINTS")).font(font("bold", 11.0)).extra_letter_spacing(3.0).color(LABEL));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(points.to_string()).font(font("head", 34.0)).color(WHITE));
                    ui.label(RichText::new(trf!("de {}", "of {}", total)).font(font("", 17.0)).color(SUB));
                });
                let mut line = String::new();
                if today_pts > 0 {
                    line = trf!("+{} hoje", "+{} today", today_pts);
                }
                if let Some(a) = &last {
                    if !line.is_empty() {
                        line.push_str(" · ");
                    }
                    line.push_str(&trf!("última: {}", "last: {}", a.title));
                }
                if !line.is_empty() {
                    ui.label(RichText::new(line).font(font("", 14.0)).color(CYAN));
                }
            });
        });
        ui.add_space(22.0);

        // The filters, and the group.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (index, text) in [tr!("Todas", "All"), tr!("Desbloqueadas", "Unlocked"), tr!("Faltando", "Locked"), tr!("Quase lá", "Almost there")].iter().enumerate() {
                if pill(ui, text, self.achievement_filter == index) {
                    self.achievement_filter = index;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let clear = egui::Button::new(RichText::new(tr!("🗑 Zerar conquistas", "🗑 Reset achievements")).font(font("semibold", 14.0)).color(Color32::from_rgb(240, 110, 130)))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(120, 50, 80)))
                    .corner_radius(16)
                    .min_size(vec2(0.0, 32.0));
                if ui.add_enabled(!self.mapv.map.taken.is_empty() || !self.unlocked.is_empty(), clear)
                    .on_hover_text(tr!("Volta as conquistas a zero (os itens marcados no mapa também). Pede confirmação antes.", "Sets the achievements back to zero (the items ticked on the map too). Asks first."))
                    .clicked()
                {
                    self.mapv.confirm_reset = true;
                }
                ui.add_space(6.0);
                let mut groups: Vec<String> = list.iter().map(|a| a.group.clone()).filter(|g| !g.is_empty()).collect();
                groups.sort();
                groups.dedup();
                let shown = if self.achievement_group.is_empty() { tr!("Todos os grupos", "All groups").to_string() } else { achievements::group_name(&self.achievement_group).to_string() };
                egui::ComboBox::from_id_salt("grupo-conquistas").selected_text(RichText::new(shown).font(font("semibold", 14.5))).width(190.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.achievement_group, String::new(), tr!("Todos os grupos", "All groups"));
                    for g in &groups {
                        ui.selectable_value(&mut self.achievement_group, g.clone(), achievements::group_name(g));
                    }
                });
            });
        });
        ui.add_space(16.0);

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let columns = ((ui.available_width() / 360.0) as usize).clamp(1, 3);
            let visible: Vec<_> = list
                .iter()
                .filter(|a| self.achievement_group.is_empty() || a.group == self.achievement_group)
                .filter(|a| {
                    let done = self.unlocked.contains_key(&a.id);
                    match self.achievement_filter {
                        1 => done,
                        2 => !done,
                        3 => !done && a.have > 0 && a.have * 2 >= a.need,
                        _ => true,
                    }
                })
                .collect();
            if visible.is_empty() {
                ui.label(RichText::new(tr!("Nenhuma conquista aqui ainda.", "No achievements here yet.")).font(font("", 14.0)).color(SUB));
            }
            for row in visible.chunks(columns) {
                ui.columns(columns, |uis| {
                    for (ui, item) in uis.iter_mut().zip(row) {
                        let day = self.unlocked.get(&item.id).cloned();
                        achievement_card(ui, item, day.as_deref());
                    }
                });
                ui.add_space(14.0);
            }
        });
    }
}

const WHITE: Color32 = Color32::from_rgb(255, 246, 244);
const SUB: Color32 = Color32::from_rgb(183, 164, 207);
const LABEL: Color32 = Color32::from_rgb(160, 140, 190);
const GOLD: Color32 = Color32::from_rgb(255, 205, 76);
const PINK: Color32 = Color32::from_rgb(255, 42, 145);
const ORANGE: Color32 = Color32::from_rgb(255, 133, 61);
const CYAN: Color32 = Color32::from_rgb(38, 221, 225);
const CARD: Color32 = Color32::from_rgb(28, 15, 46);
const CARD_LINE: Color32 = Color32::from_rgb(60, 34, 84);

/// The launcher's fonts by family ("" the plain one), at `size` points.
fn font(family: &str, size: f32) -> FontId {
    if family.is_empty() { FontId::new(size, FontFamily::Proportional) } else { FontId::new(size, FontFamily::Name(family.into())) }
}

/// The level by points: its name, the next one's and from how many points it is, and where this
/// one began.
fn level_of(points: u32) -> (&'static str, Option<&'static str>, u32, u32) {
    let levels: [(u32, &'static str); 7] = [
        (0, tr!("Recém-chegado", "Newcomer")),
        (50, tr!("Turista", "Tourist")),
        (150, tr!("Morador", "Local")),
        (300, tr!("Explorador", "Explorer")),
        (600, tr!("Rei de Vice Beach", "King of Vice Beach")),
        (1000, tr!("Lenda de Leonida", "Leonida legend")),
        (2000, tr!("Mito", "Myth")),
    ];
    let i = levels.iter().rposition(|(at, _)| points >= *at).unwrap_or(0);
    let next = levels.get(i + 1);
    (levels[i].1, next.map(|n| n.1), next.map_or(points, |n| n.0), levels[i].0)
}

fn stat_frame(ui: &mut egui::Ui, width: f32, warm: bool, add: impl FnOnce(&mut egui::Ui)) {
    let (fill, line) = if warm { (Color32::from_rgb(42, 16, 44), PINK.gamma_multiply(0.55)) } else { (CARD, CARD_LINE) };
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.5, line)).corner_radius(20).inner_margin(22).show(ui, |ui| {
        ui.set_width((width - 47.0).max(60.0));
        ui.set_min_height(118.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui);
        });
    });
}

/// A thin bar, pink to orange as far as `frac`.
fn bar(ui: &mut egui::Ui, width: f32, frac: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width.max(20.0), 8.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 4.0, Color32::from_rgb(48, 30, 74));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = egui::Rect::from_min_size(r.min, vec2((r.width() * f).max(8.0), r.height()));
        let mut mesh = egui::Mesh::default();
        let right = lerp(PINK, ORANGE, f);
        mesh.colored_vertex(fill.left_top(), PINK);
        mesh.colored_vertex(fill.right_top(), right);
        mesh.colored_vertex(fill.right_bottom(), right);
        mesh.colored_vertex(fill.left_bottom(), PINK);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        // Rounded ends: the mesh clipped by circles at each end is too much; a rounded cap
        // painted over is enough at 8 px.
        p.add(egui::Shape::mesh(mesh));
        p.circle_filled(pos2(fill.left() + 4.0, fill.center().y), 4.0, PINK);
        p.circle_filled(pos2(fill.right() - 4.0, fill.center().y), 4.0, right);
    }
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A square tile with an icon: gold when reached, dark when not.
fn medal(ui: &mut egui::Ui, size: f32, icon: &str, gold: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let p = ui.painter();
    let round = size * 0.22;
    if gold {
        p.rect_filled(r.expand(3.0), round + 3.0, Color32::from_rgba_unmultiplied(255, 150, 60, 40));
        p.rect_filled(r, round, Color32::from_rgb(255, 160, 62));
        let top = egui::Rect::from_min_size(r.min, vec2(r.width(), r.height() * 0.55));
        p.rect_filled(top, egui::CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 }, Color32::from_rgb(255, 196, 92));
    } else {
        p.rect_filled(r, round, Color32::from_rgb(38, 22, 60));
        p.rect_stroke(r, round, Stroke::new(1.5, Color32::from_rgb(72, 46, 100)), egui::StrokeKind::Inside);
    }
    let tint = if gold { Color32::WHITE } else { Color32::from_white_alpha(170) };
    p.text(r.center(), egui::Align2::CENTER_CENTER, icon, FontId::proportional(size * 0.5), tint);
}

/// A filter as a pill: the chosen one pink to orange.
fn pill(ui: &mut egui::Ui, text: &str, on: bool) -> bool {
    let f = font("semibold", 14.5);
    let tw = ui.fonts_mut(|x| x.layout_no_wrap(text.to_owned(), f.clone(), WHITE).size().x);
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 40.0, 40.0), egui::Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(r, 20.0, PINK);
        let right = egui::Rect::from_min_max(pos2(r.center().x, r.top()), r.max);
        p.rect_filled(right, egui::CornerRadius { nw: 0, sw: 0, ne: 20, se: 20 }, Color32::from_rgb(255, 98, 104));
        p.rect_filled(egui::Rect::from_center_size(r.center(), vec2(r.width() * 0.3, r.height())), 0.0, Color32::from_rgb(255, 72, 124));
    } else {
        p.rect_filled(r, 20.0, if resp.hovered() { Color32::from_rgb(40, 24, 62) } else { Color32::from_rgb(26, 15, 42) });
        p.rect_stroke(r, 20.0, Stroke::new(1.2, CARD_LINE), egui::StrokeKind::Inside);
    }
    p.text(r.center(), egui::Align2::CENTER_CENTER, text, f, if on { WHITE } else { SUB });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn achievement_card(ui: &mut egui::Ui, item: &achievements::Ach, day: Option<&str>) {
    let done = day.is_some();
    egui::Frame::new()
        .fill(if done { Color32::from_rgb(34, 18, 40) } else { CARD })
        .stroke(Stroke::new(1.5, if done { GOLD.gamma_multiply(0.55) } else { CARD_LINE }))
        .corner_radius(18)
        .inner_margin(egui::Margin { left: 20, right: 20, top: 18, bottom: 18 })
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 2.0).max(60.0));
            ui.set_min_height(108.0);
            ui.horizontal_top(|ui| {
                ui.add_space(2.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    medal(ui, 62.0, &item.icon, done);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    egui::Sides::new().shrink_left().spacing(10.0).show(
                        ui,
                        |ui| {
                            ui.add(egui::Label::new(RichText::new(&item.title).font(font("head", 17.0)).color(WHITE)).wrap());
                        },
                        |ui| {
                            ui.label(RichText::new(format!("{} pts", item.points)).font(font("bold", 12.5)).color(if done { GOLD } else { Color32::from_rgb(214, 170, 90) }));
                        },
                    );
                    ui.add(egui::Label::new(RichText::new(&item.what).font(font("", 14.0)).color(SUB)).wrap());
                    ui.add_space(2.0);
                    match day {
                        Some(d) => {
                            ui.label(RichText::new(trf!("✔ Conquistada em {}", "✔ Unlocked on {}", short_day(d))).font(font("bold", 13.5)).color(GOLD));
                        }
                        None => {
                            ui.horizontal(|ui| {
                                let count = format!("{} / {}", item.have, item.need);
                                let cw = ui.fonts_mut(|x| x.layout_no_wrap(count.clone(), font("", 13.0), SUB).size().x);
                                bar(ui, ui.available_width() - cw - 12.0, item.have as f32 / item.need.max(1) as f32);
                                ui.label(RichText::new(count).font(font("", 13.0)).color(SUB));
                            });
                        }
                    }
                });
            });
        });
}

/// A day as the card shows it: day/month.
fn short_day(day: &str) -> String {
    match day.splitn(3, '-').collect::<Vec<_>>().as_slice() {
        [_, m, d] if !crate::mapa::util::en() => format!("{d}/{m}"),
        [_, m, d] => format!("{m}/{d}"),
        _ => day.to_owned(),
    }
}
