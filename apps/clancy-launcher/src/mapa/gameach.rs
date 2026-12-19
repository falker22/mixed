//! The game's own achievements ("conquistas do jogo"), as the game itself reports them:
//! `AchievementUpdate` events in play.log carry an `AchievementId` and a `PercentComplete`
//! (see [`super::live`]), and nothing else — no name, no description, no icon.
//!
//! What is known locally about the catalog, and where it came from:
//! - The ids, gamerscore and hidden flag below are the built-in catalog of PengVIn 0.3.0
//!   (lobomfz/PengVIn, GPL-3.0-or-later, commit 9293224), read as text in
//!   `crates/pengvin-core/src/achievements.rs`. That catalog has no real names either: every
//!   entry there is the placeholder "Achievement #N". No name or description for these ids was
//!   found in this tree, in the saved sources, or in the datasets on disk, so none is invented
//!   here: the page shows each one as "Conquista do jogo #N" until a trustworthy source for
//!   the names exists. Fernando's own log corroborates the id range (1, 13, 30, 34, 41).
//! - The one hint shown (id 30 tracks the WAiNK scans) is Mixed's own observation, already
//!   used by the map: a rise of achievement 30 ticks a WAiNK pin (see `mapview::live_rises`).
//!
//! The best percentage seen per id is kept between sessions in
//! `BuildHub-dados\mapa\conquistas-jogo.txt`, one per line: `id<TAB>pct<TAB>yyyy-mm-dd`
//! (the day it first reached 100%, empty before that). Percentages never regress: a later
//! lower value (another save, a fresh session's sync) does not erase what was already seen.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// One catalog entry: what the PengVIn catalog states about an id (see the module note).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Def {
    pub id: u32,
    pub gamerscore: u32,
    /// A secret achievement in the game's list.
    pub hidden: bool,
}

const fn def(id: u32, gamerscore: u32, hidden: bool) -> Def {
    Def { id, gamerscore, hidden }
}

/// Ids 1–54 and 1000, with gamerscore and hidden flag, from the PengVIn 0.3.0 catalog
/// named in the module note. No names: that source has none to give.
pub const CATALOG: &[Def] = &[
    def(1, 5, true),
    def(2, 20, true),
    def(3, 20, true),
    def(4, 20, true),
    def(5, 20, true),
    def(6, 50, true),
    def(7, 10, true),
    def(8, 25, true),
    def(9, 15, true),
    def(10, 15, true),
    def(11, 25, true),
    def(12, 25, true),
    def(13, 100, false),
    def(14, 40, false),
    def(15, 20, false),
    def(16, 40, false),
    def(17, 15, false),
    def(18, 20, false),
    def(19, 10, false),
    def(20, 10, false),
    def(21, 15, true),
    def(22, 15, true),
    def(23, 15, true),
    def(24, 30, false),
    def(25, 20, true),
    def(26, 15, true),
    def(27, 10, false),
    def(28, 15, true),
    def(29, 30, false),
    def(30, 30, false),
    def(31, 5, false),
    def(32, 20, false),
    def(33, 20, false),
    def(34, 20, false),
    def(35, 10, false),
    def(36, 10, true),
    def(37, 10, true),
    def(38, 10, false),
    def(39, 40, false),
    def(40, 10, false),
    def(41, 20, false),
    def(42, 20, false),
    def(43, 5, true),
    def(44, 5, true),
    def(45, 5, true),
    def(46, 5, true),
    def(47, 5, true),
    def(48, 5, true),
    def(49, 5, true),
    def(50, 5, true),
    def(51, 20, false),
    def(52, 15, false),
    def(53, 15, false),
    def(54, 15, false),
    def(1000, 0, false),
];

pub fn def_of(id: u32) -> Option<&'static Def> {
    CATALOG.iter().find(|d| d.id == id)
}

