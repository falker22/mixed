//! Ícones vetoriais próprios da Mixed (para o Mapa e para as Conquistas).
//! 100% desenhados com `egui::Painter`, sem emojis e sem assets externos.
//! Padrão aprovado pelo Fernando (mockup do mapa limpo, 2026-12-19): no mapa
//! o glifo é SOLTO e PREENCHIDO/sólido, sem bolha nem disco atrás — uma cor
//! por item numa paleta fechada sem neon, halo branco fino e sombra leve para
//! ler sobre a terra clara. Cluster é a única forma redonda, pequena e
//! discreta, só com a contagem. Nenhum desenho copiado de fora.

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

/// Uma peça do glifo sólido, na caixa unitária (-1..1, multiplicada por `s`).
/// O egui só preenche polígono convexo, então cada silhueta é decomposta em
/// peças convexas (retângulos, discos, polígonos) que se sobrepõem na mesma
/// cor; os detalhes são recortes claros por cima (`Cut*`) e os traços soltos
/// na cor do item são `Ink*` (pernas, raios, respingos).
enum Prim {
    Poly(&'static [(f32, f32)]),
    /// centro x, centro y, largura, altura
    Rect(f32, f32, f32, f32),
    Circle(f32, f32, f32),
    CutPoly(&'static [(f32, f32)]),
    CutRect(f32, f32, f32, f32),
    CutCircle(f32, f32, f32),
    /// de, até, espessura (em unidades da caixa)
    CutLine((f32, f32), (f32, f32), f32),
    InkPoly(&'static [(f32, f32)]),
    InkCircle(f32, f32, f32),
    InkLine((f32, f32), (f32, f32), f32),
}

use Prim::{Circle as C, CutCircle as CC, CutLine as CL, CutPoly as CP, CutRect as CR, InkCircle as IC, InkLine as IL, InkPoly as IP, Poly as P, Rect as R};

/// A silhueta sólida de cada categoria, desenhada por nós na grade do mockup
/// aprovado (2026-12-19): forma preenchida na cor do item, detalhe recortado
/// em branco. Nenhum asset de fora; nenhum disco atrás do item.
fn prims(key: &str) -> Vec<Prim> {
    match key {
        // Carta colecionável = carta TCG em pé (correção do Fernando,
        // 2026-12-19: no jogo são cartas estilo TCG, não envelope): moldura
        // recortada, janela de arte com estrela, faixa de nome e linhas de
        // texto — lê "carta de jogo" de longe, sem círculo atrás.
        "card" => vec![
            R(0.0, 0.0, 1.36, 1.92),
            CR(0.0, 0.0, 1.08, 1.64),
            // Janela de arte preenchida de novo na cor do item (Ink: os
            // recortes são pintados depois dos sólidos).
            IP(&[(-0.46, -0.73), (0.46, -0.73), (0.46, 0.05), (-0.46, 0.05)]),
            // Estrela recortada na arte.
            CP(&[(0.0, -0.62), (0.1, -0.42), (0.3, -0.42), (0.15, -0.3), (0.2, -0.1), (0.0, -0.2), (-0.2, -0.1), (-0.15, -0.3), (-0.3, -0.42), (-0.1, -0.42)]),
            // Faixa do nome e linhas de texto da carta.
            IP(&[(-0.46, 0.14), (0.46, 0.14), (0.46, 0.3), (-0.46, 0.3)]),
            IP(&[(-0.46, 0.42), (0.22, 0.42), (0.22, 0.54), (-0.46, 0.54)]),
            IP(&[(-0.46, 0.62), (0.06, 0.62), (0.06, 0.74), (-0.46, 0.74)]),
        ],
        "magazine" => vec![
            R(0.0, 0.0, 1.4, 1.85),
            CL((-0.52, -0.92), (-0.52, 0.92), 0.12),
            CR(0.12, -0.42, 0.78, 0.55),
            CR(0.12, 0.28, 0.78, 0.18),
            CR(0.12, 0.58, 0.78, 0.18),
        ],
        "bookswap" => vec![
            R(-0.38, -0.08, 0.95, 1.6),
            R(0.42, 0.14, 0.95, 1.6),
            CR(-0.38, -0.45, 0.55, 0.2),
            CR(0.42, 0.52, 0.55, 0.2),
        ],
        "watch" => vec![
            R(0.0, -0.8, 0.55, 0.42),
            C(0.0, 0.14, 0.78),
            CL((0.0, 0.14), (0.0, -0.34), 0.16),
            CL((0.0, 0.14), (0.38, 0.34), 0.16),
        ],
        // Moeda com losango recortado: o anel vazado antigo era igual ao aro
        // (hoop) e ao alvo (weapon/kenton) de longe.
        "doubloon" => vec![
            C(0.0, 0.0, 0.88),
            CP(&[(0.0, -0.48), (0.34, 0.0), (0.0, 0.48), (-0.34, 0.0)]),
        ],
        "kenton" => vec![C(0.0, 0.0, 0.88), CC(0.0, 0.0, 0.56), IC(0.0, 0.0, 0.27)],
        "treasure" => vec![
            P(&[(-0.9, -0.12), (-0.62, -0.75), (0.62, -0.75), (0.9, -0.12)]),
            R(0.0, 0.36, 1.8, 1.02),
            CR(0.0, -0.1, 1.8, 0.15),
            CC(0.0, 0.28, 0.18),
        ],
        // Contêiner SCOOP: caixa de carga corrugada — trilhos de cima/baixo e
        // nervuras verticais recortadas, sem faixa nem ponto (era o que o
        // fazia parecer a carta).
        "scoop" => vec![
            R(0.0, 0.0, 1.92, 1.44),
            CL((-0.96, -0.5), (0.96, -0.5), 0.13),
            CL((-0.96, 0.52), (0.96, 0.52), 0.13),
            CL((-0.64, -0.44), (-0.64, 0.46), 0.12),
            CL((-0.32, -0.44), (-0.32, 0.46), 0.12),
            CL((0.0, -0.44), (0.0, 0.46), 0.12),
            CL((0.32, -0.44), (0.32, 0.46), 0.12),
            CL((0.64, -0.44), (0.64, 0.46), 0.12),
        ],
        "package" => vec![
            P(&[(-0.88, -0.38), (0.0, -0.9), (0.88, -0.38), (0.88, 0.52), (0.0, 0.98), (-0.88, 0.52)]),
            CL((-0.88, -0.38), (0.0, 0.1), 0.14),
            CL((0.88, -0.38), (0.0, 0.1), 0.14),
            CL((0.0, 0.1), (0.0, 0.98), 0.14),
        ],
        "loot" => vec![
            R(0.0, -0.6, 1.85, 0.38),
            R(0.0, 0.22, 1.75, 1.3),
            CL((-0.42, -0.78), (-0.42, 0.85), 0.15),
            CL((0.42, -0.78), (0.42, 0.85), 0.15),
            CC(0.0, 0.18, 0.15),
        ],
        "waink" => vec![
            P(&[(-0.45, -0.48), (-0.25, -0.85), (0.35, -0.85), (0.55, -0.48)]),
            R(0.0, 0.16, 1.9, 1.35),
            CC(0.0, 0.16, 0.4),
            IC(0.0, 0.16, 0.17),
        ],
        "underwater" => vec![
            P(&[(-0.9, -0.32), (-0.55, -0.8), (0.0, -0.95), (0.55, -0.8), (0.9, -0.32), (0.45, 0.78), (-0.45, 0.78)]),
            CL((0.0, 0.68), (-0.62, -0.55), 0.1),
            CL((0.0, 0.68), (0.0, -0.78), 0.1),
            CL((0.0, 0.68), (0.62, -0.55), 0.1),
        ],
        "bottle" => vec![
            R(0.0, -0.72, 0.42, 0.55),
            P(&[(-0.52, -0.18), (-0.2, -0.62), (0.2, -0.62), (0.52, -0.18)]),
            R(0.0, 0.36, 1.04, 1.15),
            CR(0.0, 0.38, 1.04, 0.45),
        ],
        "playlist" => vec![
            C(-0.38, 0.55, 0.34),
            R(0.0, -0.05, 0.22, 1.4),
            P(&[(-0.1, -0.75), (0.72, -0.45), (0.72, 0.08), (-0.1, -0.18)]),
        ],
        "clothing" => vec![
            R(0.0, 0.2, 1.15, 1.45),
            P(&[(-0.55, -0.48), (-0.98, -0.05), (-0.62, 0.34), (-0.48, 0.02)]),
            P(&[(0.55, -0.48), (0.98, -0.05), (0.62, 0.34), (0.48, 0.02)]),
            CC(0.0, -0.66, 0.32),
        ],
        "footwear" => vec![
            R(-0.62, 0.22, 0.56, 0.9),
            P(&[(-0.36, -0.08), (0.9, 0.34), (0.9, 0.68), (-0.36, 0.68)]),
            CR(0.0, 0.58, 1.85, 0.13),
        ],
        "mural" => vec![
            R(0.0, 0.0, 1.85, 1.45),
            CC(0.52, -0.36, 0.17),
            CP(&[(-0.72, 0.58), (-0.22, -0.02), (0.18, 0.58)]),
            CP(&[(0.05, 0.58), (0.45, 0.05), (0.72, 0.58)]),
        ],
        "streetart" => vec![
            R(-0.28, -0.66, 0.55, 0.42),
            R(-0.28, 0.24, 0.88, 1.45),
            CR(-0.28, 0.3, 0.88, 0.4),
            IC(0.52, -0.68, 0.14),
            IC(0.86, -0.42, 0.11),
            IC(0.48, -0.3, 0.1),
        ],
        "vehicle" => vec![
            P(&[(-0.7, 0.02), (-0.45, -0.62), (0.45, -0.62), (0.7, 0.02)]),
            R(0.0, 0.34, 1.9, 0.72),
            CR(-0.3, -0.3, 0.48, 0.36),
            CR(0.3, -0.3, 0.48, 0.36),
            CC(-0.58, 0.64, 0.2),
            CC(0.58, 0.64, 0.2),
        ],
        "meteorite" => vec![
            P(&[(-0.2, -0.6), (0.5, -0.8), (0.92, -0.15), (0.6, 0.62), (-0.3, 0.52), (-0.55, -0.1)]),
            CC(0.28, -0.22, 0.16),
            CC(-0.02, 0.26, 0.12),
            IL((-0.58, -0.68), (-0.95, -0.95), 0.16),
            IL((-0.72, -0.3), (-1.0, -0.42), 0.13),
        ],
        "flamingo" => vec![
            P(&[(-0.78, 0.28), (-0.32, -0.14), (0.34, -0.04), (0.56, 0.3), (0.1, 0.56), (-0.56, 0.56)]),
            P(&[(0.22, 0.12), (0.52, -0.72), (0.8, -0.64), (0.54, 0.22)]),
            C(0.62, -0.76, 0.25),
            P(&[(0.8, -0.86), (1.0, -0.6), (0.7, -0.56)]),
            R(-0.16, 0.72, 0.16, 0.52),
            R(0.0, 0.96, 0.52, 0.14),
            CC(0.68, -0.8, 0.07),
            CL((-0.55, 0.32), (0.2, 0.18), 0.1),
        ],
        "meditation" => vec![
            C(0.0, -0.62, 0.28),
            P(&[(-0.26, -0.3), (0.26, -0.3), (0.56, 0.42), (-0.56, 0.42)]),
            P(&[(-0.92, 0.86), (-0.46, 0.38), (0.46, 0.38), (0.92, 0.86)]),
        ],
        // Aro de basquete: anel com costuras, não só o donut.
        "hoop" => vec![
            C(0.0, 0.0, 0.9),
            CC(0.0, 0.0, 0.5),
            CL((-0.9, 0.0), (0.9, 0.0), 0.11),
            CL((0.0, -0.9), (0.0, 0.9), 0.11),
        ],
        "stunt" => vec![
            P(&[(-0.95, 0.85), (0.9, -0.55), (0.9, 0.85)]),
            CP(&[(-0.22, 0.85), (0.9, 0.08), (0.9, 0.85)]),
        ],
        "bridge" => vec![
            P(&[(-0.98, 0.52), (-0.56, -0.56), (-0.24, -0.56), (-0.6, 0.52)]),
            P(&[(0.98, 0.52), (0.56, -0.56), (0.24, -0.56), (0.6, 0.52)]),
            R(0.0, -0.44, 1.2, 0.36),
            R(0.0, 0.64, 1.98, 0.34),
            CP(&[(-0.56, 0.48), (-0.3, -0.2), (0.3, -0.2), (0.56, 0.48)]),
        ],
        "knife" => vec![
            P(&[(0.92, -0.92), (-0.02, 0.02), (0.46, 0.08)]),
            P(&[(-0.02, 0.02), (-0.22, 0.24), (0.1, 0.46), (0.46, 0.08)]),
            P(&[(-0.14, 0.16), (0.12, 0.42), (-0.62, 0.92), (-0.9, 0.64)]),
        ],
        "basejump" => vec![
            P(&[(-0.95, -0.02), (-0.6, -0.7), (0.0, -0.9), (0.6, -0.7), (0.95, -0.02), (0.45, 0.14), (-0.45, 0.14)]),
            IL((-0.8, 0.08), (0.0, 0.58), 0.11),
            IL((0.8, 0.08), (0.0, 0.58), 0.11),
            C(0.0, 0.74, 0.19),
        ],
        "race" => vec![
            R(-0.74, 0.0, 0.18, 1.92),
            R(0.1, -0.46, 1.5, 0.95),
            CR(-0.46, -0.7, 0.37, 0.47),
            CR(0.28, -0.7, 0.37, 0.47),
            CR(-0.09, -0.23, 0.37, 0.47),
            CR(0.65, -0.23, 0.37, 0.47),
        ],
        "drone" => vec![
            IL((-0.68, -0.68), (0.68, 0.68), 0.15),
            IL((0.68, -0.68), (-0.68, 0.68), 0.15),
            C(-0.72, -0.72, 0.25),
            C(0.72, -0.72, 0.25),
            C(-0.72, 0.72, 0.25),
            C(0.72, 0.72, 0.25),
            C(0.0, 0.0, 0.37),
            CC(-0.72, -0.72, 0.11),
            CC(0.72, -0.72, 0.11),
            CC(-0.72, 0.72, 0.11),
            CC(0.72, 0.72, 0.11),
            CC(0.0, 0.0, 0.15),
        ],
        "range" | "bret" => vec![
            C(0.0, 0.0, 0.82),
            CC(0.0, 0.0, 0.52),
            IC(0.0, 0.0, 0.22),
            IL((0.0, -1.0), (0.0, -0.72), 0.15),
            IL((0.0, 0.72), (0.0, 1.0), 0.15),
            IL((-1.0, 0.0), (-0.72, 0.0), 0.15),
            IL((0.72, 0.0), (1.0, 0.0), 0.15),
        ],
        // Arma = bala em pé (o alvo antigo era igual ao kenton/range).
        "weapon" => vec![
            P(&[(-0.34, 0.1), (-0.3, -0.55), (0.0, -0.95), (0.3, -0.55), (0.34, 0.1)]),
            R(0.0, 0.52, 0.68, 0.72),
            CR(0.0, 0.2, 0.68, 0.16),
            CR(0.0, 0.74, 0.68, 0.14),
        ],
        "arcade" => vec![
            R(0.0, 0.56, 1.62, 0.66),
            IL((0.0, 0.32), (0.0, -0.34), 0.18),
            C(0.0, -0.58, 0.3),
            CC(0.46, 0.56, 0.13),
            CC(-0.46, 0.56, 0.13),
        ],
        "fishing" => vec![
            P(&[(-0.95, 0.0), (-0.35, -0.52), (0.35, -0.44), (0.62, 0.0), (0.35, 0.44), (-0.35, 0.52)]),
            P(&[(0.48, -0.12), (0.96, -0.56), (0.96, 0.56), (0.48, 0.12)]),
            CC(-0.56, -0.1, 0.11),
        ],
        "hunting" => vec![
            P(&[(-0.42, -0.92), (-0.08, -0.92), (0.3, 0.0), (-0.05, 0.0)]),
            P(&[(-0.05, 0.0), (0.3, 0.0), (-0.08, 0.92), (-0.42, 0.92)]),
            IL((-0.85, 0.0), (0.62, 0.0), 0.15),
            IP(&[(0.52, -0.28), (0.98, 0.0), (0.52, 0.28)]),
            IP(&[(-0.88, -0.26), (-0.52, 0.0), (-0.88, 0.26)]),
        ],
        "event" => vec![
            P(&[(0.0, -0.95), (0.8, 0.0), (0.0, 0.95), (-0.8, 0.0)]),
            CL((0.0, -0.46), (0.0, 0.18), 0.18),
            CC(0.0, 0.52, 0.11),
        ],
        "gang" => vec![
            C(0.0, -0.18, 0.72),
            R(0.0, 0.5, 0.86, 0.56),
            CC(-0.3, -0.2, 0.16),
            CC(0.3, -0.2, 0.16),
            CL((-0.16, 0.42), (-0.16, 0.76), 0.1),
            CL((0.16, 0.42), (0.16, 0.76), 0.1),
        ],
        "bank" => vec![
            P(&[(-0.96, -0.3), (0.0, -0.86), (0.96, -0.3)]),
            R(0.0, -0.16, 1.72, 0.24),
            R(-0.66, 0.24, 0.25, 0.86),
            R(-0.22, 0.24, 0.25, 0.86),
            R(0.22, 0.24, 0.25, 0.86),
            R(0.66, 0.24, 0.25, 0.86),
            R(0.0, 0.8, 1.92, 0.28),
        ],
        "smash" => vec![
            P(&[(-0.55, -0.72), (0.55, -0.72), (0.95, -0.15), (0.0, 0.92), (-0.95, -0.15)]),
            CL((-0.95, -0.15), (0.95, -0.15), 0.12),
            CL((-0.55, -0.72), (0.0, -0.15), 0.1),
            CL((0.55, -0.72), (0.0, -0.15), 0.1),
        ],
        "store" | "shop" => vec![
            P(&[(-0.86, -0.14), (-0.62, -0.8), (0.62, -0.8), (0.86, -0.14)]),
            C(-0.56, -0.12, 0.29),
            C(0.0, -0.12, 0.29),
            C(0.56, -0.12, 0.29),
            R(0.0, 0.46, 1.46, 0.96),
            CR(0.0, 0.56, 0.46, 0.76),
        ],
        "fence" => vec![
            C(-0.48, -0.48, 0.44),
            P(&[(-0.34, -0.04), (-0.04, -0.34), (0.86, 0.58), (0.56, 0.9)]),
            CP(&[(-0.98, -0.98), (-0.3, -0.98), (-0.52, -0.42)]),
        ],
        "kittylab" => vec![
            R(0.0, -0.64, 0.52, 0.58),
            P(&[(-0.26, -0.36), (0.26, -0.36), (0.82, 0.86), (-0.82, 0.86)]),
            CL((-0.52, 0.34), (0.52, 0.34), 0.13),
            CC(-0.24, 0.62, 0.1),
            CC(0.28, 0.56, 0.08),
        ],
        "safe" => vec![R(0.0, 0.0, 1.66, 1.66), CC(0.0, 0.0, 0.46), IC(0.0, 0.0, 0.2)],
        "towatm" => vec![
            R(0.0, 0.0, 1.46, 1.86),
            CR(0.0, -0.42, 0.96, 0.56),
            CR(0.0, 0.4, 0.82, 0.16),
            CR(0.0, 0.68, 0.82, 0.16),
        ],
        "payday" => vec![R(0.0, 0.0, 1.92, 1.16), CC(0.0, 0.0, 0.35), IC(0.0, 0.0, 0.16)],
        "safehouse" => vec![
            P(&[(-0.96, -0.04), (0.0, -0.9), (0.96, -0.04)]),
            R(0.0, 0.4, 1.36, 1.1),
            CR(0.0, 0.56, 0.44, 0.78),
        ],
        "food" => vec![
            R(-0.64, -0.56, 0.15, 0.72),
            R(-0.3, -0.56, 0.15, 0.72),
            R(-0.47, -0.24, 0.48, 0.2),
            R(-0.47, 0.34, 0.2, 1.16),
            P(&[(0.34, -0.92), (0.74, -0.44), (0.56, 0.06), (0.34, 0.06)]),
            R(0.46, 0.52, 0.2, 0.86),
        ],
        "hotel" => vec![
            R(-0.84, 0.02, 0.28, 1.3),
            R(0.86, 0.34, 0.24, 0.9),
            R(0.02, 0.44, 1.78, 0.52),
            CR(-0.52, 0.3, 0.52, 0.3),
            CL((0.18, 0.2), (0.18, 0.68), 0.12),
            R(-0.8, 0.82, 0.16, 0.28),
            R(0.82, 0.82, 0.16, 0.28),
        ],
        "transport" => vec![
            R(0.0, -0.06, 1.72, 1.46),
            CR(0.0, -0.44, 1.36, 0.5),
            CC(-0.62, 0.24, 0.11),
            CC(0.62, 0.24, 0.11),
            CC(-0.5, 0.68, 0.2),
            CC(0.5, 0.68, 0.2),
        ],
        "civic" => vec![
            P(&[(0.0, -0.9), (0.76, -0.62), (0.76, 0.16), (0.0, 0.92), (-0.76, 0.16), (-0.76, -0.62)]),
            CC(0.0, -0.12, 0.22),
            IC(0.0, -0.12, 0.1),
        ],
        "leisure" => vec![
            C(0.0, -0.2, 0.72),
            CC(0.0, -0.2, 0.5),
            IL((0.0, -0.2), (-0.56, 0.92), 0.14),
            IL((0.0, -0.2), (0.56, 0.92), 0.14),
            IC(0.0, -0.2, 0.13),
            IC(0.0, -0.92, 0.13),
            IC(0.72, -0.2, 0.13),
            IC(-0.72, -0.2, 0.13),
        ],
        "nature" => vec![
            P(&[(-0.13, 0.96), (0.13, 0.96), (0.3, -0.24), (0.04, -0.3)]),
            P(&[(0.16, -0.32), (-0.88, -0.7), (-0.8, -0.92), (0.22, -0.52)]),
            P(&[(0.16, -0.34), (-0.34, -0.94), (-0.12, -0.98), (0.3, -0.52)]),
            P(&[(0.18, -0.34), (0.58, -0.94), (0.78, -0.86), (0.34, -0.5)]),
            P(&[(0.2, -0.3), (0.94, -0.54), (0.96, -0.32), (0.3, -0.48)]),
            C(0.02, -0.28, 0.14),
            C(0.34, -0.24, 0.13),
        ],
        "building" => vec![
            R(0.0, 0.0, 1.22, 1.92),
            CR(-0.3, -0.58, 0.28, 0.3),
            CR(0.3, -0.58, 0.28, 0.3),
            CR(-0.3, 0.0, 0.28, 0.3),
            CR(0.3, 0.0, 0.28, 0.3),
            CR(-0.3, 0.58, 0.28, 0.3),
            CR(0.3, 0.58, 0.28, 0.3),
        ],
        "easteregg" => vec![
            P(&[(0.0, -0.92), (0.42, -0.72), (0.66, -0.18), (0.58, 0.48), (0.28, 0.84), (-0.28, 0.84), (-0.58, 0.48), (-0.66, -0.18), (-0.42, -0.72)]),
            CL((-0.52, -0.02), (-0.18, 0.26), 0.13),
            CL((-0.18, 0.26), (0.16, -0.02), 0.13),
            CL((0.16, -0.02), (0.52, 0.26), 0.13),
        ],
        "star" | "combo" => vec![
            P(&[(0.0, -0.96), (0.24, -0.2), (-0.24, -0.2)]),
            P(&[(0.0, 0.96), (0.24, 0.2), (-0.24, 0.2)]),
            P(&[(-0.96, 0.0), (-0.2, -0.24), (-0.2, 0.24)]),
            P(&[(0.96, 0.0), (0.2, -0.24), (0.2, 0.24)]),
            R(0.0, 0.0, 0.44, 0.44),
        ],
        "trophy" | "milestone" => vec![
            C(-0.72, -0.42, 0.27),
            C(0.72, -0.42, 0.27),
            P(&[(-0.62, -0.78), (0.62, -0.78), (0.44, 0.16), (-0.44, 0.16)]),
            CC(-0.72, -0.42, 0.13),
            CC(0.72, -0.42, 0.13),
            R(0.0, 0.42, 0.24, 0.52),
            R(0.0, 0.8, 1.02, 0.26),
        ],
        "crown" | "master" => vec![
            P(&[(-0.88, 0.12), (-0.88, -0.52), (-0.3, 0.12)]),
            P(&[(-0.34, 0.12), (0.0, -0.72), (0.34, 0.12)]),
            P(&[(0.3, 0.12), (0.88, -0.52), (0.88, 0.12)]),
            R(0.0, 0.38, 1.76, 0.58),
            CC(-0.5, 0.38, 0.11),
            CC(0.0, 0.38, 0.11),
            CC(0.5, 0.38, 0.11),
        ],
        "region" | "compass" => vec![
            C(0.0, 0.0, 0.88),
            CP(&[(0.0, -0.58), (0.27, 0.0), (0.0, 0.58), (-0.27, 0.0)]),
            IC(0.0, 0.0, 0.1),
        ],
        "streak" | "flame" => vec![
            P(&[(0.2, -0.94), (-0.52, 0.28), (0.48, 0.22)]),
            P(&[(-0.5, 0.16), (0.54, 0.1), (0.02, 0.94)]),
            CP(&[(0.08, -0.28), (-0.2, 0.34), (0.3, 0.3)]),
        ],
        "level" | "sunset" => vec![
            IL((0.0, -0.62), (0.0, -0.94), 0.15),
            IL((-0.56, -0.42), (-0.78, -0.64), 0.15),
            IL((0.56, -0.42), (0.78, -0.64), 0.15),
            C(0.0, 0.16, 0.5),
            R(0.0, 0.66, 1.92, 0.24),
        ],
        _ => vec![C(0.0, 0.0, 0.6)],
    }
}

/// Desenha a silhueta sólida: sombra deslocada (opcional), halo atrás do
/// preenchimento (o `paint-order: stroke fill` do mockup — a passada do halo
/// pinta a forma inteira na cor do halo com traço grosso, e a passada do
/// preenchimento cobre o miolo, sobrando só o contorno fino por fora) e por
/// fim os recortes e traços soltos. Nenhum disco atrás.
fn draw_solid(
    painter: &Painter,
    center: Pos2,
    s: f32,
    key: &str,
    fill: Color32,
    halo: Color32,
    cut: Color32,
    shadow: Option<Color32>,
) {
    let parts = prims(key);
    let halo_w = (s * 0.22).clamp(2.0, 3.4);
    let at = |c: Pos2, x: f32, y: f32| c + vec2(x * s, y * s);
    let shape = |c: Pos2, prim: &Prim, col: Color32, stroke_w: f32| match prim {
        Prim::Poly(pts) => {
            let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| at(c, x, y)).collect();
            painter.add(egui::Shape::convex_polygon(pts, col, Stroke::new(stroke_w, col)));
        }
        Prim::Rect(cx, cy, w, h) => {
            let rect = Rect::from_center_size(at(c, *cx, *cy), vec2(w * s, h * s));
            painter.rect(rect, (s * 0.1).min(w * s * 0.5), col, Stroke::new(stroke_w, col), egui::StrokeKind::Middle);
        }
        Prim::Circle(cx, cy, r) => {
            painter.circle(at(c, *cx, *cy), r * s, col, Stroke::new(stroke_w, col));
        }
        _ => {}
    };
    if let Some(col) = shadow {
        let c = center + vec2(0.0, 1.4);
        for prim in &parts {
            shape(c, prim, col, halo_w + 1.0);
        }
    }
    for prim in &parts {
        shape(center, prim, halo, halo_w);
    }
    for prim in &parts {
        shape(center, prim, fill, 0.0);
    }
    for prim in &parts {
        match prim {
            Prim::CutPoly(pts) => {
                let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| at(center, x, y)).collect();
                painter.add(egui::Shape::convex_polygon(pts, cut, Stroke::NONE));
            }
            Prim::CutRect(cx, cy, w, h) => {
                let rect = Rect::from_center_size(at(center, *cx, *cy), vec2(w * s, h * s));
                painter.rect(rect, (s * 0.06).min(w * s * 0.5), cut, Stroke::NONE, egui::StrokeKind::Middle);
            }
            Prim::CutCircle(cx, cy, r) => {
                painter.circle(at(center, *cx, *cy), r * s, cut, Stroke::NONE);
            }
            Prim::CutLine(a, b, w) => {
                painter.line_segment([at(center, a.0, a.1), at(center, b.0, b.1)], Stroke::new(w * s, cut));
            }
            Prim::InkPoly(pts) => {
                let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| at(center, x, y)).collect();
                painter.add(egui::Shape::convex_polygon(pts, fill, Stroke::NONE));
            }
            Prim::InkCircle(cx, cy, r) => {
                painter.circle(at(center, *cx, *cy), r * s, fill, Stroke::NONE);
            }
            Prim::InkLine(a, b, w) => {
                painter.line_segment([at(center, a.0, a.1), at(center, b.0, b.1)], Stroke::new(w * s, fill));
            }
            _ => {}
        }
    }
}

