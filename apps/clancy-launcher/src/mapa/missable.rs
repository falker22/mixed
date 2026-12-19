//! Mixed: items lost after a chapter (the warning of idea 9).
//!
//! The map's open data says nothing of chapters, so which collectibles are
//! lost past which chapter comes from `perdiveis.tsv` in the map's folder,
//! one line per item: `id-or-key\tfrom\tuntil` (chapters, 0 = no bound;
//! `#` starts a comment). Without the file nothing is warned about. The
//! person's own points keep their own `from`/`until` (`map::Point`).

use std::collections::HashMap;

use super::map::When;

/// The file's name, in the map's folder.
pub const FILE: &str = "perdiveis.tsv";

/// The chapters of an item: from which it can be had, the last one (0 = no bound).
pub type Chapters = HashMap<String, (u32, u32)>;

pub fn parse(text: &str) -> Chapters {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').map(str::trim).collect();
            let id = f.first().filter(|s| !s.is_empty())?;
            let from = f.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let until = f.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            Some(((*id).to_owned(), (from, until)))
        })
        .collect()
}

pub fn load() -> Chapters {
    std::fs::read_to_string(super::config::data_dir().join(FILE))
        .map(|t| parse(&t))
        .unwrap_or_default()
}

/// What an item with `chapters` is in `chapter` (as `map::Point::when`).
pub fn when((from, until): (u32, u32), chapter: u32) -> When {
    if from > 0 && chapter < from {
        When::Later
    } else if until > 0 && chapter > until {
        When::Lost
    } else if until > 0 && chapter == until {
        When::LastChance
    } else {
        When::Open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_file_and_tells_the_last_chance() {
        let c = parse("# comment\nflamingo_101\t0\t3\ncard_7\t2\t0\n\n");
        assert_eq!(c["flamingo_101"], (0, 3));
        assert_eq!(when(c["flamingo_101"], 3), When::LastChance);
        assert_eq!(when(c["flamingo_101"], 4), When::Lost);
        assert_eq!(when(c["card_7"], 1), When::Later);
        assert_eq!(when(c["card_7"], 5), When::Open);
    }
}
