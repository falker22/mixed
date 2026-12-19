use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Stroke, pos2, vec2};

use super::{Hub, achievements::{self, Rarity}, gameach, icons};

const TOAST_SECONDS: f32 = 6.0;

impl Hub {
    pub(super) fn sync_achievements(&mut self) {
        let Some(atlas) = self.mapv.atlas.clone() else { return };
        if !self.achievements_loaded {
            self.unlocked = achievements::load().unwrap_or_default();
            self.achievements_loaded = true;
        }
        // Manual ∪ save: what the save marks pin by pin counts here too.
        let taken = self.effective_taken();
        let list = achievements::list_full(
            &atlas,
            &taken,
            self.mapv.map.standard,
            &self.recent_pickups,
            &self.unlocked,
        );
        let fresh = achievements::newly_reached(&list, &mut self.unlocked, &achievements::today());
        if fresh.is_empty() {
            return;
        }
        if let Err(error) = achievements::save(&self.unlocked) {
            self.say(false, error.to_string());
        }
        let now = std::time::Instant::now();
        for item in fresh {
            self.achievement_toasts.push((item, now));
        }
        if self.achievement_toasts.len() > 6 {
            let drop_n = self.achievement_toasts.len() - 6;
            self.achievement_toasts.drain(..drop_n);
        }
    }

    /// The game's own achievements, merged from what the log has reported this session
    /// into the kept best-per-id state (see [`gameach`]). Runs on every page, so progress
    /// and unlocks land live wherever the person is; an unlock crossed live (not in the
    /// session's initial sync) gets a discreet toast.
    pub(super) fn sync_game_achievements(&mut self) {
        if !self.game_ach_loaded {
            self.game_ach = gameach::load();
            self.game_ach_loaded = true;
        }
        let Some(live) = &self.mapv.live else { return };
        let snap = live.snapshot();
        if self.game_ach_session != Some(snap.session) {
            self.game_ach_session = Some(snap.session);
            self.game_ach_seen.clear();
        }
        let day = achievements::today();
        let mut changed = false;
        let mut toasts = Vec::new();
        for (id, pct) in &snap.achievements {
            let Ok(id) = id.parse::<u32>() else { continue };
            let prev = self.game_ach_seen.get(&id).copied();
            let applied = gameach::apply(&mut self.game_ach, id, *pct, prev, &day);
            changed |= applied.changed;
            if applied.toast {
                toasts.push(id);
            }
            let seen = self.game_ach_seen.entry(id).or_default();
            *seen = (*seen).max(*pct);
        }
        if changed && let Err(error) = gameach::save(&self.game_ach) {
            self.say(false, error.to_string());
        }
        // Same always-on-top toast queue as the hub's own achievements, so a game
        // unlock shows over the game even with the launcher minimized (a plain
        // in-window message was lost there). Names are unavailable (see
        // `gameach`), so the card says the number, never an invented name.
        let now = std::time::Instant::now();
        for id in toasts {
            let points = gameach::rows(&self.game_ach)
                .into_iter()
                .find(|r| r.id == id)
                .and_then(|r| r.gamerscore)
                .unwrap_or(0);
            self.achievement_toasts.push((
                achievements::Ach {
                    id: format!("game-{id}"),
                    icon: String::new(),
                    icon_key: "trophy".into(),
                    title: trf!("Conquista do jogo #{}", "Game achievement #{}", id),
                    what: tr!(
                        "Desbloqueada agora, pelo progresso do próprio jogo.",
                        "Just unlocked, by the game's own progress."
                    )
                    .to_owned(),
                    group: String::new(),
                    have: 1,
                    need: 1,
                    points,
                    rarity: achievements::Rarity::from_points(points),
                },
                now,
            ));
        }
        if self.achievement_toasts.len() > 6 {
            let drop_n = self.achievement_toasts.len() - 6;
            self.achievement_toasts.drain(..drop_n);
        }
    }

