//! The launcher's look: its colours, fonts and style, and the window's icon.

use std::sync::Arc;

use eframe::egui::{self, CornerRadius, FontFamily, FontId, Stroke, vec2};

pub(super) mod ui_colors {
    use eframe::egui::Color32;
    pub const BASE: Color32 = Color32::from_rgb(14, 8, 31);
    pub const PAGE: Color32 = Color32::from_rgb(18, 10, 37);
    pub const CARD: Color32 = Color32::from_rgb(29, 16, 49);
    pub const CARD_LINE: Color32 = Color32::from_rgb(68, 40, 96);
    pub const FIELD: Color32 = Color32::from_rgb(22, 12, 39);
    pub const FIELD_HOVER: Color32 = Color32::from_rgb(49, 26, 69);
    pub const FIELD_DOWN: Color32 = Color32::from_rgb(39, 18, 57);
    pub const FIELD_LINE: Color32 = Color32::from_rgb(62, 35, 87);
    pub const FIELD_OFF: Color32 = Color32::from_rgb(27, 18, 40);
    pub const TEXT: Color32 = Color32::from_rgb(247, 237, 247);
    pub const SUB: Color32 = Color32::from_rgb(198, 182, 222);
    pub const DIM: Color32 = Color32::from_rgb(144, 124, 170);
    pub const WHITE: Color32 = Color32::from_rgb(255, 246, 244);
    pub const LINE: Color32 = Color32::from_rgb(59, 37, 79);
    pub const ACCENT: Color32 = Color32::from_rgb(255, 42, 145);
    pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 86, 161);
    pub const ACCENT_DOWN: Color32 = Color32::from_rgb(174, 28, 103);
    pub const OFF: Color32 = Color32::from_rgb(51, 33, 64);
    pub const FOCUS: Color32 = Color32::from_rgb(38, 221, 225);
    pub const GOOD: Color32 = Color32::from_rgb(38, 221, 225);
    pub const WARN: Color32 = Color32::from_rgb(255, 205, 76);
    pub const BAD: Color32 = Color32::from_rgb(237, 61, 103);
    pub const NAV_HOVER: Color32 = Color32::from_rgb(33, 18, 52);
    pub const NAV_TEXT: Color32 = Color32::from_rgb(198, 182, 222);
    pub const BANNER_TEXT: Color32 = Color32::from_rgb(220, 207, 236);
}
pub(super) use ui_colors as c;