/// What Mixed itself has observed an id tracking, when it has. Not the game's name for it.
pub fn hint(id: u32) -> Option<&'static str> {
    match id {
        // A rise of 30 is a WAiNK scan on the map (89 of them); see the module note.
        30 => Some(tr!(
            "Acompanha os escaneamentos WAiNK (89 no mapa).",
            "Tracks the WAiNK scans (89 on the map)."
        )),
        _ => None,
    }
}

/// The best percentage seen for one id, and the day it first reached 100% ("" before).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub pct: u32,
    pub day: String,
}

impl Entry {
    pub fn unlocked(&self) -> bool {
        self.pct >= 100
    }
}

pub type State = BTreeMap<u32, Entry>;

/// One line of the page: a catalog entry (or an id the game sent that the catalog does not
/// know) with the best percentage seen for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u32,
    pub pct: u32,
    pub day: String,
    /// `None` for an id outside the known catalog.
    pub gamerscore: Option<u32>,
    pub hidden: bool,
}

impl Row {
    pub fn unlocked(&self) -> bool {
        self.pct >= 100
    }
}

/// Every catalog entry in id order, plus any unknown id the game has reported, in id order.
pub fn rows(state: &State) -> Vec<Row> {
    let mut out: Vec<Row> = CATALOG
        .iter()
        .map(|d| {
            let e = state.get(&d.id);
            Row {
                id: d.id,
                pct: e.map_or(0, |e| e.pct),
                day: e.map_or_else(String::new, |e| e.day.clone()),
                gamerscore: Some(d.gamerscore),
                hidden: d.hidden,
            }
        })
        .collect();
    for (id, e) in state {
        if def_of(*id).is_none() {
            out.push(Row { id: *id, pct: e.pct, day: e.day.clone(), gamerscore: None, hidden: false });
        }
    }
    out.sort_by_key(|r| r.id);
    out
}

/// What one reported percentage did to the kept state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// The kept state changed and wants saving.
    pub changed: bool,
    /// It reached 100% just now, in front of us: worth a discreet toast.
    pub toast: bool,
}

/// Merges one reported percentage into `state`, keeping the highest ever seen (100% never
/// regresses). `prev_in_session` is the previous value this game session reported for the
/// id, or `None` when this is the session's first word on it — that first word is the
/// session's initial sync (where the save already stands), so it never toasts, however many
/// achievements it arrives with. A toast is only for crossing to 100% from a lower value
/// seen in this same session, and only the first time it is ever reached.
pub fn apply(state: &mut State, id: u32, pct: u32, prev_in_session: Option<u32>, day: &str) -> Applied {
    let pct = pct.min(100);
    let entry = state.entry(id).or_default();
    let was = entry.pct;
    let mut applied = Applied::default();
    if pct > was {
        entry.pct = pct;
        applied.changed = true;
        if pct >= 100 && entry.day.is_empty() {
            entry.day = day.to_owned();
        }
    }
    applied.toast = pct >= 100 && was < 100 && prev_in_session.is_some_and(|p| p < 100);
    applied
}

pub fn file() -> PathBuf {
    crate::mapa::map::dir().join("conquistas-jogo.txt")
}

/// The kept state; an absent or unreadable file is simply nothing seen yet.
pub fn load() -> State {
    std::fs::read_to_string(file()).map(|text| parse(&text)).unwrap_or_default()
}

/// `id<TAB>pct<TAB>day` per line. Anything that does not parse is skipped, percentages are
/// clamped, and a repeated id keeps its highest percentage (and a day, if any line has one):
/// a hand-edited or half-written file loses at most the lines that are broken.
pub fn parse(text: &str) -> State {
    let mut state = State::new();
    for line in text.lines() {
        let mut fields = line.split('\t');
        let Some(id) = fields.next().and_then(|f| f.trim().parse::<u32>().ok()) else { continue };
        let Some(pct) = fields.next().and_then(|f| f.trim().parse::<u32>().ok()) else { continue };
        let day = fields.next().map_or("", str::trim).to_owned();
        let entry = state.entry(id).or_default();
        entry.pct = entry.pct.max(pct.min(100));
        if entry.day.is_empty() {
            entry.day = day;
        }
    }
    state
}