    /// The main list: the game's own achievements, by id, with the percentage the game
    /// itself reports. It has no names to show (see [`gameach`]), and says so.
    fn game_section(&mut self, ui: &mut egui::Ui) {
        let rows = gameach::rows(&self.game_ach);
        let done = rows.iter().filter(|r| r.unlocked()).count();
        let score: u32 = rows.iter().filter(|r| r.unlocked()).filter_map(|r| r.gamerscore).sum();
        let score_total: u32 = rows.iter().filter_map(|r| r.gamerscore).sum();
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr!("Do jogo", "From the game")).font(font("head", 22.0)).color(WHITE));
            ui.add_space(8.0);
            ui.label(
                RichText::new(trf!(
                    "{} de {} desbloqueadas · {} de {} G",
                    "{} of {} unlocked · {} of {} G",
                    done,
                    rows.len(),
                    score,
                    score_total
                ))
                .font(font("semibold", 14.5))
                .color(GOLD),
            );
            if let Some(save) = &self.save_truth {
                ui.separator();
                let pct = format!("{:.2}", save.completion_pct);
                ui.label(
                    RichText::new(trf!("conclusão do jogo: {}% (pelo save)", "game completion: {}% (from the save)", pct))
                        .font(font("", 13.5))
                        .color(SUB),
                );
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(tr!(
                "Progresso emitido pelo próprio jogo. Ele manda só o número e o % — os nomes oficiais não estão nos dados locais, então cada conquista aparece pelo número, sem nome inventado.",
                "Progress reported by the game itself. It sends only the number and the % — the official names are not in the local data, so each achievement shows by number, with no invented name."
            ))
            .font(font("", 13.0))
            .color(SUB),
        );
        if self.game_ach.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr!(
                    "Ainda sem progresso do jogo por aqui: jogue com o launcher aberto e as porcentagens aparecem sozinhas.",
                    "No game progress here yet: play with the launcher open and the percentages show up by themselves."
                ))
                .font(font("", 13.0))
                .color(CYAN),
            );
        }
        ui.add_space(12.0);
        bar(ui, ui.available_width(), done as f32 / rows.len().max(1) as f32);
        ui.add_space(14.0);
        // Closest to done, so the next unlock is visible without hunting.
        if let Some(next) = rows.iter().filter(|r| !r.unlocked() && r.pct > 0).max_by_key(|r| r.pct) {
            ui.label(
                RichText::new(trf!(
                    "Mais perto de desbloquear: #{} com {}%",
                    "Closest to unlocking: #{} at {}%",
                    next.id,
                    next.pct
                ))
                .font(font("semibold", 13.5))
                .color(CYAN),
            );
            ui.add_space(10.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (index, text) in [
                tr!("Todas", "All"),
                tr!("Desbloqueadas", "Unlocked"),
                tr!("Faltando", "Locked"),
                tr!("Secretas", "Secret"),
            ]
            .iter()
            .enumerate()
            {
                if pill(ui, text, self.game_ach_filter == index) {
                    self.game_ach_filter = index;
                }
            }
        });
        ui.add_space(14.0);
        let mut visible: Vec<_> = rows
            .iter()
            .filter(|r| match self.game_ach_filter {
                1 => r.unlocked(),
                2 => !r.unlocked(),
                3 => r.hidden && !r.unlocked(),
                _ => true,
            })
            .collect();
        // Unlocked first (newest day first), then by progress, then id:
        // the list reads as a trophy shelf, not a catalog dump.
        visible.sort_by(|a, b| {
            b.unlocked()
                .cmp(&a.unlocked())
                .then_with(|| b.day.cmp(&a.day))
                .then_with(|| b.pct.cmp(&a.pct))
                .then_with(|| a.id.cmp(&b.id))
        });
        if visible.is_empty() {
            ui.label(
                RichText::new(tr!("Nenhuma conquista do jogo neste filtro ainda.", "No game achievements in this filter yet."))
                    .font(font("", 14.0))
                    .color(SUB),
            );
        }
        let columns = ((ui.available_width() / 360.0) as usize).clamp(1, 3);
        for row in visible.chunks(columns) {
            ui.columns(columns, |uis| {
                for (ui, item) in uis.iter_mut().zip(row) {
                    game_card(ui, item);
                }
            });
            ui.add_space(12.0);
        }
    }

    /// Popup brilhante de conquista desbloqueada: aparece no canto superior direito do launcher
    /// ou por cima do jogo (overlay de janela `always_on_top`) quando o launcher está em segundo plano.
    pub(super) fn achievement_popup(&mut self, ctx: &egui::Context) {
        self.achievement_toasts.retain(|(_, at)| at.elapsed().as_secs_f32() < TOAST_SECONDS);
        let Some((item, at)) = self.achievement_toasts.first().cloned() else { return };
        let left = (TOAST_SECONDS - at.elapsed().as_secs_f32()).max(0.0);

        let (focused, minimized, monitor) = ctx.input(|i| {
            (
                i.viewport().focused.unwrap_or(true),
                i.viewport().minimized.unwrap_or(false),
                i.viewport().monitor_size,
            )
        });
        let outside = minimized || !focused;
        if outside && self.mapv.map.no_popup {
            return;
        }

        let accent = rarity_color(item.rarity);
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(24, 13, 40))
            .stroke(Stroke::new(1.8, accent))
            .corner_radius(16)
            .inner_margin(egui::Margin { left: 16, right: 18, top: 14, bottom: 12 });

        let body = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                let (mr, _) = ui.allocate_exact_size(vec2(54.0, 54.0), egui::Sense::hover());
                icons::draw_medal(ui.painter(), mr, &item.icon_key, accent, true);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  +{} PTS",
                            tr!("CONQUISTA DESBLOQUEADA", "ACHIEVEMENT UNLOCKED"),
                            item.points
                        ))
                        .font(font("bold", 11.0))
                        .extra_letter_spacing(2.0)
                        .color(accent),
                    );
                    ui.label(RichText::new(&item.title).font(font("head", 17.5)).color(WHITE));
                    ui.label(RichText::new(&item.what).font(font("", 13.0)).color(SUB));
                });
            });
            ui.add_space(6.0);
            // Barra discreta de tempo restante
            let (br, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), egui::Sense::hover());
            ui.painter().rect_filled(br, 2.0, Color32::from_rgb(48, 30, 74));
            let mut fill = br;
            fill.set_width(br.width() * (left / TOAST_SECONDS).clamp(0.0, 1.0));
            ui.painter().rect_filled(fill, 2.0, accent);
        };

        if outside {
            let width = 410.0;
            let y = if self.mapv.asking() { 250.0 } else { 24.0 };
            let screen = monitor.unwrap_or(vec2(1920.0, 1080.0));
            let builder = egui::ViewportBuilder::default()
                .with_title("Mixed Conquista")
                .with_decorations(false)
                .with_always_on_top()
                // never take the focus from the game, nor its clicks
                .with_active(false)
                .with_mouse_passthrough(true)
                // see-through outside the card, so its round corners show no square behind them
                .with_transparent(true)
                .with_taskbar(false)
                .with_resizable(false)
                .with_inner_size([width, 104.0])
                .with_position([screen.x - width - 24.0, y]);
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("mixed-conquista-toast"),
                builder,
                |ctx, _| {
                    egui::CentralPanel::default().frame(frame).show(ctx, |ui| body(ui));
                },
            );
        } else {
            let y = if self.mapv.asking() { 260.0 } else { 24.0 };
            egui::Area::new(egui::Id::unique("mixed-conquista-toast"))
                .anchor(egui::Align2::RIGHT_TOP, [-24.0, y])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(385.0);
                        body(ui);
                    });
                });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
    }

    pub fn page_achievements(&mut self, ui: &mut egui::Ui, english: bool) {
        super::util::set_en(english);
        self.ensure_map_data(ui.ctx(), true);
        self.take_loaded(ui.ctx());
        self.live_rises();
        self.sync_game_achievements();
        self.reset_window(ui.ctx());
        // Título da página; a lista principal é a do jogo, a da Mixed vem depois.
        ui.label(RichText::new(tr!("Conquistas", "Achievements")).font(font("head", 32.0)).color(WHITE));
        ui.label(
            RichText::new(tr!(
                "As conquistas do jogo, com o progresso que ele mesmo emite · e as próprias da Mixed, abaixo",
                "The game's achievements, with the progress it reports itself · and Mixed's own, below"
            ))
            .font(font("", 14.0))
            .color(SUB),
        );
        ui.add_space(18.0);
        let Some(atlas) = self.mapv.atlas.clone() else {
            // The game's list needs no map data; only the Mixed section waits for it.
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                self.game_section(ui);
                ui.add_space(18.0);
                ui.spinner();
                ui.label(tr!("Carregando as coleções do mapa…", "Loading map collections…"));
            });
            return;
        };
        self.sync_achievements();
        // Manual ∪ save: what the save marks pin by pin counts here too.
        let taken = self.effective_taken();
        let list = achievements::list_full(
            &atlas,
            &taken,
            self.mapv.map.standard,
            &self.recent_pickups,
            &self.unlocked,
        );
        let count = list.iter().filter(|a| self.unlocked.contains_key(&a.id)).count();
        let points: u32 = list.iter().filter(|a| self.unlocked.contains_key(&a.id)).map(|a| a.points).sum();
        let total: u32 = list.iter().map(|a| a.points).sum();
        let today = achievements::today();
        let today_pts: u32 = list.iter().filter(|a| self.unlocked.get(&a.id).is_some_and(|d| *d == today)).map(|a| a.points).sum();
        let last = list
            .iter()
            .filter_map(|a| self.unlocked.get(&a.id).map(|d| (d.clone(), a.points, a)))
            .max_by(|x, y| x.0.cmp(&y.0).then(x.1.cmp(&y.1)))
            .map(|(_, _, a)| a.clone());

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.game_section(ui);
            ui.add_space(22.0);
            ui.separator();
            ui.add_space(18.0);

            // Da Mixed: as próprias, com pontos, nível e a última desbloqueada.
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(tr!("Da Mixed", "Mixed's own")).font(font("head", 22.0)).color(WHITE));
                    ui.label(
                        RichText::new(tr!(
                            "Conquistas próprias da Mixed · coleções, regiões, combinações e sequências",
                            "Mixed's own achievements · collections, regions, combos and streaks"
                        ))
                        .font(font("", 13.5))
                        .color(SUB),
                    );
                });
                if let Some(a) = &last {
                    let accent = rarity_color(a.rarity);
                    // A fixed height, or the card fills the whole page and the list goes off it.
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), 76.0), egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(24, 13, 38))
                            .stroke(Stroke::new(1.5, accent.gamma_multiply(0.85)))
                            .corner_radius(16)
                            .inner_margin(egui::Margin { left: 14, right: 18, top: 10, bottom: 10 })
                            .show(ui, |ui| {
                                ui.scope_builder(egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                                    let (mr, _) = ui.allocate_exact_size(vec2(48.0, 48.0), egui::Sense::hover());
                                    icons::draw_medal(ui.painter(), mr, &a.icon_key, accent, true);
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(
                                            RichText::new(format!("{} · +{}", tr!("ÚLTIMA CONQUISTA", "LATEST UNLOCK"), a.points))
                                                .font(font("bold", 10.5))
                                                .extra_letter_spacing(2.2)
                                                .color(accent),
                                        );
                                        ui.label(RichText::new(&a.title).font(font("head", 17.0)).color(WHITE));
                                        ui.label(RichText::new(&a.what).font(font("", 12.5)).color(SUB));
                                    });
                                });
                            });
                    });
                }
            });
            ui.add_space(18.0);

            // Cartões de resumo: Nível, Desbloqueadas, Pontos
            let (level, next, next_at, from) = level_of(points);
            let w = ui.available_width();
            let gap = 16.0;
            let level_w = (w - 2.0 * gap - 8.0) * 0.42;
            let small_w = (w - 2.0 * gap - 8.0 - level_w) / 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_frame(ui, level_w, true, |ui| {
                    ui.horizontal(|ui| {
                        let (mr, _) = ui.allocate_exact_size(vec2(72.0, 72.0), egui::Sense::hover());
                        icons::draw_medal(ui.painter(), mr, "level", ORANGE, true);
                        ui.add_space(12.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(tr!("NÍVEL", "LEVEL")).font(font("bold", 11.0)).extra_letter_spacing(2.8).color(LABEL));
                            ui.label(RichText::new(level).font(font("head", 24.0)).color(WHITE));
                            ui.add_space(4.0);
                            let frac = if next_at > from { (points - from) as f32 / (next_at - from) as f32 } else { 1.0 };
                            bar(ui, ui.available_width(), frac);
                            ui.add_space(3.0);
                            let text = match next {
                                Some(n) => trf!("{} / {} pts para \"{}\"", "{} / {} pts to \"{}\"", points, next_at, n),
                                None => tr!("Nível máximo alcançado", "Highest level reached").to_string(),
                            };
                            ui.label(RichText::new(text).font(font("", 12.5)).color(SUB));
                        });
                    });
                });
                stat_frame(ui, small_w, false, |ui| {
                    ui.label(RichText::new(tr!("DESBLOQUEADAS", "UNLOCKED")).font(font("bold", 11.0)).extra_letter_spacing(2.8).color(LABEL));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(count.to_string()).font(font("head", 32.0)).color(WHITE));
                        ui.label(RichText::new(trf!("de {}", "of {}", list.len())).font(font("", 16.0)).color(SUB));
                    });
                    bar(ui, ui.available_width(), count as f32 / list.len().max(1) as f32);
                });
                stat_frame(ui, small_w, false, |ui| {
                    ui.label(RichText::new(tr!("PONTOS", "POINTS")).font(font("bold", 11.0)).extra_letter_spacing(2.8).color(LABEL));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(points.to_string()).font(font("head", 32.0)).color(WHITE));
                        ui.label(RichText::new(trf!("de {}", "of {}", total)).font(font("", 16.0)).color(SUB));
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
                        ui.label(RichText::new(line).font(font("", 13.0)).color(CYAN));
                    }
                });
            });
            ui.add_space(18.0);

            // Filtros em pílula + grupo + zerar
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (index, text) in [
                    tr!("Todas", "All"),
                    tr!("Desbloqueadas", "Unlocked"),
                    tr!("Faltando", "Locked"),
                    tr!("Quase lá", "Almost there"),
                    tr!("Especiais", "Special"),
                ]
                .iter()
                .enumerate()
                {
                    if pill(ui, text, self.achievement_filter == index) {
                        self.achievement_filter = index;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let clear = egui::Button::new(RichText::new(tr!("Zerar conquistas da Mixed", "Reset Mixed achievements")).font(font("semibold", 13.5)).color(Color32::from_rgb(240, 110, 130)))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, Color32::from_rgb(120, 50, 80)))
                        .corner_radius(16)
                        .min_size(vec2(0.0, 32.0));
                    if ui
                        .add_enabled(!self.mapv.map.taken.is_empty() || !self.unlocked.is_empty(), clear)
                        .on_hover_text(tr!("Volta as conquistas da Mixed a zero (os itens marcados no mapa também). As do jogo ficam. Pede confirmação antes.", "Sets the Mixed achievements back to zero (the items ticked on the map too). The game's stay. Asks first."))
                        .clicked()
                    {
                        self.mapv.confirm_reset = true;
                    }
                    ui.add_space(6.0);
                    let mut groups: Vec<String> = list.iter().map(|a| a.group.clone()).filter(|g| !g.is_empty()).collect();
                    groups.sort();
                    groups.dedup();
                    let shown = if self.achievement_group.is_empty() {
                        tr!("Todos os grupos", "All groups").to_string()
                    } else {
                        achievements::group_name(&self.achievement_group).to_string()
                    };
                    egui::ComboBox::from_id_salt("grupo-conquistas")
                        .selected_text(RichText::new(shown).font(font("semibold", 14.0)))
                        .width(185.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.achievement_group, String::new(), tr!("Todos os grupos", "All groups"));
                            for g in &groups {
                                ui.selectable_value(&mut self.achievement_group, g.clone(), achievements::group_name(g));
                            }
                        });
                });
            });
            ui.add_space(14.0);

            let columns = ((ui.available_width() / 360.0) as usize).clamp(1, 3);
            let mut visible: Vec<_> = list
                .iter()
                .filter(|a| self.achievement_group.is_empty() || a.group == self.achievement_group)
                .filter(|a| {
                    let done = self.unlocked.contains_key(&a.id);
                    match self.achievement_filter {
                        1 => done,
                        2 => !done,
                        3 => !done && a.have > 0 && a.have * 2 >= a.need,
                        4 => a.group == "Special",
                        _ => true,
                    }
                })
                .collect();
            // Mostra desbloqueadas e mais próximas de concluir primeiro quando em "Todas"
            if self.achievement_filter == 0 {
                visible.sort_by(|a, b| {
                    let da = self.unlocked.contains_key(&a.id);
                    let db = self.unlocked.contains_key(&b.id);
                    db.cmp(&da)
                        .then_with(|| {
                            let fa = a.have as f32 / a.need.max(1) as f32;
                            let fb = b.have as f32 / b.need.max(1) as f32;
                            fb.total_cmp(&fa)
                        })
                        .then(b.points.cmp(&a.points))
                });
            }
            if visible.is_empty() {
                ui.label(RichText::new(tr!("Nenhuma conquista neste filtro ainda.", "No achievements in this filter yet.")).font(font("", 14.0)).color(SUB));
            }
            for row in visible.chunks(columns) {
                ui.columns(columns, |uis| {
                    for (ui, item) in uis.iter_mut().zip(row) {
                        let day = self.unlocked.get(&item.id).cloned();
                        achievement_card(ui, item, day.as_deref());
                    }
                });
                ui.add_space(12.0);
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
const CARD: Color32 = Color32::from_rgb(26, 15, 44);
const CARD_LINE: Color32 = Color32::from_rgb(60, 34, 84);

fn rarity_color(r: Rarity) -> Color32 {
    match r {
        Rarity::Common => Color32::from_rgb(178, 186, 214),
        Rarity::Rare => CYAN,
        Rarity::Epic => Color32::from_rgb(236, 72, 153),
        Rarity::Legendary => GOLD,
    }
}

fn font(family: &str, size: f32) -> FontId {
    if family.is_empty() {
        FontId::new(size, FontFamily::Proportional)
    } else {
        FontId::new(size, FontFamily::Name(family.into()))
    }
}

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
    let (fill, line) = if warm { (Color32::from_rgb(40, 16, 46), PINK.gamma_multiply(0.78)) } else { (CARD, CARD_LINE) };
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.5, line)).corner_radius(18).inner_margin(20).show(ui, |ui| {
        ui.set_width((width - 43.0).max(60.0));
        ui.set_min_height(110.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            add(ui);
        });
    });
}

