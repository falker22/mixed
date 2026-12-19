//! The points and the base map of the Map page, from Open GTA 6 Map
//! (<https://github.com/fbritoferreira/gta6>): its data, tiles, pins and screenshots are under
//! CC BY 4.0, so the hub can show them with the credit in the corner of the map. Nothing of it is
//! in the hub's own files: it is fetched from the project's site on first use and kept in
//! `BuildHub-dados\mapa\opengta6\`, so it stays up to date and the hub stays small.
//!
//! Positions are the project's map units: the map is a square 1024 units wide, (0, 0) at the top
//! left; at tile zoom `z` it is `4 << z` tiles of `256 >> z` units across.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::mapa::json::{Json, parse_json};

pub const SITE: &str = "https://gta6.fbritoferreira.com";
pub const REPO: &str = "https://github.com/fbritoferreira/gta6";
/// The deepest tile zoom the project has.
pub const MAX_Z: u32 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub key: String,
    pub name: String,
    pub colour: [u8; 3],
    pub icon: String,
    pub group: String,
    /// Whether it can be marked as found (collectibles and activities; not shops).
    pub found: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loc {
    pub id: String,
    /// The marker key of the dataset the point came from (GTAVIMap's, e.g.
    /// `flamingo_101`): how the save's hashes find this pin (see
    /// [`super::savepins`]). Empty for Open GTA 6 Map points, which carry no
    /// such key; those match the save by place. The `id` is unchanged.
    pub key: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub name: String,
    pub what: String,
    pub description: String,
    pub screenshot: Option<String>,
    pub area: String,
    /// Only in the Ultimate Edition.
    pub ultimate: bool,
    /// Seen by someone, not yet checked by the project ("confidence": "community").
    pub community: bool,
}

