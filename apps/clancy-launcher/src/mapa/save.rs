//! Read-only reader of the game's own save: the source of truth for what was
//! actually picked up, item by item, in place of the proximity guess.
//!
//! The story save is an `ASAV` container (autosave slot `SARC0015`, blob `0`
//! of the XGameSave tree under `data/<title>/saves/...`): a 0x170-byte
//! header, an AES-256-CTR encrypted, PKCS#7-padded LZ4 block, and a 32-byte
//! integrity trailer. Decrypted and decompressed it is a `JSAV` block whose
//! JSON body (`{"CodeSaveBlocks":[...]}`) carries the collectible tables:
//! Unique (722 entries) and Infinite (887), each with parallel `keys` and
//! `stateFlags` columns; a non-zero flag (5 in practice) means taken.
//!
//! Design follows sizzlins/gtavimap-native `src/save.rs` (MIT): the crypto
//! parameters are never embedded in this repository. They are fetched once
//! from a pinned commit of alfizari/GTA-6-Save-decrypt, verified by SHA-256,
//! and cached beside the launcher. Without them (offline first run, say)
//! this module simply reports no save and the map keeps its old behaviour.
//! The save file itself is only ever read, never written.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};

use super::json::{parse_json, Json};

const HDR_LEN: usize = 0x170;
const TAG_LEN: usize = 32;
const FLAG_ENCRYPTED: u32 = 0x80;
const FLAG_INTEGRITY: u32 = 0x100;

/// Pinned parameter source (see the module note): commit and file hash are
/// both fixed, so a changed upstream file is refused, not trusted.
const PARAM_URL: &str = "https://raw.githubusercontent.com/alfizari/GTA-6-Save-decrypt/ea3b8f4b83cd50c49c253016258994c5e912d7a9/gta6_save_tool.py";
const PARAM_SHA256: &str = "c3d68ab1112b276d2bb91ceab80ad757e29e5216860b111b9e23ed3574605be4";

/// Collectibles section and its two tables / columns, by their hashed keys
/// (named by NotHGM/gta6-hash-database, MIT).
const SEC_COLLECTIBLES: &str = "e4fcc5fa";
const TBL_UNIQUE: &str = "bc515b02";
const TBL_INFINITE: &str = "a474d047";
const COL_KEYS: &str = "2c99b768";
const COL_STATE_FLAGS: &str = "cab27d5f";

/// What the save says: the taken item hashes and the game's own completion.
#[derive(Clone, Debug, Default)]
pub struct SaveTruth {
    /// Hashes with a non-zero state flag, Unique and Infinite together.
    pub taken: HashSet<u32>,
    pub unique_total: usize,
    pub infinite_total: usize,
    /// Completion percentage from the ASAV header (0x158).
    pub completion_pct: f32,
    /// The autosave blob this was read from, and when it last changed.
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

struct Params {
    key: [u8; 32],
    counter: [u8; 16],
}

fn u32_le(raw: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(raw[at..at + 4].try_into().unwrap_or([0; 4]))
}

/// The header fields the reader relies on, parsed and range-checked.
#[derive(Debug, PartialEq)]
struct Header {
    flags: u32,
    /// Logical end of the container: header + padded ciphertext + trailer.
    stored: usize,
    /// 0x170 + decompressed JSAV length.
    decoded: usize,
    completion_pct: f32,
}

fn parse_header(raw: &[u8]) -> Result<Header, String> {
    if raw.len() < HDR_LEN || &raw[..4] != b"ASAV" {
        return Err("not an ASAV file".into());
    }
    if u32_le(raw, 0x14) as usize != HDR_LEN {
        return Err(format!("unexpected header size 0x{:X}", u32_le(raw, 0x14)));
    }
    let flags = u32_le(raw, 0x10);
    let stored = u32_le(raw, 0x168) as usize;
    let decoded = u32_le(raw, 0x1c) as usize;
    let trailer = if flags & (FLAG_ENCRYPTED | FLAG_INTEGRITY) != 0 { TAG_LEN } else { 0 };
    if stored > raw.len() || stored < HDR_LEN + trailer {
        return Err("ASAV stored length out of range".into());
    }
    if decoded <= HDR_LEN {
        return Err("ASAV decoded length out of range".into());
    }
    let pct = f32::from_le_bytes(raw[0x158..0x15c].try_into().unwrap_or([0; 4]));
    Ok(Header { flags, stored, decoded, completion_pct: if pct.is_finite() { pct } else { 0.0 } })
}

/// Decrypt (when flagged) and LZ4-decompress the payload into the JSAV block.
fn decode_jsav(params: &Params, raw: &[u8], hdr: &Header) -> Result<Vec<u8>, String> {
    let trailer = if hdr.flags & (FLAG_ENCRYPTED | FLAG_INTEGRITY) != 0 { TAG_LEN } else { 0 };
    let ct = &raw[HDR_LEN..hdr.stored - trailer];
    let mut plain;
    let comp: &[u8] = if hdr.flags & FLAG_ENCRYPTED != 0 {
        if ct.is_empty() || ct.len() % 16 != 0 {
            return Err("encrypted payload is not a positive multiple of 16".into());
        }
        plain = ct.to_vec();
        let mut cipher = ctr::Ctr128BE::<Aes256>::new_from_slices(&params.key, &params.counter)
            .map_err(|e| e.to_string())?;
        cipher.apply_keystream(&mut plain);
        let pad = *plain.last().ok_or("empty payload")? as usize;
        if pad == 0 || pad > 16 || pad > plain.len() || plain[plain.len() - pad..].iter().any(|&b| b as usize != pad) {
            return Err("invalid PKCS#7 padding".into());
        }
        plain.truncate(plain.len() - pad);
        &plain
    } else {
        ct
    };
    lz4_flex::block::decompress(comp, hdr.decoded - HDR_LEN).map_err(|e| format!("LZ4: {e}"))
}

/// A JSAV key with any `$` / `0x` prefix stripped, lower-cased, for matching.
fn norm_key(s: &str) -> String {
    let s = s.trim().trim_start_matches('$');
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    s.to_ascii_lowercase()
}

/// First value under `key` (hashed-key spelling aside), depth-first.
fn find_key<'a>(v: &'a Json, key: &str) -> Option<&'a Json> {
    match v {
        Json::Obj(m) => {
            for (k, val) in m {
                if norm_key(k) == key {
                    return Some(val);
                }
            }
            m.values().find_map(|val| find_key(val, key))
        }
        Json::Arr(a) => a.iter().find_map(|val| find_key(val, key)),
        _ => None,
    }
}

