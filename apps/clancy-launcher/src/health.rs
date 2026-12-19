//! PC health before Play (idea credited to Launcher do Rafa, MIT, RParagon; reimplemented):
//! mesh shaders, HAGS, virtual memory, game/launcher folders and RAM, each item with a
//! guided fix where Windows has a settings page for it. Nothing is changed automatically:
//! the buttons only open the Windows page, the player decides (and can undo there).

use std::path::Path;

use crate::paths::{self, GameExe, wide};
use crate::system::{self, Hardware};
use crate::texts::{Lang, fmt, text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Bad,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Windows Settings > Display > Graphics (hardware-accelerated GPU scheduling).
    Hags,
    /// Performance Options > Advanced > Virtual memory.
    VirtualMemory,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub level: Level,
    pub text: String,
    pub fix: Option<Fix>,
}

/// HAGS as the registry has it: `HwSchMode` 2 on, 1 off, absent: Windows' default (on where
/// the card and driver allow it, so not judged).
fn hags() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_ANY, RegGetValueW};
    let (k, n) = (wide(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers"), wide("HwSchMode"));
    let mut buf = [0u8; 4];
    let mut size = 4u32;
    // SAFETY: terminated names; four bytes.
    let ok = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, k.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) } == 0;
    if !ok || size != 4 {
        return None;
    }
    match u32::from_le_bytes(buf) {
        2 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// A folder Windows or a sync service fights over: OneDrive, Program Files.
fn awkward_folder(dir: &Path) -> bool {
    let p = dir.display().to_string().to_ascii_lowercase();
    p.contains("onedrive") || p.contains("program files")
}

pub fn check(hw: Option<&Hardware>, game_dir: &str, root_dir: &Path, lang: Lang) -> Vec<Item> {
    let t = |k| text(lang, k);
    let mut out = Vec::new();
    // Mesh shaders: the game's pipelines need them; an old card never runs it well.
    out.push(match hw {
        Some(h) if h.unsupported => Item { level: Level::Bad, text: fmt(t("health_mesh_bad"), &[&h.gpu]), fix: None },
        Some(h) if !h.gpu.is_empty() => Item { level: Level::Ok, text: fmt(t("health_mesh_ok"), &[&h.gpu]), fix: None },
        _ => Item { level: Level::Unknown, text: t("health_mesh_unknown").to_owned(), fix: None },
    });
    // HAGS: frame generation wants it on.
    out.push(match hags() {
        Some(true) => Item { level: Level::Ok, text: t("health_hags_ok").to_owned(), fix: None },
        Some(false) => Item { level: Level::Warn, text: t("health_hags_off").to_owned(), fix: Some(Fix::Hags) },
        None => Item { level: Level::Unknown, text: t("health_hags_unknown").to_owned(), fix: Some(Fix::Hags) },
    });
    // Virtual memory: the same judgement PLAY makes (RAM + page files against 40 GB).
    out.push(match system::memory_check(lang) {
        Some((w, block)) => Item { level: if block { Level::Bad } else { Level::Warn }, text: w, fix: Some(Fix::VirtualMemory) },
        None => Item { level: Level::Ok, text: t("health_vm_ok").to_owned(), fix: None },
    });
    // The game folder: the executable there, whole and on this PC.
    out.push(match paths::game_exe(game_dir) {
        GameExe::Ok => Item { level: Level::Ok, text: t("health_game_ok").to_owned(), fix: None },
        GameExe::Cloud => Item { level: Level::Bad, text: t("health_game_cloud").to_owned(), fix: None },
        GameExe::Empty(_) => Item { level: Level::Bad, text: t("health_game_empty").to_owned(), fix: None },
        GameExe::Missing => Item { level: Level::Warn, text: t("health_game_missing").to_owned(), fix: None },
    });
    // The launcher's own folder: cache and logs suffer under OneDrive / Program Files.
    if awkward_folder(root_dir) {
        out.push(Item { level: Level::Warn, text: fmt(t("health_folder"), &[&root_dir.display().to_string()]), fix: None });
    }
    // RAM: under 16 GB the game swaps hard even with a big page file.
    if let Some(h) = hw
        && h.ram_gb > 0.0
        && h.ram_gb < 15.5
    {
        out.push(Item { level: Level::Warn, text: fmt(t("health_ram"), &[&format!("{:.0}", h.ram_gb)]), fix: None });
    }
    out
}

/// Open the Windows page a fix points at. Nothing is changed by the launcher itself.
pub fn open_fix(fix: Fix) {
    match fix {
        Fix::Hags => paths::open("ms-settings:display-advancedgraphics"),
        Fix::VirtualMemory => {
            let _ = std::process::Command::new("SystemPropertiesPerformance.exe").spawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awkward_folders_are_named() {
        assert!(awkward_folder(Path::new(r"C:\Users\Falk\OneDrive\Mixed")));
        assert!(awkward_folder(Path::new(r"C:\Program Files\Mixed")));
        assert!(!awkward_folder(Path::new(r"C:\Users\Falk\Desktop\Mixed")));
    }
}