impl Loc {
    /// The pin's name: the id without its number (`bank-001` → `bank`).
    pub fn pin(&self) -> &str {
        match self.id.rsplit_once('-') {
            Some((a, n)) if n.chars().all(|c| c.is_ascii_digit()) => a,
            _ => &self.id,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub name: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Atlas {
    /// Open GTA 6 Map points replaced by GTAVIMap's, and by which (to move what was ticked).
    pub moved: Vec<(String, String)>,
    pub groups: Vec<String>,
    pub kinds: Vec<Kind>,
    pub locs: Vec<Loc>,
    pub labels: Vec<Label>,
    /// The pins the project draws, by name.
    pub pins: Vec<String>,
}

impl Atlas {
    pub fn kind(&self, key: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.key == key)
    }
}

fn hex(s: &str) -> [u8; 3] {
    let s = s.trim_start_matches('#');
    let b = |i: usize| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(128);
    [b(0), b(2), b(4)]
}

fn num(j: &Json, key: &str) -> Option<f32> {
    match j.get(key)? {
        Json::Num(n) => Some(*n as f32),
        _ => None,
    }
}

fn text(j: &Json, key: &str) -> String {
    j.get(key).and_then(Json::str).unwrap_or_default().trim().to_owned()
}

/// The project's `categories.json`, `locations.json`, `labels.json` and `icons/pins/index.json`.
pub fn parse(categories: &str, locations: &str, labels: &str, pins: &str) -> Option<Atlas> {
    let c = parse_json(categories)?;
    let groups = c.get("groups")?.arr().iter().filter_map(|g| g.str().map(str::to_owned)).collect();
    let kinds = c
        .get("kinds")?
        .arr()
        .iter()
        .filter_map(|k| {
            Some(Kind {
                key: k.get("key")?.str()?.to_owned(),
                name: text(k, "name"),
                colour: hex(&text(k, "colour")),
                icon: text(k, "icon"),
                group: text(k, "group"),
                // Basketball hoops are places to play, not something the game counts as found.
                found: k.get("pinnable").is_some_and(Json::truth) && !matches!(k.get("key").and_then(Json::str), Some("hoop")),
            })
        })
        .collect();
    let locs = parse_json(locations)?
        .arr()
        .iter()
        .filter_map(|l| {
            Some(Loc {
                id: l.get("id")?.str()?.to_owned(),
                key: String::new(),
                kind: text(l, "kind"),
                x: num(l, "x")?,
                y: num(l, "y")?,
                name: text(l, "name"),
                what: text(l, "type"),
                description: text(l, "description"),
                screenshot: l.get("screenshot").and_then(Json::str).filter(|s| !s.is_empty()).map(str::to_owned),
                area: text(l, "area"),
                ultimate: l.get("edition").and_then(Json::str) == Some("ultimate"),
                community: l.get("confidence").and_then(Json::str) == Some("community"),
            })
        })
        .collect();
    let labels = parse_json(labels)?.arr().iter().filter_map(|l| Some(Label { name: text(l, "name"), x: num(l, "x")?, y: num(l, "y")? })).collect();
    let pins = parse_json(pins).map(|p| p.arr().iter().filter_map(|s| s.str().map(str::to_owned)).collect()).unwrap_or_default();
    Some(Atlas { moved: Vec::new(), groups, kinds, locs, labels, pins })
}

/// A description's "; Label: value" parts as rows, after the text before them.
pub fn facts(description: &str) -> (String, Vec<(String, String)>) {
    let mut parts = description.split("; ");
    let first = parts.next().unwrap_or_default().to_owned();
    let mut text = first;
    let mut rows = Vec::new();
    for p in parts {
        match p.split_once(": ") {
            Some((k, v)) if k.len() <= 24 && !k.contains('.') => rows.push((k.trim().to_owned(), v.trim().to_owned())),
            _ => {
                text.push_str("; ");
                text.push_str(p);
            }
        }
    }
    (text, rows)
}

pub fn dir() -> PathBuf {
    crate::mapa::map::dir().join("opengta6")
}

const FILES: [(&str, &str); 4] = [
    ("categories.json", "data/categories.json"),
    ("locations.json", "data/locations.json"),
    ("labels.json", "data/labels.json"),
    ("pins.json", "icons/pins/index.json"),
];

/// Mixed: the kept data is a versioned snapshot. A download writes
/// `snapshot.txt` beside the data: one line per file, its FNV-1a hash
/// and length, so a copy changed under the launcher (a half-finished
/// copy over the folder, another build's data) is known as such instead
/// of silently shown. A snapshot that does not match is not used:
/// `cached` answers none and the caller fetches again — the declared
/// fallback. Data kept before snapshots existed has no file and is
/// taken as it is once; the next download pins it.
fn snapshot_hash(body: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in body.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn snapshot_line(name: &str, body: &str) -> String {
    format!("{name} {:016x} {}", snapshot_hash(body), body.len())
}

fn snapshot_matches(dir: &std::path::Path) -> bool {
    let Ok(pinned) = std::fs::read_to_string(dir.join("snapshot.txt")) else {
        return true;
    };
    pinned.lines().filter(|l| !l.trim().is_empty()).all(|line| {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(hash), Some(len)) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        std::fs::read_to_string(dir.join(name)).is_ok_and(|body| {
            format!("{:016x}", snapshot_hash(&body)) == hash && body.len().to_string() == len
        })
    })
}

/// The copy kept from the last download, if there is one.
pub fn cached() -> Option<Atlas> {
    let d = dir();
    if !snapshot_matches(&d) {
        return None;
    }
    let read = |n: &str| std::fs::read_to_string(d.join(n)).ok();
    let mut atlas = parse(&read(FILES[0].0)?, &read(FILES[1].0)?, &read(FILES[2].0)?, &read(FILES[3].0).unwrap_or_default())?;
    // Fetched once if missing (this runs on the map's loading thread).
    if let Some(files) = crate::mapa::gtavimap::cached().or_else(crate::mapa::gtavimap::download) {
        let mut moved = Vec::new();
        crate::mapa::gtavimap::merge(&mut atlas, &files, &mut moved);
        atlas.moved = moved;
    }
    Some(atlas)
}

/// The data fetched again from the project's site and kept.
pub fn download() -> Result<Atlas> {
    let d = dir();
    std::fs::create_dir_all(&d)?;
    let mut got = Vec::new();
    for (name, path) in FILES {
        let url = format!("{SITE}/{path}");
        let body = clancy_net::text(&url).with_context(|| trf!("baixando {url}", "downloading {url}"))?;
        got.push((name, body));
    }
    let mut atlas = parse(&got[0].1, &got[1].1, &got[2].1, &got[3].1).context(tr!("os dados do Open GTA 6 Map vieram num formato que o hub não conhece", "the Open GTA 6 Map data came in a shape the hub does not know"))?;
    // Mixed: the project publishes no version file for its tiles, so the data files are the
    // version: when a refresh brings different data, the kept tiles and pins are dropped and
    // fetched again, instead of showing last month's drawing forever.
    let changed = got.iter().any(|(name, body)| std::fs::read_to_string(d.join(name)).is_ok_and(|old| old != *body));
    let snapshot = got.iter().map(|(name, body)| snapshot_line(name, body)).collect::<Vec<_>>().join("\n");
    for (name, body) in got {
        std::fs::write(d.join(name), body)?;
    }
    let _ = std::fs::write(d.join("snapshot.txt"), format!("{snapshot}\n"));
    if changed {
        for sub in ["tiles", "tiles-night", "pins"] {
            let _ = std::fs::remove_dir_all(d.join(sub));
        }
    }
    // The exact places of the collectibles; without them (site not reached) the map still works.
    if let Some(files) = crate::mapa::gtavimap::download().or_else(crate::mapa::gtavimap::cached) {
        let mut moved = Vec::new();
        crate::mapa::gtavimap::merge(&mut atlas, &files, &mut moved);
        atlas.moved = moved;
    }
    Ok(atlas)
}

/// Something of the project's that the map shows: a tile (never the screenshots,
/// which are captures of the game). Pin images are gone (2026-12-18): map pins
/// are Mixed's own loose vector glyphs, drawn in `icons`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Asset {
    /// `(night, z, x, y)`
    Tile(bool, u32, u32, u32),
}

impl Asset {
    fn path(&self) -> (String, PathBuf) {
        let d = dir();
        match self {
            Asset::Tile(false, z, x, y) => (format!("{SITE}/tiles/day/{z}/{z},{y},{x}.webp"), d.join("tiles").join(format!("{z}-{y}-{x}.webp"))),
            Asset::Tile(true, z, x, y) => (format!("{SITE}/tiles/night/{z}/{z},{y},{x}.webp"), d.join("tiles-night").join(format!("{z}-{y}-{x}.webp"))),
        }
    }

