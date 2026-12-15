use eframe::egui::{self, Color32, RichText, Stroke, vec2};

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
        let pink = Color32::from_rgb(255, 42, 145);
        let gold = Color32::from_rgb(255, 205, 76);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 32.0) / 3.0;
            for (label, value) in [
                (tr!("NÍVEL", "LEVEL"), trf!("Explorador de Leonida · {}", "Leonida explorer · {}", points / 100 + 1)),
                (tr!("DESBLOQUEADAS", "UNLOCKED"), format!("{count} / {}", list.len())),
                (tr!("PONTOS", "POINTS"), format!("{points} / {total}")),
            ] {
                egui::Frame::new().fill(Color32::from_rgb(31, 17, 50)).stroke(Stroke::new(1.0, Color32::from_rgb(63, 35, 88)))
                    .corner_radius(16).inner_margin(20).show(ui, |ui| {
                        ui.set_width((width - 40.0).max(80.0));
                        ui.label(RichText::new(label).size(13.0).color(Color32::from_rgb(172, 148, 197)));
                        ui.add_space(10.0);
                        ui.label(RichText::new(value).size(24.0).strong());
                        ui.add_space(12.0);
                    });
            }
        });
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            for (index, text) in [tr!("Todas", "All"), tr!("Desbloqueadas", "Unlocked"), tr!("Faltando", "Locked"), tr!("Quase lá", "Almost there")].iter().enumerate() {
                ui.selectable_value(&mut self.achievement_filter, index, *text);
            }
        });
        ui.add_space(18.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let columns = ((ui.available_width() / 340.0) as usize).clamp(1, 3);
            let visible: Vec<_> = list.iter().filter(|a| {
                let done = self.unlocked.contains_key(&a.id);
                match self.achievement_filter {
                    1 => done,
                    2 => !done,
                    3 => !done && a.have > 0 && a.have * 2 >= a.need,
                    _ => true,
                }
            }).collect();
            for row in visible.chunks(columns) {
                ui.columns(columns, |uis| {
                    for (ui, item) in uis.iter_mut().zip(row) {
                        let done = self.unlocked.contains_key(&item.id);
                        egui::Frame::new().fill(Color32::from_rgb(28, 16, 46))
                            .stroke(Stroke::new(1.0, if done { gold.gamma_multiply(0.6) } else { Color32::from_rgb(57, 32, 80) }))
                            .corner_radius(16).inner_margin(18).show(ui, |ui| {
                                ui.set_min_size(vec2((ui.available_width()).max(1.0), 125.0));
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&item.icon).size(30.0));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&item.title).size(19.0).strong());
                                        ui.label(RichText::new(format!("{} pts", item.points)).color(gold));
                                    });
                                });
                                ui.label(&item.what);
                                ui.add_space(10.0);
                                if let Some(day) = self.unlocked.get(&item.id) {
                                    ui.label(RichText::new(trf!("Conquistada em {}", "Unlocked on {}", achievements::show_day(day))).color(gold));
                                } else {
                                    ui.add(egui::ProgressBar::new(item.have as f32 / item.need.max(1) as f32)
                                        .fill(pink).text(format!("{} / {}", item.have, item.need)));
                                }
                            });
                    }
                });
                ui.add_space(14.0);
            }
        });
    }
}
