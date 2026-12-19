//! Mixed: path prefetch (`CLANCY_PATH_PREFETCH`, off by default).
//!
//! What the title streams through DirectStorage is noted by where the
//! player was when it was read (cells of [`CELL`] metres). Once a second
//! the player's position a few seconds ahead (`clancy_gpu::motion`) is
//! looked at; when it falls in a cell that is not the current one, the
//! ranges read there before are read again, by one low-priority thread,
//! into a scratch buffer and thrown away. The only effect is that
//! Windows' file cache already holds them when the title asks: its own
//! reads (buffered, `dstorage.rs` `open_file`) then come from memory
//! instead of the drive. Nothing of the title's is called or changed.
//!
//! The notes are kept between runs in `mixed-prefetch.tsv` in the data
//! folder (`CLANCY_DATA_DIR`), written every minute. Mostly a help on a
//! hard disk; on an NVMe the reads were already fast.
//!
//! Only files inside the game folder (`CLANCY_GAME_DIR`) are noted, and
//! only their path relative to it is kept or written: no absolute path
//! of the person's disk is persisted, and a tampered notes file can at
//! most name files inside the game folder (absolute paths and `..` are
//! refused). Cells, files and ranges are all capped, and the notes
//! file itself is refused past a size cap. Without `CLANCY_GAME_DIR`
//! the piece is inert and says so in the log.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The side of a cell, in metres.
pub const CELL: f32 = 256.0;
/// How far ahead the player's position is predicted.
pub const AHEAD_SECONDS: f32 = 6.0;
/// Most ranges kept for one cell.
const PER_CELL: usize = 4096;
/// Most bytes read ahead for one cell.
const BYTES_PER_CELL: u64 = 256 << 20;
/// Ranges smaller than this are not worth a note.
const SMALLEST: u32 = 16 << 10;
/// Caps, so the notes stay a note and not a second streaming system:
/// cells remembered, distinct files, ranges in all, one range's bytes,
/// and the notes file read back.
const MAX_CELLS: usize = 1024;
const MAX_FILES: usize = 512;
const MAX_RANGES: usize = 65_536;
const MAX_RANGE_BYTES: u32 = 64 << 20;
const MAX_NOTES_BYTES: u64 = 16 << 20;

type Cell = (i32, i32);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Range {
    file: u32,
    offset: u64,
    len: u32,
}

#[derive(Default)]
struct Notes {
    /// Paths relative to the game folder.
    files: Vec<PathBuf>,
    file_ids: HashMap<PathBuf, u32>,
    cells: HashMap<Cell, Vec<Range>>,
    seen: HashSet<(Cell, Range)>,
    ranges: usize,
    dirty: bool,
}

impl Notes {
    /// Notes one range of a game-relative `path`; caps refuse the rest.
    fn note(&mut self, cell: Cell, path: &Path, offset: u64, len: u32) {
        if len == 0 || len > MAX_RANGE_BYTES || self.ranges >= MAX_RANGES {
            return;
        }
        if !self.cells.contains_key(&cell) && self.cells.len() >= MAX_CELLS {
            return;
        }
        let file = match self.file_ids.get(path) {
            Some(&id) => id,
            None => {
                if self.files.len() >= MAX_FILES {
                    return;
                }
                let id = self.files.len() as u32;
                self.files.push(path.to_path_buf());
                self.file_ids.insert(path.to_path_buf(), id);
                id
            }
        };
        let range = Range { file, offset, len };
        let list = self.cells.entry(cell).or_default();
        if list.len() >= PER_CELL || !self.seen.insert((cell, range.clone())) {
            return;
        }
        list.push(range);
        self.ranges += 1;
        self.dirty = true;
    }

    fn text(&self) -> String {
        let mut out = String::new();
        for (cell, list) in &self.cells {
            for r in list {
                out.push_str(&format!(
                    "{}\t{}\t{}\t{}\t{}\n",
                    cell.0,
                    cell.1,
                    self.files[r.file as usize].display(),
                    r.offset,
                    r.len
                ));
            }
        }
        out
    }

    fn parse(text: &str) -> Notes {
        let mut n = Notes::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if let [x, y, path, offset, len] = f[..]
                && let (Ok(x), Ok(y), Ok(offset), Ok(len)) =
                    (x.parse(), y.parse(), offset.parse(), len.parse())
                && let Some(rel) = game_relative(Path::new(path))
            {
                n.note((x, y), &rel, offset, len);
            }
        }
        n.dirty = false;
        n
    }
}