/// Glifo sólido solto do mapa: preenchido na cor do item, halo branco fino,
/// sombra leve — sem bolha nem disco atrás.
fn draw_loose(painter: &Painter, center: Pos2, s: f32, key: &str, color: Color32, dim: bool) {
    let halo = Color32::from_white_alpha(if dim { 150 } else { 235 });
    let cut = Color32::from_white_alpha(if dim { 150 } else { 240 });
    let shadow = Color32::from_black_alpha(if dim { 55 } else { 90 });
    draw_solid(painter, center, s, key, color, halo, cut, Some(shadow));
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

/// ✔ verde solto com halo branco, sem selo redondo.
fn draw_check(painter: &Painter, badge: Pos2, t: f32) {
    let green = Color32::from_rgb(31, 174, 95);
    for (w, c) in [(5.2, Color32::from_white_alpha(230)), (3.0, green)] {
        painter.line_segment([badge + vec2(-t, 0.1 * t), badge + vec2(-0.15 * t, 0.85 * t)], Stroke::new(w, c));
        painter.line_segment([badge + vec2(-0.15 * t, 0.85 * t), badge + vec2(t, -0.75 * t)], Stroke::new(w, c));
        painter.circle(badge + vec2(-0.15 * t, 0.85 * t), w * 0.5, c, Stroke::NONE);
    }
}

/// Pino do mapa: UM caminho só — glifo sólido preenchido, cor por item, halo
/// branco fino, sem disco e sem borda circular atrás (build 22 saiu só
/// contorno; o mockup do mapa limpo pede preenchido). Pego pelo save recua
/// esmaecido com ✔ verde solto; seleção/rota ganham cantos de mira.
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
    // Meia-caixa por nível de zoom (longe/médio/perto, ver mapview): glifo de
    // ~20 px longe, ~24 médio, ~30 perto. Pego recua só um pouco — o que o
    // apaga é o esmaecido, não o tamanho.
    let s = (if scale >= 9.0 { 15.0 } else if scale >= 3.5 { 12.0 } else { 10.0 })
        * if found { 0.88 } else { 1.0 }
        + if selected { 2.0 } else { 0.0 };
    let center = tip;

    if pinned_route {
        draw_corners(painter, center, s + 7.0, Color32::from_rgb(8, 145, 178));
    }
    if selected {
        // Rosa do mockup: branco sumia no mapa claro novo.
        draw_corners(painter, center, s + 4.5, Color32::from_rgb(255, 42, 145));
    }

    let color = if found {
        Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), 105)
    } else {
        base
    };
    draw_loose(painter, center, s, key, color, found);

    if found {
        draw_check(painter, center + vec2(s * 0.82, -s * 0.82), (s * 0.42).clamp(4.0, 6.0));
    }

    center
}

