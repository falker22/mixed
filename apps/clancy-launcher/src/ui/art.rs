//! Mixed's own drawings: the logo in a pink to orange gradient, the side bar's ground and the
//! sunset with palms behind the Play page (all drawn from shapes, no pictures).

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Shape, Stroke, pos2, vec2};

pub(super) const PINK: Color32 = Color32::from_rgb(255, 42, 145);
pub(super) const ORANGE: Color32 = Color32::from_rgb(255, 133, 61);

/// `a` to `b` at `t` (0..1).
pub(super) fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// A rectangle going from `top` to `bottom`.
pub(super) fn vertical(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// A word whose letters go from pink to orange, leaning forward, with a soft glow; its rectangle.
pub(super) fn gradient_word(painter: &egui::Painter, left_center: Pos2, word: &str, font: FontId) -> Rect {
    let letters: Vec<char> = word.chars().collect();
    let widths: Vec<f32> = painter.fonts_mut(|f| letters.iter().map(|ch| f.layout_no_wrap(ch.to_string(), font.clone(), PINK).size().x).collect());
    let total: f32 = widths.iter().sum();
    let height = font.size;
    // The glow: the word a few times, faint, around its place.
    for (dx, dy, a) in [(1.5, 1.5, 20u8), (-1.5, 1.0, 14)] {
        let mut x = left_center.x;
        for (ch, w) in letters.iter().zip(&widths) {
            painter.text(pos2(x + dx, left_center.y + dy), egui::Align2::LEFT_CENTER, ch.to_string(), font.clone(), Color32::from_rgba_unmultiplied(255, 42, 145, a));
            x += w;
        }
    }
    let mut x = left_center.x;
    let n = letters.len().max(2) as f32 - 1.0;
    for (i, (ch, w)) in letters.iter().zip(&widths).enumerate() {
        let colour = mix(PINK, ORANGE, i as f32 / n);
        let galley = painter.layout_no_wrap(ch.to_string(), font.clone(), colour);
        let pos = pos2(x, left_center.y - galley.size().y / 2.0);
        // Leaning: each glyph's mesh skewed by its height (the top to the right).
        let mut shape = egui::epaint::TextShape::new(pos, galley, colour);
        shape.angle = 0.0;
        painter.add(skewed(painter, shape, 0.04));
        x += w;
    }
    Rect::from_min_size(pos2(left_center.x, left_center.y - height / 2.0), vec2(total, height))
}

/// A text shape as a mesh whose points move right by `lean` times their height over its baseline.
fn skewed(painter: &egui::Painter, text: egui::epaint::TextShape, lean: f32) -> Shape {
    let base = text.pos.y + text.galley.size().y;
    let pixels = painter.pixels_per_point();
    let mut tess = egui::epaint::Tessellator::new(pixels, Default::default(), painter.fonts(|f| f.font_image_resolution()), Vec::new());
    let mut mesh = egui::Mesh::default();
    tess.tessellate_text(&text, &mut mesh);
    for v in &mut mesh.vertices {
        v.pos.x += (base - v.pos.y) * lean;
    }
    Shape::mesh(mesh)
}

/// The sunset with two palms, low and faint, in the corner of `area` (the page).
pub(super) fn sunset(painter: &egui::Painter, area: Rect) {
    // Small, low in the corner as the mockup has it: under the settings, not behind them.
    let r = (area.height() * 0.14).clamp(70.0, 140.0);
    let centre = pos2(area.right() - r - 90.0, area.bottom() - r * 0.62);
    let painter = painter.with_clip_rect(area.intersect(painter.clip_rect()));
    // The glow behind the sun.
    for (k, a) in [(2.2f32, 10u8), (1.7, 14), (1.35, 20)] {
        painter.circle_filled(centre, r * k, Color32::from_rgba_unmultiplied(255, 42, 145, a));
    }
    // The sun, orange at the top to pink at the bottom, in bands with gaps below its middle.
    let rows = 90;
    let edge = |y: f32| (r * r - (y - centre.y).powi(2)).max(0.0).sqrt();
    let mut mesh = egui::Mesh::default();
    for i in 0..rows {
        let t0 = i as f32 / rows as f32;
        let t1 = (i + 1) as f32 / rows as f32;
        // The gaps: from just under the middle, each band thinner going down.
        if t0 > 0.5 {
            let k = (t0 - 0.5) / 0.5;
            let period = 0.11 - 0.05 * k;
            let gap = 0.015 + 0.04 * k;
            if (t0 - 0.5) % period < gap {
                continue;
            }
        }
        let (y0, y1) = (centre.y - r + 2.0 * r * t0, centre.y - r + 2.0 * r * t1);
        let (h0, h1) = (edge(y0), edge(y1));
        let (c0, c1) = (sun_colour(t0), sun_colour(t1));
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(centre.x - h0, y0), c0);
        mesh.colored_vertex(pos2(centre.x + h0, y0), c0);
        mesh.colored_vertex(pos2(centre.x + h1, y1), c1);
        mesh.colored_vertex(pos2(centre.x - h1, y1), c1);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(mesh));
    // Two palms in front, dark.
    let dark = Color32::from_rgba_unmultiplied(10, 4, 22, 235);
    palm(&painter, pos2(centre.x - r * 1.05, area.bottom() + 4.0), r * 2.1, -0.10, dark);
    palm(&painter, pos2(centre.x + r * 0.95, area.bottom() + 4.0), r * 1.55, 0.14, dark);
}

/// A palm from `foot`, `height` tall, its trunk bending by `bend` of its height.
fn palm(painter: &egui::Painter, foot: Pos2, height: f32, bend: f32, colour: Color32) {
    let top = pos2(foot.x + bend * height, foot.y - height);
    let point = |t: f32| {
        // A gentle curve: the bend mostly near the top.
        let x = foot.x + bend * height * t * t;
        pos2(x, foot.y - height * t)
    };
    let steps = 24;
    for i in 0..steps {
        let (a, b) = (point(i as f32 / steps as f32), point((i + 1) as f32 / steps as f32));
        let w = 9.0 - 5.0 * (i as f32 / steps as f32);
        painter.line_segment([a, b], Stroke::new(w * height / 300.0 + 2.0, colour));
    }
    // The fronds: thin leaves drooping out of the top.
    for (angle, len) in [(-2.7f32, 0.55f32), (-2.2, 0.62), (-1.6, 0.42), (-0.95, 0.6), (-0.4, 0.55), (0.1, 0.45), (-3.1, 0.4)] {
        let len = len * height * 0.55;
        let dir = vec2(angle.cos(), angle.sin());
        let mut pts = Vec::new();
        let n = 14;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            // Out along `dir`, falling as it goes.
            let p = top + dir * (len * t) + vec2(0.0, len * 0.45 * t * t);
            pts.push(p);
        }
        for i in 0..n {
            let t = i as f32 / n as f32;
            let w = (1.0 - t) * 7.0 * height / 300.0 + 1.0;
            painter.line_segment([pts[i], pts[i + 1]], Stroke::new(w, colour));
        }
    }
}

/// The sun's colour `t` of the way down: a dusky orange into pink.
fn sun_colour(t: f32) -> Color32 {
    mix(Color32::from_rgba_unmultiplied(214, 112, 64, 150), Color32::from_rgba_unmultiplied(214, 46, 128, 150), t)
}