/// A path safe to keep: relative, no `..`, no root or drive. Anything
/// else (an absolute path in a tampered notes file) is refused.
fn game_relative(path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    // By text too, so a drive or UNC spelling is refused wherever this
    // is parsed, not only where the host parses it as one.
    let text = path.to_string_lossy();
    if text.contains(':')
        || text.starts_with(['\\', '/'])
        || text.split(['\\', '/']).any(|part| part == "..")
    {
        return None;
    }
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// `path` (a host path, maybe `\\?\`-prefixed) relative to the game
/// folder, when it is inside it. Compared without case, as Windows
/// paths are; the relative part keeps its own spelling.
fn relative_to_game(path: &Path, game: &Path) -> Option<PathBuf> {
    let plain = |p: &Path| {
        let s = p.to_string_lossy().replace('/', "\\");
        s.strip_prefix("\\\\?\\")
            .unwrap_or(&s)
            .trim_end_matches('\\')
            .to_owned()
    };
    let (path, game) = (plain(path), plain(game));
    let rest = path.get(game.len()..)?;
    if !path[..game.len()].eq_ignore_ascii_case(&game) || !rest.starts_with('\\') {
        return None;
    }
    game_relative(Path::new(rest.trim_start_matches('\\')))
}

fn game_dir() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        std::env::var_os("CLANCY_GAME_DIR")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    })
    .clone()
}

fn cell_of(p: [f32; 3]) -> Cell {
    ((p[0] / CELL).floor() as i32, (p[1] / CELL).floor() as i32)
}

static NOTES: OnceLock<Mutex<Notes>> = OnceLock::new();
static READ_AHEAD_BYTES: AtomicU64 = AtomicU64::new(0);

fn file_path() -> Option<PathBuf> {
    std::env::var_os("CLANCY_DATA_DIR").map(|d| PathBuf::from(d).join("mixed-prefetch.tsv"))
}

/// Whether the switch is on; the first call loads the notes and starts the thread.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("CLANCY_PATH_PREFETCH").is_ok_and(|v| v == "1") && game_dir().is_some();
        if std::env::var("CLANCY_PATH_PREFETCH").is_ok_and(|v| v == "1") && game_dir().is_none() {
            tracing::info!("path prefetch (CLANCY_PATH_PREFETCH): inert, no CLANCY_GAME_DIR to keep paths relative to");
        }
        if on {
            let notes = file_path()
                .filter(|p| std::fs::metadata(p).is_ok_and(|m| m.len() <= MAX_NOTES_BYTES))
                .and_then(|p| std::fs::read_to_string(p).ok())
                .map(|t| Notes::parse(&t))
                .unwrap_or_default();
            tracing::info!(
                cells = notes.cells.len(),
                "path prefetch (CLANCY_PATH_PREFETCH): what was streamed in a place is read into the file cache before the player gets there"
            );
            let _ = NOTES.set(Mutex::new(notes));
            let _ = std::thread::Builder::new().name("clancy-prefetch".into()).spawn(run);
        }
        on
    })
}

/// A DirectStorage read of `path` at `offset`, `len` bytes (`dstorage.rs`).
pub fn note(path: Option<&Path>, offset: u64, len: u32) {
    if !on() || len < SMALLEST {
        return;
    }
    let (Some(path), Some(game), Some(m)) = (path, game_dir(), clancy_gpu::motion::now()) else {
        return;
    };
    // Only the game folder's own files, kept relative to it.
    let Some(rel) = relative_to_game(path, &game) else {
        return;
    };
    if let Some(notes) = NOTES.get() {
        notes.lock().unwrap_or_else(|e| e.into_inner()).note(
            cell_of(m.position),
            &rel,
            offset,
            len,
        );
    }
}

/// Reads `ranges` (game-relative files) into a scratch buffer, up to
/// [`BYTES_PER_CELL`].
fn warm(game: &Path, files: &[PathBuf], ranges: &[Range]) -> u64 {
    use std::os::windows::fs::FileExt;
    let mut open: HashMap<u32, std::fs::File> = HashMap::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut total = 0u64;
    for r in ranges {
        if total >= BYTES_PER_CELL {
            break;
        }
        let file = match open.entry(r.file) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                match std::fs::File::open(game.join(&files[r.file as usize])) {
                    Ok(f) => e.insert(f),
                    Err(_) => continue,
                }
            }
        };
        let mut done = 0u64;
        while done < u64::from(r.len) {
            let n = (u64::from(r.len) - done).min(buf.len() as u64) as usize;
            match file.seek_read(&mut buf[..n], r.offset + done) {
                Ok(0) | Err(_) => break,
                Ok(k) => done += k as u64,
            }
        }
        total += done;
    }
    total
}

