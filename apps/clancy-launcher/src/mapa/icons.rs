//! Ícones vetoriais próprios da Mixed (para o Mapa e para as Conquistas).
//! 100% desenhados com `egui::Painter`, sem emojis e sem assets externos.
//! Padrão aprovado pelo Fernando (2026-12-18): no mapa o glifo é SOLTO, sem
//! círculo — uma cor por item numa paleta fechada sem neon, halo branco e
//! sombra para ler sobre a terra clara; cluster continua círculo com contagem.
//! Limpeza e traço consistente na grade 24; nenhum desenho copiado de fora.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, vec2};

/// Paleta fechada, uma cor por item, sem neon (mockup aprovado 2026-12-18).
/// Fallback na cor do atlas, escurecida para não gritar.
pub fn kind_color(key: &str, fallback: [u8; 3]) -> Color32 {
    match key {
        "card" => Color32::from_rgb(225, 29, 120),       // rosa
        "doubloon" => Color32::from_rgb(217, 119, 6),    // âmbar
        "flamingo" => Color32::from_rgb(219, 39, 119),   // pink
        "magazine" => Color32::from_rgb(124, 58, 237),   // roxo
        "watch" => Color32::from_rgb(180, 83, 9),        // bronze
        "package" => Color32::from_rgb(146, 64, 14),     // marrom
        "hoop" => Color32::from_rgb(8, 145, 178),        // ciano
        "stunt" => Color32::from_rgb(13, 148, 136),      // teal
        "bridge" => Color32::from_rgb(37, 99, 235),      // azul
        "store" | "shop" => Color32::from_rgb(147, 51, 234), // violeta
        "vehicle" => Color32::from_rgb(220, 38, 38),     // vermelho
        "scoop" => Color32::from_rgb(194, 65, 12),
        "waink" => Color32::from_rgb(2, 132, 199),
        "underwater" => Color32::from_rgb(3, 105, 161),
        "playlist" => Color32::from_rgb(22, 163, 74),
        "treasure" => Color32::from_rgb(202, 138, 4),
        "kenton" => Color32::from_rgb(161, 98, 7),
        "meteorite" => Color32::from_rgb(109, 40, 217),
        "basejump" => Color32::from_rgb(5, 150, 105),
        "knife" => Color32::from_rgb(71, 85, 105),
        "mural" => Color32::from_rgb(190, 24, 93),
        "streetart" => Color32::from_rgb(219, 39, 119),
        "bookswap" => Color32::from_rgb(15, 118, 110),
        "bottle" => Color32::from_rgb(21, 128, 61),
        "meditation" => Color32::from_rgb(13, 148, 136),
        "clothing" => Color32::from_rgb(190, 24, 93),
        "footwear" => Color32::from_rgb(194, 65, 12),
        "bank" => Color32::from_rgb(5, 150, 105),
        "safe" => Color32::from_rgb(71, 85, 105),
        "towatm" => Color32::from_rgb(8, 145, 178),
        "payday" => Color32::from_rgb(22, 163, 74),
        "gang" => Color32::from_rgb(153, 27, 27),
        "smash" => Color32::from_rgb(8, 145, 178),
        "fence" => Color32::from_rgb(180, 83, 9),
        "kittylab" => Color32::from_rgb(13, 148, 136),
        "loot" => Color32::from_rgb(146, 64, 14),
        "race" => Color32::from_rgb(30, 41, 59),
        "drone" => Color32::from_rgb(79, 70, 229),
        "range" | "bret" | "weapon" => Color32::from_rgb(185, 28, 28),
        "arcade" => Color32::from_rgb(124, 58, 237),
        "fishing" => Color32::from_rgb(2, 132, 199),
        "hunting" => Color32::from_rgb(21, 128, 61),
        "event" => Color32::from_rgb(217, 119, 6),
        "safehouse" => Color32::from_rgb(79, 70, 229),
        "food" => Color32::from_rgb(194, 65, 12),
        "hotel" => Color32::from_rgb(147, 51, 234),
        "transport" => Color32::from_rgb(37, 99, 235),
        "civic" => Color32::from_rgb(30, 64, 175),
        "leisure" => Color32::from_rgb(219, 39, 119),
        "nature" => Color32::from_rgb(22, 163, 74),
        "building" => Color32::from_rgb(100, 116, 139),
        "easteregg" => Color32::from_rgb(202, 138, 4),
        _ => Color32::from_rgb(fallback[0], fallback[1], fallback[2]).gamma_multiply(0.82),
    }
}

