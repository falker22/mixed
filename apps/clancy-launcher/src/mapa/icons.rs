//! Ícones vetoriais próprios da Mixed (para o Mapa e para as Conquistas).
//! 100% desenhados com `egui::Painter`: círculo colorido + símbolo branco limpo,
//! sem emojis, sem assets externos e sem nada da Rockstar.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, pos2, vec2};

/// Paleta vibrante por categoria do mapa (fallback na cor do atlas).
pub fn kind_color(key: &str, fallback: [u8; 3]) -> Color32 {
    match key {
        "card" => Color32::from_rgb(245, 196, 62),        // Dourado
        "flamingo" => Color32::from_rgb(236, 72, 153),    // Rosa Mixed
        "scoop" => Color32::from_rgb(249, 115, 22),       // Laranja
        "waink" => Color32::from_rgb(56, 189, 248),       // Ciano
        "magazine" => Color32::from_rgb(168, 85, 247),    // Roxo
        "watch" => Color32::from_rgb(234, 179, 8),        // Ouro relógio
        "doubloon" => Color32::from_rgb(217, 119, 6),     // Âmbar
        "underwater" => Color32::from_rgb(14, 165, 233),  // Azul oceano
        "playlist" => Color32::from_rgb(34, 197, 94),     // Verde música
        "treasure" | "kenton" => Color32::from_rgb(245, 158, 11),
        "meteorite" => Color32::from_rgb(139, 92, 246),
        "vehicle" => Color32::from_rgb(239, 68, 68),
        "stunt" | "basejump" | "bridge" | "knife" => Color32::from_rgb(251, 146, 60),
        "mural" | "streetart" => Color32::from_rgb(244, 63, 94),
        "bookswap" => Color32::from_rgb(20, 184, 166),
        "package" | "bottle" => Color32::from_rgb(99, 102, 241),
        "meditation" => Color32::from_rgb(45, 212, 191),
        "clothing" | "footwear" => Color32::from_rgb(214, 62, 140),
        "bank" | "safe" | "towatm" | "payday" => Color32::from_rgb(16, 185, 129),
        "gang" | "smash" | "store" | "fence" | "kittylab" => Color32::from_rgb(239, 68, 68),
        _ => Color32::from_rgb(fallback[0], fallback[1], fallback[2]),
    }
}

/// Pino circular moderno do mapa (círculo colorido + borda branca + símbolo branco).
pub fn draw_pin(
    painter: &Painter,
    tip: Pos2,
    key: &str,
    fallback_rgb: [u8; 3],
    found: bool,
    selected: bool,
    pinned_route: bool,
    balloon: bool,
) -> Pos2 {
    let base = kind_color(key, fallback_rgb);
    let fill = if found { base.gamma_multiply(0.45) } else { base };
    let r = if selected { 13.5 } else { 11.5 };
    let center = if balloon { tip - vec2(0.0, r + 6.0) } else { tip };

    // Sombra suave
    painter.circle_filled(center + vec2(0.0, 2.0), r + 1.0, Color32::from_black_alpha(115));

    // Destaque de rota fixada ou seleção
    if pinned_route {
        painter.circle_stroke(center, r + 5.5, Stroke::new(2.5, Color32::from_rgb(56, 232, 245)));
    }
    if selected {
        painter.circle_stroke(center, r + 3.0, Stroke::new(2.5, Color32::WHITE));
    }

    // Ponta do balão (opcional)
    if balloon {
        let tri = vec![
            tip,
            center + vec2(r * 0.55, r * 0.55),
            center + vec2(-r * 0.55, r * 0.55),
        ];
        painter.add(egui::Shape::convex_polygon(tri, fill, Stroke::new(1.5, Color32::WHITE)));
    }

    // Círculo principal + borda branca limpa
    let border = if found { Color32::from_white_alpha(145) } else { Color32::WHITE };
    painter.circle(center, r, fill, Stroke::new(1.8, border));

    // Símbolo vetorial branco no centro
    let fg = if found { Color32::from_white_alpha(185) } else { Color32::WHITE };
    draw_glyph(painter, center, r * 0.58, key, fg);

    // Selo verde de "já peguei"
    if found {
        let badge = center + vec2(r * 0.72, -r * 0.72);
        painter.circle(badge, 5.5, Color32::from_rgb(34, 197, 94), Stroke::new(1.4, Color32::WHITE));
        let s = 2.6;
        painter.line_segment([badge + vec2(-s, 0.2), badge + vec2(-0.4, s * 0.8)], Stroke::new(1.6, Color32::WHITE));
        painter.line_segment([badge + vec2(-0.4, s * 0.8), badge + vec2(s, -s * 0.7)], Stroke::new(1.6, Color32::WHITE));
    }

    center
}