/// Cluster do mockup (mapa-novo): disco rosa #ff2a91, borda branca, só o
/// número — a única forma redonda do mapa; o que tem dentro está no tooltip
/// e o clique aproxima ou abre em leque. Tudo pego: rosa esmaecido com ✔
/// verde solto, sem selo redondo.
pub fn draw_cluster(painter: &Painter, at: Pos2, count: usize, _key: &str, _fallback_rgb: [u8; 3], all_taken: bool) {
    let r = (11.0 + (count as f32).log2() * 1.7).clamp(11.5, 17.0) * if all_taken { 0.88 } else { 1.0 };
    painter.circle(at + vec2(0.0, 2.0), r, Color32::from_black_alpha(70), Stroke::NONE);
    let fill = if all_taken {
        Color32::from_rgba_unmultiplied(196, 120, 155, 215)
    } else {
        Color32::from_rgb(255, 42, 145)
    };
    painter.circle(at, r, fill, Stroke::new(2.6, Color32::WHITE));
    painter.text(
        at,
        egui::Align2::CENTER_CENTER,
        count.to_string(),
        egui::FontId::proportional(if count >= 100 { 10.5 } else { 12.5 }),
        Color32::WHITE,
    );
    if all_taken {
        draw_check(painter, at + vec2(r * 0.78, -r * 0.78), 4.2);
    }
}