/// A left-to-right gradient in a rectangle with round corners.
///
/// The mesh is feathered like egui's own filled rectangles (a one-physical-pixel band
/// straddling the edge, fading to transparent) and snapped to the physical pixel grid:
/// a bare fan has hard, faceted corners that look blown out next to the plain pills,
/// which was Fernando's print of the selected Mapa button. The same fix covers PLAY,
/// the only other gradient button.
pub(super) fn gradient_round(painter: &egui::Painter, rect: egui::Rect, radius: f32, left: egui::Color32, right: egui::Color32) {
    let ppp = painter.pixels_per_point().max(0.5);
    let snap = |v: f32| (v * ppp).round() / ppp;
    let rect = egui::Rect::from_min_max(egui::pos2(snap(rect.left()), snap(rect.top())), egui::pos2(snap(rect.right()), snap(rect.bottom())));
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (egui::pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let colour = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        egui::Color32::from_rgba_premultiplied(m(left.r(), right.r()), m(left.g(), right.g()), m(left.b(), right.b()), m(left.a(), right.a()))
    };
    // Outline points with their outward normal; arc ends double as the straight edges.
    let feather = 1.0 / ppp;
    let mut outline: Vec<(egui::Pos2, egui::Vec2)> = Vec::new();
    for (centre, start) in corners {
        for k in 0..=16 {
            let a = (start + 90.0 * k as f32 / 16.0).to_radians();
            let normal = egui::vec2(a.cos(), a.sin());
            outline.push((centre + normal * r, normal));
        }
    }
    let mut mesh = egui::Mesh::default();
    let c = rect.center();
    mesh.colored_vertex(c, colour(c.x));
    // Inner ring half a pixel inside the edge, then the transparent outer ring.
    for (p, normal) in &outline {
        let inner = *p - *normal * (feather / 2.0);
        mesh.colored_vertex(inner, colour(inner.x));
    }
    let inner_start = 1u32;
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, inner_start + i, inner_start + (i + 1) % n);
    }
    let outer_start = mesh.vertices.len() as u32;
    for (p, normal) in &outline {
        mesh.colored_vertex(*p + *normal * (feather / 2.0), egui::Color32::TRANSPARENT);
    }
    for i in 0..n {
        let (a, b) = (inner_start + i, inner_start + (i + 1) % n);
        let (a_out, b_out) = (outer_start + i, outer_start + (i + 1) % n);
        mesh.add_triangle(a, a_out, b_out);
        mesh.add_triangle(a, b_out, b);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Point sizes of `launcher.ps1` as pixels at 96 DPI (egui scales by the screen's own).
pub(super) fn pt(points: f32) -> f32 {
    points * 96.0 / 72.0
}
pub(super) fn body() -> FontId {
    FontId::new(pt(11.5), FontFamily::Proportional)
}
pub(super) fn title_font() -> FontId {
    FontId::new(pt(12.5), FontFamily::Name("semibold".into()))
}
pub(super) fn desc() -> FontId {
    FontId::new(pt(10.5), FontFamily::Proportional)
}
pub(super) fn small() -> FontId {
    FontId::new(pt(9.0), FontFamily::Name("medium".into()))
}
pub(super) fn strong() -> FontId {
    FontId::new(pt(11.0), FontFamily::Name("semibold".into()))
}
pub(super) fn cond(points: f32) -> FontId {
    FontId::new(pt(points), FontFamily::Name("cond".into()))
}
pub(super) fn head_font(points: f32) -> FontId {
    FontId::new(pt(points), FontFamily::Name("head".into()))
}
pub(super) fn logo(points: f32) -> FontId {
    FontId::new(pt(points), FontFamily::Name("logo".into()))
}
pub(super) fn icon(points: f32) -> FontId {
    FontId::new(pt(points), FontFamily::Name("icons".into()))
}


/// The system fonts the launcher draws with (Segoe UI, Bahnschrift, Segoe's icons), egui's own
/// where one is missing; with `cjk`, Windows' Chinese fonts (Microsoft YaHei, JhengHei) behind
/// them, for the Chinese texts (Segoe UI has no Han characters). Loaded only then: 20 MB and more.
pub fn fonts(ctx: &egui::Context, cjk: bool) {
    let mut defs = egui::FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    // Mixed: Archivo, the mockup's font (SIL Open Font License, assets/fonts/Archivo-OFL.txt),
    // in the launcher itself, cut to Latin; Segoe UI behind it for what it has no letters for
    // (Cyrillic, some symbols).
    for (name, bytes) in [
        ("archivo", &include_bytes!("../../assets/fonts/Archivo-Regular.ttf")[..]),
        ("archivo-medium", &include_bytes!("../../assets/fonts/Archivo-Medium.ttf")[..]),
        ("archivo-semibold", &include_bytes!("../../assets/fonts/Archivo-SemiBold.ttf")[..]),
        ("archivo-bold", &include_bytes!("../../assets/fonts/Archivo-Bold.ttf")[..]),
        ("archivo-extrabold", &include_bytes!("../../assets/fonts/Archivo-ExtraBold.ttf")[..]),
        ("archivo-black-italic", &include_bytes!("../../assets/fonts/Archivo-BlackItalic.ttf")[..]),
    ] {
        defs.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_static(bytes)));
    }
    let mut load = |name: &str, files: &[&str]| -> bool {
        for f in files {
            if let Ok(bytes) = std::fs::read(dir.join(f)) {
                defs.font_data.insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
                return true;
            }
        }
        false
    };
    let ui = load("segoe", &["segoeui.ttf"]);
    let semi = load("segoe-semibold", &["seguisb.ttf"]);
    let icons = load("icons", &["SegoeIcons.ttf", "segmdl2.ttf"]);
    let emoji = load("emoji", &["seguiemj.ttf"]);
    let mut fallback: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if emoji {
        fallback.insert(0, "emoji".to_owned());
    }
    if ui {
        fallback.insert(0, "segoe".to_owned());
    }
    if cjk {
        for (name, files) in [("jhenghei", ["msjh.ttc", "msjh.ttf"]), ("yahei", ["msyh.ttc", "msyh.ttf"])] {
            if load(name, &files) {
                fallback.insert(0, name.to_owned());
            }
        }
    }
    let with = |first: &[&str]| -> Vec<String> { first.iter().map(|s| (*s).to_owned()).chain(fallback.iter().cloned()).collect() };
    let _ = semi;
    defs.families.insert(FontFamily::Proportional, with(&["archivo"]));
    defs.families.insert(FontFamily::Name("semibold".into()), with(&["archivo-semibold"]));
    defs.families.insert(FontFamily::Name("medium".into()), with(&["archivo-medium"]));
    defs.families.insert(FontFamily::Name("cond".into()), with(&["archivo-bold"]));
    defs.families.insert(FontFamily::Name("head".into()), with(&["archivo-extrabold"]));
    defs.families.insert(FontFamily::Name("bold".into()), with(&["archivo-bold"]));
    defs.families.insert(FontFamily::Name("logo".into()), with(&["archivo-black-italic"]));
    defs.families.insert(FontFamily::Name("icons".into()), if icons { with(&["icons"]) } else { fallback.clone() });
    ctx.set_fonts(defs);
}