/// Glifo solto do mapa (sem círculo): sombra, halo branco e o desenho na cor
/// do item. `s` é a meia-caixa do glifo; o traço acompanha a grade 24.
fn draw_loose(painter: &Painter, center: Pos2, s: f32, key: &str, color: Color32, dim: bool) {
    let w = (s * 0.17).clamp(1.5, 2.3);
    // Halo é só contorno fino do próprio glifo (build 20: +2.6 de traço
    // preenchia os glifos em anel e virava disco/círculo). Sombra deslocada
    // fina atrás, branco levemente mais grosso, sem preencher nada.
    draw_glyph_w(painter, center + vec2(0.0, 1.4), s, key, Color32::from_black_alpha(if dim { 60 } else { 95 }), w + 1.3);
    draw_glyph_w(painter, center, s, key, Color32::from_white_alpha(if dim { 140 } else { 225 }), w + 1.3);
    draw_glyph_w(painter, center, s, key, color, w);
}

/// Cantos de mira ao redor do glifo (seleção/rota): quatro traços em L,
/// nenhum círculo — o pino é o glifo solto e mais nada.
fn draw_corners(painter: &Painter, center: Pos2, half: f32, color: Color32) {
    let arm = half * 0.45;
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let corner = center + vec2(sx * half, sy * half);
        painter.line_segment([corner, corner - vec2(sx * arm, 0.0)], Stroke::new(2.5, color));
        painter.line_segment([corner, corner - vec2(0.0, sy * arm)], Stroke::new(2.5, color));
    }
}

/// Pino do mapa: UM caminho só — glifo solto colorido com halo fino, sem
/// disco, sem borda circular, sem modo atlas/balão (removidos 2026-12-18:
/// o estado salvo deles fazia o mapa desenhar disco colorido cheio).
/// Pego recua apagado com ✔ verde solto; seleção/rota ganham cantos de mira.
pub fn draw_pin(
    painter: &Painter,
    tip: Pos2,
    key: &str,
    fallback_rgb: [u8; 3],
    found: bool,
    selected: bool,
    pinned_route: bool,
    scale: f32,
) -> Pos2 {
    let base = kind_color(key, fallback_rgb);
    // Meia-caixa ~15 px no zoom de rua (glifo de ~30), menor longe, sem
    // explodir no zoom máximo. Pego recua.
    let s = (if scale >= 14.0 { 15.0 } else if scale >= 5.0 { 13.0 } else { 11.0 })
        * if found { 0.78 } else { 1.0 }
        + if selected { 2.0 } else { 0.0 };
    let center = tip;

    if pinned_route {
        draw_corners(painter, center, s + 7.0, Color32::from_rgb(8, 145, 178));
    }
    if selected {
        draw_corners(painter, center, s + 4.5, Color32::WHITE);
    }

    let color = if found { base.gamma_multiply(0.42) } else { base };
    draw_loose(painter, center, s, key, color, found);

    if found {
        // ✔ verde solto com halo branco, sem disco de selo.
        let badge = center + vec2(s * 0.85, -s * 0.85);
        let t = 4.2;
        for (w, c) in [(3.6, Color32::from_white_alpha(225)), (2.2, Color32::from_rgb(22, 163, 74))] {
            painter.line_segment([badge + vec2(-t, 0.2), badge + vec2(-0.6, t * 0.8)], Stroke::new(w, c));
            painter.line_segment([badge + vec2(-0.6, t * 0.8), badge + vec2(t, -t * 0.7)], Stroke::new(w, c));
        }
    }

    center
}

/// Bolha de cluster: círculo escuro com anel na cor do item, glifo branco
/// sobre a contagem — nunca pinos sobrepostos.
pub fn draw_cluster(painter: &Painter, at: Pos2, count: usize, key: &str, fallback_rgb: [u8; 3], all_taken: bool) {
    let accent = kind_color(key, fallback_rgb);
    let r = (14.0 + (count as f32).log2() * 2.0).clamp(16.0, 23.0) * if all_taken { 0.8 } else { 1.0 };
    painter.circle_filled(at + vec2(0.0, 3.0), r + 0.5, Color32::from_black_alpha(90));
    let ring = if all_taken { accent.gamma_multiply(0.45) } else { accent };
    painter.circle(at, r, Color32::from_rgba_unmultiplied(16, 24, 40, if all_taken { 190 } else { 235 }), Stroke::new(2.6, ring));
    let fg = if all_taken { Color32::from_white_alpha(170) } else { Color32::WHITE };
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
        painter.circle(badge, 6.5, Color32::from_rgb(22, 163, 74), Stroke::new(1.6, Color32::WHITE));
        painter.text(badge, egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(9.0), Color32::WHITE);
    }
}

