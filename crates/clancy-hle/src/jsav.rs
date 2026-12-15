//! Mixed: the game's save as the game itself opened it, for the launcher's map.
//!
//! The save on disk is an envelope (`ASAV`) the title opens when it loads; what it opens is the
//! save proper, a `JSAV` block (a table of sections, each a JSON text). Once the title has sent
//! its first game events (it does so as a save loads), the process's own memory is looked
//! through, in the background, for that block; the first whole one found is written to
//! `<data>/mixed/save/jsav-latest.bin` (and a dated copy, the last five kept), and a `jsav` line
//! goes to `play.log`. Nothing is decrypted here and nothing leaves the PC: the bytes are those
//! the title already has in this process. Looked for again every few minutes, written only
//! when they changed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// `JSAV` read as a little-endian number, and the version this reads.
const MAGIC: u32 = u32::from_le_bytes(*b"JSAV");
const VERSION: u32 = 3;
/// The most a save can measure (the readers of the format take no more).
const MOST: usize = 32 << 20;
/// How much of the process is read at once.
const CHUNK: usize = 8 << 20;
/// Dated copies kept.
const KEEP: usize = 5;

static STARTED: AtomicBool = AtomicBool::new(false);

/// A game event came: the first one starts the looking, only where `CLANCY_JSAV=1` asks for it.
/// (Off by default: in a test a look through the memory took 5 to 7 minutes of a processor core
/// and found no save.)
pub fn noticed() {
    if !std::env::var("CLANCY_JSAV").is_ok_and(|v| v.trim() == "1") || STARTED.swap(true, Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new().name("mixed jsav".into()).spawn(|| {
        // The events come as the save loads: give the title time to finish opening it.
        let mut last: Option<u64> = None;
        for wait in std::iter::once(8).chain(std::iter::once(40)).chain(std::iter::repeat(180)) {
            std::thread::sleep(Duration::from_secs(wait));
            look(&mut last);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "jsav: the looking thread could not start");
    }
}

/// One look through the process: the save written when found and changed since `last`.
fn look(last: &mut Option<u64>) {
    let started = std::time::Instant::now();
    let found = scan();
    let ms = started.elapsed().as_millis();
    let Some(bytes) = found.first() else {
        tracing::info!(ms, "jsav: no save found in the process's memory this time");
        return;
    };
    let hash = fnv(bytes);
    if *last == Some(hash) {
        return;
    }
    match write(bytes) {
        Ok(path) => {
            *last = Some(hash);
            tracing::info!(bytes = bytes.len(), copies = found.len(), ms, path = %path.display(), "jsav: the save as the game opened it, written");
        }
        Err(e) => tracing::warn!(error = %e, "jsav: the save was found but could not be written"),
    }
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// Where the copies go: the data folder's `mixed/save`.
fn folder() -> PathBuf {
    let data = std::env::var_os("CLANCY_DATA_DIR").map(PathBuf::from).or_else(|| {
        std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("data")))
    });
    data.unwrap_or_else(|| PathBuf::from("data")).join("mixed").join("save")
}

fn write(bytes: &[u8]) -> std::io::Result<PathBuf> {
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    std::fs::write(dir.join(format!("jsav-{secs}.bin")), bytes)?;
    let latest = dir.join("jsav-latest.bin");
    let partial = dir.join("jsav-latest.bin.part");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, &latest)?;
    // The oldest dated copies go.
    let mut dated: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("jsav-") && n != "jsav-latest.bin" && n.ends_with(".bin")))
        .collect();
    dated.sort();
    while dated.len() > KEEP {
        let _ = std::fs::remove_file(dated.remove(0));
    }
    Ok(latest)
}

/// The length of a whole save at the start of `b`, or `None` where it is not one: the header,
/// the section table, each section after the one before it and within the save.
pub fn whole_length(b: &[u8]) -> Option<usize> {
    let word = |at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize);
    if word(0)? != MAGIC as usize || word(4)? != VERSION as usize {
        return None;
    }
    let named = word(8)?;
    let count = named.checked_add(word(12)?)?;
    if named == 0 || count > 100_000 {
        return None;
    }
    let table_end = 16 + count * 20;
    let mut end = table_end;
    for t in 0..count {
        let entry = 16 + t * 20;
        let start = word(entry + 12)?;
        let stop = start.checked_add(word(entry + 16)?)?;
        if start >= stop || start < end || stop > MOST {
            return None;
        }
        end = stop;
    }
    Some(end)
}

