//! Which map pin each save collectible hash is: the save ([`super::save`])
//! says *that* an item was taken, by hash; this table says *where* it is.
//!
//! `savepins.tsv` (918 pins, 936 hashes) was generated from the prepared
//! flag↔pin matching (`Mixed-mapa-flag-ponto.csv`, 2026-12-18), keeping only
//! the rows of confidence `exata` (804), `alta` (101) and
//! `alta-sufixo-ambiguo` (13 — several candidate hashes for one pin; any of
//! them taken means the pin is taken). Rows of confidence `media`/`nenhuma`
//! are left out on purpose: an unmatched save item is declared as unmatched
//! in the progress card, never guessed onto a pin.
//!
//! Wave-2 audit (2026-12-18): the CSV holds no further high-confidence
//! rows — every `exata`/`alta`/`alta-sufixo-ambiguo` row is already in
//! the table. The five `media` rows (magazine pins whose screenshot hash
//! is not a known save key) stay out, and the remaining families (cards
//! past 240, watches, meteorites, Kenton, Wyman, Ahol past 27) need the
//! LootGoblinTracker tables, whose licence is unconfirmed, or an
//! empirical save diff per category. Zero rows added, on purpose.
//!
//! Provenance and licence of the matching: the save names/hashes come from
//! NotHGM/gta6-hash-database (MIT); the pin keys and world positions come
//! from GTAVIMap (jeanropke; data reuse allowed, see [`super::gtavimap`])
//! and Open GTA 6 Map (fbritoferreira, CC BY 4.0; the on-screen credit in
//! the map corner already covers it). Only the derived key/position/hash
//! triples are embedded here — no screenshots, no dataset dumps.
//!
//! Columns: `pin_key \t world_x \t world_y \t hash[;hash…] \t save_name[;…]`
//! (hashes hex without `0x`; names parallel to the hashes, may be empty).
//! For GTAVIMap collections `pin_key` is the marker key itself, retained in
//! [`Loc::key`]; for atlas-only categories (hoops, bridges, knife flights)
//! it is a `native_*` key no atlas point carries, so those match by place.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::atlas::{Atlas, Loc};

/// How far (map units; 1 unit = 32 m, so this is ≈48 m) a pin may be from a
/// table row's converted position and still be that row's pin, when no pin
/// carries the row's key. Community-placed atlas points can sit tens of
/// metres from the game's own position; the nearest pin inside this radius
/// wins, and anything farther is left unmatched rather than guessed.
pub const COORD_TOLERANCE: f32 = 1.5;

struct Row {
    pin_key: &'static str,
    /// World units, as GTAVIMap/the native catalogues give them.
    x: f32,
    y: f32,
    hashes: Vec<u32>,
    names: Vec<&'static str>,
}

fn table() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("savepins.tsv")
            .lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let pin_key = f.next()?;
                let x = f.next()?.parse().ok()?;
                let y = f.next()?.parse().ok()?;
                let hashes = f.next()?.split(';').filter_map(|h| u32::from_str_radix(h, 16).ok()).collect::<Vec<_>>();
                let names = f.next().map(|n| if n.is_empty() { Vec::new() } else { n.split(';').collect() }).unwrap_or_default();
                (!hashes.is_empty()).then_some(Row { pin_key, x, y, hashes, names })
            })
            .collect()
    })
}

/// World units to map units (the same conversion as [`super::gtavimap`]).
fn to_map(x: f32, y: f32) -> (f32, f32) {
    ((16384.0 + x) / 32.0, (16384.0 - y) / 32.0)
}

/// The pin a table row is, in this atlas: the point carrying its marker
/// key, else the nearest point to its converted position within
/// [`COORD_TOLERANCE`]. `None` when the atlas has no such pin (yet).
fn resolve<'a>(row: &Row, by_key: &HashMap<&str, &'a Loc>, locs: &'a [Loc]) -> Option<&'a Loc> {
    if let Some(loc) = by_key.get(row.pin_key) {
        return Some(loc);
    }
    let (mx, my) = to_map(row.x, row.y);
    locs.iter()
        .map(|l| (((l.x - mx).powi(2) + (l.y - my).powi(2)).sqrt(), l))
        .filter(|(d, _)| *d <= COORD_TOLERANCE)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, l)| l)
}