/// Bolha de cluster no estilo do mockup Mixed (centro escuro + anel brilhante + glow).
pub fn draw_cluster(painter: &Painter, at: Pos2, count: usize, key: &str, fallback_rgb: [u8; 3]) {
    let accent = kind_color(key, fallback_rgb);
    let r = (13.0 + (count as f32).log2() * 2.2).clamp(14.0, 22.0);
    // Glow externo em duas camadas
    painter.circle_filled(at, r + 6.5, accent.gamma_multiply(0.16));
    painter.circle_filled(at, r + 3.2, accent.gamma_multiply(0.34));
    // Núcleo escuro + anel colorido
    painter.circle(at, r, Color32::from_rgb(22, 16, 36), Stroke::new(2.6, accent));
    painter.text(
        at,
        egui::Align2::CENTER_CENTER,
        count.to_string(),
        egui::FontId::proportional(if count >= 100 { 11.5 } else { 13.0 }),
        Color32::WHITE,
    );
}

/// Mini ícone circular para a barra lateral do mapa (lista de categorias).
pub fn draw_sidebar_dot(painter: &Painter, center: Pos2, key: &str, fallback_rgb: [u8; 3], active: bool) {
    let c = kind_color(key, fallback_rgb);
    let fill = if active { c } else { c.gamma_multiply(0.24) };
    let fg = if active { Color32::WHITE } else { Color32::from_white_alpha(115) };
    painter.circle_filled(center, 9.5, fill);
    draw_glyph(painter, center, 5.2, key, fg);
}

