//! The Map page: the map of Leonida and its points from Open GTA 6 Map ([`atlas`]), ready on
//! first open: tiles that stay sharp at any zoom (wheel, drag, double click), the points in groups
//! with their pins, grouped into bubbles when zoomed out, a card with the description and photo
//! of the one clicked, what was found ticked and counted; plus points the person adds, with
//! chapters, and the test that will link the map to the game.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};

use eframe::egui;
use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};

use crate::mapa::atlas::{self, Asset, Atlas, Loc};
use crate::mapa::icons;
use crate::mapa::map::{self, Map, Point, When};
use crate::mapa::Hub;

/// The sea of the project's day tiles.
const WATER: Color32 = Color32::from_rgb(1, 90, 144);
const WATER_NIGHT: Color32 = Color32::from_rgb(14, 19, 34);
/// The land's bounds in map units, for the first view.
const LAND: Rect = Rect { min: pos2(170.0, 210.0), max: pos2(640.0, 780.0) };
/// The closest zoom: past the sharpest tiles' own size (32 px a unit) only a little.
const MAX_SCALE: f32 = 48.0;
/// Seconds after the map was last dragged that following comes back.
const FOLLOW_AGAIN: f64 = 8.0;
/// The zoom the map goes to around the player: a few streets around them.
const PLAYER_SCALE: f32 = 10.0;
/// Seconds "did you pick it up?" stays unanswered before it counts as picked up.
const ASK_SECONDS: f32 = 10.0;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Sel {
    Loc(String),
    Point(String),
}

type Loaded = (Asset, Option<egui::ColorImage>);

pub struct State {
    pub map: Map,
    loaded: bool,
    pub(super) atlas: Option<Arc<Atlas>>,
    data: Option<mpsc::Receiver<Result<Atlas, String>>>,
    data_error: Option<String>,
    ask: Option<mpsc::Sender<Asset>>,
    got: Option<mpsc::Receiver<Loaded>>,
    pending: HashSet<Asset>,
    textures: HashMap<Asset, (Option<egui::TextureHandle>, u64)>,
    frame: u64,
    center: Pos2,
    scale: f32,
    fit: f32,
    selected: Option<Sel>,
    pinned_route: Option<Sel>,
    adding: bool,
    new_category: String,
    hide_taken: bool,
    search: String,
    only_last_chance: bool,
    hide_later: bool,
    pub before: Option<PathBuf>,
    pub after: Option<PathBuf>,
    changes: Option<Vec<map::FileChange>>,
    /// The map, live: the game's position and counters, from the build's log.
    pub(super) live: Option<crate::mapa::live::Live>,
    follow: bool,
    /// Whether following has brought the map close to the player yet (once each time it starts).
    near_player: bool,
    /// When dragging the map last paused following; it comes back by itself a little later.
    paused_at: Option<f64>,
    /// The item the player stands at, and since when (to ask "did you pick it up?").
    near: Option<(String, std::time::Instant)>,
    /// What the person said no to, and when (not asked again for a while).
    declined: HashMap<String, std::time::Instant>,
    ask_found: Option<String>,
    /// Since when the question is on screen (10 seconds unanswered: it counts as picked up).
    ask_since: Option<std::time::Instant>,
    /// The game the map last saw (a new one closes in on the player again).
    seen_session: u64,
    /// Which way the player last went (map units, length 1).
    heading: Option<Vec2>,
    /// The list to tick what was found before (by collection, as the game's Progress screen).
    checklist: bool,
    /// Draw the path of the last minutes behind the player.
    show_trail: bool,
    check_kind: String,
    check_area: String,
    /// The filters' panel folded away, the map the whole width (as IGN's).
    panel_hidden: bool,
    /// The question "erase every pickup?" is open.
    pub(super) confirm_reset: bool,
}

impl State {
    pub(super) fn asking(&self) -> bool {
        self.ask_found.is_some()
    }
}

impl Default for State {
    fn default() -> Self {
        State {
            map: Map::default(),
            loaded: false,
            atlas: None,
            data: None,
            data_error: None,
            ask: None,
            got: None,
            pending: HashSet::new(),
            textures: HashMap::new(),
            frame: 0,
            center: LAND.center(),
            scale: 0.0,
            fit: 1.0,
            selected: None,
            pinned_route: None,
            adding: false,
            new_category: String::new(),
            hide_taken: false,
            search: String::new(),
            only_last_chance: false,
            hide_later: false,
            before: None,
            after: None,
            changes: None,
            live: None,
            follow: true,
            near_player: false,
            paused_at: None,
            near: None,
            declined: HashMap::new(),
            ask_found: None,
            ask_since: None,
            seen_session: 0,
            heading: None,
            checklist: false,
            show_trail: false,
            check_kind: "card".into(),
            check_area: String::new(),
            panel_hidden: false,
            confirm_reset: false,
        }
    }
}

fn color(category: &str) -> Color32 {
    let h = category.bytes().fold(2166136261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16777619));
    egui::ecolor::Hsva::new((h % 360) as f32 / 360.0, 0.75, 0.95, 1.0).into()
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// An asset's picture, made small enough to keep many on the card.
fn decode(asset: &Asset, bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?;
    // Mixed: tiles keep their full 1024 px (they were halved to 512 here, which was the
    // map's real resolution loss); the texture cache evicts sooner instead. Pins stay small.
    let most = match asset {
        Asset::Tile(..) => 1024,
        Asset::Pin(_) => 128,
    };
    let img = if img.width() > most || img.height() > most { img.resize(most, most, image::imageops::FilterType::Triangle) } else { img };
    // The tiles keep their own colours: a tint over them flattened streets and buildings.
    let mut rgba = img.to_rgba8();
    if let Asset::Tile(night, ..) = asset {
        grade_tile(&mut rgba, *night);
    }
    if matches!(asset, Asset::Tile(..)) {
        // A light unsharp mask: the tiles' art is soft by design and the downscale to the
        // screen softens it further; this gives streets and coast their edge back.
        rgba = image::imageops::unsharpen(&rgba, 1.2, 2);
    }
    match asset {
        Asset::Pin(n) if n == "magazine" => magazine_glyph(&mut rgba),
        Asset::Pin(n) if n == "hidden-package" => package_glyph(&mut rgba),
        Asset::Pin(n) if n == "meteorite" => meteorite_glyph(&mut rgba),
        // Clothes and shoes: a pale pink pin with a black figure, hard to see on the map; a
        // strong pink with the figure in white, as the Mixed pink.
        Asset::Pin(n) if n == "clothing" || n == "footwear" => recolour_pin(&mut rgba, [214, 62, 140], [255, 255, 255]),
        _ => {}
    }
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

/// Mixed phase 3: the project's tiles are washed out — flat sea, pale land. One
/// per-pixel pass at decode (worker thread, once per tile, then cached as a
/// texture): sea pixels deepen toward a richer blue, land gains saturation and
/// a mild contrast curve so coast and streets separate. Night tiles get the
/// same treatment at half strength. ~1M pixels of plain arithmetic per tile.
fn grade_tile(img: &mut image::RgbaImage, night: bool) {
    let k = if night { 0.5 } else { 1.0 };
    for px in img.pixels_mut() {
        let [r, g, b, a] = px.0;
        if a == 0 {
            continue;
        }
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        // Sea: blue clearly dominant (the day sea is rgb(1,90,144) and kin).
        let sea = b > g + 18.0 && g > r + 18.0;
        let (mut r, mut g, mut b) = if sea {
            // Deepen and enrich: darker, a touch more cyan near the coast tones.
            (r * (1.0 - 0.25 * k), g * (1.0 - 0.10 * k), b * (1.0 - 0.04 * k) + 6.0 * k)
        } else {
            // Land: saturation around the mean, then a gentle S-curve.
            let mean = (r + g + b) / 3.0;
            let sat = 1.0 + 0.22 * k;
            let curve = |v: f32| {
                let x = (mean + (v - mean) * sat) / 255.0;
                (x + (x - 0.5) * 0.14 * k * (1.0 - (2.0 * x - 1.0).abs())) * 255.0
            };
            (curve(r), curve(g), curve(b))
        };
        r = r.clamp(0.0, 255.0);
        g = g.clamp(0.0, 255.0);
        b = b.clamp(0.0, 255.0);
        px.0 = [r as u8, g as u8, b as u8, a];
    }
}

/// A pin's own colour (the most common opaque one that is not the black of its edge) and which
/// pixels the outside reaches without crossing it: its edge, not the figure inside.
fn pin_parts(img: &image::RgbaImage) -> Option<([u8; 3], Vec<bool>)> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w < 8 || h < 8 {
        return None;
    }
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    for p in img.pixels() {
        let [r, g, b, a] = p.0;
        if a > 250 && u32::from(r) + u32::from(g) + u32::from(b) > 60 {
            *counts.entry([r / 8, g / 8, b / 8]).or_default() += 1;
        }
    }
    let (&[r, g, b], _) = counts.iter().max_by_key(|e| *e.1)?;
    let fill = [r * 8 + 4, g * 8 + 4, b * 8 + 4];
    let at = |x: i32, y: i32| (y * w + x) as usize;
    let is_fill = |p: [u8; 4]| p[3] > 128 && (0..3).map(|i| (i32::from(p[i]) - i32::from(fill[i])).abs()).sum::<i32>() < 90;
    let mut reached = vec![false; (w * h) as usize];
    let mut queue = std::collections::VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x as u32, y as u32).0[3] < 128 {
                reached[at(x, y)] = true;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if (0..w).contains(&nx) && (0..h).contains(&ny) && !reached[at(nx, ny)] && !is_fill(img.get_pixel(nx as u32, ny as u32).0) {
                reached[at(nx, ny)] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    Some((fill, reached))
}

/// The pin with its figure taken away (in `fill`, or its own colour), and where the figure was:
/// its middle. For the pins whose figure says nothing or looks like something else.
fn blank_pin(img: &mut image::RgbaImage, fill: Option<[u8; 3]>) -> Option<(f32, f32)> {
    let (own, reached) = pin_parts(img)?;
    let (w, h) = (img.width() as i32, img.height() as i32);
    let fill = fill.unwrap_or(own);
    let mut sum = (0.0, 0.0, 0.0);
    for y in 0..h {
        for x in 0..w {
            if !reached[(y * w + x) as usize] {
                sum = (sum.0 + x as f32, sum.1 + y as f32, sum.2 + 1.0);
                img.put_pixel(x as u32, y as u32, image::Rgba([fill[0], fill[1], fill[2], 255]));
            }
        }
    }
    (sum.2 > 0.0).then(|| (sum.0 / sum.2, sum.1 / sum.2))
}

fn put(img: &mut image::RgbaImage, x: i32, y: i32, c: [u8; 3]) {
    if x >= 0 && y >= 0 && (x as u32) < img.width() && (y as u32) < img.height() {
        img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], 255]));
    }
}

/// The magazines' pin showed a "V": a small magazine instead (a white page, its edge and title
/// band dark, three lines of text).
fn magazine_glyph(img: &mut image::RgbaImage) {
    let Some((cx, cy)) = blank_pin(img, None) else { return };
    let w = img.width() as f32;
    let (pw, ph) = (w * 0.36, w * 0.46);
    let (px0, py0) = (cx - pw / 2.0, cy - ph / 2.0);
    let edge = (w / 28.0).max(1.0);
    for y in 0..img.height() as i32 {
        for x in 0..img.width() as i32 {
            let (fx, fy) = (x as f32, y as f32);
            if fx < px0 || fx >= px0 + pw || fy < py0 || fy >= py0 + ph {
                continue;
            }
            let border = fx < px0 + edge || fx >= px0 + pw - edge || fy < py0 + edge || fy >= py0 + ph - edge;
            let band = fy < py0 + ph * 0.28;
            let line = [0.5, 0.66, 0.82].iter().any(|f| (fy - (py0 + ph * f)).abs() < edge / 2.0 + 0.5) && fx > px0 + pw * 0.2 && fx < px0 + pw * 0.8;
            put(img, x, y, if border || band || line { [22, 28, 48] } else { [250, 250, 252] });
        }
    }
}