/// Mini glifo sólido solto para a barra lateral do mapa (lista de categorias).
pub fn draw_sidebar_dot(painter: &Painter, center: Pos2, key: &str, fallback_rgb: [u8; 3], active: bool) {
    let c = kind_color(key, fallback_rgb);
    let color = if active { c } else { Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 90) };
    draw_loose(painter, center, 8.5, key, color, !active);
}

/// Medalha vetorial para a tela de Conquistas e para o popup dentro do jogo:
/// glifo sólido branco sobre o disco da medalha, recorte na cor do disco.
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
        // Círculo interno colorido + símbolo sólido branco
        let r = size * 0.30;
        painter.circle(c, r, accent, Stroke::NONE);
        draw_solid(painter, c, r * 0.66, icon_key, Color32::WHITE, Color32::WHITE, accent, None);
    } else {
        painter.rect_filled(rect, round, Color32::from_rgb(32, 20, 52));
        painter.rect_stroke(rect, round, Stroke::new(1.3, Color32::from_rgb(70, 46, 102)), egui::StrokeKind::Inside);
        let r = size * 0.28;
        let disc = Color32::from_rgb(48, 32, 74);
        painter.circle(c, r, disc, Stroke::NONE);
        draw_solid(painter, c, r * 0.64, icon_key, Color32::from_white_alpha(135), Color32::from_white_alpha(135), disc, None);
    }
}
