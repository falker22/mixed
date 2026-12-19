//! The native mods `clancy.exe` loads (`apps/clancy/src/mods.rs`, `load_mods`): every `.dll` and
//! `.asi` in `<clancy-root>\mods`, `<exe-dir>\mods` and `%LOCALAPPDATA%\clancy\mods`, the first
//! of two with the same file name, none with `CLANCY_NO_MODS=1`. Its loader takes a file by its
//! last extension only, so a mod is turned off here by renaming it to `<name>.off` (`x.asi.off`)
//! and back on by taking that away; the loader is not changed for it.

use std::path::{Path, PathBuf};

use crate::paths::Layer;

/// What a turned-off mod's name ends with.
pub const OFF: &str = ".off";

/// The folders `clancy.exe` (at `exe`) loads mods from, in its order: `<clancy-root>\mods` (the
/// folder above `exe`'s), `<exe-dir>\mods`, `<local>\clancy\mods` (`local`: `%LOCALAPPDATA%`).
pub fn dirs_of(exe: &Path, local: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(bin) = exe.parent() {
        if let Some(root) = bin.parent() {
            dirs.push(root.join("mods"));
        }
        dirs.push(bin.join("mods"));
    }
    if let Some(local) = local {
        dirs.push(local.join("clancy").join("mods"));
    }
    dirs
}

/// The mod folders of `layer`'s `clancy.exe`.
pub fn dirs(layer: &Layer) -> Vec<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    dirs_of(&layer.exe, local.as_deref())
}

/// The folder a new mod goes to, and the one Open shows: `<clancy-root>\mods`, the first.
pub fn main_dir(layer: &Layer) -> PathBuf {
    dirs(layer).into_iter().next().unwrap_or_else(|| layer.home.join("mods"))
}

/// Whether `name` is a mod's name as the loader takes it (`.dll`, `.asi`, any case).
pub fn is_mod_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    (lower.ends_with(".dll") || lower.ends_with(".asi")) && lower.len() > 4
}

/// A mod found in one of the folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mod {
    pub dir: PathBuf,
    /// The name it is loaded by (`x.asi`), without the `.off` of a mod turned off.
    pub name: String,
    pub on: bool,
    pub size: u64,
    /// Last written, in seconds since 1970.
    pub modified: Option<i64>,
    /// On, but not loaded: a mod of the same name in this folder (`Some`) comes first.
    pub shadowed_by: Option<PathBuf>,
}

impl Mod {
    /// The file as it is now (`x.asi` or `x.asi.off`).
    pub fn path(&self) -> PathBuf {
        self.dir.join(if self.on { self.name.clone() } else { format!("{}{OFF}", self.name) })
    }
}

/// The mods of `dirs`, in the loader's order (folder by folder, each by name); turned-off ones
/// with them. A folder that is not there has none.
pub fn list(dirs: &[PathBuf]) -> Vec<Mod> {
    let mut mods: Vec<Mod> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut found: Vec<Mod> = entries
            .flatten()
            .filter_map(|e| {
                let meta = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
                let file = e.file_name().to_string_lossy().into_owned();
                let (name, on) = match file.len().checked_sub(OFF.len()).filter(|&n| file.is_char_boundary(n)) {
                    Some(n) if file[n..].eq_ignore_ascii_case(OFF) => (file[..n].to_owned(), false),
                    _ => (file, true),
                };
                if !is_mod_name(&name) {
                    return None;
                }
                let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
                Some(Mod { dir: dir.clone(), name, on, size: meta.len(), modified, shadowed_by: None })
            })
            .collect();
        // The loader sorts each folder's paths: by name, as Rust orders them.
        found.sort_by_key(Mod::path);
        mods.append(&mut found);
    }
    for i in 0..mods.len() {
        if !mods[i].on {
            continue;
        }
        let first = mods[..i].iter().find(|m| m.on && m.name.eq_ignore_ascii_case(&mods[i].name)).map(|m| m.dir.clone());
        mods[i].shadowed_by = first;
    }
    mods
}

/// Turns `m` on or off: renamed to its name, or to its name with `.off`. A file already there
/// under the other name is not replaced.
pub fn set_on(m: &Mod, on: bool) -> std::io::Result<()> {
    if m.on == on {
        return Ok(());
    }
    let from = m.path();
    let to = Mod { on, ..m.clone() }.path();
    if to.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} is already there", to.display())));
    }
    std::fs::rename(&from, &to)
}