/// The hidden packages' pin showed a chest (as the treasures'): a parcel instead, brown with a
/// lighter tape across it.
fn package_glyph(img: &mut image::RgbaImage) {
    let Some((cx, cy)) = blank_pin(img, Some([46, 52, 78])) else { return };
    let w = img.width() as f32;
    let (bw, bh) = (w * 0.50, w * 0.40);
    let (x0, y0) = (cx - bw / 2.0, cy - bh / 2.0);
    let edge = (w / 28.0).max(1.0);
    for y in 0..img.height() as i32 {
        for x in 0..img.width() as i32 {
            let (fx, fy) = (x as f32, y as f32);
            if fx < x0 || fx >= x0 + bw || fy < y0 || fy >= y0 + bh {
                continue;
            }
            let border = fx < x0 + edge || fx >= x0 + bw - edge || fy < y0 + edge || fy >= y0 + bh - edge;
            let lid = (fy - (y0 + bh * 0.3)).abs() < edge / 2.0 + 0.4;
            let tape = (fx - cx).abs() < bw * 0.09;
            let c = if border || lid { [74, 46, 24] } else if tape { [236, 206, 150] } else { [196, 134, 72] };
            put(img, x, y, c);
        }
    }
}

/// The meteorites' pin was a rock with no pin around it: on a pin as the others, purple, a grey
/// rock falling with an orange tail.
fn meteorite_glyph(img: &mut image::RgbaImage) {
    let Some((cx, cy)) = blank_pin(img, Some([88, 46, 132])) else { return };
    let w = img.width() as f32;
    let r = w * 0.15;
    let (rx, ry) = (cx + w * 0.08, cy + w * 0.07);
    for y in 0..img.height() as i32 {
        for x in 0..img.width() as i32 {
            let (fx, fy) = (x as f32, y as f32);
            // The tail: a band toward the top left, hot at the rock, fading away from it.
            let (dx, dy) = (rx - fx, ry - fy);
            let along = (dx + dy) / std::f32::consts::SQRT_2;
            let across = (dx - dy).abs() / std::f32::consts::SQRT_2;
            if along > 0.0 && along < w * 0.36 && across < r * (1.0 - along / (w * 0.42)) {
                let t = along / (w * 0.36);
                let c = [255, (170.0 + 60.0 * t) as u8, (60.0 + 120.0 * t) as u8];
                put(img, x, y, c);
            }
            let d = ((fx - rx).powi(2) + (fy - ry).powi(2)).sqrt();
            if d < r {
                let c = if d > r - (w / 28.0).max(1.0) { [40, 36, 44] } else if (fx - rx + r * 0.3).hypot(fy - ry + r * 0.3) < r * 0.3 { [190, 186, 192] } else { [140, 134, 142] };
                put(img, x, y, c);
            }
        }
    }
}