/// A JSAV column: either a plain array or an object wrapping one.
fn column(v: &Json) -> &[Json] {
    match v {
        Json::Arr(a) => a,
        Json::Obj(m) => m.values().find_map(|val| match val {
            Json::Arr(a) => Some(a.as_slice()),
            _ => None,
        }).unwrap_or(&[]),
        _ => &[],
    }
}

fn as_u32(v: &Json) -> Option<u32> {
    match v {
        Json::Num(n) if *n >= 0.0 && *n <= f64::from(u32::MAX) => Some(*n as u32),
        Json::Str(s) => {
            let s = s.trim().trim_start_matches('$');
            u32::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok()
        }
        _ => None,
    }
}

/// Taken hashes and row count from one collectible table.
fn read_table(tbl: &Json, taken: &mut HashSet<u32>) -> usize {
    let (Some(keys), Some(flags)) = (find_key(tbl, COL_KEYS), find_key(tbl, COL_STATE_FLAGS)) else {
        return 0;
    };
    let (keys, flags) = (column(keys), column(flags));
    for (k, f) in keys.iter().zip(flags.iter()) {
        if as_u32(f).is_some_and(|f| f != 0) {
            if let Some(k) = as_u32(k) {
                taken.insert(k);
            }
        }
    }
    keys.len()
}

/// The collectible truth out of a decoded JSAV JSON document.
fn extract(doc: &Json) -> (HashSet<u32>, usize, usize) {
    let mut taken = HashSet::new();
    let (mut unique_total, mut infinite_total) = (0, 0);
    if let Some(sec) = find_key(doc, SEC_COLLECTIBLES) {
        if let Some(tbl) = find_key(sec, TBL_UNIQUE) {
            unique_total = read_table(tbl, &mut taken);
        }
        if let Some(tbl) = find_key(sec, TBL_INFINITE) {
            infinite_total = read_table(tbl, &mut taken);
        }
    }
    (taken, unique_total, infinite_total)
}

/// Decode one autosave blob into the truth it carries.
fn decode_save(params: &Params, path: &Path) -> Result<SaveTruth, String> {
    let raw = std::fs::read(path).map_err(|e| e.to_string())?;
    let hdr = parse_header(&raw)?;
    let jsav = decode_jsav(params, &raw, &hdr)?;
    let body_at = jsav.windows(19).position(|w| w == b"{\"CodeSaveBlocks\":[")
        .ok_or("JSON body not found in JSAV")?;
    let body = std::str::from_utf8(&jsav[body_at..]).map_err(|e| e.to_string())?;
    let doc = parse_json(body.trim_end_matches('\0')).ok_or("JSAV JSON did not parse")?;
    let (taken, unique_total, infinite_total) = extract(&doc);
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    Ok(SaveTruth {
        taken,
        unique_total,
        infinite_total,
        completion_pct: hdr.completion_pct,
        path: path.to_path_buf(),
        modified,
    })
}

/// The newest autosave blob (`SARC0015~*/v*/0`) under a folder, if any.
/// The tree is `data/<title>/saves/<user>/<profile>/SARC0015~<hash>/v<n>/0`;
/// the search is bounded so a stray huge folder cannot stall the launcher.
fn newest_autosave(root: &Path) -> Option<PathBuf> {
    fn walk(dir: &Path, depth: u32, best: &mut Option<(SystemTime, PathBuf)>) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                walk(&path, depth + 1, best);
            } else if path.file_name().is_some_and(|n| n == "0")
                && path.ancestors().any(|a| {
                    a.file_name().is_some_and(|n| n.to_string_lossy().starts_with("SARC0015"))
                })
            {
                let when = entry.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                if best.as_ref().is_none_or(|(t, _)| when > *t) {
                    *best = Some((when, path));
                }
            }
        }
    }
    let mut best = None;
    walk(root, 0, &mut best);
    best.map(|(_, p)| p)
}