/// Barra de progresso em degradê rosa → laranja.
pub(super) fn bar(ui: &mut egui::Ui, width: f32, frac: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width.max(20.0), 9.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 4.5, Color32::from_rgb(58, 38, 88));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = egui::Rect::from_min_size(r.min, vec2((r.width() * f).max(9.0), r.height()));
        let mut mesh = egui::Mesh::default();
        let right = lerp(PINK, ORANGE, f);
        mesh.colored_vertex(fill.left_top(), PINK);
        mesh.colored_vertex(fill.right_top(), right);
        mesh.colored_vertex(fill.right_bottom(), right);
        mesh.colored_vertex(fill.left_bottom(), PINK);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        p.circle_filled(pos2(fill.left() + 4.5, fill.center().y), 4.5, PINK);
        p.circle_filled(pos2(fill.right() - 4.5, fill.center().y), 4.5, right);
    }
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn pill(ui: &mut egui::Ui, text: &str, on: bool) -> bool {
    let f = font("semibold", 14.0);
    let tw = ui.fonts_mut(|x| x.layout_no_wrap(text.to_owned(), f.clone(), WHITE).size().x);
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 36.0, 36.0), egui::Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(r, 18.0, PINK);
        let right = egui::Rect::from_min_max(pos2(r.center().x, r.top()), r.max);
        p.rect_filled(right, egui::CornerRadius { nw: 0, sw: 0, ne: 18, se: 18 }, Color32::from_rgb(255, 98, 104));
        p.rect_filled(egui::Rect::from_center_size(r.center(), vec2(r.width() * 0.3, r.height())), 0.0, Color32::from_rgb(255, 72, 124));
    } else {
        p.rect_filled(r, 18.0, if resp.hovered() { Color32::from_rgb(40, 24, 62) } else { Color32::from_rgb(26, 15, 42) });
        p.rect_stroke(r, 18.0, Stroke::new(1.2, CARD_LINE), egui::StrokeKind::Inside);
    }
    p.text(r.center(), egui::Align2::CENTER_CENTER, text, f, if on { WHITE } else { SUB });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One of the game's achievements: unlocked in gold, locked dimmed with its progress bar.