/// What a Homestead installation looks like where Mixed can see it,
/// detected — never downloaded, installed or run by Mixed.
///
/// Homestead (13 purchasable homes, LibertyCity file 250348) is not a
/// plain `.asi` drop-in: it ships its own unsigned setup app
/// (`Homestead.exe`, WebView2) that detects stock LarpCity 1.3.1 NVIDIA,
/// larp-more-better 0.6.2 Universal and Vodka 0.7.6 by their folders,
/// starts with the game, and is a release candidate whose own note says
/// to back up the save folder and test on a copy first. Mixed is not in
/// that supported list and its layout is none of the three the setup
/// looks for, so the setup is expected not to recognise it. What can be
/// toggled safely here is only a Homestead mod file (`.asi`/`.dll`)
/// already in the mods folders, through the same rename as any mod,
/// with the saves backed up first; a lone `Homestead.exe` gets a
/// declared state and no switch, and Mixed never runs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Homestead {
    /// `Homestead.exe` setup apps found (in the mods folders, the
    /// launcher's folder, `bin`, or a `Homestead` folder in any of
    /// them): reported, never run.
    pub setups: Vec<PathBuf>,
    /// A Homestead mod file in the mods folders, on or off, where one
    /// is there: the only part with a safe switch.
    pub mod_file: Option<Mod>,
}

impl Homestead {
    /// Anything of Homestead's found at all.
    pub fn found(&self) -> bool {
        !self.setups.is_empty() || self.mod_file.is_some()
    }
    /// A switch is safe only for a mod file in the mods folders.
    pub fn toggleable(&self) -> bool {
        self.mod_file.is_some()
    }
}

/// Homestead as found: `mods` is the mods folders' list ([`list`]),
/// `roots` the folders a setup app might sit in (the launcher's, `bin`,
/// the mods folders themselves). Read-only: nothing is moved, run or
/// fetched.
pub fn homestead(mods: &[Mod], roots: &[PathBuf]) -> Homestead {
    let mod_file = mods
        .iter()
        .find(|m| m.name.to_ascii_lowercase().starts_with("homestead"))
        .cloned();
    let mut setups = Vec::new();
    for root in roots {
        for candidate in [
            root.join("Homestead.exe"),
            root.join("Homestead").join("Homestead.exe"),
        ] {
            if candidate.is_file() && !setups.contains(&candidate) {
                setups.push(candidate);
            }
        }
    }
    Homestead { setups, mod_file }
}

/// A mod that did not load in a game, as `play.log` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// Its file, where the log line names it.
    pub path: Option<PathBuf>,
    /// The name it went by (the file's name without its extension).
    pub stem: String,
    /// Windows' error.
    pub code: u32,
}

/// Escape sequences (colours) out of a log line.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The mods that did not load, from `play.log`'s text: the loader's warning
/// (`mod failed to load mod_name=x path=... error=126`) and its line for the player
/// (`Mod x did not load (Windows error 126): running without it.`), the same mod once.
pub fn failures(log: &str) -> Vec<Failure> {
    let mut out: Vec<Failure> = Vec::new();
    for line in log.lines() {
        let line = plain(line);
        let found = if let Some(at) = line.find("mod failed to load") {
            let rest = &line[at..];
            let field = |name: &str| rest.find(&format!(" {name}=")).map(|i| &rest[i + name.len() + 2..]);
            let stem = field("mod_name").map(|v| v.split(" path=").next().unwrap_or(v).trim().to_owned());
            let path = field("path").map(|v| PathBuf::from(v.split(" error=").next().unwrap_or(v).trim()));
            let code = field("error").and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse().ok());
            match (stem, code) {
                (Some(stem), Some(code)) => Some(Failure { path, stem, code }),
                _ => None,
            }
        } else if let Some(rest) = line.strip_prefix("Mod ")
            && let Some((stem, after)) = rest.split_once(" did not load (Windows error ")
        {
            after.split(')').next().and_then(|c| c.trim().parse().ok()).map(|code| Failure { path: None, stem: stem.to_owned(), code })
        } else {
            None
        };
        let Some(f) = found else { continue };
        if let Some(same) = out.iter_mut().find(|o| o.stem == f.stem && o.code == f.code && (o.path.is_none() || f.path.is_none() || o.path == f.path)) {
            if same.path.is_none() {
                same.path = f.path;
            }
        } else {
            out.push(f);
        }
    }
    out
}