/// Mini glifo solto para a barra lateral do mapa (lista de categorias).
pub fn draw_sidebar_dot(painter: &Painter, center: Pos2, key: &str, fallback_rgb: [u8; 3], active: bool) {
    let c = kind_color(key, fallback_rgb);
    let color = if active { c } else { c.gamma_multiply(0.35) };
    draw_loose(painter, center, 8.5, key, color, !active);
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
    draw_glyph_w(p, c, s, key, fg, (s * 0.24).clamp(1.2, 2.2));
}

/// Mesmo glifo com peso de traço explícito (halo/sombra desenham mais grosso).
fn draw_glyph_w(p: &Painter, c: Pos2, s: f32, key: &str, fg: Color32, weight: f32) {
    let st = Stroke::new(weight, fg);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([c + vec2(a.0 * s, a.1 * s), c + vec2(b.0 * s, b.1 * s)], st);
    let rect = |w: f32, h: f32, dy: f32| p.rect_stroke(Rect::from_center_size(c + vec2(0.0, dy * s), vec2(w * s, h * s)), 1.5, st, egui::StrokeKind::Inside);
    let circ = |dx: f32, dy: f32, r: f32| p.circle_stroke(c + vec2(dx * s, dy * s), r * s, st);
    let dot = |dx: f32, dy: f32, r: f32| p.circle_filled(c + vec2(dx * s, dy * s), r * s, fg);
    let poly = |pts: &[(f32, f32)]| p.add(egui::Shape::closed_line(pts.iter().map(|q| c + vec2(q.0 * s, q.1 * s)).collect(), st));
    match key {
        "card" => {
            // Carta com estrela, como no mockup
            rect(1.35, 1.85, 0.0);
            poly(&[(0.0, -0.55), (0.16, -0.18), (0.55, -0.15), (0.26, 0.12), (0.36, 0.5), (0.0, 0.28), (-0.36, 0.5), (-0.26, 0.12), (-0.55, -0.15), (-0.16, -0.18)]);
        }
        "magazine" => {
            // Revista: lombada e linhas de texto
            rect(1.45, 1.85, 0.0);
            line((-0.42, -0.92), (-0.42, 0.92));
            line((-0.12, -0.45), (0.45, -0.45));
            line((-0.12, 0.0), (0.45, 0.0));
            line((-0.12, 0.45), (0.3, 0.45));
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
            // Moeda: dois anéis
            circ(0.0, 0.0, 0.85);
            circ(0.0, 0.0, 0.42);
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
            // Caixa em cubo com fita
            poly(&[(-0.85, -0.35), (0.0, -0.85), (0.85, -0.35), (0.85, 0.5), (0.0, 0.95), (-0.85, 0.5)]);
            line((-0.85, -0.35), (0.0, 0.12));
            line((0.85, -0.35), (0.0, 0.12));
            line((0.0, 0.12), (0.0, 0.95));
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
            // Carro de frente
            line((-0.85, 0.35), (-0.62, -0.45));
            line((-0.62, -0.45), (0.62, -0.45));
            line((0.62, -0.45), (0.85, 0.35));
            line((-0.95, 0.35), (0.95, 0.35));
            line((-0.95, 0.35), (-0.95, 0.75));
            line((0.95, 0.35), (0.95, 0.75));
            circ(-0.58, 0.72, 0.2);
            circ(0.58, 0.72, 0.2);
        }
        "meteorite" => {
            // Rocha irregular + rastro
            poly(&[(-0.15, -0.55), (0.55, -0.75), (0.9, -0.1), (0.55, 0.55), (-0.25, 0.45), (-0.5, -0.1)]);
            line((-0.55, -0.75), (-0.9, -0.95));
            line((-0.7, -0.35), (-1.0, -0.45));
        }
        "flamingo" => {
            // Pescoço em S, bico e perna
            line((-0.45, 0.95), (-0.45, 0.1));
            line((-0.45, 0.1), (0.05, -0.25));
            line((0.05, -0.25), (0.55, -0.8));
            line((0.55, -0.8), (0.95, -0.62));
            line((0.95, -0.62), (0.62, -0.42));
            line((-0.45, 0.95), (0.35, 0.95));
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
            // Aro: dois anéis
            circ(0.0, 0.0, 0.85);
            circ(0.0, 0.0, 0.34);
        }
        "stunt" => {
            // Rampa
            poly(&[(-0.95, 0.85), (0.9, -0.35), (0.9, 0.85)]);
            line((-0.35, 0.85), (0.55, 0.12));
        }
        "bridge" => {
            // Arco com pilares
            line((-0.95, 0.45), (-0.55, -0.35));
            line((-0.55, -0.35), (0.55, -0.35));
            line((0.55, -0.35), (0.95, 0.45));
            line((-0.95, 0.85), (0.95, 0.85));
            line((-0.55, -0.2), (-0.55, 0.85));
            line((0.0, -0.35), (0.0, 0.85));
            line((0.55, -0.2), (0.55, 0.85));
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