/// No official name exists locally (see [`gameach`]), so the title is its number.
fn game_card(ui: &mut egui::Ui, item: &gameach::Row) {
    let done = item.unlocked();
    let accent = if done { GOLD } else { CYAN };
    egui::Frame::new()
        .fill(if done { Color32::from_rgb(38, 26, 30) } else { CARD })
        .stroke(Stroke::new(if done { 1.6 } else { 1.1 }, if done { GOLD.gamma_multiply(0.92) } else { CARD_LINE }))
        .corner_radius(16)
        .inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 2.0).max(60.0));
            ui.set_min_height(106.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    let (mr, _) = ui.allocate_exact_size(vec2(58.0, 58.0), egui::Sense::hover());
                    icons::draw_medal(ui.painter(), mr, "trophy", accent, done);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    egui::Sides::new().shrink_left().spacing(8.0).show(
                        ui,
                        |ui| {
                            // Tier by gamerscore, the only rarity signal the
                            // catalog carries: 100G+ reads legendary, 50G+
                            // epic, 25G+ rare. No invented rarity beyond it.
                            let label = if done {
                                tr!("DESBLOQUEADA", "UNLOCKED")
                            } else if item.hidden {
                                tr!("SECRETA", "SECRET")
                            } else {
                                match item.gamerscore {
                                    Some(g) if g >= 100 => tr!("LENDÁRIA · DO JOGO", "LEGENDARY · FROM THE GAME"),
                                    Some(g) if g >= 50 => tr!("ÉPICA · DO JOGO", "EPIC · FROM THE GAME"),
                                    Some(g) if g >= 25 => tr!("RARA · DO JOGO", "RARE · FROM THE GAME"),
                                    _ => tr!("DO JOGO", "FROM THE GAME"),
                                }
                            };
                            ui.label(
                                RichText::new(label)
                                    .font(font("bold", 10.0))
                                    .extra_letter_spacing(1.8)
                                    .color(if done { GOLD } else { LABEL }),
                            );
                        },
                        |ui| {
                            if let Some(g) = item.gamerscore {
                                ui.label(
                                    RichText::new(format!("{g} G"))
                                        .font(font("bold", 12.0))
                                        .color(if done { GOLD } else { Color32::from_rgb(200, 168, 105) }),
                                );
                            }
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(trf!("Conquista do jogo #{}", "Game achievement #{}", item.id))
                                .font(font("head", 16.5))
                                .color(if done { WHITE } else { SUB }),
                        )
                        .wrap(),
                    );
                    let what = match gameach::hint(item.id) {
                        Some(hint) => hint.to_owned(),
                        None if item.gamerscore.is_none() => tr!(
                            "Id fora do catálogo conhecido; progresso guardado do mesmo jeito.",
                            "Id outside the known catalog; its progress is kept all the same."
                        )
                        .to_owned(),
                        None if item.hidden && !done => {
                            tr!("Conquista secreta do jogo.", "A secret achievement of the game.").to_owned()
                        }
                        None => tr!("Progresso emitido pelo próprio jogo.", "Progress reported by the game itself.").to_owned(),
                    };
                    ui.add(egui::Label::new(RichText::new(what).font(font("", 13.0)).color(SUB)).wrap());
                    ui.add_space(3.0);
                    if done {
                        let text = if item.day.is_empty() {
                            tr!("✓ Desbloqueada · 100%", "✓ Unlocked · 100%").to_owned()
                        } else {
                            trf!("✓ Desbloqueada em {} · 100%", "✓ Unlocked on {} · 100%", full_day(&item.day))
                        };
                        ui.label(RichText::new(text).font(font("bold", 12.5)).color(GOLD));
                    } else {
                        ui.horizontal(|ui| {
                            let count = format!("{}%", item.pct);
                            let cw = ui.fonts_mut(|x| x.layout_no_wrap(count.clone(), font("", 12.5), SUB).size().x);
                            bar(ui, ui.available_width() - cw - 10.0, item.pct as f32 / 100.0);
                            ui.label(RichText::new(count).font(font("", 12.5)).color(SUB));
                        });
                    }
                });
            });
        });
}

