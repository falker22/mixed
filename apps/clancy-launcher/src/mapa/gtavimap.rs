//! The collectibles as GTAVIMap (<https://jeanropke.github.io/GTAVIMap/>) has them: read from the
//! game's own files, so every card, magazine, scan, watch… is there, at its exact place, and the
//! counts match the game's Progress screen. Its author lets the data be reused ("You may reuse the
//! data collected by GTAVIMap, subject to the rights of the game's owners"); the source code is
//! not used. Only positions and names are taken, never the screenshots (captures of the game).
//!
//! Its points replace Open GTA 6 Map's of the same kinds; the description of an Open GTA 6 Map
//! point at the same place (CC BY 4.0) is kept, and what was ticked moves to the new point.

use std::path::PathBuf;

use crate::mapa::json::{Json, parse_json};
use crate::mapa::atlas::{Atlas, Loc};

pub const SITE: &str = "https://jeanropke.github.io/GTAVIMap";

/// The files read, and the map kind (Open GTA 6 Map's) of each of their collections.
const FILES: [&str; 12] = [
    "native-collectible-cards",
    "native-magazine-collections",
    "native-style-magazines",
    "native-scanning-collections",
    "native-luxury-watches",
    "native-doubloons",
    "native-cocaine-flamingos",
    "native-scoop-containers",
    "native-stunt-jumps",
    "native-book-swaps",
    "native-1010-murals",
    "native-kenton-relics",
];

fn kind_of(collection: &str) -> Option<&'static str> {
    Some(match collection {
        c if c.starts_with("native_cards_") => "card",
        "native_tattoo_magazines" | "native_reading_collectibles" | "native_style_magazines" => "magazine",
        "native_waink_landmarks" | "native_waink_curiosities" | "native_waink_sculptures" | "native_waink_peewees_billboards" | "native_waink_no_flusher_tags" => "waink",
        "native_unique_playlists" => "playlist",
        "native_underwater_discoveries" => "underwater",
        "native_ahol_street_art" => "streetart",
        "native_luxury_watches" => "watch",
        "native_doubloons" => "doubloon",
        "native_cocaine_flamingos" => "flamingo",
        "native_scoop_containers" => "scoop",
        "native_stunt_jumps" => "stunt",
        "native_book_swaps" => "bookswap",
        "native_1010_murals" => "mural",
        "native_kenton_relics" => "kenton",
        _ => return None,
    })
}

/// A collection's name, as the game's Progress screen shows it.
fn collection_name(c: &str) -> String {
    let known = match c {
        "native_cards_panic" => "Los Santos Panic",
        "native_cards_narcos" => "Vice City Narcos",
        "native_cards_manatees" => "Vice City Manatees",
        "native_cards_flamingos" => "Vice City Flamingos",
        "native_cards_clubfutbol" => "Vice City Club de Futbol",
        "native_cards_corkers" => "Los Santos Corkers",
        "native_cards_penetrators" => "Liberty City Penetrators",
        "native_cards_delights" => "Delights",
        "native_cards_amhero" => "Right Wing: America's Hero",
        "native_cards_eduni" => "ED Comics Universe",
        "native_cards_hooker" => "America's Next Top Hooker",
        "native_cards_ratface" => "Legends of Ratface",
        "native_cards_jack_of_hearts" => "Jack of Hearts",
        "native_cards_nine1nine" => "Nine1nine",
        "native_tattoo_magazines" => "Magazine tattoos",
        "native_reading_collectibles" => "Magazines, books and comics",
        "native_style_magazines" => "Magazine styles",
        "native_waink_landmarks" => "WAiNK landmarks",
        "native_waink_curiosities" => "WAiNK curiosities",
        "native_waink_sculptures" => "WAiNK sculptures",
        "native_waink_peewees_billboards" => "WAiNK Peewee's billboards",
        "native_waink_no_flusher_tags" => "WAiNK No Flusher tags",
        "native_stunt_jumps" => "Stunt jump",
        "native_book_swaps" => "Book swap",
        "native_1010_murals" => "1010 mural",
        "native_kenton_relics" => "Kenton relic",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_owned();
    }
    let rest = c.trim_start_matches("native_cards_").trim_start_matches("native_");
    title(rest)
}