/// The pin in `new_fill`, its figure in `glyph`: the pin's colour and the figure are told apart
/// as [`magazine_glyph`] does, and each pixel between the two keeps its share of each.
fn recolour_pin(img: &mut image::RgbaImage, new_fill: [u8; 3], glyph: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    for p in img.pixels() {
        let [r, g, b, a] = p.0;
        if a > 250 && u32::from(r) + u32::from(g) + u32::from(b) > 300 {
            *counts.entry([r / 8, g / 8, b / 8]).or_default() += 1;
        }
    }
    let Some((&[r, g, b], _)) = counts.iter().max_by_key(|e| *e.1) else { return };
    let fill = [r * 8 + 4, g * 8 + 4, b * 8 + 4];
    let luma = |c: [u8; 3]| 0.3 * f32::from(c[0]) + 0.59 * f32::from(c[1]) + 0.11 * f32::from(c[2]);
    let at = |x: i32, y: i32| (y * w + x) as usize;
    let is_fill = |p: [u8; 4]| p[3] > 128 && (0..3).map(|i| (i32::from(p[i]) - i32::from(fill[i])).abs()).sum::<i32>() < 90;
    let mut reached = vec![false; (w * h) as usize];
    let mut queue = std::collections::VecDeque::new();
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x as u32, y as u32).0[3] < 128 {
                reached[at(x, y)] = true;
                queue.push_back((x, y));
            }
        }
    }
    while let Some((x, y)) = queue.pop_front() {
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            if (0..w).contains(&nx) && (0..h).contains(&ny) && !reached[at(nx, ny)] && !is_fill(img.get_pixel(nx as u32, ny as u32).0) {
                reached[at(nx, ny)] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    let top = luma(fill).max(1.0);
    for y in 0..h {
        for x in 0..w {
            if reached[at(x, y)] {
                continue;
            }
            let p = img.get_pixel(x as u32, y as u32).0;
            let t = (luma([p[0], p[1], p[2]]) / top).clamp(0.0, 1.0);
            let c: [u8; 3] = std::array::from_fn(|i| (f32::from(glyph[i]) + (f32::from(new_fill[i]) - f32::from(glyph[i])) * t).round() as u8);
            img.put_pixel(x as u32, y as u32, image::Rgba([c[0], c[1], c[2], p[3]]));
        }
    }
}

/// Something drawn at a place on the map, for clicks and the tooltip.
#[derive(Clone)]
enum Mark {
    Loc(usize),
    Point(usize),
    /// Several points close together: where, and how many.
    Bubble(Pos2, usize),
}

impl Hub {
    fn save_map(&mut self) {
        if let Err(e) = map::save(&self.mapv.map) {
            self.say(false, trf!("Não deu para salvar o mapa: {e}", "Could not save the map: {e}"));
        }
    }

    /// The marks read from disk, and the map's points fetched when `want` (or once anything was
    /// ever found, for the achievements); what came back taken in.
    pub(crate) fn ensure_map_data(&mut self, ctx: &egui::Context, want: bool) {
        if !self.mapv.loaded {
            self.mapv.map = map::load();
            self.mapv.loaded = true;
        }
        let want = want || !self.mapv.map.taken.is_empty()
            || self.save_truth.as_ref().is_some_and(|s| !s.taken.is_empty());
        if want && self.mapv.atlas.is_none() && self.mapv.data.is_none() && self.mapv.data_error.is_none() {
            self.fetch_data(ctx, false);
        }
        if let Some(rx) = &self.mapv.data
            && let Ok(got) = rx.try_recv()
        {
            self.mapv.data = None;
            match got {
                Ok(a) => {
                    // What was ticked on an Open GTA 6 Map point moves to the exact point.
                    let mut changed = false;
                    for (old, new) in &a.moved {
                        if self.mapv.map.taken.remove(old) {
                            self.mapv.map.taken.insert(new.clone());
                            changed = true;
                        }
                        if self.mapv.map.wrong.remove(old) {
                            changed = true;
                        }
                    }
                    if changed {
                        self.save_map();
                    }
                    let mut a = a;
                    for l in &mut a.locs {
                        if let Some(&(x, y)) = self.mapv.map.fixed.get(&l.id) {
                            (l.x, l.y) = (x, y);
                        }
                    }
                    if !self.mapv.map.defaults_set {
                        self.mapv.map.hidden.extend(a.kinds.iter().filter(|k| !map::shown_at_first(&k.key, &k.group)).map(|k| k.key.clone()));
                        self.mapv.map.defaults_set = true;
                        let _ = map::save(&self.mapv.map);
                    }
                    self.mapv.atlas = Some(Arc::new(a));
                }
                Err(e) => self.mapv.data_error = Some(e),
            }
        }
        // The atlas may have just landed (or been replaced): the save's
        // pins are rematched against it, once, not per frame.
        self.sync_save_pins();
    }

    pub(crate) fn map_atlas(&self) -> Option<Arc<Atlas>> {
        self.mapv.atlas.clone()
    }

    pub(crate) fn map_loading(&self) -> bool {
        self.mapv.data.is_some()
    }

    pub(crate) fn map_error(&self) -> Option<&str> {
        self.mapv.data_error.as_deref()
    }

    /// The map's data fetched in the background: the copy kept, else (or `fresh`) the site's.
    fn fetch_data(&mut self, ctx: &egui::Context, fresh: bool) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let got = if fresh { None } else { atlas::cached() };
            let got = match got {
                Some(a) => Ok(a),
                None => atlas::download().map_err(|e| format!("{e:#}")),
            };
            let _ = tx.send(got);
            ctx.request_repaint();
        });
        self.mapv.data = Some(rx);
        self.mapv.data_error = None;
    }

    /// Workers that fetch and decode tiles, pins and photos, so the window never waits on them.
    fn start_workers(&mut self, ctx: &egui::Context) {
        let (ask, asked) = mpsc::channel::<Asset>();
        let (give, got) = mpsc::channel::<Loaded>();
        let asked = Arc::new(Mutex::new(asked));
        for _ in 0..6 {
            let asked = Arc::clone(&asked);
            let give = give.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let Ok(asset) = asked.lock().map_err(|_| ()).and_then(|r| r.recv().map_err(|_| ())) else { return };
                    let image = asset.bytes().and_then(|b| decode(&asset, &b));
                    if give.send((asset, image)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
        }
        self.mapv.ask = Some(ask);
        self.mapv.got = Some(got);
    }

    pub(super) fn take_loaded(&mut self, ctx: &egui::Context) {
        let mut done = Vec::new();
        if let Some(got) = &self.mapv.got {
            while let Ok(x) = got.try_recv() {
                done.push(x);
            }
        }
        let frame = self.mapv.frame;
        for (asset, image) in done {
            self.mapv.pending.remove(&asset);
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            let tex = image.map(|i| ctx.load_texture(format!("mapa-{asset:?}"), i, options));
            self.mapv.textures.insert(asset, (tex, frame));
        }
        // Tiles not drawn for a while go, so the card's memory stays small.
        if self.mapv.textures.len() > 240 {
            self.mapv.textures.retain(|a, (_, used)| !matches!(a, Asset::Tile(..)) || *used + 10 > frame);
        }
    }

    /// The asset's texture when it is ready; asked for when it is not.
    fn texture(&mut self, asset: &Asset) -> Option<egui::TextureHandle> {
        let frame = self.mapv.frame;
        if let Some((tex, used)) = self.mapv.textures.get_mut(asset) {
            *used = frame;
            return tex.clone();
        }
        if self.mapv.pending.insert(asset.clone())
            && let Some(ask) = &self.mapv.ask
        {
            let _ = ask.send(asset.clone());
        }
        None
    }

    /// The texture only if it is already there (for a coarser tile under a missing one).
    fn texture_if_ready(&mut self, asset: &Asset) -> Option<egui::TextureHandle> {
        let frame = self.mapv.frame;
        let (tex, used) = self.mapv.textures.get_mut(asset)?;
        *used = frame;
        tex.clone()
    }

    fn loc_shown(&self, a: &Atlas, l: &Loc) -> bool {
        let m = &self.mapv.map;
        !m.hidden.contains(&l.kind)
            && !(m.hide_taken && self.is_taken(&l.id))
            && !(m.standard && l.ultimate)
            && !m.wrong.contains(&l.id)
            && !(m.only_checked && l.community)
            && a.kind(&l.kind).is_some()
    }

    fn point_shown(&self, p: &Point) -> bool {
        let m = &self.mapv.map;
        let when = p.when(m.chapter);
        !m.hidden.contains(&format!("meus:{}", p.category))
            && !(m.hide_taken && m.taken.contains(&p.id))
            && !(self.mapv.only_last_chance && when != When::LastChance)
            && !(self.mapv.hide_later && when == When::Later)
            // Chapters are left out for now: nothing sets these filters.
    }

    pub(crate) fn page_map(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.ensure_map_data(&ctx, true);
        if self.mapv.ask.is_none() {
            self.start_workers(&ctx);
        }
        self.mapv.frame += 1;
        self.take_loaded(&ctx);
        if self.mapv.live.is_none() {
            self.mapv.live = Some(crate::mapa::live::Live::start(None, ctx.clone()));
        }
        self.live_rises();

        if let Some(e) = self.mapv.data_error.clone() {
            ui.horizontal(|ui| {
                ui.colored_label(Color32::from_rgb(220, 90, 80), trf!("Não deu para baixar os pontos: {e}", "Could not download the points: {e}"));
                if ui.button(tr!("Tentar de novo", "Try again")).clicked() {
                    self.fetch_data(&ctx, true);
                }
            });
        }

        let height = ui.available_height().max(1.0);
        let sidebar = (ui.available_width() * 0.25).clamp(235.0, 290.0);
        let folded = self.mapv.map.panel_hidden;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if !folded {
                egui::Frame::new()
                    .fill(Color32::from_rgb(20, 12, 34))
                    .inner_margin(egui::Margin { left: 14, right: 12, top: 12, bottom: 10 })
                    .show(ui, |ui| {
                        // The frame sits in a horizontal row: its contents go top to bottom.
                        ui.vertical(|ui| {
                            ui.set_width((sidebar - 26.0).max(160.0));
                            ui.set_height((height - 22.0).max(1.0));
                            egui::ScrollArea::vertical().id_salt("filtros-mapa").auto_shrink([false, false]).show(ui, |ui| {
                                ui.set_width((ui.available_width() - 8.0).max(1.0));
                                self.side_panel(ui);
                            });
                        });
                    });
            }
            let width = ui.available_width().max(1.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click_and_drag());
            self.map_canvas(ui, rect, resp);
        });
    }

    fn to_screen(&self, rect: Rect, u: Pos2) -> Pos2 {
        rect.center() + (u - self.mapv.center) * self.mapv.scale
    }

    fn to_units(&self, rect: Rect, s: Pos2) -> Pos2 {
        self.mapv.center + (s - rect.center()) / self.mapv.scale
    }

    fn zoom_at(&mut self, rect: Rect, at: Pos2, by: f32) {
        let u = self.to_units(rect, at);
        self.mapv.scale = (self.mapv.scale * by).clamp(self.mapv.fit * 0.5, MAX_SCALE);
        self.mapv.center = u - (at - rect.center()) / self.mapv.scale;
    }

    fn go_to(&mut self, u: Pos2) {
        self.mapv.center = u;
        self.mapv.scale = self.mapv.scale.max(10.0);
    }

    fn map_canvas(&mut self, ui: &mut egui::Ui, rect: Rect, resp: egui::Response) {
        self.mapv.fit = (rect.width() / LAND.width()).min(rect.height() / LAND.height()) * 0.97;
        if self.mapv.scale <= 0.0 {
            self.mapv.scale = self.mapv.fit;
            self.mapv.center = LAND.center();
        }
        // Moving and zooming.
        if resp.dragged() {
            self.mapv.center -= resp.drag_delta() / self.mapv.scale;
        }
        if resp.hovered()
            && let Some(at) = resp.hover_pos()
        {
            let (scroll, pinch, plus, minus) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals), i.key_pressed(egui::Key::Minus)));
            let mut by = pinch * (scroll * 0.0025).exp();
            if plus {
                by *= 1.5;
            }
            if minus {
                by /= 1.5;
            }
            if (by - 1.0).abs() > 1e-4 {
                self.zoom_at(rect, at, by);
            }
        }
        if resp.double_clicked()
            && let Some(at) = resp.interact_pointer_pos()
        {
            self.zoom_at(rect, at, 2.0);
        }
        let painter = ui.painter_at(rect);
        let water = if self.mapv.map.night_map { WATER_NIGHT } else { WATER };
        painter.rect_filled(rect, 0.0, water);
        self.draw_tiles(&painter, rect);
        draw_depth(&painter, rect, self.mapv.map.night_map);
        self.draw_pinned_route(&painter, rect);
        let marks = self.draw_marks(ui, &painter, rect);
        self.draw_player(ui, &painter, rect, resp.dragged());

        // Clicks and the tooltip: the nearest thing drawn under the pointer.
        let near = |p: Option<Pos2>| -> Option<Mark> {
            let p = p?;
            marks.iter().filter(|(at, _)| at.distance(p) < 22.0).min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p))).map(|(_, m)| m.clone())
        };
        let hover = near(resp.hover_pos());
        let clicked = resp.clicked() && !resp.double_clicked();
        if clicked {
            match near(resp.interact_pointer_pos()) {
                Some(Mark::Bubble(at, _)) => self.zoom_at(rect, at, 2.5),
                Some(Mark::Loc(i)) => {
                    if let Some(a) = &self.mapv.atlas {
                        self.mapv.selected = Some(Sel::Loc(a.locs[i].id.clone()));
                    }
                }
                Some(Mark::Point(i)) => self.mapv.selected = Some(Sel::Point(self.mapv.map.points[i].id.clone())),
                None => {
                    if self.mapv.adding
                        && let Some(at) = resp.interact_pointer_pos()
                    {
                        let u = self.to_units(rect, at);
                        if (0.0..1024.0).contains(&u.x) && (0.0..1024.0).contains(&u.y) {
                            self.add_point(u);
                        }
                    } else {
                        self.mapv.selected = None;
                    }
                }
            }
        }
        if let Some(m) = hover {
            let text = match m {
                Mark::Bubble(_, n) => trf!("{n} locais aqui: clique para aproximar", "{n} places here: click to zoom in"),
                Mark::Loc(i) => self.mapv.atlas.as_ref().map(|a| {
                    let l = &a.locs[i];
                    if l.what.is_empty() { crate::mapa::tradu::name(&l.name) } else { format!("{}\n{}", crate::mapa::tradu::name(&l.name), crate::mapa::achievements::type_name(&l.what)) }
                }).unwrap_or_default(),
                Mark::Point(i) => self.mapv.map.points[i].name.clone(),
            };
            resp.clone().on_hover_text_at_pointer(text);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        self.floating_top_left(ui, rect);
        self.map_buttons(ui, rect);
        self.reset_window(ui.ctx());
        self.card(ui, rect);
        self.checklist_window(ui.ctx());
        // The credit CC BY 4.0 asks for, always in sight.
        let credit = tr!("Mapa e pontos: Open GTA 6 Map (fbritoferreira), CC BY 4.0 · colecionáveis: GTAVIMap (jeanropke)", "Map and points: Open GTA 6 Map (fbritoferreira), CC BY 4.0 · collectibles: GTAVIMap (jeanropke)");
        let at = Rect::from_min_max(rect.right_bottom() - vec2(640.0, 22.0), rect.right_bottom() - vec2(6.0, 4.0));
        let link = ui.put(at, egui::Label::new(egui::RichText::new(credit).small().color(Color32::WHITE).background_color(Color32::from_black_alpha(150))).sense(egui::Sense::click()));
        if link.on_hover_text(atlas::REPO).clicked() {
            crate::mapa::util::open(atlas::REPO);
        }
        if self.mapv.data.is_none() && self.mapv.atlas.is_none() && self.mapv.data_error.is_none() {
            ui.ctx().request_repaint();
        }
        if self.mapv.map.points.iter().any(|p| p.when(self.mapv.map.chapter) == When::LastChance && !self.mapv.map.taken.contains(&p.id)) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
    }

    /// "Erase every pickup?": the list of what was found is kept in a copy first, then emptied,
    /// with the achievements reached.
    pub(super) fn reset_window(&mut self, ctx: &egui::Context) {
        if !self.mapv.confirm_reset {
            return;
        }
        let n = self.mapv.map.taken.len();
        let mut open = true;
        let mut done = false;
        egui::Window::new(tr!("Zerar coletas e conquistas", "Reset pickups and achievements"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.label(egui::RichText::new(trf!("Isso vai remover os {} itens marcados à mão no mapa.", "This removes the {} items ticked by hand on the map.", n)).strong());
                if self.save_truth.is_some() {
                    ui.label(tr!(
                        "O que o save do jogo diz que você pegou continua marcado pin a pin (e as conquistas de coleção voltam pelo save) — zerar aqui não apaga o save.",
                        "What the game's save says you picked up stays ticked pin by pin (and collection achievements come back from the save) — resetting here does not erase the save."
                    ));
                }
                ui.label(tr!(
                    "As conquistas da Mixed também voltam a zero. Uma cópia da lista fica guardada na pasta do mapa (pegos-copia-…txt).",
                    "The Mixed achievements go back to zero too. A copy of the list is kept in the map folder (pegos-copia-…txt)."
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let erase = egui::Button::new(egui::RichText::new(tr!("Zerar tudo", "Reset everything")).strong().color(Color32::WHITE)).fill(Color32::from_rgb(190, 50, 60));
                    if ui.add(erase).clicked() {
                        done = true;
                    }
                    if ui.button(tr!("Cancelar", "Cancel")).clicked() {
                        self.mapv.confirm_reset = false;
                    }
                });
            });
        if !open {
            self.mapv.confirm_reset = false;
        }
        if done {
            let d = map::dir();
            let copy = d.join(format!("pegos-copia-{}.txt", crate::mapa::achievements::today()));
            let list: Vec<&str> = self.mapv.map.taken.iter().map(String::as_str).collect();
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(&copy, list.join("\r\n"));
            self.mapv.map.taken.clear();
            self.save_map();
            self.unlocked.clear();
            let _ = crate::mapa::achievements::save(&self.unlocked);
            self.mapv.confirm_reset = false;
            self.say(true, trf!("Coletas zeradas ({} itens). Cópia em {}", "Pickups reset ({} items). Copy in {}", n, copy.display()));
        }
    }

    /// The line above the map: whether the game is being followed, and its counters.
    fn live_bar(&mut self, ui: &mut egui::Ui) {
        let Some(live) = &self.mapv.live else { return };
        let snap = live.snapshot();
        ui.horizontal_wrapped(|ui| {
            match snap.pos {
                Some((_, ago)) if ago < 15.0 => {
                    ui.colored_label(Color32::from_rgb(60, 220, 200), tr!("● Ao vivo: seguindo o jogo", "● Live: following the game"));
                }
                _ => {
                    let text = match &snap.file {
                        Some(_) => tr!("○ Esperando o jogo (clique em JOGAR e entre no mundo)", "○ Waiting for the game (click PLAY and get into the world)"),
                        None => tr!("○ O jogo ainda não foi aberto por aqui (play.log)", "○ The game was not started from here yet (play.log)"),
                    };
                    ui.weak(text);
                }
            }
            if let Some(f) = &snap.file {
                ui.weak("ⓘ").on_hover_text(f.display().to_string());
            }
            if ui.checkbox(&mut self.mapv.follow, tr!("Seguir o jogador", "Follow the player")).changed() {
                self.mapv.paused_at = None;
            }
            if snap.pos.is_some() && ui.small_button(tr!("📍 Ir até mim", "📍 Go to me")).clicked() {
                self.mapv.follow = true;
                self.mapv.near_player = false;
            }
            ui.checkbox(&mut self.mapv.show_trail, tr!("Mostrar o caminho", "Show the path"));
            for (name, v) in &snap.stats {
                let total = match name.as_str() {
                    "HERO_STAT_2" => Some((628.0, tr!("colecionáveis", "collectibles"))),
                    "HERO_STAT_4" => Some((80.0, tr!("carros de coleção", "collection cars"))),
                    _ => None,
                };
                if let Some((t, what)) = total {
                    ui.separator();
                    ui.label(format!("{} {}/{}", what, (v * t / 100.0).round() as u32, t as u32)).on_hover_text(tr!("Contador do próprio jogo", "The game's own counter"));
                }
            }
            if let Some((_, pct)) = snap.achievements.iter().find(|(id, _)| id == "30") {
                ui.separator();
                ui.label(trf!("escaneamentos WAiNK {}/89", "WAiNK scans {}/89", (f64::from(*pct) * 0.89).round() as u32)).on_hover_text(tr!("Da conquista do jogo (aproximado)", "From the game's achievement (approximate)"));
            }
        });
        // What the game counts and the map has not ticked: found before the map was following.
        let Some(a) = self.mapv.atlas.clone() else { return };
        let ticked = |kind: &str| a.locs.iter().filter(|l| l.kind == kind && self.is_taken(&l.id)).count() as u32;
        let mut missing = Vec::new();
        if let Some((_, pct)) = snap.achievements.iter().find(|(id, _)| id == "30") {
            let game = (f64::from(*pct) * 0.89).round() as u32;
            if game > ticked("waink") {
                missing.push(("waink", game - ticked("waink"), tr!("escaneamentos WAiNK", "WAiNK scans")));
            }
        }
        if let Some((_, v)) = snap.stats.iter().find(|(n, _)| n == "HERO_STAT_4") {
            let game = (v * 0.8).round() as u32;
            let cars = a.locs.iter().filter(|l| l.kind == "vehicle" && l.what == "Standout vehicle" && self.is_taken(&l.id)).count() as u32;
            if game > cars {
                missing.push(("vehicle", game - cars, tr!("carros de coleção", "collection cars")));
            }
        }
        for (kind, n, what) in missing {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::from_rgb(240, 180, 60), trf!("⚠ O jogo conta {} {} que o mapa não tem marcados (pegos antes de usar o mapa).", "⚠ The game counts {} {} the map has not ticked (found before using the map).", n, what));
                if ui.small_button(tr!("Marcar pela lista", "Tick from the list")).clicked() {
                    self.mapv.check_kind = kind.into();
                    self.mapv.checklist = true;
                }
            });
        }
    }

    /// The list to tick what was found before using the map: one kind, its collections (as the
    /// game's Progress screen shows them), a box per item; or a whole region at once.
    fn checklist_window(&mut self, ctx: &egui::Context) {
        if !self.mapv.checklist {
            return;
        }
        let Some(a) = self.mapv.atlas.clone() else { return };
        let mut open = true;
        let mut changed = false;
        egui::Window::new(tr!("Marcar o que já peguei", "Tick what I found")).open(&mut open).default_size(vec2(460.0, 560.0)).show(ctx, |ui| {
            ui.weak(if self.save_truth.is_some() {
                tr!(
                    "O save do jogo já marca pin a pin o que você pegou. Esta lista é só correção manual por cima — desmarcar aqui não apaga o que o save diz.",
                    "The game's save already ticks pin by pin what you picked up. This list is only a manual correction on top — unticking here does not erase what the save says."
                )
            } else {
                tr!(
                    "Abra no jogo Pausa → Progresso → Coleções e marque aqui o que aparece como encontrado. Sem save legível, o mapa marca por proximidade enquanto você joga.",
                    "In the game open Pause → Progress → Collections and tick here what shows as found. With no readable save, the map ticks by proximity while you play."
                )
            });
            let kinds: Vec<_> = a.kinds.iter().filter(|k| k.found && a.locs.iter().any(|l| l.kind == k.key)).collect();
            egui::ComboBox::from_id_salt("lista-tipo")
                .selected_text(kinds.iter().find(|k| k.key == self.mapv.check_kind).map(|k| format!("{} {}", k.icon, crate::mapa::achievements::kind_name(&k.key, &k.name))).unwrap_or_default())
                .show_ui(ui, |ui| {
                    for k in &kinds {
                        ui.selectable_value(&mut self.mapv.check_kind, k.key.clone(), format!("{} {}", k.icon, crate::mapa::achievements::kind_name(&k.key, &k.name)));
                    }
                });
            let kind = self.mapv.check_kind.clone();
            let mut groups: std::collections::BTreeMap<String, Vec<&Loc>> = Default::default();
            for l in a.locs.iter().filter(|l| l.kind == kind) {
                groups.entry(if l.what.is_empty() { tr!("Outros", "Others").to_string() } else { crate::mapa::achievements::type_name(&l.what) }).or_default().push(l);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr!("Região inteira:", "Whole region:"));
                let mut areas: Vec<String> = a.locs.iter().filter(|l| l.kind == kind && !l.area.is_empty()).map(|l| l.area.clone()).collect();
                areas.sort();
                areas.dedup();
                egui::ComboBox::from_id_salt("lista-area").selected_text(if self.mapv.check_area.is_empty() { tr!("escolha…", "choose…").to_string() } else { self.mapv.check_area.clone() }).show_ui(ui, |ui| {
                    for ar in &areas {
                        ui.selectable_value(&mut self.mapv.check_area, ar.clone(), ar);
                    }
                });
                if ui.add_enabled(!self.mapv.check_area.is_empty(), egui::Button::new(tr!("Marcar tudo de lá", "Tick all there"))).clicked() {
                    for l in a.locs.iter().filter(|l| l.kind == kind && l.area == self.mapv.check_area) {
                        changed |= self.mapv.map.taken.insert(l.id.clone());
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for (g, mut items) in groups {
                    items.sort_by(|x, y| x.name.cmp(&y.name));
                    let found = items.iter().filter(|l| self.is_taken(&l.id)).count();
                    egui::CollapsingHeader::new(format!("{g}   {found}/{}", items.len())).id_salt(&g).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(tr!("Marcar todos", "Tick all")).clicked() {
                                for l in &items {
                                    changed |= self.mapv.map.taken.insert(l.id.clone());
                                }
                            }
                            if ui.small_button(tr!("Desmarcar todos", "Untick all")).clicked() {
                                for l in &items {
                                    changed |= self.mapv.map.taken.remove(&l.id);
                                }
                            }
                        });
                        for l in items {
                            let by_save = self.save_pins.contains(&l.id);
                            let mut on = by_save || self.mapv.map.taken.contains(&l.id);
                            let label = if l.area.is_empty() { crate::mapa::tradu::name(&l.name) } else { format!("{}  ·  {}", crate::mapa::tradu::name(&l.name), l.area) };
                            let label = if by_save { format!("{label}  ·  {}", tr!("pelo save", "from the save")) } else { label };
                            // Locked: unticking the manual mark would not
                            // un-take what the save says, so it is not offered.
                            if ui.add_enabled(!by_save, egui::Checkbox::new(&mut on, label)).changed() {
                                changed = true;
                                if on {
                                    self.mapv.map.taken.insert(l.id.clone());
                                } else {
                                    self.mapv.map.taken.remove(&l.id);
                                }
                            }
                        }
                    });
                }
            });
        });
        if changed {
            self.save_map();
        }
        self.mapv.checklist = open;
    }

    /// The counters that went up: the nearest item of their kind on the path just walked, ticked.
    ///
    /// Proximity fallback only: with a readable save the save is the truth
    /// (pin by pin, see [`super::savepins`]) and counters tick nothing —
    /// the rises are still drained, so they cannot apply stale if the save
    /// later becomes unreadable.
    pub(super) fn live_rises(&mut self) {
        let Some(live) = &self.mapv.live else { return };
        let (rises, trail) = live.take_rises();
        if rises.is_empty() || self.save_truth.is_some() {
            return;
        }
        let Some(a) = self.mapv.atlas.clone() else { return };
        for r in rises {
            let kind = match &r {
                // (HERO_STAT_2 is not the cards: in the 15 December test two cards and two
                // magazines were picked with no rise of it, and it rose where no card was.)
                crate::mapa::live::Rise::Stat(n, _) if n == "HERO_STAT_4" => "vehicle",
                crate::mapa::live::Rise::Achievement(id, _) if id == "30" => "waink",
                _ => continue,
            };
            let best = a
                .locs
                .iter()
                .filter(|l| l.kind == kind && !self.is_taken(&l.id) && !self.mapv.map.wrong.contains(&l.id))
                .filter_map(|l| {
                    let p = pos2(l.x, l.y);
                    let d = trail.iter().map(|t| t.distance(p)).fold(f32::INFINITY, f32::min);
                    // A WAiNK scan is a photo, often taken from across the street or the water.
                    (d < if kind == "waink" { 6.0 } else { 2.5 }).then_some((d, l))
                })
                .min_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((_, l)) = best {
                let (id, name) = (l.id.clone(), l.name.clone());
                if self.mapv.map.taken.insert(id) {
                    self.record_pickup();
                }
                self.save_map();
                self.say(true, trf!("Marcado sozinho: {name}", "Ticked by itself: {name}"));
            }
        }
    }

    /// The player on the map: the path of the last minutes and a dot; the map follows it.
    fn draw_player(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, dragged: bool) {
        let Some(live) = &self.mapv.live else { return };
        let snap = live.snapshot();
        let Some((p, ago)) = snap.pos else { return };
        if ago > 120.0 {
            return;
        }
        let now = ui.input(|i| i.time);
        // A new game: follow again and close in on the player, whatever was done before.
        if snap.session != self.mapv.seen_session {
            self.mapv.seen_session = snap.session;
            self.mapv.follow = true;
            self.mapv.paused_at = None;
            self.mapv.near_player = false;
            self.mapv.heading = None;
        }
        if dragged && self.mapv.follow {
            self.mapv.follow = false;
            self.mapv.paused_at = Some(now);
        } else if dragged && self.mapv.paused_at.is_some() {
            self.mapv.paused_at = Some(now);
        }
        // A look around pauses following; 8 seconds without moving the map and it follows again,
        // at the zoom chosen. Unticked by hand, it stays off.
        if let Some(t) = self.mapv.paused_at
            && now - t > FOLLOW_AGAIN
        {
            self.mapv.paused_at = None;
            self.mapv.follow = true;
            self.mapv.near_player = true;
        }
        if !self.mapv.follow {
            self.mapv.near_player = false;
        }
        if self.mapv.follow && ago < 15.0 {
            self.mapv.center = p;
            // Close in on the player's area when following starts; after that the zoom is theirs.
            if !self.mapv.near_player {
                self.mapv.scale = self.mapv.scale.max(PLAYER_SCALE);
                self.mapv.near_player = true;
            }
        }
        let pts: Vec<Pos2> = snap.trail.iter().map(|t| self.to_screen(rect, *t)).collect();
        if self.mapv.show_trail && pts.len() > 1 {
            painter.add(egui::Shape::line(pts, egui::Stroke::new(3.0, Color32::from_rgba_unmultiplied(60, 220, 200, 140))));
        }
        let s = self.to_screen(rect, p);
        let pulse = (ui.input(|i| i.time) as f32 * 3.0).sin() * 0.5 + 0.5;
        painter.circle_filled(s, 10.0 + 6.0 * pulse, Color32::from_rgba_unmultiplied(60, 220, 200, 50));
        // Which way they go: from the last point at least 3 m back.
        if let Some(back) = snap.trail.iter().rev().find(|t| t.distance(p) > 3.0 / 32.0) {
            self.mapv.heading = Some((p - *back).normalized());
        }
        if let Some(d) = self.mapv.heading {
            let n = vec2(-d.y, d.x);
            let tip = s + d * 19.0;
            let base = s + d * 10.0;
            painter.add(egui::Shape::convex_polygon(vec![tip, base + n * 6.5, base - n * 6.5], Color32::from_rgb(60, 220, 200), egui::Stroke::new(1.5, Color32::WHITE)));
        }
        painter.circle(s, 7.0, Color32::from_rgb(60, 220, 200), egui::Stroke::new(2.5, Color32::WHITE));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));

    }

    /// The game's position, each frame on any page: an item stood on is ticked, one stood near
    /// for a few seconds is asked about.
    pub(super) fn live_watch(&mut self, ctx: &egui::Context) {
        // With a readable save, standing on a pin marks nothing and asks
        // nothing: the next save read marks exactly what was picked up.
        // Without one, the proximity behaviour below is the declared
        // fallback (the progress card says so).
        if self.save_truth.is_some() {
            self.mapv.ask_found = None;
            self.mapv.near = None;
            return;
        }
        let Some(live) = &self.mapv.live else { return };
        let snap = live.snapshot();
        let Some((pos, ago)) = snap.pos else { return };
        if self.mapv.ask_found.is_some() || self.mapv.near.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        // Standing at an item not yet found: ask after a few seconds.
        if ago > 15.0 || self.mapv.ask_found.is_some() {
            return;
        }
        let p = pos;
        let Some(a) = self.mapv.atlas.clone() else { return };
        // Standing on an item picked up by hand (within 2 m, the position is the player's own to
        // half a metre): ticked by itself, no question. In the test every card and magazine
        // picked up was passed at 0.4 to 0.6 m.
        const PICKED: [&str; 7] = ["card", "magazine", "watch", "flamingo", "doubloon", "kenton", "bookswap"];
        let on = a
            .locs
            .iter()
            .filter(|l| PICKED.contains(&l.kind.as_str()) && !self.is_taken(&l.id) && !self.mapv.map.wrong.contains(&l.id))
            .find(|l| pos2(l.x, l.y).distance(p) < 2.0 / 32.0)
            .map(|l| (l.id.clone(), l.name.clone()));
        if let Some((id, name)) = on {
            if self.mapv.map.taken.insert(id.clone()) {
                self.record_pickup();
            }
            self.mapv.near = None;
            self.save_map();
            self.say(true, trf!("Marcado sozinho: {} (clique no ponto para desmarcar)", "Ticked by itself: {} (click the point to undo)", crate::mapa::tradu::name(&name)));
            return;
        }
        let near = a
            .locs
            .iter()
            .filter(|l| a.kind(&l.kind).is_some_and(|k| k.found) && !self.is_taken(&l.id) && self.loc_shown(&a, l))
            .map(|l| (pos2(l.x, l.y).distance(p), l))
            .filter(|(d, _)| *d < 0.8)
            .min_by(|x, y| x.0.total_cmp(&y.0))
            .map(|(_, l)| l.id.clone());
        self.mapv.declined.retain(|_, t| t.elapsed() < std::time::Duration::from_secs(600));
        match (near, &self.mapv.near) {
            (Some(id), Some((was, since))) if *was == id => {
                if since.elapsed() > std::time::Duration::from_secs(3) && !self.mapv.declined.contains_key(&id) {
                    self.mapv.ask_found = Some(id);
                    self.mapv.ask_since = None;
                }
            }
            (Some(id), _) => self.mapv.near = Some((id, std::time::Instant::now())),
            (None, _) => self.mapv.near = None,
        }
    }

    /// "Did you pick it up?": at the top right of the launcher, or (the launcher in the
    /// background) in a small window over the game. Ten seconds unanswered: picked up.
    pub(super) fn ask_popup(&mut self, ctx: &egui::Context) {
        if self.save_truth.is_some() {
            // The save is readable now: it, not this countdown, decides.
            self.mapv.ask_found = None;
            return;
        }
        let Some(id) = self.mapv.ask_found.clone() else { return };
        let Some(a) = self.mapv.atlas.clone() else { return };
        // Gone, or already ticked (by the game's own counter, say): nothing left to ask.
        let Some(l) = a.locs.iter().find(|l| l.id == id && !self.is_taken(&l.id)) else {
            self.mapv.ask_found = None;
            return;
        };
        let (focused, minimized, monitor) = ctx.input(|i| (i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false), i.viewport().monitor_size));
        let outside = minimized || !focused;
        if outside && self.mapv.map.no_popup {
            // Nobody sees it: no counting down either.
            self.mapv.ask_since = None;
            return;
        }
        let since = *self.mapv.ask_since.get_or_insert_with(std::time::Instant::now);
        let left = ASK_SECONDS - since.elapsed().as_secs_f32();
        let kind = a.kind(&l.kind).map(|k| crate::mapa::achievements::kind_name(&k.key, &k.name)).unwrap_or_default();
        let pin = a.pins.iter().any(|p| p == l.pin()).then(|| Asset::Pin(l.pin().to_owned())).and_then(|p| self.texture(&p));
        let name = crate::mapa::tradu::name(&l.name);
        let description = crate::mapa::tradu::text(&l.description).0;
        let community = l.community;
        let mut answer = None;
        let body = |ui: &mut egui::Ui, answer: &mut Option<u8>| {
            ui.horizontal_top(|ui| {
                if let Some(t) = &pin {
                    ui.add(egui::Image::new(t).fit_to_exact_size(vec2(40.0, 46.0)));
                }
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(kind.to_uppercase()).size(11.0).color(Color32::from_rgb(255, 205, 76)).extra_letter_spacing(1.5));
                    ui.label(egui::RichText::new(trf!("Você está em cima de: {}", "You are right at: {}", name)).size(15.0).strong().color(Color32::WHITE));
                });
            });
            if !description.is_empty() {
                ui.label(egui::RichText::new(&description).size(12.5).color(Color32::from_rgb(200, 190, 220)));
            }
            if community {
                ui.colored_label(Color32::from_rgb(240, 180, 60), tr!("⚠ Ponto ainda não confirmado pela comunidade.", "⚠ Point not confirmed yet."));
            }
            ui.add_space(4.0);
            // The countdown: a bar that empties, pink to orange.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 3.0, Color32::from_rgb(52, 36, 78));
            let mut full = r;
            full.set_width(r.width() * (left / ASK_SECONDS).clamp(0.0, 1.0));
            ui.painter().rect_filled(full, 3.0, Color32::from_rgb(255, 79, 154));
            ui.label(egui::RichText::new(trf!("Conta como pego em {} s, se você não disser que não.", "Counts as picked up in {} s unless you say no.", left.ceil().max(0.0) as u32)).size(12.0).color(Color32::from_rgb(170, 160, 195)));
            ui.horizontal(|ui| {
                let go = egui::Button::new(egui::RichText::new(tr!("✔ Peguei", "✔ Got it")).strong().color(Color32::WHITE)).fill(Color32::from_rgb(232, 64, 140)).corner_radius(10);
                if ui.add(go).clicked() {
                    *answer = Some(1);
                }
                if ui.add(egui::Button::new(tr!("Não peguei", "Not picked up")).corner_radius(10)).clicked() {
                    *answer = Some(0);
                }
                if ui.add(egui::Button::new(tr!("✗ Não tem nada aqui", "✗ Nothing here")).corner_radius(10)).on_hover_text(tr!("Esconde este ponto do mapa", "Hides this point from the map")).clicked() {
                    *answer = Some(2);
                }
            });
        };
        let frame = egui::Frame::new()
            .fill(Color32::from_rgb(28, 16, 46))
            .stroke(egui::Stroke::new(1.5, Color32::from_rgb(255, 79, 154)))
            .corner_radius(16)
            .inner_margin(16);
        if outside {
            // Its own little window, on top of everything, at the screen's top right.
            let width = 430.0;
            let screen = monitor.unwrap_or(vec2(1920.0, 1080.0));
            let builder = egui::ViewportBuilder::default()
                .with_title("Mixed")
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false)
                .with_resizable(false)
                .with_inner_size([width, 210.0])
                .with_position([screen.x - width - 24.0, 24.0]);
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("mixed-pegou"), builder, |ctx, _| {
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| body(ui, &mut answer));
            });
        } else {
            egui::Area::new(egui::Id::unique("mixed-pegou"))
                .anchor(egui::Align2::RIGHT_TOP, [-24.0, 24.0])
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(400.0);
                        body(ui, &mut answer);
                    });
                });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        if answer.is_none() && left <= 0.0 {
            answer = Some(3);
        }
        match answer {
            Some(1) | Some(3) => {
                if self.mapv.map.taken.insert(id) {
                    self.record_pickup();
                }
                self.save_map();
                if answer == Some(3) {
                    self.say(true, trf!("Contou como pego: {name}", "Counted as picked up: {name}"));
                }
                self.mapv.ask_found = None;
            }
            Some(2) => {
                self.mapv.map.wrong.insert(id);
                self.save_map();
                self.mapv.ask_found = None;
            }
            Some(_) => {
                self.mapv.declined.insert(id, std::time::Instant::now());
                self.mapv.ask_found = None;
            }
            None => {}
        }
    }

    fn draw_tiles(&mut self, painter: &egui::Painter, rect: Rect) {
        let scale = self.mapv.scale;
        let night = self.mapv.map.night_map;
        // Mixed: a tile is a 1024 px image, so at zoom z it carries 2^(z+2) pixels per map
        // unit (measured on the project's tiles, 2026-12-18). Pick the coarsest level whose
        // pixels still cover the screen's: finer only downscales harder and softens detail.
        let z = ((scale * painter.ctx().pixels_per_point()).log2() - 2.0).ceil().clamp(0.0, atlas::MAX_Z as f32) as u32;
        let n = 4u32 << z;
        let span = 1024.0 / n as f32;
        let lo = self.to_units(rect, rect.min);
        let hi = self.to_units(rect, rect.max);
        let range = |a: f32, b: f32| ((a / span).floor().max(0.0) as u32)..((b / span).ceil().clamp(0.0, n as f32) as u32);
        for y in range(lo.y, hi.y) {
            for x in range(lo.x, hi.x) {
                let u = Rect::from_min_size(pos2(x as f32 * span, y as f32 * span), vec2(span, span));
                let screen = Rect::from_min_max(self.to_screen(rect, u.min), self.to_screen(rect, u.max)).expand(0.5);
                if let Some(t) = self.texture(&Asset::Tile(night, z, x, y)) {
                    painter.image(t.id(), screen, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                    continue;
                }
                // Not there yet: a coarser tile already loaded, stretched, until it comes.
                for pz in (0..z).rev() {
                    let d = z - pz;
                    let (px, py) = (x >> d, y >> d);
                    if let Some(t) = self.texture_if_ready(&Asset::Tile(night, pz, px, py)) {
                        let k = 1.0 / (1u32 << d) as f32;
                        let uv0 = pos2((x - (px << d)) as f32 * k, (y - (py << d)) as f32 * k);
                        painter.image(t.id(), screen, Rect::from_min_size(uv0, vec2(k, k)), Color32::WHITE);
                        break;
                    }
                }
            }
        }
        self.preload_tiles(rect, night, z);
    }

    /// Mixed: ask the workers for the neighbouring levels around the view, so zooming in or
    /// out lands on a sharp tile instead of a stretched fallback. Parents always (few);
    /// children only when the finer grid over the view stays small.
    fn preload_tiles(&mut self, rect: Rect, night: bool, z: u32) {
        let lo = self.to_units(rect, rect.min);
        let hi = self.to_units(rect, rect.max);
        for pz in [z.checked_sub(1), Some(z + 1).filter(|&n| n <= atlas::MAX_Z)].into_iter().flatten() {
            let n = 4u32 << pz;
            let span = 1024.0 / n as f32;
            let xs = ((lo.x / span).floor().max(0.0) as u32)..((hi.x / span).ceil().clamp(0.0, n as f32) as u32);
            let ys = ((lo.y / span).floor().max(0.0) as u32)..((hi.y / span).ceil().clamp(0.0, n as f32) as u32);
            if xs.len() * ys.len() > 64 {
                continue;
            }
            for y in ys {
                for x in xs.clone() {
                    let _ = self.texture(&Asset::Tile(night, pz, x, y));
                }
            }
        }
    }

    /// The labels, pins, bubbles and the person's points; where each was drawn, for clicks.
    fn draw_marks(&mut self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect) -> Vec<(Pos2, Mark)> {
        let mut marks = Vec::new();
        let inside = rect.expand(30.0);
        let atlas = self.mapv.atlas.clone();
        if let Some(a) = &atlas {
            // Mixed phase 3: region labels with hierarchy — large and spaced far
            // out, quiet at street zoom where pins own the screen.
            let (label_size, label_alpha) = if self.mapv.scale < 2.5 {
                (21.0, 235)
            } else if self.mapv.scale < 6.0 {
                (17.0, 225)
            } else if self.mapv.scale < 14.0 {
                (14.0, 205)
            } else {
                (12.0, 170)
            };
            for l in &a.labels {
                let at = self.to_screen(rect, pos2(l.x, l.y));
                if inside.contains(at) {
                    let name = crate::mapa::tradu::name(&l.name).to_uppercase();
                    let spaced: String = name.chars().flat_map(|c| [c, '\u{2009}']).collect();
                    outlined(painter, at, spaced.trim_end(), label_size, Color32::from_white_alpha(label_alpha));
                }
            }
            // Bubbles while zoomed out: the pins in a cell of the screen counted as one.
            // The grid is fixed to the map, in steps of a power of two, so moving the map never
            // regroups the pins (which made them flicker); only zooming does.
            // Each kind is grouped apart (as IGN's map shows each collection with its own icon):
            // a card never hides a flamingo in a bubble of cards.
            // Mixed phase 3: cluster at every zoom. Street zoom used to stop
            // clustering, so dense collections (doubloons) drew as an overlapping
            // mass of pins; a ~40 px cell keeps one circle per collection cell.
            let px = if self.mapv.scale < 5.0 { 52.0 } else if self.mapv.scale < 14.0 { 42.0 } else { 30.0 };
            let cell = if px > 0.0 { 2f32.powf((px / self.mapv.scale).log2().round()) } else { 0.0 };
            let wide = rect.expand(160.0);
            let mut cells: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
            let kind_no: HashMap<&str, i32> = a.kinds.iter().enumerate().map(|(n, k)| (k.key.as_str(), n as i32)).collect();
            let mut order = Vec::new();
            for (i, l) in a.locs.iter().enumerate() {
                if !self.loc_shown(a, l) {
                    continue;
                }
                let at = self.to_screen(rect, pos2(l.x, l.y));
                if !wide.contains(at) {
                    continue;
                }
                let kind = kind_no.get(l.kind.as_str()).copied().unwrap_or(-1);
                let key = if cell > 0.0 { ((l.x / cell).floor() as i32, (l.y / cell).floor() as i32, kind) } else { (i as i32, -1, kind) };
                let e = cells.entry(key).or_default();
                if e.is_empty() {
                    order.push(key);
                }
                e.push(i);
            }
            let selected = match &self.mapv.selected {
                Some(Sel::Loc(id)) => Some(id.clone()),
                _ => None,
            };
            for key in order {
                let list = &cells[&key];
                if list.len() > 1 {
                    let mid = list.iter().fold(Vec2::ZERO, |s, i| s + vec2(a.locs[*i].x, a.locs[*i].y)) / list.len() as f32;
                    let at = self.to_screen(rect, mid.to_pos2());
                    if !inside.contains(at) {
                        continue;
                    }
                    let first = &a.locs[list[0]];
                    let fallback_rgb = a.kind(&first.kind).map_or([180, 180, 180], |k| k.colour);
                    let all_taken = list.iter().all(|i| self.is_taken(&a.locs[*i].id));
                    icons::draw_cluster(painter, at, list.len(), &first.kind, fallback_rgb, all_taken);
                    marks.push((at, Mark::Bubble(at, list.len())));
                } else {
                    let i = list[0];
                    let l = &a.locs[i];
                    let tip = self.to_screen(rect, pos2(l.x, l.y));
                    let found = self.is_taken(&l.id);
                    let kind = a.kind(&l.kind);
                    let fallback_rgb = kind.map_or([180, 180, 180], |k| k.colour);
                    let is_selected = selected.as_deref() == Some(l.id.as_str());
                    let is_pinned = self.mapv.pinned_route.as_ref() == Some(&Sel::Loc(l.id.clone()));
                    if !self.mapv.map.use_atlas_pins {
                        let head = icons::draw_pin(painter, tip, &l.kind, fallback_rgb, found, is_selected, is_pinned, self.mapv.map.balloons, self.mapv.scale);
                        marks.push((head, Mark::Loc(i)));
                    } else {
                        let pin = a.pins.iter().any(|p| p == l.pin()).then(|| Asset::Pin(l.pin().to_owned()));
                        let tex = pin.and_then(|p| self.texture(&p));
                        let compact = !self.mapv.map.balloons;
                        // Mixed phase 3: atlas pins at the vector pins' size (~30 px
                        // at street zoom), taken smaller.
                        let d = (if self.mapv.scale >= 14.0 { 30.0 } else if self.mapv.scale >= 5.0 { 26.0 } else { 22.0 })
                            * if found { 0.74 } else { 1.0 };
                        let head = if compact { tip } else { tip - vec2(0.0, d * 0.72) };
                        painter.circle_filled(head + vec2(0.0, 3.0), d * 0.5, Color32::from_black_alpha(90));
                        if is_selected {
                            painter.circle_stroke(head, d * 0.5 + 4.0, egui::Stroke::new(3.0, Color32::WHITE));
                        }
                        let tint = if found { Color32::from_white_alpha(82) } else { Color32::WHITE };
                        if let Some(t) = &tex && compact {
                            painter.image(t.id(), Rect::from_center_size(tip, vec2(d, d * 52.0 / 56.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 52.0 / 64.0)), tint);
                            painter.circle_stroke(tip, d * 0.5, egui::Stroke::new(2.6, if found { Color32::from_white_alpha(150) } else { Color32::WHITE }));
                        } else if let Some(t) = tex {
                            let w = d * 0.56;
                            painter.image(t.id(), Rect::from_min_max(tip - vec2(w, d * 1.28), tip + vec2(w, 0.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), tint);
                        } else {
                            let h = icons::draw_pin(painter, tip, &l.kind, fallback_rgb, found, is_selected, is_pinned, self.mapv.map.balloons, self.mapv.scale);
                            marks.push((h, Mark::Loc(i)));
                            continue;
                        }
                        if found {
                            let b = head + vec2(d * 0.36, -d * 0.36);
                            painter.circle(b, 6.5, Color32::from_rgb(60, 180, 90), egui::Stroke::new(1.5, Color32::WHITE));
                            painter.text(b, egui::Align2::CENTER_CENTER, "✔", egui::FontId::proportional(9.5), Color32::WHITE);
                        }
                        marks.push((head, Mark::Loc(i)));
                    }
                }
            }
        }

        // The person's own points, as round markers with the category's first letter.
        let pulse = (ui.input(|i| i.time) * 4.0).sin() as f32 * 0.5 + 0.5;
        let chapter = self.mapv.map.chapter;
        for (i, p) in self.mapv.map.points.iter().enumerate() {
            if !self.point_shown(p) {
                continue;
            }
            let at = self.to_screen(rect, pos2(p.x * 1024.0, p.y * 1024.0));
            if !inside.contains(at) {
                continue;
            }
            let taken = self.mapv.map.taken.contains(&p.id);
            let when = p.when(chapter);
            let fill = if taken {
                Color32::from_gray(120)
            } else {
                match when {
                    When::Lost => Color32::from_rgb(90, 60, 60),
                    When::Later => color(&p.category).gamma_multiply(0.45),
                    _ => color(&p.category),
                }
            };
            if when == When::LastChance && !taken {
                painter.circle_stroke(at, 14.0 + 5.0 * pulse, egui::Stroke::new(3.0, Color32::from_rgb(255, 150, 40)));
            }
            let chosen = self.mapv.selected == Some(Sel::Point(p.id.clone()));
            painter.circle_filled(at + vec2(0.0, 3.0), if taken { 9.0 } else { 12.5 }, Color32::from_black_alpha(90));
            painter.circle(at, if taken { 9.0 } else { 12.5 }, fill, egui::Stroke::new(if chosen { 3.0 } else { 2.6 }, Color32::WHITE));
            let mark = if taken {
                "✔".to_owned()
            } else if when == When::Lost {
                "✖".to_owned()
            } else if when == When::LastChance {
                "!".to_owned()
            } else {
                p.category.chars().next().map_or_else(|| "•".to_owned(), |c| c.to_uppercase().collect())
            };
            painter.text(at, egui::Align2::CENTER_CENTER, mark, egui::FontId::proportional(12.0), Color32::WHITE);
            marks.push((at, Mark::Point(i)));
        }
        marks
    }

    fn add_point(&mut self, u: Pos2) {
        let id = map::new_id(&self.mapv.map.points);
        let n = self.mapv.map.points.len() + 1;
        self.mapv.map.points.push(Point {
            id: id.clone(),
            category: self.mapv.new_category.trim().to_owned(),
            name: trf!("Ponto {n}", "Point {n}"),
            x: u.x / 1024.0,
            y: u.y / 1024.0,
            note: String::new(),
            game: String::new(),
            from: 0,
            until: 0,
        });
        self.mapv.selected = Some(Sel::Point(id));
        self.save_map();
    }

    /// Draws a dashed cyan route line from the live player position to the pinned destination.
    fn draw_pinned_route(&self, painter: &egui::Painter, rect: Rect) {
        let Some(pin) = &self.mapv.pinned_route else { return };
        let target_u = match pin {
            Sel::Loc(id) => self.mapv.atlas.as_ref().and_then(|a| a.locs.iter().find(|l| &l.id == id)).map(|l| pos2(l.x, l.y)),
            Sel::Point(id) => self.mapv.map.points.iter().find(|p| &p.id == id).map(|p| pos2(p.x * 1024.0, p.y * 1024.0)),
        };
        let Some(tu) = target_u else { return };
        let ts = self.to_screen(rect, tu);
        let cyan = Color32::from_rgb(56, 232, 245);
        painter.circle_stroke(ts, 18.0, egui::Stroke::new(2.2, cyan.gamma_multiply(0.85)));

        let player_u = self.mapv.live.as_ref().and_then(|l| l.snapshot().pos).filter(|(_, ago)| *ago < 120.0).map(|(p, _)| p);
        let Some(pu) = player_u else { return };
        let ps = self.to_screen(rect, pu);
        let delta = ts - ps;
        let dist_px = delta.length();
        if dist_px > 4.0 {
            let dir = delta / dist_px;
            let mut d = 0.0;
            while d < dist_px {
                let a = ps + dir * d;
                let b = ps + dir * (d + 10.0).min(dist_px);
                painter.line_segment([a, b], egui::Stroke::new(2.5, cyan));
                d += 18.0;
            }
            let meters = (pu.distance(tu) * 32.0).round() as u32;
            let mid = ps + delta * 0.5;
            let label = format!("{meters} m");
            let pill = Rect::from_center_size(mid, vec2(58.0, 20.0));
            painter.rect_filled(pill, 10.0, Color32::from_rgba_unmultiplied(18, 12, 32, 225));
            painter.rect_stroke(pill, 10.0, egui::Stroke::new(1.2, cyan), egui::StrokeKind::Inside);
            painter.text(mid, egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.5), Color32::WHITE);
        }
    }

    /// Floating pills over the top-left corner of the map (Filters toggle when folded + Live status).
    fn floating_top_left(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let live_pos = self.mapv.live.as_ref().and_then(|l| l.snapshot().pos);
        let live_ok = live_pos.is_some_and(|(_, ago)| ago < 15.0);
        egui::Area::new(egui::Id::unique("mapa-topo-esq"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.left_top() + vec2(12.0, 12.0))
            .show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if self.mapv.map.panel_hidden {
                        let btn = egui::Button::new(egui::RichText::new(tr!("☰ Filtros", "☰ Filters")).strong().color(Color32::WHITE))
                            .fill(Color32::from_rgba_unmultiplied(22, 14, 38, 232))
                            .stroke(egui::Stroke::new(1.2, Color32::from_rgb(92, 54, 138)))
                            .corner_radius(16)
                            .min_size(vec2(0.0, 32.0));
                        if ui.add(btn).clicked() {
                            self.mapv.map.panel_hidden = false;
                            self.save_map();
                        }
                    }
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(20, 14, 36, 228))
                        .stroke(egui::Stroke::new(1.0, if live_ok { Color32::from_rgb(56, 232, 245).gamma_multiply(0.6) } else { Color32::from_rgb(76, 48, 114) }))
                        .corner_radius(16)
                        .inner_margin(egui::Margin { left: 12, right: 12, top: 6, bottom: 6 })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (dot_col, label) = if self.save_truth.is_some() {
                                    (Color32::from_rgb(120, 235, 170), tr!("Marcando pelo save do jogo, pin a pin", "Ticking from the game's save, pin by pin"))
                                } else if live_ok {
                                    (Color32::from_rgb(56, 232, 245), tr!("Sem save legível: marcando por proximidade", "No readable save: ticking by proximity"))
                                } else {
                                    (Color32::from_rgb(130, 115, 160), tr!("Esperando o jogo (play.log)", "Waiting for the game (play.log)"))
                                };
                                let (dr, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
                                ui.painter().circle_filled(dr.center(), 4.0, dot_col);
                                ui.label(egui::RichText::new(label).size(12.5).color(Color32::from_rgb(235, 228, 248)));
                                if live_pos.is_some() {
                                    if ui.small_button("📍").on_hover_text(tr!("Centralizar no jogador", "Center on player")).clicked() {
                                        self.mapv.follow = true;
                                        self.mapv.near_player = false;
                                    }
                                    ui.toggle_value(&mut self.mapv.show_trail, "〰").on_hover_text(tr!("Mostrar rastro", "Show trail"));
                                }
                                if self.mapv.pinned_route.is_some()
                                    && ui.small_button(tr!("✕ Rota", "✕ Route")).on_hover_text(tr!("Limpar rota fixada", "Clear pinned route")).clicked()
                                {
                                    self.mapv.pinned_route = None;
                                }
                            });
                        });
                });
            });
    }

    /// Zoom, reset and Day/Night controls over the map's bottom right corner (above credit bar).
    fn map_buttons(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut at = rect.right_bottom() - vec2(44.0, 174.0);
        let day_icon = if self.mapv.map.night_map { "☀" } else { "🌙" };
        let day_tip = if self.mapv.map.night_map { tr!("Mudar para mapa diurno (cores originais)", "Switch to day map (original colours)") } else { tr!("Mudar para mapa noturno", "Switch to night map") };
        for (text, tip, what) in [
            ("+", tr!("Aproximar", "Zoom in"), 1),
            ("−", tr!("Afastar", "Zoom out"), 2),
            ("⟲", tr!("Mapa inteiro", "Whole map"), 3),
            (day_icon, day_tip, 4),
        ] {
            let btn = egui::Button::new(egui::RichText::new(text).size(16.0).strong().color(Color32::WHITE))
                .fill(Color32::from_rgba_unmultiplied(22, 14, 38, 232))
                .stroke(egui::Stroke::new(1.0, Color32::from_rgb(80, 50, 118)))
                .corner_radius(10);
            let b = ui.put(Rect::from_min_size(at, vec2(34.0, 32.0)), btn);
            if b.on_hover_text(tip).clicked() {
                match what {
                    1 => self.zoom_at(rect, rect.center(), 1.6),
                    2 => self.zoom_at(rect, rect.center(), 1.0 / 1.6),
                    3 => {
                        self.mapv.scale = self.mapv.fit;
                        self.mapv.center = LAND.center();
                    }
                    _ => {
                        self.mapv.map.night_map = !self.mapv.map.night_map;
                        self.save_map();
                    }
                }
            }
            at.y += 36.0;
        }
    }

    /// The card of the place or point clicked, strictly constrained inside the map's top-right corner.
    fn card(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(sel) = self.mapv.selected.clone() else { return };
        let width = 330.0_f32.min((rect.width() - 32.0).max(200.0));
        let pos = pos2(
            (rect.right() - width - 14.0).max(rect.left() + 12.0),
            rect.top() + 12.0,
        );
        let area = egui::Area::new(egui::Id::unique("cartao-mapa-flutuante"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain_to(rect.shrink(6.0));
        let mut close = false;
        let mut changed = false;
        area.show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(22, 13, 38, 245))
                .stroke(egui::Stroke::new(1.3, Color32::from_rgb(92, 54, 136)))
                .corner_radius(14)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(width - 28.0);
                    ui.set_max_height((rect.height() - 60.0).max(120.0));
                    egui::ScrollArea::vertical().id_salt("cartao").show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                if ui.small_button("✖").clicked() {
                                    close = true;
                                }
                            });
                        });
                        match &sel {
                            Sel::Loc(id) => changed |= self.loc_card(ui, id),
                            Sel::Point(id) => changed |= self.point_card(ui, id),
                        }
                    });
                });
        });
        if close {
            self.mapv.selected = None;
        }
        if changed {
            self.save_map();
        }
    }

    /// "✓ Já peguei": toggles the manual mark. Taken is manual ∪ save, so
    /// a pin the save already marks says so and is locked — there is no
    /// manual mark to add, and unticking one would not un-take the save's
    /// truth. With both marks, clicking removes only the manual one.
    fn found_box(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let manual = self.mapv.map.taken.contains(id);
        let by_save = self.save_pins.contains(id);
        let (text, fill) = if by_save && manual {
            (tr!("✓ Já peguei (save + manual)", "✓ Found (save + manual)"), Color32::from_rgb(44, 148, 86))
        } else if by_save {
            (tr!("✓ Já peguei (pelo save)", "✓ Found (from the save)"), Color32::from_rgb(44, 148, 86))
        } else if manual {
            (tr!("✓ Já peguei", "✓ Found"), Color32::from_rgb(44, 148, 86))
        } else {
            (tr!("✓ Já peguei", "✓ Mark found"), Color32::from_rgb(232, 62, 134))
        };
        let b = egui::Button::new(egui::RichText::new(text).strong().size(14.0).color(Color32::WHITE))
            .fill(fill)
            .corner_radius(10)
            .min_size(vec2(ui.available_width(), 34.0));
        let resp = ui.add_enabled(!(by_save && !manual), b);
        let resp = if by_save {
            resp.on_hover_text(tr!(
                "Marcado pelo save do jogo. Desmarcar o manual não apaga isso.",
                "Ticked by the game's save. Unticking the manual mark does not erase it."
            ))
        } else {
            resp
        };
        if resp.clicked() {
            if manual {
                self.mapv.map.taken.remove(id);
            } else if self.mapv.map.taken.insert(id.to_owned()) {
                self.record_pickup();
            }
            return true;
        }
        false
    }

    fn loc_card(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let Some(a) = self.mapv.atlas.clone() else { return false };
        let Some(l) = a.locs.iter().find(|l| l.id == id) else { return false };
        let kind = a.kind(&l.kind);
        let mut changed = false;
        ui.label(egui::RichText::new(crate::mapa::tradu::name(&l.name)).size(18.0).strong().color(Color32::WHITE));
        ui.horizontal_wrapped(|ui| {
            if let Some(k) = kind {
                let col = icons::kind_color(&k.key, k.colour);
                ui.label(egui::RichText::new(crate::mapa::achievements::kind_name(&k.key, &k.name)).strong().color(col));
            }
            if !l.what.is_empty() {
                ui.weak(format!("· {}", crate::mapa::achievements::type_name(&l.what)));
            }
        });
        if !l.area.is_empty() {
            ui.label(egui::RichText::new(format!("📍 {} · Leonida", l.area)).size(13.0).color(Color32::from_rgb(56, 220, 225)));
        }
        if l.ultimate {
            ui.colored_label(Color32::from_rgb(230, 190, 60), tr!("⭐ Só na Ultimate Edition", "⭐ Ultimate Edition only"));
        }
        if l.community {
            ui.colored_label(Color32::from_rgb(240, 180, 60), tr!("⚠ Ainda não confirmado: pode não estar aí", "⚠ Not confirmed yet: may not be there"));
        }
        // No screenshots: they are captures of the game, its owner's work.
        let (pt, all) = crate::mapa::tradu::text(&l.description);
        let (text, rows) = atlas::facts(&pt);
        if !text.is_empty() {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(text).color(Color32::from_rgb(225, 218, 240)));
        }
        if !all && ui.small_button(tr!("🌐 Traduzir o resto (Google Tradutor)", "🌐 Translate the rest")).on_hover_text(tr!("Parte do texto veio em inglês; abre no navegador já traduzido", "Part of the text is in English; opens it translated in the browser")).clicked() {
            crate::mapa::util::open(&crate::mapa::tradu::translator_link(&l.description));
        }
        if !rows.is_empty() {
            ui.add_space(4.0);
            egui::Grid::new("fatos").num_columns(2).striped(true).show(ui, |ui| {
                for (k, v) in rows {
                    ui.strong(k);
                    ui.label(v);
                    ui.end_row();
                }
            });
        }

        // Primary action row: "✓ Já peguei" + "📌 Fixar rota" side by side (as in mockup)
        ui.add_space(8.0);
        let is_pinned = self.mapv.pinned_route.as_ref() == Some(&Sel::Loc(l.id.clone()));
        let half = ((ui.available_width() - 8.0) / 2.0).max(90.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if kind.is_some_and(|k| k.found) {
                ui.allocate_ui(vec2(half, 34.0), |ui| {
                    changed |= self.found_box(ui, &l.id);
                });
            }
            let route_label = if is_pinned { tr!("📌 Tirar rota", "📌 Unpin route") } else { tr!("📌 Fixar rota", "📌 Pin route") };
            let route_btn = egui::Button::new(egui::RichText::new(route_label).strong().size(13.5).color(Color32::WHITE))
                .fill(if is_pinned { Color32::from_rgb(28, 92, 110) } else { Color32::from_rgb(42, 26, 68) })
                .stroke(egui::Stroke::new(1.0, if is_pinned { Color32::from_rgb(56, 232, 245) } else { Color32::from_rgb(86, 56, 128) }))
                .corner_radius(10)
                .min_size(vec2(if kind.is_some_and(|k| k.found) { half } else { ui.available_width() }, 34.0));
            if ui.add(route_btn).clicked() {
                self.mapv.pinned_route = if is_pinned { None } else { Some(Sel::Loc(l.id.clone())) };
            }
        });

        // Secondary utility actions
        ui.add_space(6.0);
        if kind.is_some_and(|k| k.found)
            && ui.small_button(tr!("✗ Fui lá e não tinha nada", "✗ Went there, nothing")).on_hover_text(tr!("Esconde este ponto do mapa", "Hides this point from the map")).clicked()
        {
            self.mapv.map.wrong.insert(l.id.clone());
            changed = true;
        }
        let here = self.mapv.live.as_ref().and_then(|live| live.snapshot().pos).filter(|(_, ago)| *ago < 10.0).map(|(p, _)| p);
        if let Some(p) = here {
            let far = ((p.x - l.x).powi(2) + (p.y - l.y).powi(2)).sqrt();
            if far > 0.05 && far < 20.0
                && ui.small_button(tr!("📍 Está aqui onde estou: corrigir o ponto", "📍 It's where I am: fix the point"))
                    .on_hover_text(tr!("Põe o ponto onde você está no jogo agora (vale só neste PC)", "Puts the point where you are in the game now (this PC only)"))
                    .clicked()
            {
                let mut moved = (*a).clone();
                if let Some(m) = moved.locs.iter_mut().find(|m| m.id == l.id) {
                    (m.x, m.y) = (p.x, p.y);
                }
                self.mapv.map.fixed.insert(l.id.clone(), (p.x, p.y));
                self.mapv.atlas = Some(Arc::new(moved));
                changed = true;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(tr!("📋 Copiar nome", "📋 Copy name")).clicked() {
                ui.ctx().copy_text(l.name.clone());
            }
            if ui.small_button(tr!("🌐 Ver no site", "🌐 See on the site")).clicked() {
                crate::mapa::util::open(&format!("{}/?id={}", atlas::SITE, l.id));
            }
        });
        changed
    }

    fn point_card(&mut self, ui: &mut egui::Ui, id: &str) -> bool {
        let Some(i) = self.mapv.map.points.iter().position(|p| p.id == id) else { return false };
        let mut changed = false;
        let cats: Vec<String> = map::categories(&self.mapv.map.points);
        ui.strong(tr!("Meu ponto", "My point"));
        {
            let p = &mut self.mapv.map.points[i];
            ui.horizontal(|ui| {
                ui.label(tr!("Nome", "Name"));
                changed |= ui.text_edit_singleline(&mut p.name).changed();
            });
            ui.horizontal(|ui| {
                ui.label(tr!("Categoria", "Category"));
                changed |= ui.add(egui::TextEdit::singleline(&mut p.category).desired_width(140.0)).changed();
                egui::ComboBox::from_id_salt("categorias").width(24.0).selected_text("").show_ui(ui, |ui| {
                    for c in cats {
                        if ui.selectable_label(p.category == c, &c).clicked() {
                            p.category = c;
                            changed = true;
                        }
                    }
                });
            });
            ui.label(tr!("Nota", "Note"));
            changed |= ui.add(egui::TextEdit::multiline(&mut p.note).desired_rows(2).desired_width(f32::INFINITY)).changed();
            ui.horizontal(|ui| {
                ui.label(tr!("Id no jogo", "Game id"))
                    .on_hover_text(tr!("Como o save do jogo chama este item, para a ligação com o jogo quando ela existir. Pode deixar vazio.", "What the game's save calls this item, for the link to the game once it exists. Can stay empty."));
                changed |= ui.text_edit_singleline(&mut p.game).changed();
            });
        }
        changed |= self.found_box(ui, id);
        if ui.button(tr!("🗑 Apagar ponto", "🗑 Delete point")).clicked() {
            self.mapv.map.points.retain(|p| p.id != id);
            self.mapv.map.taken.remove(id);
            self.mapv.selected = None;
            changed = true;
        }
        changed
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut changed = false;

        // Cabeçalho do painel (como no mockup: Mapa + subtítulo + botões compactos de recolher e opções)
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr!("Mapa", "Map")).size(22.0).strong().color(Color32::WHITE));
                let ed = if self.mapv.map.standard { tr!("padrão", "standard") } else { tr!("completo", "full") };
                ui.label(egui::RichText::new(format!("Leonida · {ed}")).size(11.5).color(Color32::from_rgb(155, 138, 185)));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if ui.small_button("◀").on_hover_text(tr!("Esconder painel de filtros", "Hide filters panel")).clicked() {
                    self.mapv.map.panel_hidden = true;
                    changed = true;
                }
                ui.menu_button("⚙", |ui| {
                    changed |= ui.checkbox(&mut self.mapv.map.night_map, tr!("Mapa noturno", "Night map")).changed();
                    changed |= ui.checkbox(&mut self.mapv.map.use_atlas_pins, tr!("Usar pinos clássicos do Open GTA 6 Map", "Use classic Open GTA 6 Map pins")).changed();
                    changed |= ui.checkbox(&mut self.mapv.map.balloons, tr!("Ícones em balão (com ponta)", "Balloon icons (with a tail)")).changed();
                    changed |= ui.checkbox(&mut self.mapv.map.only_checked, tr!("Só pontos confirmados", "Only confirmed points")).changed();
                    changed |= ui.checkbox(&mut self.mapv.map.standard, tr!("Edição padrão (esconder Ultimate)", "Standard edition (hide Ultimate)")).changed();
                    let mut popup = !self.mapv.map.no_popup;
                    if ui.checkbox(&mut popup, tr!("Avisos por cima do jogo", "Popups over the game")).changed() {
                        self.mapv.map.no_popup = !popup;
                        changed = true;
                    }
                    if !self.mapv.map.wrong.is_empty() && ui.button(trf!("Mostrar {} removidos", "Restore {} hidden", self.mapv.map.wrong.len())).clicked() {
                        self.mapv.map.wrong.clear();
                        changed = true;
                    }
                    ui.separator();
                    if ui.add_enabled(!self.mapv.map.taken.is_empty(), egui::Button::new(egui::RichText::new(tr!("🗑 Zerar coletas…", "🗑 Reset pickups…")).color(Color32::from_rgb(240, 110, 110)))).clicked() {
                        self.mapv.confirm_reset = true;
                        ui.close();
                    }
                    if ui.add_enabled(self.mapv.data.is_none(), egui::Button::new(tr!("🔄 Atualizar pontos", "🔄 Update points"))).clicked() {
                        self.fetch_data(&ctx, true);
                    }
                    if ui.add_enabled(!self.mapv.map.points.is_empty(), egui::Button::new(tr!("📤 Exportar meus pontos", "📤 Export my points"))).clicked() {
                        match map::export(&self.mapv.map.points) {
                            Ok(p) => {
                                self.say(true, trf!("Lista exportada: {}", "List exported: {}", p.display()));
                                crate::mapa::util::open(&map::dir().display().to_string());
                            }
                            Err(e) => self.say(false, format!("{e:#}")),
                        }
                    }
                    if ui.button(tr!("📁 Pasta do mapa", "📁 Map folder")).clicked() {
                        let _ = std::fs::create_dir_all(map::dir());
                        crate::mapa::util::open(&map::dir().display().to_string());
                    }
                });
            });
        });
        ui.add_space(6.0);

        // Campo de busca inteligente (encontra mesmo em categorias ocultas e reativa ao clicar)
        ui.add(
            egui::TextEdit::singleline(&mut self.mapv.search)
                .hint_text(tr!("🔍 Buscar local, item ou região…", "🔍 Search place, item or region…"))
                .desired_width(f32::INFINITY),
        );
        let atlas = self.mapv.atlas.clone();
        let search = self.mapv.search.trim().to_lowercase();
        if !search.is_empty() {
            let mut go: Option<(Sel, Pos2, Option<String>)> = None;
            let mut shown = 0;
            if let Some(a) = &atlas {
                for l in a.locs.iter().filter(|l| !(self.mapv.map.standard && l.ultimate) && !self.mapv.map.wrong.contains(&l.id)) {
                    if shown >= 80 {
                        break;
                    }
                    let pt_name = crate::mapa::tradu::name(&l.name);
                    if l.name.to_lowercase().contains(&search)
                        || pt_name.to_lowercase().contains(&search)
                        || l.what.to_lowercase().contains(&search)
                        || l.area.to_lowercase().contains(&search)
                    {
                        shown += 1;
                        let hidden_cat = self.mapv.map.hidden.contains(&l.kind);
                        let found = self.is_taken(&l.id);
                        let label = if hidden_cat {
                            format!("{pt_name} {}", tr!("(oculto)", "(hidden)"))
                        } else {
                            pt_name
                        };
                        let text = egui::RichText::new(label).color(if found {
                            Color32::GRAY
                        } else if hidden_cat {
                            Color32::from_rgb(175, 160, 200)
                        } else {
                            Color32::WHITE
                        });
                        if ui.selectable_label(false, text).on_hover_text(&l.area).clicked() {
                            go = Some((Sel::Loc(l.id.clone()), pos2(l.x, l.y), hidden_cat.then(|| l.kind.clone())));
                        }
                    }
                }
            }
            for p in &self.mapv.map.points {
                if p.name.to_lowercase().contains(&search) || p.note.to_lowercase().contains(&search) {
                    shown += 1;
                    if ui.selectable_label(false, format!("📌 {}", p.name)).clicked() {
                        go = Some((Sel::Point(p.id.clone()), pos2(p.x * 1024.0, p.y * 1024.0), None));
                    }
                }
            }
            if shown == 0 {
                ui.weak(tr!("Nada encontrado.", "Nothing found."));
            }
            if let Some((sel, at, unhide)) = go {
                if let Some(k) = unhide {
                    self.mapv.map.hidden.remove(&k);
                    changed = true;
                }
                self.mapv.selected = Some(sel);
                self.mapv.scale = self.mapv.scale.max(12.0);
                self.go_to(at);
            }
            ui.separator();
        }

        if let Some(a) = &atlas {
            let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
            let (mut total_found, mut total_all) = (0usize, 0usize);
            for l in a.locs.iter().filter(|l| !(self.mapv.map.standard && l.ultimate) && !self.mapv.map.wrong.contains(&l.id)) {
                let e = counts.entry(l.kind.as_str()).or_default();
                e.1 += 1;
                let is_taken = self.is_taken(&l.id);
                if is_taken {
                    e.0 += 1;
                }
                if a.kind(&l.kind).is_some_and(|k| k.found) {
                    total_all += 1;
                    if is_taken {
                        total_found += 1;
                    }
                }
            }

            // Cartão PROGRESSO com barra degradê rosa → laranja (igual ao mockup)
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(Color32::from_rgb(26, 16, 46))
                .stroke(egui::Stroke::new(1.2, Color32::from_rgb(42, 130, 152)))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr!("PROGRESSO", "PROGRESS")).size(11.0).strong().color(Color32::from_rgb(56, 220, 225)));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{total_found} / {total_all}")).size(13.0).strong().color(Color32::WHITE));
                        });
                    });
                    ui.add_space(4.0);
                    crate::mapa::page_achievements::bar(ui, ui.available_width(), total_found as f32 / total_all.max(1) as f32);
                    // The save is the truth, pin by pin; the count above is
                    // manual ∪ save. Say how many of the save's items found
                    // their pin and how many are still unmatched — the
                    // unmatched are declared, never guessed onto a pin.
                    match &self.save_truth {
                        Some(save) if self.save_pins.ready => {
                            let matched = self.save_pins.matched_hashes;
                            let unmatched = save.taken.len().saturating_sub(matched);
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(trf!(
                                "Pelo save: {} pegos · {} com pino no mapa · {} ainda sem casamento · {:.2}% do jogo",
                                "From the save: {} taken · {} with a pin on the map · {} still unmatched · {:.2}% of the game",
                                save.taken.len(), matched, unmatched, save.completion_pct
                            )).size(11.0).color(Color32::from_rgb(150, 235, 190)));
                            ui.label(egui::RichText::new(tr!(
                                "Contagem acima: manual + save.",
                                "Count above: manual + save."
                            )).size(11.0).color(Color32::from_rgb(175, 160, 200)));
                        }
                        Some(save) => {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(trf!(
                                "Pelo save: {} pegos · pinos ainda carregando · {:.2}% do jogo",
                                "From the save: {} taken · pins still loading · {:.2}% of the game",
                                save.taken.len(), save.completion_pct
                            )).size(11.0).color(Color32::from_rgb(150, 235, 190)));
                        }
                        None => {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(tr!(
                                "Save ainda não lido: marcando por proximidade (fallback)",
                                "Save not read yet: ticking by proximity (fallback)"
                            )).size(11.0).color(Color32::from_rgb(175, 160, 200)));
                        }
                    }
                });
            ui.add_space(6.0);

            // Atalhos rápidos estilo IGN
            ui.horizontal(|ui| {
                if ui.small_button(tr!("Colecionáveis", "Collectibles")).on_hover_text(tr!("Mapa limpo padrão", "Clean default map")).clicked() {
                    self.mapv.map.hidden.retain(|k| k.starts_with("meus:"));
                    self.mapv.map.hidden.extend(a.kinds.iter().filter(|k| !map::shown_at_first(&k.key, &k.group)).map(|k| k.key.clone()));
                    changed = true;
                }
                if ui.small_button(tr!("Tudo", "All")).clicked() {
                    self.mapv.map.hidden.retain(|k| k.starts_with("meus:"));
                    changed = true;
                }
                if ui.small_button(tr!("Limpar", "None")).clicked() {
                    self.mapv.map.hidden.extend(a.kinds.iter().map(|k| k.key.clone()));
                    changed = true;
                }
            });
            if ui.checkbox(&mut self.mapv.map.hide_taken, tr!("Esconder já pegos", "Hide found")).changed() {
                changed = true;
            }
            if ui.small_button(tr!("☑ Marcar em lote (Progresso)…", "☑ Batch tick (Progress)…")).clicked() {
                self.mapv.checklist = true;
            }
            ui.add_space(6.0);

            // Grupos e categorias com ícones vetoriais próprios
            for g in &a.groups {
                let kinds: Vec<&atlas::Kind> = a.kinds.iter().filter(|k| &k.group == g && counts.get(k.key.as_str()).is_some_and(|c| c.1 > 0)).collect();
                if kinds.is_empty() {
                    continue;
                }
                let (gf, gt) = kinds.iter().filter(|k| k.found).fold((0, 0), |s, k| {
                    let c = counts[k.key.as_str()];
                    (s.0 + c.0, s.1 + c.1)
                });
                let title = if gt > 0 { format!("{} · {gf}/{gt}", group_name(g)) } else { group_name(g).to_owned() };
                egui::CollapsingHeader::new(egui::RichText::new(title).size(12.5).strong().color(Color32::from_rgb(185, 165, 215)))
                    .id_salt(("grupo", g))
                    .default_open(g == "Collectibles")
                    .show(ui, |ui| {
                        for k in kinds {
                            let (f, t) = counts[k.key.as_str()];
                            let shown = !self.mapv.map.hidden.contains(&k.key);
                            let (row_r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), egui::Sense::click());
                            if resp.hovered() {
                                ui.painter().rect_filled(row_r, 6.0, Color32::from_rgba_unmultiplied(255, 255, 255, 12));
                            }
                            icons::draw_sidebar_dot(ui.painter(), pos2(row_r.left() + 12.0, row_r.center().y), &k.key, k.colour, shown);
                            let name = crate::mapa::achievements::kind_name(&k.key, &k.name);
                            let name_col = if shown { Color32::WHITE } else { Color32::from_rgb(115, 102, 140) };
                            ui.painter().text(pos2(row_r.left() + 28.0, row_r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), name_col);
                            let count_txt = if k.found { format!("{f}/{t}") } else { t.to_string() };
                            ui.painter().text(pos2(row_r.right() - 4.0, row_r.center().y), egui::Align2::RIGHT_CENTER, count_txt, egui::FontId::proportional(12.0), Color32::from_rgb(145, 130, 172));
                            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                if shown {
                                    self.mapv.map.hidden.insert(k.key.clone());
                                } else {
                                    self.mapv.map.hidden.remove(&k.key);
                                }
                                changed = true;
                            }
                        }
                    });
            }
        } else if self.mapv.data.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr!("Baixando pontos…", "Downloading points…"));
            });
        }

        // Meus pontos personalizados
        ui.add_space(4.0);
        egui::CollapsingHeader::new(egui::RichText::new(trf!("📌 Meus pontos · {}", "📌 My points · {}", self.mapv.map.points.len())).size(12.5).strong())
            .id_salt("meus")
            .show(ui, |ui| {
                ui.toggle_value(&mut self.mapv.adding, tr!("➕ Adicionar pontos no mapa", "➕ Add points on the map"))
                    .on_hover_text(tr!("Ligado: cada clique no mapa cria um ponto ali", "On: each click on the map makes a point there"));
                ui.add(egui::TextEdit::singleline(&mut self.mapv.new_category).hint_text(tr!("Categoria dos novos", "Category of new ones")).desired_width(f32::INFINITY));
                for c in map::categories(&self.mapv.map.points) {
                    let key = format!("meus:{c}");
                    let mut shown = !self.mapv.map.hidden.contains(&key);
                    let name = if c.is_empty() { tr!("(sem categoria)", "(no category)").to_owned() } else { c.clone() };
                    if ui.checkbox(&mut shown, egui::RichText::new(name).color(color(&c))).changed() {
                        if shown {
                            self.mapv.map.hidden.remove(&key);
                        } else {
                            self.mapv.map.hidden.insert(key);
                        }
                        changed = true;
                    }
                }
            });
        if changed {
            self.save_map();
        }
    }
}

