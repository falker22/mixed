//! Mixed: the performance figures as one thin strip across the top of the screen (or the
//! bottom), in place of the card at the side. Colour only where a figure needs a look.

use super::super::panels;
use super::super::perf::Figures;
use super::canvas::{Align, Canvas, Face, Type};
use super::medium::{LABEL, WHITE, ty};

const PINK: [u8; 3] = [255, 77, 166];
const ORANGE: [u8; 3] = [255, 140, 66];
const AMBER: [u8; 3] = [255, 179, 64];
const H: f32 = 30.0;
const BASE: f32 = 20.0;
const GAP: f32 = 22.0;
const BRAND: Type = ty(Face::Large, 14.0, 600, 0.14, false);
const KEY: Type = ty(Face::Names, 11.5, 400, 0.08, false);
const FIG: Type = ty(Face::Figures, 15.0, 400, 0.0, true);
const UNIT: Type = ty(Face::Names, 11.0, 400, 0.04, false);

/// A piece of the strip: its label, then its figures (each a text, a type and a colour).
struct Piece {
    key: &'static str,
    bits: Vec<(String, Type, [u8; 3])>,
}

fn gb(b: u64) -> f64 {
    b as f64 / (1u64 << 30) as f64
}

fn pieces(f: &Figures) -> Vec<Piece> {
    let fig = |s: String| (s, FIG, WHITE);
    let fig_in = |s: String, c: [u8; 3]| (s, FIG, c);
    let unit = |s: &str| (s.to_owned(), UNIT, LABEL);
    let mut out = Vec::new();
    match f.rate {
        Some((fps, ms)) => {
            let mut bits = vec![fig(format!("{fps:.0}")), unit("fps"), fig(format!("{ms:.1}")), unit("ms")];
            if let Some(shown) = f.shown {
                bits.extend([unit("\u{2192}"), fig(format!("{shown:.0}")), unit("na tela")]);
            }
            out.push(Piece { key: "FPS", bits });
        }
        None => out.push(Piece { key: "FPS", bits: vec![unit("\u{2014}")] }),
    }
    if let Some([one, tenth, _]) = f.lows {
        let rate = |ms: f32| if ms > 0.0 { 1000.0 / ms } else { 0.0 };
        out.push(Piece {
            key: "1% / 0,1%",
            bits: vec![fig(format!("{:.0}", rate(one))), unit("/"), fig(format!("{:.0}", rate(tenth)))],
        });
    }
    let r = f.reading;
    let load = r.gpu.or((!f.busy.is_nan()).then_some(f.busy));
    let mut gpu = Vec::new();
    if let Some(l) = load {
        gpu.extend([fig(format!("{l:.0}")), unit("%")]);
    }
    if let Some(c) = r.gpu_celsius {
        gpu.extend([fig_in(format!("{c:.0}"), if r.gpu_hot { AMBER } else { WHITE }), unit("\u{b0}C")]);
    }
    if !gpu.is_empty() {
        out.push(Piece { key: "GPU", bits: gpu });
    }
    let mut cpu = Vec::new();
    if let Some(l) = r.cpu {
        cpu.extend([fig(format!("{l:.0}")), unit("%")]);
    }
    if let Some(core) = r.cpu_core {
        cpu.extend([unit("n\u{fa}cleo"), fig_in(format!("{core:.0}"), if core >= 95.0 { AMBER } else { WHITE }), unit("%")]);
    }
    if !cpu.is_empty() {
        out.push(Piece { key: "CPU", bits: cpu });
    }
    if let Some(v) = &f.vram {
        let [budget, used, ..] = v.groups[0];
        let c = if used > budget { AMBER } else { WHITE };
        out.push(Piece {
            key: "VRAM",
            bits: vec![fig_in(format!("{:.1}", gb(used)), c), unit(&format!("/ {:.1} GB", gb(budget)))],
        });
    }
    if let Some([game, used, total]) = f.ram {
        let c = if used * 10 > total * 9 { AMBER } else { WHITE };
        out.push(Piece {
            key: "RAM",
            bits: vec![
                fig(format!("{:.1}", gb(game))),
                unit("GB jogo \u{b7} PC"),
                fig_in(format!("{:.1}", gb(used)), c),
                unit(&format!("/ {:.0} GB", gb(total))),
            ],
        });
    }
    let [_, _, making, waiting] = f.pipelines;
    if waiting > 0 {
        out.push(Piece {
            key: "SHADERS",
            bits: vec![fig_in(format!("{}", waiting.max(making)), AMBER), unit("compilando")],
        });
    }
    let mut pic = Vec::new();
    if let Some((render, _)) = f.render {
        pic.push(fig(format!("{}\u{d7}{}", render[0], render[1])));
    }
    if !f.upscaler.is_empty() {
        let mut name: String = f.upscaler.chars().take(34).collect();
        if f.upscaler.chars().count() > 34 {
            name.push('\u{2026}');
        }
        pic.push((name, UNIT, LABEL));
    }
    if !pic.is_empty() {
        out.push(Piece { key: "IMAGEM", bits: pic });
    }
    out
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

/// The strip, `width` wide (the output's), for an output `height` tall; `small` keeps the frame
/// rate alone.
pub(super) fn paint(f: &Figures, (width, height): (u32, u32), small: bool) -> Canvas {
    let k = super::small::scale(height) * panels::scale();
    let h = (H * k).ceil() as u32;
    let w = width.max(1);
    let mut c = Canvas::new(w, h);
    let (_, bottom) = panels::sides();
    let base = BASE * k;
    let pad = 14.0 * k;

    // The graph at the right end.
    let graph_w = if small { 0.0 } else { (150.0 * k).min(w as f32 * 0.2) };
    let right = w as f32 - pad - graph_w - if graph_w > 0.0 { GAP * k } else { 0.0 };

    // The name, in its two colours.
    let mut x = pad;
    for (i, ch) in "MIXED".chars().enumerate() {
        x += c.write(x, base, BRAND.at(k), mix(PINK, ORANGE, i as f32 / 4.0), 1.0, Align::Left, &ch.to_string());
    }
    x += GAP * k;

    let all = pieces(f);
    let shown = if small { &all[..1] } else { &all[..] };
    // Measure first: the pieces that fit (the rest left out), then the room left shared out
    // between them, so the strip is used from end to end.
    let width_of = |p: &Piece| {
        super::canvas::measure(KEY.at(k), p.key) + 6.0 * k + p.bits.iter().map(|(t, ty, _)| super::canvas::measure(ty.at(k), t) + 4.0 * k).sum::<f32>()
    };
    let mut fit = Vec::new();
    let mut used = 0.0;
    for p in shown {
        let pw = width_of(p);
        let gap = if fit.is_empty() { 0.0 } else { GAP * k };
        if x + used + gap + pw > right {
            break;
        }
        used += gap + pw;
        fit.push((p, pw));
    }
    let spare = (right - x - used).max(0.0);
    let gap = if fit.len() > 1 { GAP * k + spare / (fit.len() - 1) as f32 } else { GAP * k };
    for (n, (p, pw)) in fit.iter().enumerate() {
        if n > 0 {
            // A thin divider, in the middle of the gap.
            let dx = (x - gap / 2.0).round() as i32;
            for y in (h as f32 * 0.3) as i32..(h as f32 * 0.72) as i32 {
                c.put(dx, y, WHITE, 0.14);
            }
        }
        let start = x;
        let mut at = x + c.write(x, base, KEY.at(k), LABEL, 0.9, Align::Left, p.key) + 6.0 * k;
        for (t, ty, col) in &p.bits {
            at += c.write(at, base, ty.at(k), *col, 1.0, Align::Left, t) + 4.0 * k;
        }
        debug_assert!(at <= start + pw + 1.0);
        x = start + pw + gap;
    }

    if graph_w > 0.0 && !f.times.is_empty() {
        let rect = (w as f32 - pad - graph_w, 5.0 * k, graph_w, h as f32 - 10.0 * k);
        super::medium::plot(&mut c, rect, 3.0 * k, k, &f.times, f.frames, (1.2 * k).max(1.0), false);
    }

    // The edge toward the game: a fine pink to orange line.
    let edge = if bottom { 0 } else { h as i32 - 1 };
    for xx in 0..w as i32 {
        let t = xx as f32 / w.max(2) as f32;
        let col = mix(PINK, ORANGE, t);
        c.put(xx, edge, col, 0.85);
        c.put(xx, if bottom { edge + 1 } else { edge - 1 }, col, 0.35);
    }

    // Lighter than the card: the game shows through.
    let ground = 0.3 + 0.35 * panels::opacity();
    super::shade(&mut c.px, w, |_, _| ground);
    c
}

/// Mixed: the small panel in the strip's look, as wide as its figures and against the corner:
/// the name, the frame rate (with frame generation the rate shown) and, unless the detail is
/// hidden, the frame time, the 1 % low and a short line of the last frames' times. `widest` keeps
/// it from narrowing while it shows.
pub(super) fn paint_small(s: &super::paint::Snapshot, height: u32, widest: &mut f32) -> Canvas {
    let k = super::small::scale(height) * panels::scale();
    let detail = panels::shows(panels::Part::SmallDetail);
    let fig = |t: String| (t, FIG, WHITE);
    let unit = |t: &str| (t.to_owned(), UNIT, LABEL);
    let mut pieces = Vec::new();
    let mut rate = vec![fig(format!("{:.0}", s.fps))];
    if s.generation.0 > 1 {
        rate.extend([unit("\u{2192}"), (format!("{:.0}", s.screen_fps), FIG, super::medium::GREEN), unit("na tela")]);
    }
    pieces.push(Piece { key: "FPS", bits: rate });
    if detail {
        let ms = s.frame_ms;
        pieces.push(Piece { key: "MS", bits: vec![fig(if ms < 99.95 { format!("{ms:.1}") } else { format!("{ms:.0}") })] });
        let low = if s.counted { format!("{:.0}", s.low1_fps) } else { "\u{2014}".to_owned() };
        pieces.push(Piece { key: "1%", bits: vec![fig(low)] });
    }

    let pad = 12.0 * k;
    let gap = 16.0 * k;
    let graph_w = if detail { 84.0 * k } else { 0.0 };
    let width_of = |p: &Piece| {
        super::canvas::measure(KEY.at(k), p.key) + 6.0 * k + p.bits.iter().map(|(t, ty, _)| super::canvas::measure(ty.at(k), t) + 4.0 * k).sum::<f32>()
    };
    let brand_w: f32 = "MIXED".chars().map(|ch| super::canvas::measure(BRAND.at(k), &ch.to_string())).sum();
    let need = pad + brand_w + pieces.iter().map(|p| gap + width_of(p)).sum::<f32>() + if graph_w > 0.0 { gap + graph_w } else { 0.0 } + pad;
    let need = need.max(*widest);
    *widest = need;
    let (w, h) = (need.ceil() as u32, (H * k).ceil() as u32);
    let mut c = Canvas::new(w, h);
    let (right_side, bottom) = panels::sides();
    let base = BASE * k;

    let mut x = pad;
    for (i, ch) in "MIXED".chars().enumerate() {
        x += c.write(x, base, BRAND.at(k), mix(PINK, ORANGE, i as f32 / 4.0), 1.0, Align::Left, &ch.to_string());
    }
    for p in &pieces {
        // A thin divider in the middle of the gap.
        let dx = (x + gap / 2.0).round() as i32;
        for y in (h as f32 * 0.3) as i32..(h as f32 * 0.72) as i32 {
            c.put(dx, y, WHITE, 0.14);
        }
        x += gap;
        x += c.write(x, base, KEY.at(k), LABEL, 0.9, Align::Left, p.key) + 6.0 * k;
        for (t, ty, col) in &p.bits {
            x += c.write(x, base, ty.at(k), *col, 1.0, Align::Left, t) + 4.0 * k;
        }
    }
    if graph_w > 0.0 && !s.times.is_empty() {
        let rect = (w as f32 - pad - graph_w, 5.0 * k, graph_w, h as f32 - 10.0 * k);
        super::medium::plot(&mut c, rect, 3.0 * k, k, &s.times, super::small::FRAMES, (1.2 * k).max(1.0), false);
    }

    // The edges toward the game, as the strip's: a fine pink to orange line below (above, in a
    // bottom corner) and along the side away from the screen's edge.
    let edge = if bottom { 0 } else { h as i32 - 1 };
    for xx in 0..w as i32 {
        let col = mix(PINK, ORANGE, xx as f32 / w.max(2) as f32);
        c.put(xx, edge, col, 0.85);
        c.put(xx, if bottom { edge + 1 } else { edge - 1 }, col, 0.35);
    }
    let side = if right_side { 0 } else { w as i32 - 1 };
    for yy in 0..h as i32 {
        c.put(side, yy, ORANGE, 0.85);
        c.put(if right_side { side + 1 } else { side - 1 }, yy, ORANGE, 0.35);
    }

    let ground = 0.3 + 0.35 * panels::opacity();
    super::shade(&mut c.px, w, |_, _| ground);
    c
}