/// What the save marks on the map, precomputed when the atlas or the save
/// changes (never per frame): the pin ids taken according to the save, and
/// how many of the save's taken hashes found their pin. The rest of the
/// save's taken hashes are honestly unmatched (no table row, or no pin in
/// the atlas as downloaded).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matched {
    /// Loc ids the save says are taken. Idempotent by construction: a pin
    /// with several candidate hashes taken is still one id here.
    pub ids: HashSet<String>,
    /// Taken save hashes that resolved to a pin (≤ the save's taken count).
    pub matched_hashes: usize,
    /// Whether an atlas was there to match against; without one,
    /// `matched_hashes` is unknown, not zero.
    pub ready: bool,
}

impl Matched {
    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }
}

/// Match every taken save hash to its pin in `atlas`.
pub fn match_pins(atlas: &Atlas, taken: &HashSet<u32>) -> Matched {
    let by_key: HashMap<&str, &Loc> = atlas.locs.iter().filter(|l| !l.key.is_empty()).map(|l| (l.key.as_str(), l)).collect();
    let mut out = Matched { ready: true, ..Matched::default() };
    for row in table() {
        let hit: Vec<u32> = row.hashes.iter().copied().filter(|h| taken.contains(h)).collect();
        if hit.is_empty() {
            continue;
        }
        if let Some(loc) = resolve(row, &by_key, &atlas.locs) {
            out.ids.insert(loc.id.clone());
            out.matched_hashes += hit.len();
        }
    }
    out
}

/// A human name for one taken hash, for the "✔ Marcado: …" message: the
/// matched pin's name when the atlas is there, else the save's own name
/// from the table, else the pin key, else the hash itself. Never invented.
pub fn name_for(hash: u32, atlas: Option<&Atlas>) -> String {
    let Some(row) = table().iter().find(|r| r.hashes.contains(&hash)) else {
        return format!("item do save {hash:08x}");
    };
    if let Some(atlas) = atlas {
        let by_key: HashMap<&str, &Loc> = atlas.locs.iter().filter(|l| !l.key.is_empty()).map(|l| (l.key.as_str(), l)).collect();
        if let Some(loc) = resolve(row, &by_key, &atlas.locs)
            && !loc.name.is_empty()
        {
            return crate::mapa::tradu::name(&loc.name);
        }
    }
    if let Some(i) = row.hashes.iter().position(|h| *h == hash)
        && let Some(name) = row.names.get(i)
        && !name.is_empty()
    {
        return (*name).to_owned();
    }
    row.pin_key.to_owned()
}

