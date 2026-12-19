//! The Map page: the map of Leonida and its points from Open GTA 6 Map ([`atlas`]), ready on
//! first open: tiles that stay sharp at any zoom (wheel, drag, double click), the points in groups
//! with their pins, decluttered by zoom level into discreet clusters, a card with the description and photo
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

/// Turquoise, the guide palette's water (mockup mapa-novo): the sea the
/// tiles are remapped to, so open water and tile water meet without a seam.
const WATER: Color32 = Color32::from_rgb(21, 152, 184);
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
    /// Ids do cluster aberto em leque (clique quando o zoom já não separa:
    /// itens no mesmo ponto ou colados). Vazio = nenhum aberto.
    expanded_cluster: Vec<String>,
    /// The question "erase every pickup?" is open.
    pub(super) confirm_reset: bool,
    /// Mixed: draw the route through the nearest missing collectibles.
    show_route: bool,
    /// Mixed: which collectibles are lost after which chapter
    /// (`missable`), read once from the map's folder.
    missable: Option<super::missable::Chapters>,
    /// The route as last planned (map units, in walk order), and when.
    route: Option<(std::time::Instant, Vec<Pos2>)>,
    /// The chapter warning as last computed: (chapter, atlas identity,
    /// taken count, names at their last chance, no list at all), so a
    /// UI frame does not clone the chapters or walk every pin again.
    chapter_cache: Option<(u32, usize, usize, Vec<String>, bool, Option<(Sel, Pos2)>)>,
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
            expanded_cluster: Vec::new(),
            confirm_reset: false,
            show_route: false,
            route: None,
            missable: None,
            chapter_cache: None,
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
    // map's real resolution loss); the texture cache evicts sooner instead.
    let Asset::Tile(night, z, ..) = asset;
    let most = 1024;
    let img = if img.width() > most || img.height() > most { img.resize(most, most, image::imageops::FilterType::Triangle) } else { img };
    // The tiles keep their own colours: a tint over them flattened streets and buildings.
    let mut rgba = img.to_rgba8();
    grade_tile(&mut rgba, *night, *z);
    // A light unsharp mask: the tiles' art is soft by design and the downscale to the
    // screen softens it further; this gives streets and coast their edge back.
    // Sigma menor: borda fina de prédio/rua, não halo largo (2026-12-19).
    rgba = image::imageops::unsharpen(&rgba, 0.8, 1);
    Some(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

/// Mixed build 26 (mockup mapa-novo): the guide palette over the project's
/// tiles, by colour class — turquoise water, sand, blue-grey blocks,
/// blue-grey buildings with volume, cream highways, light streets. The
/// drawing is the project's own (fbritoferreira, CC BY 4.0, credited on
/// screen); only the colours are remapped, at decode, once per tile, and
/// the source's own light variation is kept inside each class so streets,
/// coast and roofs keep their texture. Nothing is copied from any other
/// map. Night tiles keep the older, gentler grade: the mockup is a day
/// guide and night stays night.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TileClass {
    Sea,
    Sand,
    Park,
    Block,
    Building,
    Highway,
    Street,
    Other,
}

/// The class of one day-tile pixel, from the source palette as measured in
/// the tree (sea rgb(1,90,144) and kin; buildings dark lavender, blocks
/// light lavender, streets the lightest; highways and beach warm).
fn tile_class(r: f32, g: f32, b: f32) -> TileClass {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
    if b > g + 14.0 && g > r + 10.0 {
        TileClass::Sea
    } else if g > r + 8.0 && g >= b - 6.0 && sat > 0.08 {
        TileClass::Park
    } else if r > g + 6.0 && g > b + 10.0 {
        // Warm: pale is the cream highway, deeper is sand and dirt.
        if lum > 185.0 && sat < 0.34 { TileClass::Highway } else { TileClass::Sand }
    } else if b >= g && r >= g - 6.0 && sat > 0.04 {
        // Lavender land, by lightness: building, block, street.
        if lum < 150.0 {
            TileClass::Building
        } else if lum <= 208.0 {
            TileClass::Block
        } else {
            TileClass::Street
        }
    } else if sat < 0.07 {
        if lum > 202.0 {
            TileClass::Street
        } else if lum > 140.0 {
            TileClass::Block
        } else {
            TileClass::Other
        }
    } else {
        TileClass::Other
    }
}

fn mix3(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// The mockup colour of a class at this pixel's lightness, how much of it
/// replaces the source colour, and the class's typical source lightness.
/// Audited against mapa-novo.html (2026-12-19): every target below is a
/// hex taken from the mockup, and the lighting in `grade_tile` is centred
/// on the typical lightness, so a typical pixel lands on the mockup
/// colour instead of being pushed past it (streets/highways went near
/// white with absolute lighting).
fn guide_colour(class: TileClass, lum: f32) -> ((f32, f32, f32), f32, f32) {
    let t = ((lum - 40.0) / 180.0).clamp(0.0, 1.0);
    match class {
        // Turquoise: deep #0f87a8 to shallow #1fa8c4.
        TileClass::Sea => (mix3((15.0, 135.0, 168.0), (31.0, 168.0, 196.0), t), 0.97, 75.0),
        TileClass::Sand => ((222.0, 196.0, 143.0), 0.85, 190.0), // areia #dec48f
        TileClass::Park => ((168.0, 189.0, 166.0), 0.80, 165.0), // parque #a8bda6
        // Quarteirão cinza-azulado: #929da6 to #a7b0b8 (mockup land).
        TileClass::Block => (mix3((146.0, 157.0, 166.0), (167.0, 176.0, 184.0), t), 0.92, 178.0),
        // Roof blue-grey: #9fb2c4 to #c6d3de.
        TileClass::Building => (mix3((159.0, 178.0, 196.0), (198.0, 211.0, 222.0), t), 0.95, 115.0),
        TileClass::Highway => ((242.0, 231.0, 201.0), 0.90, 225.0), // rodovia creme #f2e7c9
        TileClass::Street => ((238.0, 241.0, 242.0), 0.88, 232.0),  // rua clara #eef1f2
        TileClass::Other => ((0.0, 0.0, 0.0), 0.0, 0.0),
    }
}

fn grade_tile(img: &mut image::RgbaImage, night: bool, z: u32) {
    if night {
        grade_tile_night(img);
        return;
    }
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut classes = vec![TileClass::Other; (w * h).max(0) as usize];
    for (i, px) in img.pixels_mut().enumerate() {
        let [r, g, b, a] = px.0;
        if a == 0 {
            continue;
        }
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        let class = tile_class(r, g, b);
        classes[i] = class;
        let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let (target, weight, centre) = guide_colour(class, lum);
        // Keep the source's variation inside the class, centred: a pixel
        // at the class's typical lightness keeps the mockup colour, a
        // lighter/darker one moves a little either way.
        let lit = (1.0 + (lum - centre) * 0.0012).clamp(0.90, 1.10);
        let (r, g, b) = if weight > 0.0 {
            mix3((r, g, b), (target.0 * lit, target.1 * lit, target.2 * lit), weight)
        } else {
            // Unclassed (labels, odd detail): the older saturation grade.
            let mean = (r + g + b) / 3.0;
            let sat = |v: f32| mean + (v - mean) * 1.30;
            (sat(r), sat(g), sat(b))
        };
        px.0 = [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8, a];
    }
    building_volume(img, &classes, z);
}

/// Volume for the buildings (mockup: roof, walls, projected shadow). The
/// tiles are flat and carry no height, so the extrusion is uniform and
/// declared as such: the south wall shades to 0.80 and the east to 0.62
/// (the mockup's own factors), the north/west rim catches the light, and a
/// soft shadow falls to the south-east over land and streets, never over
/// water. The offset follows the tile level (4<<z px a map unit) and is
/// capped, so far out it vanishes and street zoom keeps it a few pixels.
fn building_volume(img: &mut image::RgbaImage, classes: &[TileClass], z: u32) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w < 3 || h < 3 {
        return;
    }
    let px_per_unit = (4u32 << z.min(5)) as f32;
    let dx = (0.14 * px_per_unit).round().clamp(1.0, 9.0) as i32;
    let dy = ((dx as f32) * 0.55).round().max(1.0) as i32;
    let class_at = |x: i32, y: i32| -> TileClass {
        if x < 0 || y < 0 || x >= w || y >= h {
            TileClass::Other
        } else {
            classes[(y * w + x) as usize]
        }
    };
    let src: Vec<[u8; 4]> = img.pixels().map(|p| p.0).collect();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let [r, g, b, a] = src[i];
            if a == 0 {
                continue;
            }
            let (mut r, mut g, mut b) = (f32::from(r), f32::from(g), f32::from(b));
            match classes[i] {
                TileClass::Building => {
                    // Wall bands two pixels deep, not a one-pixel edge:
                    // at street zoom the mockup's walls must read.
                    let south = class_at(x, y + 2) != TileClass::Building;
                    let east = class_at(x + 2, y) != TileClass::Building;
                    let rim = class_at(x, y - 1) != TileClass::Building || class_at(x - 1, y) != TileClass::Building;
                    let f = if south && east {
                        0.62
                    } else if east {
                        0.55
                    } else if south {
                        0.74
                    } else if rim {
                        1.07
                    } else {
                        1.0
                    };
                    r *= f;
                    g *= f;
                    b *= f;
                }
                TileClass::Sea => {}
                _ => {
                    // Projected shadow: a building to the north-west, in
                    // two taps so the edge is soft, not a hard copy.
                    let far = class_at(x - dx, y - dy) == TileClass::Building;
                    let near = class_at(x - dx / 2, y - dy / 2) == TileClass::Building;
                    let alpha = if far && near {
                        0.38
                    } else if far || near {
                        0.22
                    } else {
                        0.0
                    };
                    if alpha > 0.0 {
                        let (r2, g2, b2) = mix3((r, g, b), (61.0, 74.0, 85.0), alpha);
                        r = r2;
                        g = g2;
                        b = b2;
                    }
                }
            }
            img.get_pixel_mut(x as u32, y as u32).0 =
                [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8, a];
        }
    }
}