/// Medalha vetorial para a tela de Conquistas e para o popup dentro do jogo.
pub fn draw_medal(painter: &Painter, rect: Rect, icon_key: &str, accent: Color32, unlocked: bool) {
    let c = rect.center();
    let size = rect.width().min(rect.height());
    let round = size * 0.26;
    if unlocked {
        // Glow externo suave
        painter.rect_filled(rect.expand(4.0), round + 4.0, accent.gamma_multiply(0.18));
        painter.rect_filled(rect.expand(1.5), round + 1.5, accent.gamma_multiply(0.32));
        // Fundo escuro rico + anel brilhante
        painter.rect_filled(rect, round, Color32::from_rgb(30, 18, 48));
        // Reflexo superior sutil
        let top = Rect::from_min_size(rect.min, vec2(rect.width(), rect.height() * 0.45));
        painter.rect_filled(
            top,
            egui::CornerRadius { nw: round as u8, ne: round as u8, sw: 0, se: 0 },
            accent.gamma_multiply(0.22),
        );
        painter.rect_stroke(rect, round, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
        // Círculo interno colorido + símbolo branco
        let r = size * 0.30;
        painter.circle_filled(c, r, accent);
        draw_glyph(painter, c, r * 0.62, icon_key, Color32::WHITE);
    } else {
        painter.rect_filled(rect, round, Color32::from_rgb(32, 20, 52));
        painter.rect_stroke(rect, round, Stroke::new(1.3, Color32::from_rgb(70, 46, 102)), egui::StrokeKind::Inside);
        let r = size * 0.28;
        painter.circle_filled(c, r, Color32::from_rgb(48, 32, 74));
        draw_glyph(painter, c, r * 0.60, icon_key, Color32::from_white_alpha(135));
    }
}

/// Símbolos geométricos brancos limpos por categoria / conquista.
pub fn draw_glyph(p: &Painter, c: Pos2, s: f32, key: &str, fg: Color32) {
    let st = Stroke::new((s * 0.24).clamp(1.2, 2.2), fg);
    match key {
        "card" => {
            let r = Rect::from_center_size(c, vec2(s * 1.45, s * 1.9));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.circle_filled(c, s * 0.25, fg);
        }
        "magazine" | "bookswap" => {
            p.line_segment([c + vec2(0.0, -s * 0.6), c + vec2(0.0, s * 0.7)], st);
            p.line_segment([c + vec2(-s, -s * 0.5), c + vec2(0.0, -s * 0.3)], st);
            p.line_segment([c + vec2(s, -s * 0.5), c + vec2(0.0, -s * 0.3)], st);
            p.line_segment([c + vec2(-s, s * 0.6), c + vec2(0.0, s * 0.7)], st);
            p.line_segment([c + vec2(s, s * 0.6), c + vec2(0.0, s * 0.7)], st);
            p.line_segment([c + vec2(-s, -s * 0.5), c + vec2(-s, s * 0.6)], st);
            p.line_segment([c + vec2(s, -s * 0.5), c + vec2(s, s * 0.6)], st);
        }
        "watch" => {
            p.circle_stroke(c, s * 0.72, st);
            p.line_segment([c, c + vec2(0.0, -s * 0.42)], st);
            p.line_segment([c, c + vec2(s * 0.35, 0.0)], st);
        }
        "doubloon" | "treasure" | "kenton" => {
            let pts = vec![
                c + vec2(0.0, -s),
                c + vec2(s * 0.85, 0.0),
                c + vec2(0.0, s),
                c + vec2(-s * 0.85, 0.0),
            ];
            p.add(egui::Shape::closed_line(pts, st));
        }
        "scoop" | "package" | "loot" => {
            let r = Rect::from_center_size(c, vec2(s * 1.7, s * 1.35));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.line_segment([pos2(r.min.x, c.y - s * 0.15), pos2(r.max.x, c.y - s * 0.15)], st);
        }
        "waink" => {
            let r = Rect::from_center_size(c + vec2(0.0, s * 0.1), vec2(s * 1.8, s * 1.25));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.circle_stroke(c + vec2(0.0, s * 0.1), s * 0.35, st);
        }
        "underwater" | "bottle" => {
            p.line_segment([c + vec2(-s * 0.9, s * 0.2), c + vec2(-s * 0.3, -s * 0.3)], st);
            p.line_segment([c + vec2(-s * 0.3, -s * 0.3), c + vec2(s * 0.3, s * 0.3)], st);
            p.line_segment([c + vec2(s * 0.3, s * 0.3), c + vec2(s * 0.9, -s * 0.2)], st);
        }
        "playlist" => {
            p.circle_filled(c + vec2(-s * 0.35, s * 0.45), s * 0.3, fg);
            p.line_segment([c + vec2(-s * 0.1, s * 0.4), c + vec2(-s * 0.1, -s * 0.7)], st);
            p.line_segment([c + vec2(-s * 0.1, -s * 0.7), c + vec2(s * 0.6, -s * 0.45)], st);
        }
        "stunt" | "basejump" | "race" | "bridge" | "knife" => {
            let pts = vec![
                c + vec2(0.0, -s * 0.9),
                c + vec2(s * 0.8, s * 0.7),
                c + vec2(0.0, s * 0.3),
                c + vec2(-s * 0.8, s * 0.7),
            ];
            p.add(egui::Shape::closed_line(pts, st));
        }
        "vehicle" => {
            let body = Rect::from_center_size(c + vec2(0.0, s * 0.15), vec2(s * 1.8, s * 0.75));
            p.rect_stroke(body, 1.5, st, egui::StrokeKind::Inside);
            p.circle_filled(c + vec2(-s * 0.5, s * 0.65), s * 0.22, fg);
            p.circle_filled(c + vec2(s * 0.5, s * 0.65), s * 0.22, fg);
        }
        "meteorite" | "star" | "combo" => {
            for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (0.7, 0.7), (-0.7, 0.7)] {
                p.line_segment([c - vec2(dx * s * 0.85, dy * s * 0.85), c + vec2(dx * s * 0.85, dy * s * 0.85)], st);
            }
        }
        "flamingo" => {
            p.circle_filled(c + vec2(s * 0.25, -s * 0.55), s * 0.26, fg);
            p.line_segment([c + vec2(s * 0.1, -s * 0.4), c + vec2(-s * 0.25, s * 0.15)], st);
            p.line_segment([c + vec2(-s * 0.25, s * 0.15), c + vec2(s * 0.35, s * 0.25)], st);
            p.line_segment([c + vec2(0.0, s * 0.25), c + vec2(0.0, s * 0.9)], st);
        }
        "trophy" | "milestone" => {
            // Taça simplificada
            let cup = Rect::from_center_size(c + vec2(0.0, -s * 0.2), vec2(s * 1.2, s * 0.95));
            p.rect_stroke(cup, 2.0, st, egui::StrokeKind::Inside);
            p.line_segment([c + vec2(0.0, s * 0.28), c + vec2(0.0, s * 0.78)], st);
            p.line_segment([c + vec2(-s * 0.48, s * 0.82), c + vec2(s * 0.48, s * 0.82)], st);
        }
        "crown" | "master" => {
            // Coroa
            let pts = vec![
                c + vec2(-s * 0.85, s * 0.6),
                c + vec2(-s * 0.85, -s * 0.45),
                c + vec2(-s * 0.3, s * 0.1),
                c + vec2(0.0, -s * 0.65),
                c + vec2(s * 0.3, s * 0.1),
                c + vec2(s * 0.85, -s * 0.45),
                c + vec2(s * 0.85, s * 0.6),
            ];
            p.add(egui::Shape::closed_line(pts, st));
        }
        "region" | "compass" => {
            // Bússola / pin de região
            p.circle_stroke(c, s * 0.82, st);
            let pts = vec![
                c + vec2(0.0, -s * 0.55),
                c + vec2(s * 0.28, 0.0),
                c + vec2(0.0, s * 0.55),
                c + vec2(-s * 0.28, 0.0),
            ];
            p.add(egui::Shape::convex_polygon(pts, fg, Stroke::NONE));
        }
        "streak" | "flame" => {
            // Raio de sequência rápida
            let pts = vec![
                c + vec2(s * 0.15, -s * 0.9),
                c + vec2(-s * 0.55, s * 0.05),
                c + vec2(0.0, s * 0.05),
                c + vec2(-s * 0.15, s * 0.9),
                c + vec2(s * 0.55, -s * 0.05),
                c + vec2(0.0, -s * 0.05),
            ];
            p.add(egui::Shape::closed_line(pts, st));
        }
        "level" | "sunset" => {
            // Sol nascendo / horizonte Mixed
            p.line_segment([c + vec2(-s * 0.9, s * 0.35), c + vec2(s * 0.9, s * 0.35)], st);
            p.circle_stroke(c + vec2(0.0, s * 0.15), s * 0.48, st);
            p.line_segment([c + vec2(0.0, -s * 0.65), c + vec2(0.0, -s * 0.9)], st);
            p.line_segment([c + vec2(-s * 0.55, -s * 0.4), c + vec2(-s * 0.72, -s * 0.58)], st);
            p.line_segment([c + vec2(s * 0.55, -s * 0.4), c + vec2(s * 0.72, -s * 0.58)], st);
        }
        _ => {
            p.circle_filled(c, s * 0.42, fg);
        }
    }
}