fn achievement_card(ui: &mut egui::Ui, item: &achievements::Ach, day: Option<&str>) {
    let done = day.is_some();
    let accent = rarity_color(item.rarity);
    let fill = if done { Color32::from_rgb(33, 18, 48) } else { CARD };
    let border = if done { accent.gamma_multiply(0.92) } else { CARD_LINE };

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if done { 1.6 } else { 1.1 }, border))
        .corner_radius(16)
        .inner_margin(egui::Margin { left: 16, right: 16, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 2.0).max(60.0));
            ui.set_min_height(106.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.add_space(4.0);
                    let (mr, _) = ui.allocate_exact_size(vec2(58.0, 58.0), egui::Sense::hover());
                    icons::draw_medal(ui.painter(), mr, &item.icon_key, accent, done);
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    egui::Sides::new().shrink_left().spacing(8.0).show(
                        ui,
                        |ui| {
                            ui.label(
                                RichText::new(item.rarity.label())
                                    .font(font("bold", 10.0))
                                    .extra_letter_spacing(1.8)
                                    .color(if done { accent } else { LABEL }),
                            );
                        },
                        |ui| {
                            ui.label(
                                RichText::new(format!("+{} pts", item.points))
                                    .font(font("bold", 12.0))
                                    .color(if done { accent } else { Color32::from_rgb(200, 168, 105) }),
                            );
                        },
                    );
                    ui.add(egui::Label::new(RichText::new(&item.title).font(font("head", 16.5)).color(WHITE)).wrap());
                    ui.add(egui::Label::new(RichText::new(&item.what).font(font("", 13.0)).color(SUB)).wrap());
                    ui.add_space(3.0);
                    match day {
                        Some(d) => {
                            ui.label(
                                RichText::new(trf!("✓ Conquistada em {}", "✓ Unlocked on {}", short_day(d)))
                                    .font(font("bold", 12.5))
                                    .color(accent),
                            );
                        }
                        None => {
                            ui.horizontal(|ui| {
                                let count = format!("{} / {}", item.have, item.need);
                                let cw = ui.fonts_mut(|x| x.layout_no_wrap(count.clone(), font("", 12.5), SUB).size().x);
                                bar(ui, ui.available_width() - cw - 10.0, item.have as f32 / item.need.max(1) as f32);
                                ui.label(RichText::new(count).font(font("", 12.5)).color(SUB));
                            });
                        }
                    }
                });
            });
        });
}

fn full_day(day: &str) -> String {
    match day.splitn(3, '-').collect::<Vec<_>>().as_slice() {
        [y, m, d] if !crate::mapa::util::en() => format!("{d}/{m}/{y}"),
        [y, m, d] => format!("{m}/{d}/{y}"),
        _ => day.to_owned(),
    }
}

fn short_day(day: &str) -> String {
    match day.splitn(3, '-').collect::<Vec<_>>().as_slice() {
        [_, m, d] if !crate::mapa::util::en() => format!("{d}/{m}"),
        [_, m, d] => format!("{m}/{d}"),
        _ => day.to_owned(),
    }
}