/// The mods that loaded in a game, from `play.log`'s text: the loader's
/// `mod loaded mod_name=x path=...` line, each file once.
pub fn loaded(log: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for line in log.lines() {
        let line = plain(line);
        let Some(at) = line.find("mod loaded") else { continue };
        let rest = &line[at..];
        if let Some(i) = rest.find(" path=") {
            let p = PathBuf::from(rest[i + 6..].trim());
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Whether `m` loaded in the last game (`loaded`'s paths, case-blind).
pub fn did_load(m: &Mod, loaded: &[PathBuf]) -> bool {
    if !m.on || m.shadowed_by.is_some() {
        return false;
    }
    let text = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").to_ascii_lowercase();
    let mine = text(&m.path());
    loaded.iter().any(|p| text(p) == mine)
}

/// The failure of `m` in `failures`: by its path, else by its name where the line has no path.
pub fn failure_of<'a>(m: &Mod, failures: &'a [Failure]) -> Option<&'a Failure> {
    if !m.on || m.shadowed_by.is_some() {
        return None;
    }
    let path = m.path();
    let stem = Path::new(&m.name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let same = |p: &Path| {
        let text = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").to_ascii_lowercase();
        text(p) == text(&path)
    };
    failures.iter().find(|f| match &f.path {
        Some(p) => same(p),
        None => f.stem.eq_ignore_ascii_case(&stem),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("clancy-launcher-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_folders_are_the_loaders_in_its_order() {
        let dirs = dirs_of(Path::new(r"C:\Clancy\bin\clancy.exe"), Some(Path::new(r"C:\Users\u\AppData\Local")));
        assert_eq!(
            dirs,
            vec![PathBuf::from(r"C:\Clancy\mods"), PathBuf::from(r"C:\Clancy\bin\mods"), PathBuf::from(r"C:\Users\u\AppData\Local\clancy\mods")]
        );
        assert_eq!(dirs_of(Path::new(r"C:\Clancy\bin\clancy.exe"), None).len(), 2);
    }

    #[test]
    fn mods_are_listed_on_and_off_by_folder_and_name_and_other_files_left_out() {
        let d = scratch("list");
        let (a, b) = (d.join("root"), d.join("bin"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("zeta.asi"), b"12345").unwrap();
        std::fs::write(a.join("Alpha.DLL"), b"1").unwrap();
        std::fs::write(a.join("beta.asi.off"), b"12").unwrap();
        std::fs::write(a.join("readme.txt"), b"").unwrap();
        std::fs::write(a.join("notes.off"), b"").unwrap();
        std::fs::write(a.join(".dll"), b"").unwrap();
        std::fs::create_dir_all(a.join("sub.dll")).unwrap();
        std::fs::write(b.join("zeta.asi"), b"1").unwrap();
        std::fs::write(b.join("gamma.asi"), b"1").unwrap();
        let mods = list(&[a.clone(), b.clone(), d.join("missing")]);
        let names: Vec<(&str, bool)> = mods.iter().map(|m| (m.name.as_str(), m.on)).collect();
        assert_eq!(names, [("Alpha.DLL", true), ("beta.asi", false), ("zeta.asi", true), ("gamma.asi", true), ("zeta.asi", true)]);
        assert_eq!(mods[2].size, 5);
        assert!(mods[2].modified.is_some());
        assert_eq!(mods[1].path(), a.join("beta.asi.off"));
        // The second zeta.asi is not loaded: the first folder's comes first.
        assert_eq!(mods[4].shadowed_by.as_deref(), Some(a.as_path()));
        assert!(mods[..4].iter().all(|m| m.shadowed_by.is_none()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_mod_turned_off_is_renamed_to_off_and_back_and_nothing_is_replaced() {
        let d = scratch("rename");
        std::fs::write(d.join("x.asi"), b"mod").unwrap();
        let m = list(std::slice::from_ref(&d)).remove(0);
        set_on(&m, false).unwrap();
        assert!(!d.join("x.asi").exists() && d.join("x.asi.off").is_file());
        let off = list(std::slice::from_ref(&d)).remove(0);
        assert!(!off.on && off.name == "x.asi");
        set_on(&off, true).unwrap();
        assert!(d.join("x.asi").is_file() && !d.join("x.asi.off").exists());
        // Turning off over an `.off` already there: refused, both kept.
        std::fs::write(d.join("x.asi.off"), b"other").unwrap();
        let both = list(std::slice::from_ref(&d));
        let on = both.iter().find(|m| m.on).unwrap();
        assert!(set_on(on, false).is_err());
        assert_eq!(std::fs::read(d.join("x.asi")).unwrap(), b"mod");
        assert_eq!(std::fs::read(d.join("x.asi.off")).unwrap(), b"other");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn homestead_is_detected_and_only_a_mod_file_is_toggleable() {
        let d = scratch("homestead");
        let (root, bin, mods_dir) = (d.join("root"), d.join("bin"), d.join("mods"));
        for dir in [&root, &bin, &mods_dir] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let roots = vec![root.clone(), bin.clone(), mods_dir.clone()];
        // Nothing there: not found, no switch.
        let none = homestead(&list(std::slice::from_ref(&mods_dir)), &roots);
        assert!(!none.found() && !none.toggleable());
        // The setup app alone: found, declared, still no switch.
        std::fs::write(root.join("Homestead.exe"), b"setup").unwrap();
        let setup_only = homestead(&list(std::slice::from_ref(&mods_dir)), &roots);
        assert!(setup_only.found() && !setup_only.toggleable());
        assert_eq!(setup_only.setups, vec![root.join("Homestead.exe")]);
        // A mod file in the mods folder: the toggleable part.
        std::fs::write(mods_dir.join("Homestead.asi.off"), b"mod").unwrap();
        let with_mod = homestead(&list(std::slice::from_ref(&mods_dir)), &roots);
        assert!(with_mod.toggleable());
        let m = with_mod.mod_file.unwrap();
        assert_eq!((m.name.as_str(), m.on), ("Homestead.asi", false));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failures_are_read_from_the_loaders_lines() {
        let log = "2026-12-11T10:00:00.000000Z  INFO clancy::mods: mod loaded mod_name=good path=C:\\C\\mods\\good.asi\n\
                   2026-12-11T10:00:00.000000Z  WARN clancy::mods: mod failed to load mod_name=bad one path=C:\\My Games\\C\\mods\\bad one.dll error=193\n\
                   Mod bad one did not load (Windows error 193): running without it.\n\
                   Mod other did not load (Windows error 126): running without it.\n\
                   \u{1b}[2m2026\u{1b}[0m \u{1b}[33m WARN\u{1b}[0m \u{1b}[2mclancy::mods\u{1b}[0m: mod failed to load \u{1b}[3mmod_name\u{1b}[0m\u{1b}[2m=\u{1b}[0mcolour \u{1b}[3mpath\u{1b}[0m\u{1b}[2m=\u{1b}[0mD:\\m\\colour.asi \u{1b}[3merror\u{1b}[0m\u{1b}[2m=\u{1b}[0m5\n";
        let f = failures(log);
        assert_eq!(
            f,
            vec![
                Failure { path: Some(PathBuf::from(r"C:\My Games\C\mods\bad one.dll")), stem: "bad one".into(), code: 193 },
                Failure { path: None, stem: "other".into(), code: 126 },
                Failure { path: Some(PathBuf::from(r"D:\m\colour.asi")), stem: "colour".into(), code: 5 },
            ]
        );
        let m = |dir: &str, name: &str| Mod { dir: PathBuf::from(dir), name: name.into(), on: true, size: 1, modified: None, shadowed_by: None };
        assert_eq!(failure_of(&m(r"C:\My Games\C\mods", "Bad One.dll"), &f).map(|f| f.code), Some(193));
        assert_eq!(failure_of(&m(r"C:\elsewhere", "bad one.dll"), &f), None, "another file of the name");
        assert_eq!(failure_of(&m(r"C:\x", "other.asi"), &f).map(|f| f.code), Some(126), "by name where no path is given");
        assert_eq!(failure_of(&m(r"C:\x", "good.asi"), &f), None);
        assert_eq!(failure_of(&Mod { on: false, ..m(r"C:\x", "other.asi") }, &f), None, "turned off since");
    }

    #[test]
    fn loaded_mods_are_read_from_the_loaders_lines() {
        let log = "INFO clancy::mods: mod loaded mod_name=good path=C:\\C\\mods\\good.asi\n\
                   INFO clancy::mods: mod loaded mod_name=good path=C:\\C\\mods\\good.asi\n\
                   WARN clancy::mods: mod failed to load mod_name=bad path=C:\\C\\mods\\bad.dll error=193\n";
        let l = loaded(log);
        assert_eq!(l, vec![PathBuf::from(r"C:\C\mods\good.asi")]);
        let m = |name: &str, on: bool| Mod { dir: PathBuf::from(r"C:\C\mods"), name: name.into(), on, size: 1, modified: None, shadowed_by: None };
        assert!(did_load(&m("GOOD.ASI", true), &l));
        assert!(!did_load(&m("good.asi", false), &l), "turned off since");
        assert!(!did_load(&m("bad.dll", true), &l));
    }
}