    /// Its bytes: from the copy kept, else from the site (and kept). None when the site has
    /// none (open sea has no tile) or cannot be reached.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let (url, path) = self.path();
        if let Ok(b) = std::fs::read(&path) {
            return Some(b);
        }
        let none = path.with_extension("none");
        if none.exists() {
            return None;
        }
        std::fs::create_dir_all(path.parent()?).ok()?;
        match clancy_net::download(&url, &path, |_, _| {}) {
            Ok(()) => std::fs::read(&path).ok(),
            Err(e) => {
                // Not there (open sea): remembered; other failures are tried again next time.
                if !clancy_net::unreachable(&e) {
                    let _ = std::fs::write(&none, b"");
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_hash_is_stable_and_sensitive() {
        assert_eq!(snapshot_hash(""), 0xcbf2_9ce4_8422_2325);
        assert_ne!(snapshot_hash("a"), snapshot_hash("b"));
        assert_eq!(snapshot_line("locations.json", "[]"), format!("locations.json {:016x} 2", snapshot_hash("[]")));
    }

    #[test]
    fn the_project_data_reads() {
        let c = r##"{"groups":["Collectibles","Places"],"kinds":[{"key":"card","name":"Collectible cards","colour":"#ffd166","icon":"🃏","group":"Collectibles","pinnable":true},{"key":"shop","name":"Shops","colour":"#00ff00","icon":"🛍","group":"Places","pinnable":false}]}"##;
        let l = r#"[{"id":"card-012","kind":"card","x":501.5,"y":456.8,"name":"Card","type":"Collectible card","description":"On a bench; Take value: $100","screenshot":"screenshots/card-012.jpg","area":"Vice City","edition":"ultimate"},{"id":"shop-1x","kind":"shop","x":1,"y":2,"name":"S","type":"Shop","description":"","screenshot":null}]"#;
        let a = parse(c, l, r#"[{"name":"Vice City","x":503.9,"y":489.7}]"#, r#"["collectible-card"]"#).unwrap();
        assert_eq!(a.kinds[0].colour, [0xff, 0xd1, 0x66]);
        assert!(a.kinds[0].found && !a.kinds[1].found);
        assert_eq!(a.locs.len(), 2);
        assert!(a.locs[0].ultimate && a.locs[1].screenshot.is_none());
        assert_eq!(a.locs[0].pin(), "card");
        assert_eq!(a.locs[1].pin(), "shop-1x");
        assert_eq!(a.labels[0].name, "Vice City");
        let (t, rows) = facts(&a.locs[0].description);
        assert_eq!(t, "On a bench");
        assert_eq!(rows, vec![("Take value".to_owned(), "$100".to_owned())]);
    }
}