/// Night tiles: the older grade at half strength (sea deepened, land a
/// little more saturated). The guide palette is a day style.
fn grade_tile_night(img: &mut image::RgbaImage) {
    let k = 0.5;
    for px in img.pixels_mut() {
        let [r, g, b, a] = px.0;
        if a == 0 {
            continue;
        }
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        let sea = b > g + 18.0 && g > r + 18.0;
        let (r, g, b) = if sea {
            (r * (1.0 - 0.25 * k), g * (1.0 - 0.10 * k), b * (1.0 - 0.04 * k) + 6.0 * k)
        } else {
            let mean = (r + g + b) / 3.0;
            let sat = 1.0 + 0.38 * k;
            let curve = |v: f32| {
                let x = (mean + (v - mean) * sat) / 255.0;
                (x + (x - 0.5) * 0.24 * k * (1.0 - (2.0 * x - 1.0).abs())) * 255.0 * (1.0 - 0.06 * k)
            };
            (curve(r), curve(g), curve(b))
        };
        px.0 = [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8, a];
    }
}

/// Something drawn at a place on the map, for clicks and the tooltip.
#[derive(Clone)]
enum Mark {
    Loc(usize),
    Point(usize),
    /// Several points close together: where, and which ones (for the
    /// tooltip's contents list and the click that frames or fans them out).
    Bubble(Pos2, Vec<usize>),
}

/// Nível de zoom da despoluição do mapa limpo (mockup 2026-12-19): longe
/// (a ilha inteira, escala do enquadramento ~1,8), médio (caçando
/// colecionável) e perto (rua a rua; o zoom do jogador é 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ZoomTier {
    Far,
    Mid,
    Near,
}

fn zoom_tier(scale: f32) -> ZoomTier {
    if scale < 3.5 {
        ZoomTier::Far
    } else if scale < 9.0 {
        ZoomTier::Mid
    } else {
        ZoomTier::Near
    }
}

/// Respiro da fusão por colisão, em px na tela. Perto, ele ENCOLHE com o
/// zoom: fixo em 40 px, cluster de 2/3 nunca abria aproximando (queixa do
/// Fernando, 2026-12-19) — itens a poucos metros seguiam fundidos até o
/// zoom máximo. A 24+ o respiro é menor que o glifo e cada um aparece.
fn cluster_sep(scale: f32) -> f32 {
    match zoom_tier(scale) {
        ZoomTier::Far => 48.0,
        ZoomTier::Mid => 42.0,
        ZoomTier::Near if scale >= 24.0 => 24.0,
        ZoomTier::Near if scale >= 14.0 => 30.0,
        ZoomTier::Near => 40.0,
    }
}

/// Célula do balde perto, em px na tela: também encolhe com o zoom, senão a
/// célula fixa reagrupa o que a fusão já soltou.
fn near_bucket_px(scale: f32) -> f32 {
    if scale >= 24.0 {
        18.0
    } else if scale >= 14.0 {
        24.0
    } else {
        30.0
    }
}

/// Escala que enquadra um cluster: o conteúdo espalhado por ~150 px na
/// tela. Itens no mesmo ponto (span ~0) pedem o zoom máximo — e mesmo lá
/// não separam, então o clique abre em leque em vez de só aproximar.
/// Nível de tile para a escala: tile de 1024 px no nível z carrega
/// 2^(z+2) px por unidade do mapa. Troca meio nível ANTES do 1:1 — no 1:1
/// o webp macio da fonte aparece borrado (prédio lavado, 2026-12-19); com
/// o nível seguinte a tela recebe downscale com mipmap e a borda firma.
fn tile_z(scale: f32, pixels_per_point: f32) -> u32 {
    ((scale * pixels_per_point).log2() - 1.5).ceil().clamp(0.0, atlas::MAX_Z as f32) as u32
}

fn cluster_frame_scale(span_units: f32) -> f32 {
    if span_units > 0.05 {
        (150.0 / span_units).min(MAX_SCALE)
    } else {
        MAX_SCALE
    }
}

/// Categorias principais do mockup: longe, são as únicas que desenham
/// soltas (loja, garagem/casa, veículo, ponte, rampa/salto, câmera); todo o
/// resto vira número em cluster até aproximar.
fn is_main_kind(kind: &str) -> bool {
    matches!(kind, "store" | "shop" | "safehouse" | "vehicle" | "bridge" | "stunt" | "waink")
}