/// The dark style: the window's colours on egui's widgets (text fields, lists, scroll bars).
pub fn style(ctx: &egui::Context) {
    // Always the dark look, whatever Windows' own theme (a light Windows made the fields white).
    ctx.set_theme(egui::Theme::Dark);
    ctx.global_style_mut(|s| {
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = c::PAGE;
        v.window_fill = c::CARD;
        v.extreme_bg_color = c::FIELD;
        v.text_edit_bg_color = Some(c::FIELD);
        v.override_text_color = Some(c::TEXT);
        v.selection.bg_fill = c::ACCENT;
        v.selection.stroke = Stroke::new(1.0, c::WHITE);
        v.widgets.inactive.weak_bg_fill = c::FIELD;
        v.widgets.inactive.bg_fill = c::FIELD;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.inactive.corner_radius = CornerRadius::same(8);
        v.widgets.hovered.weak_bg_fill = c::FIELD_HOVER;
        v.widgets.hovered.bg_fill = c::FIELD_HOVER;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.corner_radius = CornerRadius::same(8);
        v.widgets.active.weak_bg_fill = c::FIELD_DOWN;
        v.widgets.active.bg_fill = c::FIELD_DOWN;
        v.widgets.active.bg_stroke = Stroke::new(1.0, c::FOCUS);
        v.widgets.active.corner_radius = CornerRadius::same(8);
        v.widgets.open.weak_bg_fill = c::FIELD;
        v.widgets.open.bg_stroke = Stroke::new(1.0, c::FOCUS);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c::CARD_LINE);
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(12.0, 7.0);
        s.spacing.interact_size = vec2(40.0, 32.0);
        s.text_styles.insert(egui::TextStyle::Body, body());
        s.text_styles.insert(egui::TextStyle::Button, body());
        s.text_styles.insert(egui::TextStyle::Small, small());
    });
}

/// The window's title bar dark, its caption the header's colour (Windows 10 20H1 and later).
pub(super) fn dark_title_bar() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible};
    unsafe extern "system" fn each(hwnd: HWND, _: LPARAM) -> windows_sys::core::BOOL {
        // SAFETY: a window of this thread; attributes of four bytes.
        unsafe {
            if IsWindowVisible(hwnd) != 0 {
                let on: u32 = 1;
                if DwmSetWindowAttribute(hwnd, 20, (&raw const on).cast(), 4) != 0 {
                    DwmSetWindowAttribute(hwnd, 19, (&raw const on).cast(), 4);
                }
                let caption: u32 = 0x001F_080E;
                DwmSetWindowAttribute(hwnd, 35, (&raw const caption).cast(), 4);
            }
        }
        1
    }
    // SAFETY: the windows of this thread, each given to `each`.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(each), 0) };
}

/// The window's icon: the brand kit's app icon, the mark on a charcoal rounded square.
pub fn window_icon() -> egui::IconData {
    const N: usize = 64;
    let mut rgba = vec![0; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let inside = (12..52).contains(&x) && (14..50).contains(&y);
            let mark = inside && (x < 20 || x >= 44 || (y < 36 && ((x as i32 - 20) - (y as i32 - 14) / 2).abs() < 5)
                || (y < 36 && ((44 - x as i32) - (y as i32 - 14) / 2).abs() < 5));
            let colour = if mark { [255, (42 + x * 91 / N) as u8, (145 - x * 84 / N) as u8, 255] } else { [18, 10, 37, 255] };
            rgba[(y * N + x) * 4..(y * N + x) * 4 + 4].copy_from_slice(&colour);
        }
    }
    egui::IconData { rgba, width: N as u32, height: N as u32 }
}