/// White words with a dark edge, centred on `at`.
/// Mixed phase 3: depth over the flat sea — the view's centre stays lit, the
/// edges sink a little, like the mockup's radial sea. Four gradient strips;
/// cheap, no texture, drawn under the pins.
fn draw_depth(painter: &egui::Painter, rect: Rect, night: bool) {
    let edge = Color32::from_black_alpha(if night { 46 } else { 64 });
    let clear = Color32::TRANSPARENT;
    let strip = |r: Rect, corners: [Color32; 4]| {
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(r.left_top(), corners[0]);
        mesh.colored_vertex(r.right_top(), corners[1]);
        mesh.colored_vertex(r.right_bottom(), corners[2]);
        mesh.colored_vertex(r.left_bottom(), corners[3]);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    };
    let w = rect.width() * 0.22;
    let h = rect.height() * 0.22;
    strip(Rect::from_min_size(rect.min, vec2(rect.width(), h)), [edge, edge, clear, clear]);
    strip(Rect::from_min_size(pos2(rect.min.x, rect.max.y - h), vec2(rect.width(), h)), [clear, clear, edge, edge]);
    strip(Rect::from_min_size(rect.min, vec2(w, rect.height())), [edge, clear, clear, edge]);
    strip(Rect::from_min_size(pos2(rect.max.x - w, rect.min.y), vec2(w, rect.height())), [clear, edge, edge, clear]);
}

fn outlined(painter: &egui::Painter, at: Pos2, text: &str, size: f32, colour: Color32) {
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(size), Color32::PLACEHOLDER);
    let pos = (at - galley.size() / 2.0).round();
    for (dx, dy) in [(-1.5, -1.5), (1.5, -1.5), (-1.5, 1.5), (1.5, 1.5), (0.0, -2.0), (0.0, 2.0), (-2.0, 0.0), (2.0, 0.0)] {
        painter.galley(pos + vec2(dx, dy), galley.clone(), Color32::from_black_alpha(200));
    }
    painter.galley(pos, galley, colour);
}

/// The project's group names, in the window's language.
pub(crate) fn group_name(g: &str) -> &str {
    match g {
        "Collectibles" => tr!("🎁 Colecionáveis", "🎁 Collectibles"),
        "Activities" => tr!("🏁 Atividades", "🏁 Activities"),
        "Crime" => tr!("💀 Crime", "💀 Crime"),
        "Places" => tr!("🏙 Lugares", "🏙 Places"),
        "Other" => tr!("❓ Outros", "❓ Other"),
        _ => g,
    }
}