/// A categoria dominante de um cluster (a do anel): a mais numerosa, empate
/// pela ordem das categorias do atlas — determinística, sem piscar ao arrastar.
fn dominant_kind<'a>(kinds: impl Iterator<Item = &'a str>, order: &HashMap<&str, i32>) -> &'a str {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for kind in kinds {
        *counts.entry(kind).or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|(ka, na), (kb, nb)| {
            na.cmp(nb).then(order.get(kb).copied().unwrap_or(i32::MAX).cmp(&order.get(ka).copied().unwrap_or(i32::MAX)))
        })
        .map_or("", |(kind, _)| kind)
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
                    // Mapa limpo: abre em Colecionáveis, uma vez só, mesmo
                    // com um "Tudo" salvo de antes; depois a escolha da
                    // pessoa fica (inclusive voltar para "Tudo").
                    if !a.kinds.is_empty() && map::open_on_collectibles(&mut self.mapv.map, a.kinds.iter().map(|k| (k.key.as_str(), k.group.as_str()))) {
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
        // "Só o que dá pra perder": with missable data, only pins at their
        // last chance in the current chapter; without data the filter is
        // inert and hides nothing (the switch is disabled in the panel).
        if self.mapv.only_last_chance
            && let Some(missable) = &self.mapv.missable
            && !missable.is_empty()
        {
            let c = missable.get(&l.id).or_else(|| missable.get(&l.key)).copied();
            if c.is_none_or(|c| super::missable::when(c, m.chapter) != When::LastChance) {
                return false;
            }
        }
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
        // Missable data read once up front, so the filter and the radar
        // agree even with the panel folded; the card can reload it.
        if self.mapv.missable.is_none() {
            self.mapv.missable = Some(super::missable::load());
        }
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
        self.draw_collect_route(&painter, rect);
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
                Some(Mark::Bubble(at, locs)) => {
                    // Clique no cluster: aproxima até ENQUADRAR o conteúdo;
                    // se o zoom já enquadra (ou está no máximo) e mesmo assim
                    // não separou — itens colados/no mesmo ponto — abre em
                    // leque com os ícones individuais. Clicar de novo fecha.
                    let ids: Vec<String> = self
                        .mapv
                        .atlas
                        .as_ref()
                        .map(|a| locs.iter().filter_map(|i| a.locs.get(*i)).map(|l| l.id.clone()).collect())
                        .unwrap_or_default();
                    let span = self.mapv.atlas.as_ref().map_or(0.0, |a| {
                        let pts: Vec<Pos2> = locs.iter().filter_map(|i| a.locs.get(*i)).map(|l| pos2(l.x, l.y)).collect();
                        let dx = pts.iter().map(|p| p.x).fold(f32::MIN, f32::max) - pts.iter().map(|p| p.x).fold(f32::MAX, f32::min);
                        let dy = pts.iter().map(|p| p.y).fold(f32::MIN, f32::max) - pts.iter().map(|p| p.y).fold(f32::MAX, f32::min);
                        dx.max(dy).max(0.0)
                    });
                    let frame = cluster_frame_scale(span);
                    if self.mapv.expanded_cluster == ids && !ids.is_empty() {
                        self.mapv.expanded_cluster.clear();
                    } else if self.mapv.scale < frame * 0.9 && self.mapv.scale < MAX_SCALE * 0.98 {
                        self.mapv.expanded_cluster.clear();
                        self.zoom_at(rect, at, (frame / self.mapv.scale).clamp(1.8, 8.0));
                    } else {
                        self.mapv.expanded_cluster = ids;
                    }
                }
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
                        self.mapv.expanded_cluster.clear();
                    }
                }
            }
        }
        if let Some(m) = hover {
            let text = match m {
                Mark::Bubble(_, locs) => {
                    // O que tem dentro, nome por nome — o número sozinho não
                    // dizia nada (queixa do Fernando, 2026-12-19).
                    let n = locs.len();
                    let mut text = trf!("{n} locais aqui:", "{n} places here:");
                    if let Some(a) = &self.mapv.atlas {
                        for i in locs.iter().take(8) {
                            if let Some(l) = a.locs.get(*i) {
                                let kind = crate::mapa::achievements::kind_name(&l.kind, a.kind(&l.kind).map_or("", |k| k.name.as_str()));
                                let taken = if self.is_taken(&l.id) { " ✔" } else { "" };
                                text.push_str(&format!("\n• {kind} — {}{taken}", crate::mapa::tradu::name(&l.name)));
                            }
                        }
                        if n > 8 {
                            text.push_str(&format!("\n+{}", n - 8));
                        }
                    }
                    text.push_str(tr!("\nClique para aproximar ou abrir", "\nClick to zoom in or open"));
                    text
                }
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

    /// Mixed build 26: the game's own counters and what they count that the
    /// map has not ticked (found before the map was following). This lived
    /// in a bar above the map that nothing called any more — the route and
    /// chapter warning landed there too and were unreachable; all of it is
    /// in the side panel now, as the mockup has it.
    fn live_counters(&mut self, ui: &mut egui::Ui) {
        let Some(live) = &self.mapv.live else { return };
        let snap = live.snapshot();
        let mut lines: Vec<String> = Vec::new();
        for (name, v) in &snap.stats {
            let total = match name.as_str() {
                "HERO_STAT_2" => Some((628.0, tr!("colecionáveis", "collectibles"))),
                "HERO_STAT_4" => Some((80.0, tr!("carros de coleção", "collection cars"))),
                _ => None,
            };
            if let Some((t, what)) = total {
                lines.push(format!("{} {}/{}", what, (v * t / 100.0).round() as u32, t as u32));
            }
        }
        if let Some((_, pct)) = snap.achievements.iter().find(|(id, _)| id == "30") {
            lines.push(trf!("escaneamentos WAiNK {}/89", "WAiNK scans {}/89", (f64::from(*pct) * 0.89).round() as u32));
        }
        if !lines.is_empty() {
            ui.label(egui::RichText::new(lines.join(" · ")).size(11.5).color(Color32::from_rgb(175, 160, 200)))
                .on_hover_text(tr!("Contadores do próprio jogo", "The game's own counters"));
        }
        let Some(a) = self.mapv.atlas.clone() else { return };
        let ticked = |kind: &str| a.kind_locs(kind).iter().filter(|l| self.is_taken(&l.id)).count() as u32;
        let mut missing = Vec::new();
        if let Some((_, pct)) = snap.achievements.iter().find(|(id, _)| id == "30") {
            let game = (f64::from(*pct) * 0.89).round() as u32;
            if game > ticked("waink") {
                missing.push(("waink", game - ticked("waink"), tr!("escaneamentos WAiNK", "WAiNK scans")));
            }
        }
        if let Some((_, v)) = snap.stats.iter().find(|(n, _)| n == "HERO_STAT_4") {
            let game = (v * 0.8).round() as u32;
            let cars = a.kind_locs("vehicle").iter().filter(|l| l.what == "Standout vehicle" && self.is_taken(&l.id)).count() as u32;
            if game > cars {
                missing.push(("vehicle", game - cars, tr!("carros de coleção", "collection cars")));
            }
        }
        for (kind, n, what) in missing {
            ui.colored_label(Color32::from_rgb(240, 180, 60), trf!("⚠ O jogo conta {} {} que o mapa não tem marcados (pegos antes de usar o mapa).", "⚠ The game counts {} {} the map has not ticked (found before using the map).", n, what));
            if ui.small_button(tr!("Marcar pela lista", "Tick from the list")).clicked() {
                self.mapv.check_kind = kind.into();
                self.mapv.checklist = true;
            }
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
            let kinds: Vec<_> = a.kinds.iter().filter(|k| k.found && a.kind_count(&k.key) > 0).collect();
            egui::ComboBox::from_id_salt("lista-tipo")
                .selected_text(kinds.iter().find(|k| k.key == self.mapv.check_kind).map(|k| format!("{} {}", k.icon, crate::mapa::achievements::kind_name(&k.key, &k.name))).unwrap_or_default())
                .show_ui(ui, |ui| {
                    for k in &kinds {
                        ui.selectable_value(&mut self.mapv.check_kind, k.key.clone(), format!("{} {}", k.icon, crate::mapa::achievements::kind_name(&k.key, &k.name)));
                    }
                });
            let kind = self.mapv.check_kind.clone();
            let mut groups: std::collections::BTreeMap<String, Vec<&Loc>> = Default::default();
            for l in a.kind_locs(&kind) {
                groups.entry(if l.what.is_empty() { tr!("Outros", "Others").to_string() } else { crate::mapa::achievements::type_name(&l.what) }).or_default().push(l);
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr!("Região inteira:", "Whole region:"));
                let mut areas: Vec<String> = a.kind_locs(&kind).iter().filter(|l| !l.area.is_empty()).map(|l| l.area.clone()).collect();
                areas.sort();
                areas.dedup();
                egui::ComboBox::from_id_salt("lista-area").selected_text(if self.mapv.check_area.is_empty() { tr!("escolha…", "choose…").to_string() } else { self.mapv.check_area.clone() }).show_ui(ui, |ui| {
                    for ar in &areas {
                        ui.selectable_value(&mut self.mapv.check_area, ar.clone(), ar);
                    }
                });
                if ui.add_enabled(!self.mapv.check_area.is_empty(), egui::Button::new(tr!("Marcar tudo de lá", "Tick all there"))).clicked() {
                    for l in a.kind_locs(&kind).iter().filter(|l| l.area == self.mapv.check_area) {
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
        let Some(l) = a.loc(&id).filter(|l| !self.is_taken(&l.id)) else {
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
        let pin_kind = l.kind.clone();
        let pin_rgb = a.kind(&l.kind).map_or([180, 180, 180], |k| k.colour);
        let name = crate::mapa::tradu::name(&l.name);
        let description = crate::mapa::tradu::text(&l.description).0;
        let community = l.community;
        let mut answer = None;
        let body = |ui: &mut egui::Ui, answer: &mut Option<u8>| {
            ui.horizontal_top(|ui| {
                let (glyph_rect, _) = ui.allocate_exact_size(vec2(40.0, 46.0), egui::Sense::hover());
                icons::draw_sidebar_dot(ui.painter(), glyph_rect.center(), &pin_kind, pin_rgb, true);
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
        // Mixed: tile de 1024 px, nível z = 2^(z+2) px/unidade (medido
        // 2026-12-18). Troca meio nível antes do 1:1 (ver tile_z): o nível
        // mais grosso que cobre a tela mostrava o webp macio borrado.
        let z = tile_z(scale, painter.ctx().pixels_per_point());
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
                    // Guide labels: slate words with a white halo, quiet
                    // over blocks and water alike (mockup mapa-novo).
                    outlined(painter, at, spaced.trim_end(), label_size, Color32::from_rgba_unmultiplied(93, 104, 114, label_alpha));
                }
            }
            // Despoluição por zoom (mockup do mapa limpo, 2026-12-19). Três
            // níveis, cada um mostrando só o que dá pra ler nele:
            // - longe: categorias principais soltas; o resto (colecionável
            //   miúdo incluso) vira cluster discreto com contagem;
            // - médio: colecionáveis sólidos com respiro; atividades, crime
            //   e lugares seguem agrupados em cluster maior;
            // - perto: tudo do filtro ativo, ícone maior; colisão na tela
            //   vira cluster pequeno em vez de empilhar.
            // Agrupamento em duas passadas estáveis ao arrastar (só o zoom
            // reagrupa, senão pisca): primeiro células fixas no mapa, em
            // passos de potência de dois, cruzando categorias (o anel do
            // cluster leva a cor da categoria dominante); depois uma fusão
            // por colisão entre centros vizinhos, para o respiro valer
            // também na fronteira entre células. Item isolado na célula
            // desenha solto em qualquer nível (o dobrão sozinho no mar).
            // Selecionado e destino da rota nunca entram em cluster.
            let tier = zoom_tier(self.mapv.scale);
            let wide = rect.expand(160.0);
            let kind_no: HashMap<&str, i32> = a.kinds.iter().enumerate().map(|(n, k)| (k.key.as_str(), n as i32)).collect();
            let selected = match &self.mapv.selected {
                Some(Sel::Loc(id)) => Some(id.clone()),
                _ => None,
            };
            let pinned = match &self.mapv.pinned_route {
                Some(Sel::Loc(id)) => Some(id.clone()),
                _ => None,
            };
            // (célula em px na tela, classe do balde): classe negativa agrupa
            // cruzando categorias; longe, categoria principal agrupa só com
            // ela mesma, em célula menor, para continuar legível solta.
            let bucket = |group: &str, kind: &str| -> (f32, i32) {
                match tier {
                    ZoomTier::Far if is_main_kind(kind) => (40.0, kind_no.get(kind).copied().unwrap_or(-1)),
                    ZoomTier::Far => (64.0, -1),
                    ZoomTier::Mid if group == "Collectibles" => (40.0, -2),
                    ZoomTier::Mid => (64.0, -1),
                    ZoomTier::Near => (near_bucket_px(self.mapv.scale), -3),
                }
            };
            struct Entry {
                locs: Vec<usize>,
                /// Centro em unidades do mapa (centroide do balde).
                center: Pos2,
                /// 3 selecionado, 2 rota, 1 tem item por pegar, 0 tudo pego.
                priority: u8,
            }
            let mut cells: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
            let mut order = Vec::new();
            let mut entries: Vec<Entry> = Vec::new();
            for (i, l) in a.locs.iter().enumerate() {
                if !self.loc_shown(a, l) {
                    continue;
                }
                let at = self.to_screen(rect, pos2(l.x, l.y));
                if !wide.contains(at) {
                    continue;
                }
                let priority = if selected.as_deref() == Some(l.id.as_str()) {
                    3
                } else if pinned.as_deref() == Some(l.id.as_str()) {
                    2
                } else {
                    0
                };
                if priority > 0 {
                    entries.push(Entry { locs: vec![i], center: pos2(l.x, l.y), priority });
                    continue;
                }
                let group = a.kind(&l.kind).map_or("", |k| k.group.as_str());
                let (px, class) = bucket(group, &l.kind);
                let cell = 2f32.powf((px / self.mapv.scale).log2().round());
                let key = ((l.x / cell).floor() as i32, (l.y / cell).floor() as i32, class);
                let e = cells.entry(key).or_default();
                if e.is_empty() {
                    order.push(key);
                }
                e.push(i);
            }
            for key in order {
                let list = cells.remove(&key).unwrap_or_default();
                let mid = list.iter().fold(Vec2::ZERO, |s, i| s + vec2(a.locs[*i].x, a.locs[*i].y)) / list.len().max(1) as f32;
                let priority = u8::from(list.iter().any(|i| !self.is_taken(&a.locs[*i].id)));
                entries.push(Entry { locs: list, center: mid.to_pos2(), priority });
            }
            // Fusão por colisão: centros mais perto que o respiro do nível
            // viram um cluster só (o de trás entra no da frente). Ordem
            // determinística — prioridade, tamanho, primeiro item — para o
            // arrastar não trocar quem fica solto. Nada funde para dentro do
            // selecionado/rota: eles ficam sempre visíveis.
            let sep = cluster_sep(self.mapv.scale);
            entries.sort_by(|x, y| {
                y.priority.cmp(&x.priority).then(y.locs.len().cmp(&x.locs.len())).then(x.locs.first().cmp(&y.locs.first()))
            });
            let mut placed: Vec<Entry> = Vec::new();
            let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
            for entry in entries {
                let at = self.to_screen(rect, entry.center);
                let cell = ((at.x / sep).floor() as i32, (at.y / sep).floor() as i32);
                let mut host = None;
                if entry.priority < 2 {
                    'search: for dx in -1..=1 {
                        for dy in -1..=1 {
                            for &n in grid.get(&(cell.0 + dx, cell.1 + dy)).into_iter().flatten() {
                                if placed[n].priority < 2 && self.to_screen(rect, placed[n].center).distance(at) < sep {
                                    host = Some(n);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
                match host {
                    Some(n) => {
                        placed[n].priority = placed[n].priority.max(entry.priority);
                        placed[n].locs.extend(entry.locs);
                    }
                    None => {
                        grid.entry(cell).or_default().push(placed.len());
                        placed.push(entry);
                    }
                }
            }
            // Cluster embaixo, pino solto por cima.
            for pass in 0..2 {
                for entry in &placed {
                    if (entry.locs.len() > 1) != (pass == 0) {
                        continue;
                    }
                    if entry.locs.len() > 1 {
                        let at = self.to_screen(rect, entry.center);
                        if !inside.contains(at) {
                            continue;
                        }
                        // Cluster aberto pelo clique: leque de ícones
                        // individuais ao redor do ponto, com fio até o centro
                        // — cada um clicável e com o próprio tooltip.
                        let expanded = !self.mapv.expanded_cluster.is_empty()
                            && entry.locs.iter().all(|i| self.mapv.expanded_cluster.contains(&a.locs[*i].id));
                        if expanded {
                            let n = entry.locs.len();
                            let radius = (34.0 + n as f32 * 5.0).clamp(40.0, 78.0);
                            for (k, &i) in entry.locs.iter().enumerate() {
                                let l = &a.locs[i];
                                let ang = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::TAU / n as f32;
                                let tip = at + vec2(ang.cos(), ang.sin()) * radius;
                                // Leque do mockup: fio rosa tracejado do
                                // centro ao glifo, com respiro branco atrás.
                                let dir = tip - at;
                                let len = dir.length().max(1.0);
                                let mut d = 4.0;
                                while d < len - 6.0 {
                                    let a = at + dir * (d / len);
                                    let b = at + dir * ((d + 5.0).min(len - 4.0) / len);
                                    painter.line_segment([a, b], egui::Stroke::new(3.4, Color32::from_white_alpha(200)));
                                    painter.line_segment([a, b], egui::Stroke::new(1.8, Color32::from_rgb(255, 42, 145)));
                                    d += 9.0;
                                }
                                let found = self.is_taken(&l.id);
                                let fallback_rgb = a.kind(&l.kind).map_or([180, 180, 180], |kk| kk.colour);
                                let is_selected = selected.as_deref() == Some(l.id.as_str());
                                let is_pinned = pinned.as_deref() == Some(l.id.as_str());
                                let head = icons::draw_pin(painter, tip, &l.kind, fallback_rgb, found, is_selected, is_pinned, self.mapv.scale);
                                marks.push((head, Mark::Loc(i)));
                            }
                            painter.circle(at, 3.5, Color32::WHITE, egui::Stroke::new(1.2, Color32::from_black_alpha(140)));
                            marks.push((at, Mark::Bubble(at, entry.locs.clone())));
                            continue;
                        }
                        let kind = dominant_kind(entry.locs.iter().map(|i| a.locs[*i].kind.as_str()), &kind_no);
                        let fallback_rgb = a.kind(kind).map_or([180, 180, 180], |k| k.colour);
                        let all_taken = entry.locs.iter().all(|i| self.is_taken(&a.locs[*i].id));
                        icons::draw_cluster(painter, at, entry.locs.len(), kind, fallback_rgb, all_taken);
                        marks.push((at, Mark::Bubble(at, entry.locs.clone())));
                    } else if let Some(&i) = entry.locs.first() {
                        let l = &a.locs[i];
                        let tip = self.to_screen(rect, pos2(l.x, l.y));
                        if !inside.contains(tip) {
                            continue;
                        }
                        let found = self.is_taken(&l.id);
                        let fallback_rgb = a.kind(&l.kind).map_or([180, 180, 180], |k| k.colour);
                        let is_selected = selected.as_deref() == Some(l.id.as_str());
                        let is_pinned = pinned.as_deref() == Some(l.id.as_str());
                        // UM caminho só: glifo sólido solto, sem disco atrás.
                        let head = icons::draw_pin(painter, tip, &l.kind, fallback_rgb, found, is_selected, is_pinned, self.mapv.scale);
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
            let chosen = self.mapv.selected == Some(Sel::Point(p.id.clone()));
            let mark = if taken {
                "✔".to_owned()
            } else if when == When::Lost {
                "✖".to_owned()
            } else if when == When::LastChance {
                "!".to_owned()
            } else {
                p.category.chars().next().map_or_else(|| "•".to_owned(), |c| c.to_uppercase().collect())
            };
            // Letra solta na cor da categoria, halo branco atrás — sem disco.
            let size = if taken { 15.0 } else { 19.0 } + if when == When::LastChance && !taken { 4.0 * pulse } else { 0.0 };
            for (dx, dy) in [(0.0, 1.4), (-1.2, 0.0), (1.2, 0.0), (0.0, -1.2)] {
                painter.text(at + vec2(dx, dy), egui::Align2::CENTER_CENTER, &mark, egui::FontId::proportional(size), Color32::from_white_alpha(220));
            }
            painter.text(at, egui::Align2::CENTER_CENTER, &mark, egui::FontId::proportional(size), fill);
            if chosen {
                let half = 15.0;
                for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let corner = at + vec2(sx * half, sy * half);
                    painter.line_segment([corner, corner - vec2(sx * 6.0, 0.0)], egui::Stroke::new(2.5, Color32::WHITE));
                    painter.line_segment([corner, corner - vec2(0.0, sy * 6.0)], egui::Stroke::new(2.5, Color32::WHITE));
                }
            }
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
            Sel::Loc(id) => self.mapv.atlas.as_ref().and_then(|a| a.loc(id)).map(|l| pos2(l.x, l.y)),
            Sel::Point(id) => self.mapv.map.points.iter().find(|p| &p.id == id).map(|p| pos2(p.x * 1024.0, p.y * 1024.0)),
        };
        let Some(tu) = target_u else { return };
        let ts = self.to_screen(rect, tu);
        let cyan = Color32::from_rgb(56, 232, 245);
        // Cantos de mira no destino, nenhum anel circular ao redor do pino.
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = ts + vec2(sx * 18.0, sy * 18.0);
            painter.line_segment([corner, corner - vec2(sx * 8.0, 0.0)], egui::Stroke::new(2.2, cyan.gamma_multiply(0.85)));
            painter.line_segment([corner, corner - vec2(0.0, sy * 8.0)], egui::Stroke::new(2.2, cyan.gamma_multiply(0.85)));
        }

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

    /// Mixed: what is at its last chance in the current chapter, whether
    /// there is no missable data at all, and where the first one is.
    /// Recomputed only when the chapter, the atlas or what is taken
    /// changed; a UI frame otherwise reuses the cache.
    fn missable_state(&mut self) -> (Vec<String>, bool, Option<(Sel, Pos2)>) {
        let chapter = self.mapv.map.chapter;
        let atlas_at = self.mapv.atlas.as_ref().map_or(0, |a| std::sync::Arc::as_ptr(a) as usize);
        let taken = self.mapv.map.taken.len() + self.save_pins.ids.len();
        let fresh = self
            .mapv
            .chapter_cache
            .as_ref()
            .is_some_and(|(c, at, n, _, _, _)| *c == chapter && *at == atlas_at && *n == taken);
        if !fresh {
            let missable = self.mapv.missable.get_or_insert_with(super::missable::load).clone();
            let mut last: Vec<String> = Vec::new();
            let mut first: Option<(Sel, Pos2)> = None;
            if let Some(atlas) = self.mapv.atlas.clone() {
                for l in &atlas.locs {
                    let c = missable.get(&l.id).or_else(|| missable.get(&l.key)).copied();
                    if let Some(c) = c
                        && super::missable::when(c, chapter) == When::LastChance
                        && !self.is_taken(&l.id)
                    {
                        last.push(if l.name.is_empty() { l.kind.clone() } else { l.name.clone() });
                        first.get_or_insert_with(|| (Sel::Loc(l.id.clone()), pos2(l.x, l.y)));
                    }
                }
            }
            for p in &self.mapv.map.points {
                if p.when(chapter) == When::LastChance && !self.mapv.map.taken.contains(&p.id) {
                    last.push(p.name.clone());
                    first.get_or_insert_with(|| (Sel::Point(p.id.clone()), pos2(p.x * 1024.0, p.y * 1024.0)));
                }
            }
            // Inerte sem dados: no perdiveis.tsv entries and no own point
            // with a last chapter — nothing is warned about, nothing is
            // filtered, and the card says so instead of inventing a list.
            let no_list = missable.is_empty() && self.mapv.map.points.iter().all(|p| p.until == 0);
            self.mapv.chapter_cache = Some((chapter, atlas_at, taken, last, no_list, first));
        }
        let (_, _, _, last, no_list, first) = self.mapv.chapter_cache.as_ref().expect("just computed");
        (last.clone(), *no_list, first.clone())
    }

    /// Whether any missable data exists (the "só o que dá pra perder"
    /// switch and filter stay inert without it).
    fn missable_has_data(&mut self) -> bool {
        !self.missable_state().1
    }

    /// EXIBIR + NÃO PERCA (mockup mapa-novo): switches for hiding what was
    /// collected, only-what-can-be-lost, the route through what is missing
    /// (preserved from build 26's route piece, now reachable), following
    /// and the trail; then the chapter card. Returns whether the saved map
    /// changed.
    fn exibir_e_nao_perca(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        section_title(ui, tr!("EXIBIR", "SHOW"));
        if switch_row(ui, tr!("Esconder coletados", "Hide collected"), self.mapv.map.hide_taken, true) {
            self.mapv.map.hide_taken = !self.mapv.map.hide_taken;
            changed = true;
        }
        let has_data = self.missable_has_data();
        if switch_row(ui, tr!("Só o que dá pra perder", "Only what can be lost"), self.mapv.only_last_chance && has_data, has_data) {
            self.mapv.only_last_chance = !self.mapv.only_last_chance;
        }
        if !has_data {
            self.mapv.only_last_chance = false;
        }
        if switch_row(ui, tr!("Rota dos que faltam", "Route to what is missing"), self.mapv.show_route, true) {
            self.mapv.show_route = !self.mapv.show_route;
            self.mapv.route = None;
        }
        ui.weak(tr!(
            "Rota: os que faltam mais perto de você, na ordem mais curta (linha reta, não segue ruas).",
            "Route: the nearest missing ones, in the shortest order (straight lines, not roads)."
        ))
        .on_hover_text(tr!("Precisa do jogo aberto pelo launcher (posição ao vivo)", "Needs the game started from the launcher (live position)"));
        // Radar no jogo (mx_radar): the toggle lives in Configurar PC;
        // here it is only reported, so the map never flips a setting it
        // does not own. Its list follows the CAMADAS below.
        ui.label(egui::RichText::new(if self.radar_on {
            tr!("Radar no jogo: ligado — segue as camadas ligadas, sem os já pegos.", "In-game radar: on — follows the layers that are on, without what was collected.")
        } else {
            tr!("Radar no jogo: desligado (liga em Configurar PC).", "In-game radar: off (turn it on in Configure PC).")
        }).size(11.5).color(Color32::from_rgb(175, 160, 200)));
        if switch_row(ui, tr!("Seguir o jogador", "Follow the player"), self.mapv.follow, true) {
            self.mapv.follow = !self.mapv.follow;
            self.mapv.paused_at = None;
        }
        if switch_row(ui, tr!("Mostrar o caminho", "Show the path"), self.mapv.show_trail, true) {
            self.mapv.show_trail = !self.mapv.show_trail;
        }
        let live_pos = self.mapv.live.as_ref().and_then(|l| l.snapshot().pos);
        if live_pos.is_some() && ui.small_button(tr!("📍 Ir até mim", "📍 Go to me")).clicked() {
            self.mapv.follow = true;
            self.mapv.near_player = false;
        }
        self.live_counters(ui);

        section_title(ui, tr!("NÃO PERCA", "DON'T MISS"));
        let mut chapter = self.mapv.map.chapter;
        if ui
            .add(egui::DragValue::new(&mut chapter).range(1..=40).prefix(tr!("Capítulo ", "Chapter ")))
            .on_hover_text(tr!("O capítulo da história em que você está", "The story chapter you are in"))
            .changed()
        {
            self.mapv.map.chapter = chapter;
            changed = true;
        }
        let (last, no_list, first) = self.missable_state();
        let chapter = self.mapv.map.chapter;
        if no_list {
            // Inerte sem dados: declared, grey, no invented warning.
            egui::Frame::new()
                .fill(Color32::from_rgb(30, 22, 48))
                .stroke(egui::Stroke::new(1.0, Color32::from_rgb(70, 54, 102)))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(tr!(
                        "Sem lista de itens perdíveis (perdiveis.tsv na pasta do mapa): nada a avisar por capítulo.",
                        "No list of missable items (perdiveis.tsv in the map folder): nothing to warn about by chapter."
                    )).size(12.5).color(Color32::from_rgb(155, 138, 185)));
                    if ui.small_button(tr!("Recarregar a lista", "Reload the list")).clicked() {
                        self.mapv.missable = None;
                        self.mapv.chapter_cache = None;
                    }
                });
        } else if last.is_empty() {
            egui::Frame::new()
                .fill(Color32::from_rgb(24, 34, 40))
                .stroke(egui::Stroke::new(1.0, Color32::from_rgb(42, 130, 152)))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(trf!(
                        "Nada sai do mapa depois do capítulo {chapter}.",
                        "Nothing leaves the map after chapter {chapter}."
                    )).size(12.5).color(Color32::from_rgb(170, 225, 215)));
                });
        } else {
            let n = last.len();
            let resp = egui::Frame::new()
                .fill(Color32::from_rgb(46, 20, 40))
                .stroke(egui::Stroke::new(1.2, Color32::from_rgb(255, 42, 145).gamma_multiply(0.7)))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(trf!(
                        "Antes do capítulo {}: {} item(ns) saem do mapa e ainda faltam. Toque pra ver onde.",
                        "Before chapter {}: {} item(s) leave the map and are still missing. Tap to see where.",
                        chapter + 1, n
                    )).size(12.5).color(Color32::from_rgb(255, 205, 225)));
                })
                .response
                .interact(egui::Sense::click());
            let resp = resp.on_hover_text(last.join("\n"));
            if resp.clicked()
                && let Some((sel, at)) = first
            {
                self.mapv.selected = Some(sel);
                self.go_to(at);
            }
        }
        changed
    }

    /// Mixed: the route through the nearest missing collectibles of the
    /// kinds shown (`route`), replanned every three seconds from where the
    /// player is.
    fn draw_collect_route(&mut self, painter: &egui::Painter, rect: Rect) {
        if !self.mapv.show_route {
            return;
        }
        let player = self.mapv.live.as_ref().and_then(|l| l.snapshot().pos).filter(|(_, ago)| *ago < 120.0).map(|(p, _)| p);
        let Some(pu) = player else { return };
        if self.mapv.route.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 3) {
            let Some(atlas) = self.mapv.atlas.clone() else { return };
            let missing: Vec<(f32, f32)> = atlas
                .locs
                .iter()
                .filter(|l| atlas.kind(&l.kind).is_some_and(|k| k.found) && self.loc_shown(&atlas, l) && !self.is_taken(&l.id))
                .map(|l| (l.x, l.y))
                .collect();
            let order = super::route::plan((pu.x, pu.y), &missing);
            self.mapv.route = Some((std::time::Instant::now(), order.into_iter().map(|i| pos2(missing[i].0, missing[i].1)).collect()));
        }
        let Some((_, stops)) = &self.mapv.route else { return };
        let colour = Color32::from_rgb(255, 150, 60);
        let mut at = self.to_screen(rect, pu);
        for (n, stop) in stops.iter().enumerate() {
            let s = self.to_screen(rect, *stop);
            painter.line_segment([at, s], egui::Stroke::new(2.0, colour.gamma_multiply(0.8)));
            painter.circle_filled(s, 8.0, Color32::from_rgba_unmultiplied(18, 12, 32, 230));
            painter.circle_stroke(s, 8.0, egui::Stroke::new(1.5, colour));
            painter.text(s, egui::Align2::CENTER_CENTER, (n + 1).to_string(), egui::FontId::proportional(10.0), Color32::WHITE);
            at = s;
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
        let Some(l) = a.loc(id) else { return false };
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
                    // Modos atlas/balão removidos (2026-12-18): pino é
                    // sempre o glifo solto, sem opção de disco.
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
                    // Anéis de progresso (mockup): o total e as maiores
                    // camadas colecionáveis, cada uma na cor do seu glifo.
                    // Contagem manual + save, como o número acima.
                    let mut ring_kinds: Vec<(&atlas::Kind, usize, usize)> = a
                        .kinds
                        .iter()
                        .filter(|k| k.found)
                        .filter_map(|k| counts.get(k.key.as_str()).map(|&(f, t)| (k, f, t)))
                        .filter(|(_, _, t)| *t > 0)
                        .collect();
                    ring_kinds.sort_by(|x, y| y.2.cmp(&x.2).then(x.0.key.cmp(&y.0.key)));
                    ring_kinds.truncate(5);
                    let cell = (ui.available_width() / 3.0).max(64.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        progress_ring(ui, cell, total_found as f32 / total_all.max(1) as f32, Color32::from_rgb(255, 42, 145), tr!("Total", "Total"));
                        for (k, f, t) in &ring_kinds {
                            let name = crate::mapa::achievements::kind_name(&k.key, &k.name);
                            progress_ring(ui, cell, *f as f32 / (*t).max(1) as f32, icons::kind_color(&k.key, k.colour), &name);
                        }
                    });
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
            if ui.small_button(tr!("☑ Marcar em lote (Progresso)…", "☑ Batch tick (Progress)…")).clicked() {
                self.mapv.checklist = true;
            }
            // EXIBIR + NÃO PERCA antes das camadas: a lista de camadas é
            // longa e os switches do mockup não podem ficar enterrados.
            changed |= self.exibir_e_nao_perca(ui);
            section_title(ui, tr!("CAMADAS", "LAYERS"));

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
                            // Nome cortado antes da contagem e do switch.
                            let name_clip = Rect::from_min_max(pos2(row_r.left() + 28.0, row_r.top()), pos2(row_r.right() - 92.0, row_r.bottom()));
                            ui.painter().with_clip_rect(name_clip).text(pos2(row_r.left() + 28.0, row_r.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), name_col);
                            let count_txt = if k.found { format!("{f}/{t}") } else { t.to_string() };
                            ui.painter().text(pos2(row_r.right() - 46.0, row_r.center().y), egui::Align2::RIGHT_CENTER, count_txt, egui::FontId::proportional(12.0), Color32::from_rgb(145, 130, 172));
                            // Camada ligável (mockup): switch rosa/cinza.
                            let pill = Rect::from_min_size(pos2(row_r.right() - 38.0, row_r.center().y - 9.5), vec2(34.0, 19.0));
                            switch_pill(ui.painter(), pill, shown, true);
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
        section_title(ui, tr!("LEGENDA", "LEGEND"));
        ui.label(egui::RichText::new(tr!(
            "Ícone é glifo solto, fora de qualquer círculo, na cor do item · ✔ verde = já coletado (save ou manual) · número rosa = cluster, clique aproxima ou abre em leque · fio rosa tracejado = leque aberto.",
            "Icons are loose glyphs, outside any circle, in the item's colour · green ✔ = already collected (save or manual) · pink number = cluster, click to zoom in or fan out · pink dashed line = open fan."
        )).size(11.5).color(Color32::from_rgb(175, 160, 200)));
        if changed {
            self.save_map();
        }
    }
}

/// A section title in the side panel (mockup: cyan, spaced, small).
fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(egui::RichText::new(text).size(11.0).strong().color(Color32::from_rgb(38, 221, 225)).extra_letter_spacing(1.6));
    ui.add_space(2.0);
}