fn title(s: &str) -> String {
    s.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A point's name from its key: `card_panic_santiago_lopez_standard` → `Santiago Lopez (Standard)`.
fn name_of(collection: &str, key: &str) -> String {
    // Keys that are only numbers: the name of the Open GTA 6 Map point there, see [`merge`].
    if matches!(collection, "native_stunt_jumps" | "native_book_swaps" | "native_1010_murals") {
        return String::new();
    }
    let set = collection.trim_start_matches("native_cards_");
    let rest = key.strip_prefix(&format!("card_{set}_")).unwrap_or(key);
    let rarities = ["standard", "bronze", "silver", "gold", "platinum", "white", "pink", "blue", "red", "green", "black", "purple", "deep_red", "blue_deep_red"];
    if collection.starts_with("native_cards_") {
        for r in rarities.iter().rev() {
            if let Some(n) = rest.strip_suffix(&format!("_{r}")) {
                return format!("{} ({})", title(n), title(r));
            }
        }
    }
    let rest = ["kenton_relic_", "waink_", "style_magazine_", "tattoo_magazine_", "reading_", "watch_", "doubloon_", "flamingo_", "scoop_"]
        .iter()
        .find_map(|p| rest.strip_prefix(p))
        .unwrap_or(rest);
    title(rest)
}

/// The Open GTA 6 Map pin for a collection, if it has one.
fn pin_of(collection: &str) -> &'static str {
    match collection {
        c if c.starts_with("native_cards_") => "collectible-card",
        "native_tattoo_magazines" | "native_reading_collectibles" | "native_style_magazines" => "magazine",
        "native_waink_landmarks" => "waink-landmark",
        "native_waink_curiosities" => "waink-curiosity",
        "native_waink_sculptures" => "waink-sculpture",
        "native_waink_no_flusher_tags" => "waink-noflusher",
        "native_unique_playlists" => "playlist",
        "native_ahol_street_art" => "ahol-street-art",
        "native_luxury_watches" => "luxury-watch",
        "native_scoop_containers" => "scoop-container",
        "native_stunt_jumps" => "stunt-jump",
        "native_book_swaps" => "book-swap",
        "native_1010_murals" => "mural",
        "native_kenton_relics" => "treasure",
        _ => "gtavimap",
    }
}

/// A point's id: its pin's name and a number made from its key, so [`Loc::pin`] finds the pin and
/// the id stays the same from one download to the next.
fn id_of(collection: &str, key: &str) -> String {
    let h = key.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    format!("{}-9{}", pin_of(collection), h % 1_000_000_000_000)
}

pub fn dir() -> PathBuf {
    crate::mapa::map::dir().join("gtavimap")
}

/// The game's world units to the map's (the same as Open GTA 6 Map's game coordinates).
fn to_map(x: f64, y: f64) -> (f32, f32) {
    (((16384.0 + x) / 32.0) as f32, ((16384.0 - y) / 32.0) as f32)
}

fn locs(file: &str) -> Vec<Loc> {
    let Some(json) = parse_json(file) else { return Vec::new() };
    let mut out = Vec::new();
    for g in json.arr() {
        let Some(collection) = g.get("key").and_then(Json::str) else { continue };
        let Some(kind) = kind_of(collection) else { continue };
        let what = collection_name(collection);
        for m in g.get("markers").map(Json::arr).unwrap_or_default() {
            let num = |k: &str| match m.get(k) {
                Some(Json::Num(n)) => Some(*n),
                _ => None,
            };
            let (Some(key), Some(x), Some(y)) = (m.get("key").and_then(Json::str), num("x"), num("y")) else { continue };
            let (mx, my) = to_map(x, y);
            out.push(Loc {
                id: id_of(collection, key),
                // Retained (it used to be discarded after hashing it into the
                // id): the save's hashes match pins by this key.
                key: key.to_owned(),
                kind: kind.to_owned(),
                x: mx,
                y: my,
                name: name_of(collection, key),
                what: what.clone(),
                description: String::new(),
                screenshot: None,
                area: String::new(),
                ultimate: false,
                community: false,
            });
        }
    }
    out
}