/// One `NAME = bytes.fromhex("...")` value out of the parameter file.
fn hex_value(text: &str, name: &str) -> Option<Vec<u8>> {
    let line = text.lines().find(|l| l.trim_start().starts_with(name))?;
    let hex = line.split('"').nth(1)?;
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

fn params_from_text(text: &str) -> Option<Params> {
    Some(Params {
        key: hex_value(text, "SAVE_KEY")?.try_into().ok()?,
        counter: hex_value(text, "INITIAL_COUNTER")?.try_into().ok()?,
    })
}

/// The crypto parameters: the verified cache beside the launcher when it is
/// there, else fetched once from the pinned source, hash-checked, cached.
/// `None` when neither works (offline first run): the map falls back.
fn load_params(cache_dir: &Path) -> Option<Params> {
    let cache = cache_dir.join("mixed-save-params.py");
    if let Ok(text) = std::fs::read_to_string(&cache) {
        if clancy_net::sha256_file(&cache).is_ok_and(|h| h.eq_ignore_ascii_case(PARAM_SHA256)) {
            if let Some(p) = params_from_text(&text) {
                return Some(p);
            }
        }
    }
    let text = clancy_net::text(PARAM_URL).ok()?;
    let _ = std::fs::create_dir_all(cache_dir);
    std::fs::write(&cache, &text).ok()?;
    if !clancy_net::sha256_file(&cache).is_ok_and(|h| h.eq_ignore_ascii_case(PARAM_SHA256)) {
        let _ = std::fs::remove_file(&cache);
        return None;
    }
    params_from_text(&text)
}

/// Read the newest autosave under `home` (the launcher folder; saves live in
/// its `data` tree). `Ok(None)` means no autosave or no parameters yet: the
/// caller keeps the proximity behaviour and says so.
pub fn read_latest(home: &Path) -> Result<Option<SaveTruth>, String> {
    let Some(path) = newest_autosave(&home.join("data")).or_else(|| newest_autosave(home)) else {
        return Ok(None);
    };
    let Some(params) = load_params(home) else {
        return Ok(None);
    };
    decode_save(&params, &path).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_header(flags: u32, stored: u32, decoded: u32) -> Vec<u8> {
        let mut raw = vec![0u8; HDR_LEN];
        raw[..4].copy_from_slice(b"ASAV");
        raw[0x10..0x14].copy_from_slice(&flags.to_le_bytes());
        raw[0x14..0x18].copy_from_slice(&(HDR_LEN as u32).to_le_bytes());
        raw[0x158..0x15c].copy_from_slice(&2.97f32.to_le_bytes());
        raw[0x168..0x16c].copy_from_slice(&stored.to_le_bytes());
        raw[0x1c..0x20].copy_from_slice(&decoded.to_le_bytes());
        raw
    }

    #[test]
    fn header_parses_and_checks_ranges() {
        let raw = synthetic_header(0x180, 0x170 + 64, 0x170 + 1024);
        let mut raw = raw;
        raw.resize(0x170 + 64, 0);
        let hdr = parse_header(&raw).unwrap();
        assert_eq!(hdr.flags, 0x180);
        assert_eq!(hdr.stored, 0x170 + 64);
        assert!((hdr.completion_pct - 2.97).abs() < 0.001);
        assert!(parse_header(b"NOPE").is_err());
        assert!(parse_header(&synthetic_header(0x180, 10, 0x170 + 1)).is_err());
    }

    #[test]
    fn extraction_reads_taken_flags_only() {
        let doc = parse_json(
            r#"{"CodeSaveBlocks":[{"$0xe4fcc5fa":{
                "$0xbc515b02":{"$0x2c99b768":[11,22,33],"$0xcab27d5f":[5,0,7]},
                "$0xa474d047":{"$0x2c99b768":[44],"$0xcab27d5f":[0]}
            }}]}"#,
        )
        .unwrap();
        let (taken, unique, infinite) = extract(&doc);
        assert_eq!(taken, HashSet::from([11, 33]));
        assert_eq!((unique, infinite), (3, 1));
    }

    #[test]
    fn params_parse_from_hex_lines() {
        let text = "SAVE_KEY = bytes.fromhex(\"00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\")\n\
                    INITIAL_COUNTER = bytes.fromhex(\"000102030405060708090a0b0c0d0e0f\")\n";
        let p = params_from_text(text).unwrap();
        assert_eq!(p.key[0], 0x00);
        assert_eq!(p.counter[15], 0x0f);
        assert!(params_from_text("nothing here").is_none());
    }
}