/// The mockup's switch: pink pill with a white knob when on, dark when
/// off, greyed and unclickable when disabled (inert without data).
fn switch_pill(painter: &egui::Painter, rect: Rect, on: bool, enabled: bool) {
    let fill = if !enabled {
        Color32::from_rgb(52, 40, 74)
    } else if on {
        Color32::from_rgb(255, 42, 145)
    } else {
        Color32::from_rgb(70, 51, 95)
    };
    painter.rect_filled(rect, rect.height() / 2.0, fill);
    let knob_r = rect.height() / 2.0 - 3.0;
    let knob_x = if on { rect.right() - knob_r - 3.0 } else { rect.left() + knob_r + 3.0 };
    let knob = if enabled { Color32::WHITE } else { Color32::from_white_alpha(110) };
    painter.circle_filled(pos2(knob_x, rect.center().y), knob_r, knob);
}

/// One EXIBIR row: label left, switch right; true when clicked (never
/// when disabled).
fn switch_row(ui: &mut egui::Ui, label: &str, on: bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::click());
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 10));
    }
    let colour = if enabled { Color32::WHITE } else { Color32::from_rgb(115, 102, 140) };
    ui.painter().text(pos2(rect.left() + 4.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5), colour);
    let pill = Rect::from_min_size(pos2(rect.right() - 42.0, rect.center().y - 11.0), vec2(38.0, 22.0));
    switch_pill(ui.painter(), pill, on, enabled);
    enabled && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A progress ring (mockup PROGRESSO): dark track, coloured arc from the