#[cfg(windows)]
fn scan() -> Vec<Vec<u8>> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS, PAGE_READONLY,
        PAGE_READWRITE, PAGE_WRITECOPY, VirtualQuery,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    // SAFETY: reads of this process's memory through ReadProcessMemory, which fails (and is
    // skipped) where a page went away or cannot be read; nothing is written.
    let read = |at: usize, out: &mut [u8]| -> usize {
        let mut got = 0usize;
        let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), out.len(), &mut got) };
        if ok == 0 { 0 } else { got }
    };
    let mut found: Vec<Vec<u8>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut at = 0usize;
    let mut buf = vec![0u8; CHUNK + 16];
    loop {
        let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: `info` is a MEMORY_BASIC_INFORMATION of the size given.
        if unsafe { VirtualQuery(at as *const _, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let base = info.BaseAddress as usize;
        let size = info.RegionSize;
        let readable = PAGE_READWRITE | PAGE_READONLY | PAGE_WRITECOPY | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE;
        if info.State == MEM_COMMIT && info.Protect & readable != 0 && info.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0 {
            let mut off = 0usize;
            while off < size {
                let n = (size - off).min(CHUNK);
                let got = read(base + off, &mut buf[..n]);
                if got < 8 {
                    break;
                }
                let mut i = 0;
                while let Some(p) = buf[i..got.saturating_sub(7)].windows(8).position(|w| w == b"JSAV\x03\0\0\0") {
                    let hit = base + off + i + p;
                    i += p + 4;
                    if !seen.insert(hit) {
                        continue;
                    }
                    let mut head = vec![0u8; 64 << 10];
                    let h = read(hit, &mut head);
                    head.truncate(h);
                    // The table may be longer than this first read: read the whole save by its
                    // length once the header says it.
                    let mut len = whole_length(&head);
                    if len.is_none() && h >= 16 {
                        let count = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize
                            + u32::from_le_bytes([head[12], head[13], head[14], head[15]]) as usize;
                        let want = (16 + count * 20).min(MOST);
                        let mut table = vec![0u8; want];
                        let t = read(hit, &mut table);
                        table.truncate(t);
                        len = whole_length(&table);
                    }
                    let Some(len) = len else { continue };
                    let mut whole = vec![0u8; len];
                    if read(hit, &mut whole) == len && whole_length(&whole) == Some(len) && !found.iter().any(|f| f == &whole) {
                        found.push(whole);
                    }
                    if found.len() >= 8 {
                        return found;
                    }
                }
                off += n.saturating_sub(7).max(1);
            }
        }
        let next = base.saturating_add(size);
        if next <= at {
            break;
        }
        at = next;
    }
    // The largest first: the whole save, not a part a reader kept.
    found.sort_by_key(|f| std::cmp::Reverse(f.len()));
    found
}

#[cfg(not(windows))]
fn scan() -> Vec<Vec<u8>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(sections: &[&[u8]]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"JSAV");
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&(sections.len() as u32).to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        let mut at = 16 + sections.len() * 20;
        for s in sections {
            b.extend_from_slice(&0x1234u32.to_le_bytes());
            b.extend_from_slice(&[0u8; 8]);
            b.extend_from_slice(&(at as u32).to_le_bytes());
            b.extend_from_slice(&(s.len() as u32).to_le_bytes());
            at += s.len();
        }
        for s in sections {
            b.extend_from_slice(s);
        }
        b
    }

    #[test]
    fn a_whole_save_measures_to_its_last_section() {
        let b = save(&[b"{\"a\":1}", b"{\"b\":2}"]);
        assert_eq!(whole_length(&b), Some(b.len()));
        let mut longer = b.clone();
        longer.extend_from_slice(b"rest of the memory");
        assert_eq!(whole_length(&longer), Some(b.len()));
    }

    #[test]
    fn not_a_save_is_none() {
        assert_eq!(whole_length(b"JSAV"), None);
        let mut b = save(&[b"{}"]);
        b[4] = 2;
        assert_eq!(whole_length(&b), None);
        let mut overlapping = save(&[b"{\"a\":1}", b"{}"]);
        overlapping[16 + 20 + 12] = 16;
        assert_eq!(whole_length(&overlapping), None);
    }
}