fn lower_priority() {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    };
    // SAFETY: the calling thread's own pseudo handle.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

fn run() {
    lower_priority();
    let mut warmed: HashMap<Cell, Instant> = HashMap::new();
    let mut saved = Instant::now();
    let mut said = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(notes) = NOTES.get() else { return };
        if let Some(m) = clancy_gpu::motion::now()
            && m.speed > 3.0
        {
            let here = cell_of(m.position);
            let ahead = cell_of(m.ahead(AHEAD_SECONDS));
            let fresh = warmed
                .get(&ahead)
                .is_none_or(|t| t.elapsed() > Duration::from_secs(300));
            if ahead != here && fresh {
                let (files, ranges) = {
                    let n = notes.lock().unwrap_or_else(|e| e.into_inner());
                    (
                        n.files.clone(),
                        n.cells.get(&ahead).cloned().unwrap_or_default(),
                    )
                };
                warmed.insert(ahead, Instant::now());
                if !ranges.is_empty() {
                    if let Some(game) = game_dir() {
                        READ_AHEAD_BYTES.fetch_add(warm(&game, &files, &ranges), Relaxed);
                    }
                }
            }
        }
        if said.elapsed() > Duration::from_secs(60) {
            said = Instant::now();
            tracing::info!(
                mb = READ_AHEAD_BYTES.load(Relaxed) >> 20,
                cells_warmed = warmed.len(),
                "path prefetch: read ahead so far"
            );
        }
        if saved.elapsed() > Duration::from_secs(60) {
            saved = Instant::now();
            let text = {
                let mut n = notes.lock().unwrap_or_else(|e| e.into_inner());
                if !n.dirty {
                    continue;
                }
                n.dirty = false;
                n.text()
            };
            if let Some(path) = file_path() {
                let tmp = path.with_extension("tsv.tmp");
                if std::fs::write(&tmp, text).is_ok() {
                    let _ = std::fs::rename(&tmp, &path);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_round_trip_and_stay_unique() {
        let mut n = Notes::default();
        n.note((1, 2), Path::new("a.rpf"), 4096, 65536);
        n.note((1, 2), Path::new("a.rpf"), 4096, 65536);
        n.note((-3, 0), Path::new("sub\\b.rpf"), 0, 32768);
        assert_eq!(n.cells[&(1, 2)].len(), 1);
        let back = Notes::parse(&n.text());
        assert_eq!(back.cells.len(), 2);
        assert_eq!(back.files.len(), 2);
    }

    #[test]
    fn only_game_relative_paths_are_kept() {
        let game = Path::new("D:\\Games\\Title");
        assert_eq!(
            relative_to_game(Path::new("\\\\?\\d:\\games\\title\\data\\a.rpf"), game),
            Some(PathBuf::from("data\\a.rpf"))
        );
        assert_eq!(
            relative_to_game(Path::new("C:\\Users\\someone\\secret.txt"), game),
            None
        );
        assert_eq!(
            relative_to_game(Path::new("D:\\Games\\TitleEvil\\a.rpf"), game),
            None
        );
        // A tampered notes file cannot name a file outside the game.
        let n = Notes::parse(
            "0\t0\tC:\\Users\\someone\\secret.txt\t0\t65536\n0\t0\t..\\..\\secret.txt\t0\t65536\n0\t0\tdata\\a.rpf\t0\t65536\n",
        );
        assert_eq!(n.files, vec![PathBuf::from("data\\a.rpf")]);
        assert_eq!(n.ranges, 1);
    }

    #[test]
    fn the_notes_are_capped() {
        let mut n = Notes::default();
        for i in 0..(MAX_CELLS + 10) {
            n.note((i as i32, 0), Path::new("a.rpf"), 0, 65536);
        }
        assert_eq!(n.cells.len(), MAX_CELLS);
        n.note((0, 0), Path::new("a.rpf"), 0, MAX_RANGE_BYTES + 1);
        assert_eq!(n.ranges, MAX_CELLS);
    }

    #[test]
    fn cells_are_by_the_floor() {
        assert_eq!(cell_of([10.0, -10.0, 0.0]), (0, -1));
        assert_eq!(cell_of([300.0, 600.0, 0.0]), (1, 2));
    }
}