/// top, percentage in the middle, name under it. `frac` is found/total.
fn progress_ring(ui: &mut egui::Ui, width: f32, frac: f32, colour: Color32, name: &str) {
    ui.allocate_ui(vec2(width, 86.0), |ui| {
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(58.0, 58.0), egui::Sense::hover());
            let centre = rect.center();
            let radius = 24.0;
            let painter = ui.painter();
            painter.circle_stroke(centre, radius, egui::Stroke::new(6.0, Color32::from_rgb(51, 32, 79)));
            let frac = frac.clamp(0.0, 1.0);
            if frac > 0.0 {
                let steps = ((frac * 64.0) as usize).max(2);
                let pts: Vec<Pos2> = (0..=steps)
                    .map(|i| {
                        let ang = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU * i as f32 / steps as f32;
                        centre + vec2(ang.cos(), ang.sin()) * radius
                    })
                    .collect();
                painter.add(egui::Shape::line(pts, egui::Stroke::new(6.0, colour)));
            }
            painter.text(centre, egui::Align2::CENTER_CENTER, format!("{}%", (frac * 100.0).round() as u32), egui::FontId::proportional(13.0), Color32::WHITE);
            let short: String = name.chars().take(13).collect();
            ui.label(egui::RichText::new(short).size(10.5).color(Color32::from_rgb(203, 184, 230)));
        });
    });
}

