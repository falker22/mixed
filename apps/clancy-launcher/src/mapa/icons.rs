//! Ícones vetoriais próprios da Mixed (para o Mapa e para as Conquistas).
//! 100% desenhados com `egui::Painter`: círculo colorido + símbolo branco limpo,
//! sem emojis, sem assets externos e sem nada da Rockstar.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, vec2};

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
    scale: f32,
) -> Pos2 {
    let base = kind_color(key, fallback_rgb);
    let fill = if found { base.gamma_multiply(0.45) } else { base };
    // Mixed phase 3: ~30 px across at street zoom, smaller far out so the whole
    // island stays readable, never ballooning at the closest zoom. Taken recedes.
    let r = (if scale >= 14.0 { 15.0 } else if scale >= 5.0 { 13.0 } else { 11.0 })
        * if found { 0.74 } else { 1.0 }
        + if selected { 2.0 } else { 0.0 };
    let center = if balloon { tip - vec2(0.0, r + 6.0) } else { tip };

    // Sombra suave, deslocada como no mockup
    painter.circle_filled(center + vec2(0.0, 3.0), r + 0.5, Color32::from_black_alpha(90));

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
    painter.circle(center, r, fill, Stroke::new(2.6, border));

    // Símbolo vetorial branco no centro
    let fg = if found { Color32::from_white_alpha(185) } else { Color32::WHITE };
    draw_glyph(painter, center, r * 0.60, key, fg);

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

/// Bolha de cluster (Mixed fase 3): um círculo só, cheio na cor da categoria,
/// borda branca grossa e sombra, glifo sobre a contagem — nunca pinos sobrepostos.
pub fn draw_cluster(painter: &Painter, at: Pos2, count: usize, key: &str, fallback_rgb: [u8; 3], all_taken: bool) {
    let accent = kind_color(key, fallback_rgb);
    let fill = if all_taken { accent.gamma_multiply(0.4) } else { accent };
    let r = (17.0 + (count as f32).log2() * 2.4).clamp(19.0, 27.0) * if all_taken { 0.8 } else { 1.0 };
    painter.circle_filled(at + vec2(0.0, 3.0), r + 0.5, Color32::from_black_alpha(90));
    let border = if all_taken { Color32::from_white_alpha(150) } else { Color32::WHITE };
    painter.circle(at, r, fill, Stroke::new(2.8, border));
    let fg = if all_taken { Color32::from_white_alpha(190) } else { Color32::WHITE };
    draw_glyph(painter, at - vec2(0.0, r * 0.34), r * 0.34, key, fg);
    painter.text(
        at + vec2(0.0, r * 0.42),
        egui::Align2::CENTER_CENTER,
        count.to_string(),
        egui::FontId::proportional(if count >= 100 { 12.0 } else { 13.5 }),
        fg,
    );
    if all_taken {
        let badge = at + vec2(r * 0.74, -r * 0.74);
        painter.circle(badge, 6.5, Color32::from_rgb(34, 197, 94), Stroke::new(1.6, Color32::WHITE));
        painter.text(badge, egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(9.0), Color32::WHITE);
    }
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
/// Mixed (2026-12-18): um glifo distinto por categoria de colecionável e de atividade,
/// desenhado na mesma grade (caixa ~2s, traço único), legível a 18–24 px. Categorias de
/// crime/lugares ganham formas simples próprias; o restante cai no ponto.
pub fn draw_glyph(p: &Painter, c: Pos2, s: f32, key: &str, fg: Color32) {
    let st = Stroke::new((s * 0.24).clamp(1.2, 2.2), fg);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([c + vec2(a.0 * s, a.1 * s), c + vec2(b.0 * s, b.1 * s)], st);
    let rect = |w: f32, h: f32, dy: f32| p.rect_stroke(Rect::from_center_size(c + vec2(0.0, dy * s), vec2(w * s, h * s)), 1.5, st, egui::StrokeKind::Inside);
    let circ = |dx: f32, dy: f32, r: f32| p.circle_stroke(c + vec2(dx * s, dy * s), r * s, st);
    let dot = |dx: f32, dy: f32, r: f32| p.circle_filled(c + vec2(dx * s, dy * s), r * s, fg);
    let poly = |pts: &[(f32, f32)]| p.add(egui::Shape::closed_line(pts.iter().map(|q| c + vec2(q.0 * s, q.1 * s)).collect(), st));
    match key {
        "card" => {
            rect(1.45, 1.9, 0.0);
            dot(0.0, 0.0, 0.25);
        }
        "magazine" => {
            line((0.0, -0.6), (0.0, 0.7));
            line((-1.0, -0.5), (0.0, -0.3));
            line((1.0, -0.5), (0.0, -0.3));
            line((-1.0, 0.6), (0.0, 0.7));
            line((1.0, 0.6), (0.0, 0.7));
            line((-1.0, -0.5), (-1.0, 0.6));
            line((1.0, -0.5), (1.0, 0.6));
        }
        "bookswap" => {
            // Dois livros / setas de troca
            rect(0.8, 1.5, 0.0);
            line((0.55, -0.55), (0.95, -0.55));
            line((0.8, -0.75), (0.95, -0.55));
            line((0.8, -0.35), (0.95, -0.55));
            line((-0.95, 0.55), (-0.55, 0.55));
            line((-0.8, 0.35), (-0.95, 0.55));
            line((-0.8, 0.75), (-0.95, 0.55));
        }
        "watch" => {
            circ(0.0, 0.0, 0.72);
            line((0.0, 0.0), (0.0, -0.42));
            line((0.0, 0.0), (0.35, 0.0));
        }
        "doubloon" => {
            // Moeda com estrela
            circ(0.0, 0.0, 0.85);
            dot(0.0, 0.0, 0.22);
            line((0.0, -0.55), (0.0, -0.3));
            line((0.0, 0.3), (0.0, 0.55));
            line((-0.55, 0.0), (-0.3, 0.0));
            line((0.3, 0.0), (0.55, 0.0));
        }
        "kenton" => {
            // Alvo concêntrico
            circ(0.0, 0.0, 0.85);
            circ(0.0, 0.0, 0.5);
            dot(0.0, 0.0, 0.18);
        }
        "treasure" => {
            // Baú: tampa curva + fecho
            line((-0.9, 0.1), (-0.9, -0.35));
            line((-0.9, -0.35), (0.0, -0.75));
            line((0.0, -0.75), (0.9, -0.35));
            line((0.9, -0.35), (0.9, 0.1));
            rect(1.8, 0.8, 0.5);
            dot(0.0, 0.35, 0.16);
        }
        "scoop" => {
            rect(1.7, 1.35, 0.0);
            line((-0.85, -0.15), (0.85, -0.15));
            dot(0.0, 0.35, 0.15);
        }
        "package" => {
            // Pacote com fita cruzada
            rect(1.6, 1.6, 0.0);
            line((0.0, -0.8), (0.0, 0.8));
            line((-0.8, 0.0), (0.8, 0.0));
        }
        "loot" => {
            // Caixa com faixa vertical e fecho
            rect(1.7, 1.3, 0.1);
            line((-0.25, -0.55), (-0.25, 0.75));
            line((0.25, -0.55), (0.25, 0.75));
            dot(0.0, 0.1, 0.14);
        }
        "waink" => {
            rect(1.8, 1.25, 0.1);
            circ(0.0, 0.1, 0.35);
            dot(0.62, -0.28, 0.1);
        }
        "underwater" => {
            // Concha em leque
            for a in [-0.8f32, -0.4, 0.0, 0.4, 0.8] {
                line((0.0, 0.75), (a, -0.55));
            }
            line((-0.85, -0.5), (0.85, -0.5));
        }
        "bottle" => {
            // Garrafa com rolha
            line((-0.18, -0.95), (0.18, -0.95));
            line((-0.18, -0.95), (-0.18, -0.45));
            line((0.18, -0.95), (0.18, -0.45));
            line((-0.18, -0.45), (-0.5, 0.0));
            line((0.18, -0.45), (0.5, 0.0));
            line((-0.5, 0.0), (-0.5, 0.85));
            line((0.5, 0.0), (0.5, 0.85));
            line((-0.5, 0.85), (0.5, 0.85));
        }
        "playlist" => {
            dot(-0.35, 0.45, 0.3);
            line((-0.1, 0.4), (-0.1, -0.7));
            line((-0.1, -0.7), (0.6, -0.45));
        }
        "clothing" | "footwear" => {
            // Camiseta
            poly(&[(-0.35, -0.7), (0.35, -0.7), (0.95, -0.25), (0.6, 0.15), (0.6, 0.85), (-0.6, 0.85), (-0.6, 0.15), (-0.95, -0.25)]);
        }
        "mural" => {
            // Quadro com montanha e sol
            rect(1.8, 1.4, 0.0);
            dot(0.5, -0.35, 0.16);
            line((-0.8, 0.6), (-0.25, -0.05));
            line((-0.25, -0.05), (0.15, 0.3));
            line((0.15, 0.3), (0.45, 0.0));
            line((0.45, 0.0), (0.8, 0.6));
        }
        "streetart" => {
            // Lata de spray + nuvem
            rect(0.75, 1.3, 0.25);
            line((-0.2, -0.65), (0.2, -0.65));
            dot(0.62, -0.62, 0.11);
            dot(0.85, -0.4, 0.09);
            dot(0.55, -0.35, 0.08);
        }
        "vehicle" => {
            rect(1.8, 0.75, 0.15);
            line((-0.55, -0.22), (-0.3, -0.65));
            line((-0.3, -0.65), (0.45, -0.65));
            line((0.45, -0.65), (0.7, -0.22));
            dot(-0.5, 0.65, 0.22);
            dot(0.5, 0.65, 0.22);
        }
        "meteorite" => {
            // Rocha irregular + rastro
            poly(&[(-0.15, -0.55), (0.55, -0.75), (0.9, -0.1), (0.55, 0.55), (-0.25, 0.45), (-0.5, -0.1)]);
            line((-0.55, -0.75), (-0.9, -0.95));
            line((-0.7, -0.35), (-1.0, -0.45));
        }
        "flamingo" => {
            dot(0.25, -0.55, 0.26);
            line((0.1, -0.4), (-0.25, 0.15));
            line((-0.25, 0.15), (0.35, 0.25));
            line((0.0, 0.25), (0.0, 0.9));
        }
        "meditation" => {
            // Figura sentada
            dot(0.0, -0.62, 0.24);
            line((0.0, -0.35), (0.0, 0.3));
            line((-0.75, 0.75), (0.0, 0.3));
            line((0.75, 0.75), (0.0, 0.3));
            line((-0.75, 0.75), (0.75, 0.75));
        }
        "hoop" => {
            // Aro + tabela
            line((-0.7, -0.85), (0.7, -0.85));
            line((-0.7, -0.85), (-0.7, -0.35));
            line((0.7, -0.85), (0.7, -0.35));
            circ(0.0, 0.05, 0.42);
            line((-0.3, 0.4), (-0.18, 0.85));
            line((0.3, 0.4), (0.18, 0.85));
        }
        "stunt" => {
            // Rampa + seta
            line((-0.95, 0.8), (0.45, 0.8));
            line((0.45, 0.8), (0.45, -0.1));
            line((-0.95, 0.8), (0.45, -0.1));
            line((0.45, -0.55), (0.9, -0.85));
            line((0.55, -0.85), (0.9, -0.85));
            line((0.9, -0.5), (0.9, -0.85));
        }
        "bridge" => {
            // Arco de ponte
            line((-0.95, 0.35), (0.95, 0.35));
            line((-0.95, 0.35), (-0.5, -0.45));
            line((-0.5, -0.45), (0.5, -0.45));
            line((0.5, -0.45), (0.95, 0.35));
            line((-0.5, -0.45), (-0.5, 0.35));
            line((0.5, -0.45), (0.5, 0.35));
            line((0.0, -0.45), (0.0, 0.35));
        }
        "knife" => {
            // Faca diagonal
            poly(&[(0.85, -0.85), (0.1, -0.1), (-0.25, 0.25), (-0.05, 0.45), (0.3, 0.1)]);
            line((-0.25, 0.25), (-0.8, 0.8));
        }
        "basejump" => {
            // Paraquedas
            line((-0.9, -0.1), (-0.45, -0.75));
            line((-0.45, -0.75), (0.45, -0.75));
            line((0.45, -0.75), (0.9, -0.1));
            line((-0.9, -0.1), (0.0, 0.55));
            line((0.9, -0.1), (0.0, 0.55));
            dot(0.0, 0.72, 0.16);
        }
        "race" => {
            // Bandeira quadriculada (mastro + grade)
            line((-0.7, -0.9), (-0.7, 0.9));
            rect(1.35, 0.95, -0.42);
            line((-0.7, -0.42), (0.65, -0.42));
            line((-0.25, -0.9), (-0.25, 0.05));
            line((0.2, -0.9), (0.2, 0.05));
        }
        "drone" => {
            circ(0.0, 0.0, 0.32);
            for (dx, dy) in [(-0.75, -0.75), (0.75, -0.75), (-0.75, 0.75), (0.75, 0.75)] {
                line((0.0, 0.0), (dx * 0.8, dy * 0.8));
                circ(dx, dy, 0.2);
            }
        }
        "range" | "bret" => {
            // Mira
            circ(0.0, 0.0, 0.8);
            line((0.0, -1.0), (0.0, -0.45));
            line((0.0, 0.45), (0.0, 1.0));
            line((-1.0, 0.0), (-0.45, 0.0));
            line((0.45, 0.0), (1.0, 0.0));
            dot(0.0, 0.0, 0.14);
        }
        "arcade" => {
            // Joystick
            dot(0.0, -0.62, 0.26);
            line((0.0, -0.4), (0.0, 0.35));
            rect(1.5, 0.55, 0.62);
        }
        "fishing" => {
            // Peixe
            poly(&[(-0.95, 0.0), (-0.2, -0.5), (0.55, -0.35), (0.95, -0.7), (0.95, 0.7), (0.55, 0.35), (-0.2, 0.5)]);
            dot(-0.55, -0.08, 0.11);
        }
        "hunting" => {
            // Arco e flecha
            line((-0.35, -0.9), (0.35, 0.0));
            line((0.35, 0.0), (-0.35, 0.9));
            line((-0.35, -0.9), (-0.35, 0.9));
            line((-0.8, 0.0), (0.9, 0.0));
            line((0.6, -0.22), (0.9, 0.0));
            line((0.6, 0.22), (0.9, 0.0));
        }
        "event" => {
            poly(&[(0.0, -0.95), (0.8, 0.0), (0.0, 0.95), (-0.8, 0.0)]);
            line((0.0, -0.45), (0.0, 0.25));
            dot(0.0, 0.55, 0.12);
        }
        "gang" => {
            // Caveira simplificada
            circ(0.0, -0.15, 0.68);
            dot(-0.28, -0.2, 0.14);
            dot(0.28, -0.2, 0.14);
            line((-0.3, 0.75), (0.3, 0.75));
            line((-0.15, 0.45), (-0.15, 0.75));
            line((0.15, 0.45), (0.15, 0.75));
        }
        "bank" => {
            // Frontão com colunas
            line((-0.95, -0.35), (0.0, -0.85));
            line((0.0, -0.85), (0.95, -0.35));
            line((-0.95, -0.35), (0.95, -0.35));
            for x in [-0.65, -0.22, 0.22, 0.65] {
                line((x, -0.15), (x, 0.6));
            }
            line((-0.95, 0.8), (0.95, 0.8));
        }
        "smash" => {
            // Diamante
            poly(&[(-0.55, -0.7), (0.55, -0.7), (0.95, -0.15), (0.0, 0.9), (-0.95, -0.15)]);
            line((-0.95, -0.15), (0.95, -0.15));
        }
        "store" | "shop" => {
            // Toldo de loja / sacola
            line((-0.8, -0.25), (-0.6, -0.8));
            line((-0.6, -0.8), (0.6, -0.8));
            line((0.6, -0.8), (0.8, -0.25));
            line((-0.8, -0.25), (0.8, -0.25));
            rect(1.4, 1.0, 0.4);
        }
        "fence" => {
            // Chave inglesa
            circ(-0.45, -0.45, 0.42);
            line((-0.2, -0.2), (0.75, 0.75));
            line((0.5, 0.5), (0.85, 0.85));
        }
        "kittylab" => {
            // Frasco de laboratório
            line((-0.25, -0.9), (0.25, -0.9));
            line((-0.25, -0.9), (-0.25, -0.3));
            line((0.25, -0.9), (0.25, -0.3));
            line((-0.25, -0.3), (-0.75, 0.8));
            line((0.25, -0.3), (0.75, 0.8));
            line((-0.75, 0.8), (0.75, 0.8));
            line((-0.45, 0.35), (0.45, 0.35));
        }
        "safe" => {
            rect(1.6, 1.6, 0.0);
            circ(0.0, 0.0, 0.42);
            dot(0.0, 0.0, 0.13);
        }
        "towatm" => {
            rect(1.5, 1.8, 0.0);
            rect(1.0, 0.55, -0.45);
            line((-0.4, 0.45), (0.4, 0.45));
        }
        "payday" => {
            // Cédula
            rect(1.9, 1.1, 0.0);
            circ(0.0, 0.0, 0.32);
        }
        "weapon" => {
            // Alvo de tiro (decisão neutra, sem desenhar arma)
            circ(0.0, 0.0, 0.85);
            circ(0.0, 0.0, 0.45);
            dot(0.0, 0.0, 0.15);
        }
        "safehouse" => {
            // Casa
            line((-0.9, -0.05), (0.0, -0.85));
            line((0.0, -0.85), (0.9, -0.05));
            rect(1.3, 1.05, 0.42);
            dot(0.0, 0.45, 0.13);
        }
        "food" => {
            // Garfo e faca
            line((-0.55, -0.85), (-0.55, -0.25));
            line((-0.3, -0.85), (-0.3, -0.25));
            line((-0.55, -0.25), (-0.3, -0.25));
            line((-0.42, -0.25), (-0.42, 0.9));
            line((0.45, -0.85), (0.45, 0.9));
            line((0.45, -0.85), (0.75, -0.4));
            line((0.75, -0.4), (0.45, 0.05));
        }
        "hotel" => {
            // Cama
            line((-0.95, 0.55), (0.95, 0.55));
            line((-0.95, 0.55), (-0.95, -0.35));
            line((0.95, 0.55), (0.95, 0.1));
            dot(-0.6, 0.1, 0.2);
            line((-0.95, 0.85), (-0.95, 0.55));
            line((0.95, 0.85), (0.95, 0.55));
        }
        "transport" => {
            // Ônibus/trem
            rect(1.7, 1.35, -0.1);
            line((-0.85, -0.1), (0.85, -0.1));
            dot(-0.45, 0.72, 0.17);
            dot(0.45, 0.72, 0.17);
        }
        "civic" => {
            // Escudo
            poly(&[(0.0, -0.9), (0.75, -0.6), (0.75, 0.15), (0.0, 0.9), (-0.75, 0.15), (-0.75, -0.6)]);
            dot(0.0, -0.1, 0.16);
        }
        "leisure" => {
            // Roda-gigante
            circ(0.0, -0.15, 0.7);
            dot(0.0, -0.15, 0.12);
            line((0.0, -0.15), (-0.55, 0.9));
            line((0.0, -0.15), (0.55, 0.9));
        }
        "nature" => {
            // Palmeira
            line((0.0, 0.9), (0.15, -0.25));
            line((0.15, -0.25), (-0.75, -0.7));
            line((0.15, -0.25), (-0.3, -0.9));
            line((0.15, -0.25), (0.55, -0.9));
            line((0.15, -0.25), (0.9, -0.55));
        }
        "building" => {
            rect(1.15, 1.85, 0.0);
            for (x, y) in [(-0.28, -0.55), (0.28, -0.55), (-0.28, 0.0), (0.28, 0.0), (-0.28, 0.55), (0.28, 0.55)] {
                dot(x, y, 0.1);
            }
        }
        "easteregg" => {
            // Ovo
            circ(0.0, 0.08, 0.62);
            line((-0.45, -0.05), (-0.15, 0.2));
            line((-0.15, 0.2), (0.15, -0.05));
            line((0.15, -0.05), (0.45, 0.2));
        }
        "star" | "combo" => {
            for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (0.7, 0.7), (-0.7, 0.7)] {
                line((-dx * 0.85, -dy * 0.85), (dx * 0.85, dy * 0.85));
            }
        }
        "trophy" | "milestone" => {
            rect(1.2, 0.95, -0.2);
            line((0.0, 0.28), (0.0, 0.78));
            line((-0.48, 0.82), (0.48, 0.82));
        }
        "crown" | "master" => {
            poly(&[(-0.85, 0.6), (-0.85, -0.45), (-0.3, 0.1), (0.0, -0.65), (0.3, 0.1), (0.85, -0.45), (0.85, 0.6)]);
        }
        "region" | "compass" => {
            circ(0.0, 0.0, 0.82);
            p.add(egui::Shape::convex_polygon(
                vec![c + vec2(0.0, -s * 0.55), c + vec2(s * 0.28, 0.0), c + vec2(0.0, s * 0.55), c + vec2(-s * 0.28, 0.0)],
                fg,
                Stroke::NONE,
            ));
        }
        "streak" | "flame" => {
            poly(&[(0.15, -0.9), (-0.55, 0.05), (0.0, 0.05), (-0.15, 0.9), (0.55, -0.05), (0.0, -0.05)]);
        }
        "level" | "sunset" => {
            line((-0.9, 0.35), (0.9, 0.35));
            circ(0.0, 0.15, 0.48);
            line((0.0, -0.65), (0.0, -0.9));
            line((-0.55, -0.4), (-0.72, -0.58));
            line((0.55, -0.4), (0.72, -0.58));
        }
        _ => {
            dot(0.0, 0.0, 0.42);
        }
    }
}