/// The files kept from the last download.
pub fn cached() -> Option<Vec<String>> {
    FILES.iter().map(|f| std::fs::read_to_string(dir().join(format!("{f}.json"))).ok()).collect()
}

/// The files fetched again and kept; none if the site could not be reached.
pub fn download() -> Option<Vec<String>> {
    let d = dir();
    std::fs::create_dir_all(&d).ok()?;
    let mut got = Vec::new();
    for f in FILES {
        let body = clancy_net::text(&format!("{SITE}/data/gtavi/{f}.json")).ok()?;
        parse_json(&body)?;
        got.push(body);
    }
    for (f, body) in FILES.iter().zip(&got) {
        let _ = crate::atomic::write_atomic(&d.join(format!("{f}.json")), body);
    }
    Some(got)
}

/// Its points in place of Open GTA 6 Map's of the same kinds. The description and area of an Open
/// GTA 6 Map point within a unit (30 m) are kept; `moved` gets, for each old point, the new one.
pub fn merge(atlas: &mut Atlas, files: &[String], moved: &mut Vec<(String, String)>) {
    let new: Vec<Loc> = files.iter().flat_map(|f| locs(f)).collect();
    if new.is_empty() {
        return;
    }
    let kinds: std::collections::HashSet<String> = new.iter().map(|l| l.kind.clone()).collect();
    let (old, keep): (Vec<Loc>, Vec<Loc>) = std::mem::take(&mut atlas.locs).into_iter().partition(|l| kinds.contains(&l.kind));
    atlas.locs = keep;
    for mut l in new {
        let near = old
            .iter()
            .filter(|o| o.kind == l.kind)
            .map(|o| (((o.x - l.x).powi(2) + (o.y - l.y).powi(2)).sqrt(), o))
            // Stunt jumps are marked at their ramps by one map and their landings by the other.
            .filter(|(d, _)| *d < if l.kind == "stunt" { 4.0 } else { 1.0 })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, o)) = near {
            if l.name.is_empty() {
                l.name = o.name.clone();
            }
            l.description = o.description.clone();
            l.area = o.area.clone();
            moved.push((o.id.clone(), l.id.clone()));
        }
        if l.name.is_empty() {
            l.name = l.what.clone();
        }
        atlas.locs.push(l);
    }
    // Ensure every GTAVIMap category exists in atlas.kinds so new collectibles
    // (luxury watches, doubloons, underwater discoveries, Kenton relics, etc.) always appear.
    for k in &kinds {
        if atlas.kind(k).is_none() {
            let colour = match k.as_str() {
                "watch" => [234, 179, 8],
                "doubloon" => [217, 119, 6],
                "underwater" => [14, 165, 233],
                "kenton" => [245, 158, 11],
                "flamingo" => [236, 72, 153],
                "scoop" => [249, 115, 22],
                _ => [236, 72, 153],
            };
            atlas.kinds.push(crate::mapa::atlas::Kind {
                key: k.clone(),
                name: title(k),
                colour,
                icon: "•".to_owned(),
                group: "Collectibles".to_owned(),
                found: true,
            });
        }
    }
    atlas.reindex();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_places() {
        assert_eq!(name_of("native_cards_panic", "card_panic_santiago_lopez_standard"), "Santiago Lopez (Standard)");
        assert_eq!(name_of("native_cards_delights", "card_delights_thelma_standard"), "Thelma (Standard)");
        assert_eq!(name_of("native_waink_landmarks", "waink_sahara_arena"), "Sahara Arena");
        let id = id_of("native_cards_panic", "card_panic_santiago_lopez_standard");
        assert!(id.starts_with("collectible-card-9") && id[17..].chars().all(|c| c.is_ascii_digit()), "{id}");
        // Thelma's card, where the live map saw the player pick it up (429.3, 700.6).
        let (x, y) = to_map(-2644.0, -6033.0);
        assert!((x - 429.4).abs() < 0.5 && (y - 700.5).abs() < 0.5, "{x} {y}");
    }
}