/// Slate words with a white halo, centred on `at`.
/// Mixed phase 3: depth over the flat sea — the view's centre stays lit, the
/// edges sink a little, like the mockup's radial sea. Four gradient strips;
/// cheap, no texture, drawn under the pins.
fn draw_depth(painter: &egui::Painter, rect: Rect, night: bool) {
    let edge = Color32::from_black_alpha(if night { 46 } else { 34 }); // mockup vignette ~10%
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
        painter.galley(pos + vec2(dx, dy), galley.clone(), Color32::from_white_alpha(205));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_tiers_match_the_clean_map_mockup() {
        // Enquadramento da ilha (~1,8) é longe; jogador (10) é perto.
        assert_eq!(zoom_tier(1.84), ZoomTier::Far);
        assert_eq!(zoom_tier(3.49), ZoomTier::Far);
        assert_eq!(zoom_tier(3.5), ZoomTier::Mid);
        assert_eq!(zoom_tier(8.99), ZoomTier::Mid);
        assert_eq!(zoom_tier(9.0), ZoomTier::Near);
        assert_eq!(zoom_tier(PLAYER_SCALE), ZoomTier::Near);
    }

    #[test]
    fn cluster_opens_as_you_zoom_in() {
        // Respiro e célula encolhem perto: aproximar separa o cluster.
        assert_eq!(cluster_sep(1.84), 48.0);
        assert_eq!(cluster_sep(5.0), 42.0);
        assert_eq!(cluster_sep(10.0), 40.0);
        assert!(cluster_sep(16.0) < cluster_sep(10.0));
        assert!(cluster_sep(32.0) < cluster_sep(16.0));
        assert!(near_bucket_px(32.0) < near_bucket_px(10.0));
        // Clique enquadra o conteúdo; mesmo ponto pede o máximo (leque).
        assert_eq!(cluster_frame_scale(0.0), MAX_SCALE);
        assert!((cluster_frame_scale(15.0) - 10.0).abs() < 0.01);
        assert_eq!(cluster_frame_scale(1.0), MAX_SCALE);
    }

    #[test]
    fn tile_level_switches_before_one_to_one() {
        // Enquadramento longe usa nível baixo; rua a rua, nível fundo.
        assert_eq!(tile_z(1.84, 1.0), 0);
        // Escala 8: nível 1 seria 8 px/unidade = 1:1 borrado; vai de 2.
        assert_eq!(tile_z(8.0, 1.0), 2);
        assert_eq!(tile_z(10.0, 1.0), 2);
        assert_eq!(tile_z(48.0, 1.0), atlas::MAX_Z);
        // Tela retina pede um nível a mais na mesma escala.
        assert!(tile_z(8.0, 2.0) > tile_z(8.0, 1.0));
    }

    #[test]
    fn only_main_kinds_draw_loose_far_away() {
        for kind in ["store", "shop", "safehouse", "vehicle", "bridge", "stunt", "waink"] {
            assert!(is_main_kind(kind), "{kind}");
        }
        for kind in ["card", "doubloon", "flamingo", "loot", "gang", "food"] {
            assert!(!is_main_kind(kind), "{kind}");
        }
    }

    #[test]
    fn cluster_ring_takes_the_dominant_kind() {
        let order: HashMap<&str, i32> = [("card", 0), ("doubloon", 1), ("flamingo", 2)].into_iter().collect();
        assert_eq!(dominant_kind(["card", "doubloon", "doubloon"].into_iter(), &order), "doubloon");
        // Empate: ordem do atlas, determinística.
        assert_eq!(dominant_kind(["flamingo", "card"].into_iter(), &order), "card");
        assert_eq!(dominant_kind([].into_iter(), &order), "");
    }

    #[test]
    fn guide_palette_classes_match_the_mockup() {
        // Source palette as measured in the tree.
        assert_eq!(tile_class(1.0, 90.0, 144.0), TileClass::Sea);
        assert_eq!(tile_class(120.0, 110.0, 150.0), TileClass::Building); // dark lavender
        assert_eq!(tile_class(180.0, 175.0, 205.0), TileClass::Block); // light lavender
        assert_eq!(tile_class(235.0, 233.0, 240.0), TileClass::Street); // lightest
        assert_eq!(tile_class(240.0, 228.0, 190.0), TileClass::Highway); // warm pale
        assert_eq!(tile_class(215.0, 190.0, 140.0), TileClass::Sand);
        assert_eq!(tile_class(140.0, 175.0, 140.0), TileClass::Park);
    }

    #[test]
    fn guide_targets_are_the_mockup_hexes() {
        // Auditoria de cores (mapa-novo.html): os alvos são os hexes do
        // mockup, não aproximações lembradas.
        assert_eq!(guide_colour(TileClass::Sand, 190.0).0, (222.0, 196.0, 143.0)); // #dec48f
        assert_eq!(guide_colour(TileClass::Park, 165.0).0, (168.0, 189.0, 166.0)); // #a8bda6
        assert_eq!(guide_colour(TileClass::Highway, 225.0).0, (242.0, 231.0, 201.0)); // #f2e7c9
        assert_eq!(guide_colour(TileClass::Street, 232.0).0, (238.0, 241.0, 242.0)); // #eef1f2
        let sea = guide_colour(TileClass::Sea, 40.0).0;
        assert_eq!(sea, (15.0, 135.0, 168.0)); // #0f87a8
        let sea = guide_colour(TileClass::Sea, 220.0).0;
        assert_eq!(sea, (31.0, 168.0, 196.0)); // #1fa8c4
        let roof = guide_colour(TileClass::Building, 220.0).0;
        assert_eq!(roof, (198.0, 211.0, 222.0)); // #c6d3de
        let block = guide_colour(TileClass::Block, 220.0).0;
        assert_eq!(block, (167.0, 176.0, 184.0)); // #a7b0b8
        assert_eq!(WATER, Color32::from_rgb(21, 152, 184)); // #1598b8
    }

    #[test]
    fn guide_grade_recolours_and_gives_buildings_volume() {
        // 24x24: sea top, street middle, one building block, sand bottom.
        let mut img = image::RgbaImage::new(24, 24);
        for y in 0..24 {
            for x in 0..24 {
                let px = if y < 6 {
                    [1, 90, 144, 255]
                } else if (8..16).contains(&x) && (9..17).contains(&y) {
                    [120, 110, 150, 255]
                } else if y > 19 {
                    [215, 190, 140, 255]
                } else {
                    [235, 233, 240, 255]
                };
                img.put_pixel(x, y, image::Rgba(px));
            }
        }
        grade_tile(&mut img, false, 3);
        let sea = img.get_pixel(2, 2).0;
        assert!(sea[1] > 130 && sea[2] > 160 && sea[0] < 60, "turquoise water: {sea:?}");
        let roof = img.get_pixel(11, 12).0;
        assert!(roof[2] > roof[0] && roof[0] > 140, "blue-grey roof: {roof:?}");
        // East wall darker than the roof, south wall in between.
        let east = img.get_pixel(15, 12).0;
        let south = img.get_pixel(11, 16).0;
        assert!(east[0] < south[0] && south[0] < roof[0], "walls shade: roof {roof:?} south {south:?} east {east:?}");
        // Projected shadow south-east of the building, on the street.
        let shadowed = img.get_pixel(18, 18).0;
        let plain = img.get_pixel(2, 18).0;
        assert!(shadowed[0] < plain[0] - 20, "shadow falls SE: {shadowed:?} vs {plain:?}");
        // No shadow on water.
        let sea_far = img.get_pixel(20, 2).0;
        assert_eq!(sea, sea_far);
        let sand = img.get_pixel(2, 22).0;
        assert!(sand[0] > sand[1] && sand[1] > sand[2] && sand[0] > 180, "sand: {sand:?}");
    }
}
