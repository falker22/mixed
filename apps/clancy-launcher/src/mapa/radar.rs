//! Mixed: the list the in-game collectible radar reads
//! (`clancy_gpu::radar`, `CLANCY_RADAR_FILE`).
//!
//! The pins still missing, of the kinds the map shows and that can be
//! found, written as `kind\tx\ty\tname` in world metres beside the map's
//! own files. Written only when the content changes, and atomically, so
//! the game never reads half a file.

use std::path::PathBuf;

use super::atlas::{Atlas, Loc};

/// The file's name, in the map's folder (the launcher's own folder).
pub const FILE: &str = "mixed-radar.tsv";

/// Where the file goes.
pub fn path() -> PathBuf {
    super::config::data_dir().join(FILE)
}

/// Map units to world metres: the inverse of `live::to_map`
/// (`map = ((16384 - wx) / 32, (16384 + wy) / 32)`).
pub fn to_world(mx: f32, my: f32) -> (f32, f32) {
    (16384.0 - 32.0 * mx, 32.0 * my - 16384.0)
}

/// The file's text: the missing pins, sorted by id so an unchanged set
/// gives the same text. `shown` is per pin, so the map's own hiding
/// (layer off, marked as not there, Ultimate on the standard edition,
/// unconfirmed when only confirmed are shown) is the radar's hiding too.
pub fn text(atlas: &Atlas, shown: impl Fn(&Loc) -> bool, taken: impl Fn(&str) -> bool) -> String {
    let mut rows: Vec<(&str, String)> = atlas
        .locs
        .iter()
        .filter(|l| atlas.kind(&l.kind).is_some_and(|k| k.found) && shown(l) && !taken(&l.id))
        .map(|l| {
            let (wx, wy) = to_world(l.x, l.y);
            let kind = atlas
                .kind(&l.kind)
                .map_or(l.kind.as_str(), |k| k.name.as_str());
            let name = if l.name.is_empty() {
                kind
            } else {
                l.name.as_str()
            };
            let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
            (
                l.id.as_str(),
                format!("{}\t{wx:.1}\t{wy:.1}\t{}\n", clean(kind), clean(name)),
            )
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    rows.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_and_map_round_trip() {
        let (wx, wy) = to_world(100.0, 600.0);
        assert_eq!(
            ((16384.0 - wx) / 32.0, (16384.0 + wy) / 32.0),
            (100.0, 600.0)
        );
    }
}