/// Hashes taken in `new` that were not taken in `old`, sorted so messages
/// come out in a stable order. The first read of a save has no `old` and
/// must not announce anything (the caller guards that).
pub fn new_hashes(old: &HashSet<u32>, new: &HashSet<u32>) -> Vec<u32> {
    let mut fresh: Vec<u32> = new.difference(old).copied().collect();
    fresh.sort_unstable();
    fresh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(id: &str, key: &str, x: f32, y: f32) -> Loc {
        Loc {
            id: id.into(),
            key: key.into(),
            kind: "flamingo".into(),
            x,
            y,
            name: id.into(),
            what: String::new(),
            description: String::new(),
            screenshot: None,
            area: String::new(),
            ultimate: false,
            community: false,
        }
    }

    fn atlas(locs: Vec<Loc>) -> Atlas {
        Atlas { locs, ..Atlas::default() }
    }

    #[test]
    fn the_table_is_the_prepared_matching() {
        let rows = table();
        assert_eq!(rows.len(), 918, "804 exata + 101 alta + 13 alta-sufixo-ambiguo");
        let hashes: HashSet<u32> = rows.iter().flat_map(|r| r.hashes.iter().copied()).collect();
        assert_eq!(hashes.len(), 936, "every hash once, no duplicates");
        // Fernando's save, 2026-12-18: flamingo_101 is in the table…
        assert!(hashes.contains(&0x3276_d786));
        // …and the fitness magazine is not (no confident row): it must stay
        // declared unmatched, not guessed.
        assert!(!hashes.contains(&0x9bc2_e95d));
    }

    #[test]
    fn a_pin_matches_by_its_marker_key() {
        // flamingo_101, hash 0x3276d786 (pinkflamingoslocation101a). The pin
        // is deliberately far from the table position: the key alone decides.
        let a = atlas(vec![loc("flamingo-9101", "flamingo_101", 10.0, 10.0), loc("other", "flamingo_102", 20.0, 20.0)]);
        let m = match_pins(&a, &HashSet::from([0x3276_d786]));
        assert_eq!(m.ids, HashSet::from(["flamingo-9101".to_owned()]));
        assert_eq!(m.matched_hashes, 1);
        assert!(m.ready);
        assert_eq!(name_for(0x3276_d786, Some(&a)), "flamingo-9101");
        assert_eq!(name_for(0x3276_d786, None), "pinkflamingoslocation101a");
    }

    #[test]
    fn an_atlas_only_pin_matches_by_place() {
        // Basketball hoop native_catalog_94cd88a2 at world
        // (-3417.99, 4179.49): no atlas point carries that key, so the
        // nearest point to the converted position, inside the tolerance.
        let (mx, my) = to_map(-3417.99, 4179.49);
        let a = atlas(vec![
            loc("hoop-near", "", mx + 1.0, my),
            loc("hoop-far", "", mx + COORD_TOLERANCE + 1.0, my),
        ]);
        let m = match_pins(&a, &HashSet::from([0x94cd_88a2]));
        assert_eq!(m.ids, HashSet::from(["hoop-near".to_owned()]));
        // Outside the tolerance nothing is guessed.
        let a = atlas(vec![loc("hoop-far", "", mx + COORD_TOLERANCE + 0.1, my)]);
        let m = match_pins(&a, &HashSet::from([0x94cd_88a2]));
        assert!(m.ids.is_empty() && m.matched_hashes == 0 && m.ready);
    }

    #[test]
    fn any_candidate_hash_takes_the_ambiguous_pin_once() {
        // flamingo_001 has four candidate hashes (…001a–d); any one taken
        // takes the pin, and several taken still mark it once.
        let a = atlas(vec![loc("flamingo-9001", "flamingo_001", 0.0, 0.0)]);
        for hash in [0xd45b_efc0, 0x7e29_435c, 0x6fc2_a68f, 0x56ee_f4fc] {
            let m = match_pins(&a, &HashSet::from([hash]));
            assert_eq!(m.ids, HashSet::from(["flamingo-9001".to_owned()]), "{hash:08x}");
            assert_eq!(m.matched_hashes, 1);
        }
        let both = HashSet::from([0xd45b_efc0, 0x56ee_f4fc]);
        let m = match_pins(&a, &both);
        assert_eq!(m.ids.len(), 1, "idempotent by pin");
        assert_eq!(m.matched_hashes, 2, "both hashes found their pin");
        // Matching again with the same inputs changes nothing.
        assert_eq!(match_pins(&a, &both), m);
    }

    #[test]
    fn the_diff_is_only_what_is_new() {
        let old = HashSet::from([1, 2, 3]);
        assert_eq!(new_hashes(&old, &HashSet::from([1, 2, 3, 5, 4])), vec![4, 5]);
        assert!(new_hashes(&old, &old).is_empty());
        assert!(new_hashes(&old, &HashSet::from([1])).is_empty(), "un-taking announces nothing");
    }

    #[test]
    fn an_unknown_hash_is_named_by_its_hash_not_invented() {
        assert_eq!(name_for(0x9bc2_e95d, None), "item do save 9bc2e95d");
    }
}