pub fn text(state: &State) -> String {
    state
        .iter()
        .map(|(id, e)| format!("{id}\t{}\t{}", e.pct, e.day))
        .collect::<Vec<_>>()
        .join("\r\n")
}

pub fn save(state: &State) -> std::io::Result<()> {
    std::fs::create_dir_all(crate::mapa::map::dir())?;
    crate::atomic::write_atomic(&file(), text(state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_the_ids_seen_in_the_log() {
        // Fernando's log: 1=100%, 13=1%, 30=1%, 34=7%, 41=3%.
        for id in [1, 13, 30, 34, 41] {
            assert!(def_of(id).is_some(), "id {id} fora do catálogo");
        }
        assert_eq!(CATALOG.len(), 55);
        assert!(hint(30).is_some() && hint(1).is_none(), "só o 30 tem pista observada");
    }

    #[test]
    fn parse_keeps_what_it_can_and_text_round_trips() {
        let state = parse("1\t100\t2026-12-18\r\n13\t1\t\r\nlixo\r\n34\t7\n41\t999\t\r\n13\t0\t\r\n\t5\t\r\n9\tabc\t\r\n");
        assert_eq!(state.len(), 4);
        assert_eq!(state[&1], Entry { pct: 100, day: "2026-12-18".into() });
        assert_eq!(state[&13].pct, 1, "repetido fica o maior");
        assert_eq!(state[&34].pct, 7, "sem o campo do dia também vale");
        assert_eq!(state[&41].pct, 100, "porcentagem é limitada a 100");
        assert_eq!(parse(&text(&state)), state);
        assert!(parse("").is_empty() && parse("nada aqui").is_empty());
    }

    #[test]
    fn percentages_never_regress() {
        let mut state = State::new();
        assert!(apply(&mut state, 1, 100, None, "2026-12-18").changed);
        let again = apply(&mut state, 1, 40, Some(100), "2026-12-19");
        assert!(!again.changed && !again.toast);
        assert_eq!(state[&1], Entry { pct: 100, day: "2026-12-18".into() }, "100% não regride nem troca o dia");
        // A lower save reporting less does not erase progress either.
        apply(&mut state, 34, 7, None, "2026-12-18");
        assert!(!apply(&mut state, 34, 3, Some(7), "2026-12-19").changed);
        assert_eq!(state[&34].pct, 7);
    }

    #[test]
    fn initial_sync_never_toasts_but_a_live_unlock_does() {
        let mut state = State::new();
        // The session's first word on each id is where the save stands: no toast, even at 100%.
        for (id, pct) in [(1, 100), (13, 1), (30, 1), (34, 7), (41, 3)] {
            assert!(!apply(&mut state, id, pct, None, "2026-12-18").toast, "sync inicial do id {id}");
        }
        // Crossing to 100% from a value seen this session toasts, once.
        assert!(apply(&mut state, 13, 100, Some(1), "2026-12-19").toast);
        assert!(!apply(&mut state, 13, 100, Some(100), "2026-12-19").toast);
        assert_eq!(state[&13].day, "2026-12-19");
        // Already unlocked in an earlier session: reaching it again live does not re-toast.
        assert!(!apply(&mut state, 1, 100, Some(90), "2026-12-19").toast);
        // Progress short of 100% never toasts.
        assert!(!apply(&mut state, 34, 8, Some(7), "2026-12-19").toast);
    }

    #[test]
    fn rows_are_the_catalog_plus_any_unknown_id() {
        let mut state = State::new();
        apply(&mut state, 1, 100, None, "2026-12-18");
        apply(&mut state, 777, 42, None, "2026-12-18");
        let rows = rows(&state);
        assert_eq!(rows.len(), CATALOG.len() + 1);
        assert_eq!(rows.iter().filter(|r| r.unlocked()).count(), 1);
        let unknown = rows.iter().find(|r| r.id == 777).unwrap();
        assert_eq!((unknown.pct, unknown.gamerscore), (42, None));
        assert!(rows.windows(2).all(|w| w[0].id < w[1].id), "em ordem de id");
    }
}
