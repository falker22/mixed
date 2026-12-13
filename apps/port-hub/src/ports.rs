//! The ports the hub knows: where each publishes its releases, what its programs are called, and
//! where it keeps its logs and saves. Taken from each project's own source (December 2026):
//!
//! | Port | Release asset | Launcher | Game | Data and logs (when not portable) |
//! |---|---|---|---|---|
//! | Clancy | `Clancy-<v>.zip` + `.sha256` | `Clancy Launcher.exe` | `bin\clancy.exe` | its own folder |
//! | VODKA | `vodka-win64.zip` + `SHA256SUMS.txt` | `vodka-launcher.exe` | `vodka.exe` | `%APPDATA%\app.skuza.vodka` |
//! | Whiskey | `whiskey-win64.zip` + `SHA256SUMS.txt` | `whiskey-launcher.exe` | `whiskey.exe` | `%APPDATA%\app.whiskey.launcher` |
//! | Sherex AMD | `Sherex-AMD-<v>-win64.zip` + `SHA256SUMS.txt` | `sherex-launcher.exe` | `vodka.exe` | `%LOCALAPPDATA%\sherex-amd` |
//!
//! VODKA and its forks keep their data beside the launcher when the folder is portable (a
//! `launcher-config.json` or `vodka-portable.txt` there); the hub looks in both places.

use std::path::{Path, PathBuf};

use crate::util::env_dir;

#[derive(Debug)]
pub struct Port {
    pub id: &'static str,
    pub name: &'static str,
    /// `owner/name` on GitHub.
    pub repo: &'static str,
    /// Whether a release asset's name is this port's Windows package.
    pub asset: fn(&str) -> bool,
    /// Whether a release's tag is this port's (one repository can publish two ports).
    pub tag: fn(&str) -> bool,
    pub launchers: &'static [&'static str],
    /// The game program, beside which AMDNR's `dxgi.dll` goes.
    pub games: &'static [&'static str],
    /// Folder names under `%APPDATA%` and `%LOCALAPPDATA%` where it keeps data and logs.
    pub app_dirs: &'static [&'static str],
    /// What the hub says about the port on an AMD card.
    pub amd: &'static str,
}

fn clancy_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.strip_prefix("clancy-").and_then(|r| r.strip_suffix(".zip")).is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

fn vodka_asset(name: &str) -> bool {
    name.eq_ignore_ascii_case("vodka-win64.zip")
}

fn whiskey_asset(name: &str) -> bool {
    name.eq_ignore_ascii_case("whiskey-win64.zip")
}

fn sherex_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("sherex-amd-") && lower.ends_with("-win64.zip")
}

fn san_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("san-amd-enhanced-") && lower.ends_with("-portable.zip")
}

fn any_tag(_: &str) -> bool {
    true
}

fn aura_asset(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("aura") && lower.ends_with(".zip") && !lower.contains("source")
}

fn amd_tag(tag: &str) -> bool {
    tag.to_ascii_lowercase().ends_with("-amd")
}

fn not_amd_tag(tag: &str) -> bool {
    !amd_tag(tag)
}

pub const PORTS: [Port; 7] = [
    Port {
        id: "vodka",
        name: "VODKA",
        repo: "skuza-oss/vodka",
        asset: vodka_asset,
        tag: any_tag,
        launchers: &["vodka-launcher.exe"],
        games: &["vodka.exe"],
        app_dirs: &["app.skuza.vodka"],
        amd: "Suporte a AMD desde a 0.7.0 (experimental). Com o AMDNR, use Dxgi = false.",
    },
    Port {
        id: "whiskey",
        name: "Whiskey",
        repo: "nerofrizzy/Whiskey",
        asset: whiskey_asset,
        tag: any_tag,
        launchers: &["whiskey-launcher.exe"],
        games: &["whiskey.exe", "vodka.exe"],
        app_dirs: &["app.whiskey.launcher"],
        amd: "Baseado na VODKA 0.7.0; roda em AMD. Com o AMDNR, use Dxgi = false.",
    },
    Port {
        id: "sherex",
        name: "Sherex AMD",
        repo: "lyrio4148-code/Sherex-AMD",
        asset: sherex_asset,
        tag: any_tag,
        launchers: &["sherex-launcher.exe"],
        games: &["vodka.exe"],
        app_dirs: &["sherex-amd", "app.sherex.amd"],
        amd: "Feito para AMD. Com o AMDNR, use Dxgi = false.",
    },
    Port {
        id: "clancy",
        name: "Clancy",
        repo: "ka1qux/clancy-larp",
        asset: clancy_asset,
        tag: any_tag,
        launchers: &["Clancy Launcher.exe"],
        games: &["clancy.exe"],
        app_dirs: &[],
        amd: "Roda em AMD. O launcher dele instala o AMDNR na página Mods.",
    },
    Port {
        id: "san",
        name: "San AMD-Enhanced",
        repo: "san7712/San-AMD-Enhanced",
        asset: san_asset,
        tag: any_tag,
        launchers: &["SanLauncher.exe"],
        games: &["larp.exe"],
        app_dirs: &[],
        amd: "Feito para AMD primeiro (RX 6000 em diante; FSR 4 nativo na RX 9000). Baseado no larp-amd-enhanced. Ainda não testado aqui.",
    },
    Port {
        id: "aura-amd",
        name: "AURA AMD",
        repo: "nogueiraaaabb/aura",
        asset: aura_asset,
        tag: amd_tag,
        launchers: &["aura.cmd"],
        games: &["aura.exe"],
        app_dirs: &[],
        amd: "Para PCs fracos (20 fps estáveis). Experimental: RX 6000 ou mais nova, testado numa RX 7600. RX 580, RX 5000 e Vega não funcionam.",
    },
    Port {
        id: "aura",
        name: "AURA (NVIDIA GTX 16)",
        repo: "nogueiraaaabb/aura",
        asset: aura_asset,
        tag: not_amd_tag,
        launchers: &["aura.cmd"],
        games: &["aura.exe"],
        app_dirs: &[],
        amd: "Para PCs fracos com NVIDIA GTX 16 (sem ray tracing). Não abre em AMD nem Intel.",
    },
];

#[cfg_attr(not(test), allow(dead_code))]
pub fn by_id(id: &str) -> Option<&'static Port> {
    PORTS.iter().find(|p| p.id == id)
}

/// The first file named one of `names` in `dir` or one level below it (a zip that kept its
/// top folder), compared without regard to case.
fn find_in(dir: &Path, names: &[&str]) -> Option<PathBuf> {
    let here = |d: &Path| {
        std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).find(|p| {
            p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| names.iter().any(|w| w.eq_ignore_ascii_case(n)))
        })
    };
    if let Some(found) = here(dir) {
        return Some(found);
    }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.iter().find_map(|d| here(d))
}

/// Game programs of larp and the ports built on it, for a port the hub does not know.
pub const GAME_NAMES: [&str; 6] = ["vodka.exe", "whiskey.exe", "clancy.exe", "larp.exe", "porto.exe", "aura.exe"];

/// A launcher in `root` or one level below for a port the hub does not know: a program whose
/// name has "launcher" in it.
fn any_launcher(root: &Path) -> Option<PathBuf> {
    let here = |d: &Path| {
        let mut l: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| {
            p.is_file()
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    let n = n.to_ascii_lowercase();
                    n.ends_with(".exe") && n.contains("launcher")
                })
        }).collect();
        l.sort();
        l.into_iter().next()
    };
    here(root).or_else(|| {
        let mut subs: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subs.sort();
        subs.iter().find_map(|d| here(d))
    })
}

/// A port in a folder: one the hub knows ([`PORTS`]), or one the user added by hand.
#[derive(Clone, Debug)]
pub struct Place {
    pub name: String,
    pub root: PathBuf,
    pub port: Option<&'static Port>,
}

impl Place {
    pub fn known(port: &'static Port, root: PathBuf) -> Place {
        Place { name: port.name.to_owned(), root, port: Some(port) }
    }

    pub fn custom(name: String, root: PathBuf) -> Place {
        let port = identify(&root);
        Place { name, root, port }
    }

    pub fn launcher(&self) -> Option<PathBuf> {
        self.port.and_then(|p| find_in(&self.root, p.launchers)).or_else(|| any_launcher(&self.root))
    }

    pub fn game(&self) -> Option<PathBuf> {
        self.port.and_then(|p| find_in(&self.root, p.games)).or_else(|| find_in(&self.root, &GAME_NAMES))
    }

    /// The folder AMDNR goes in: the game program's.
    pub fn game_dir(&self) -> Option<PathBuf> {
        self.game().and_then(|g| g.parent().map(Path::to_owned))
    }

    /// Where the port may keep its data and logs: its folder, the launcher's and the game's,
    /// then its folders under `%APPDATA%` and `%LOCALAPPDATA%`.
    pub fn bases(&self) -> Vec<PathBuf> {
        let mut out = vec![self.root.clone()];
        for extra in [self.launcher(), self.game()].into_iter().flatten().filter_map(|p| p.parent().map(Path::to_owned)) {
            if !out.contains(&extra) {
                out.push(extra);
            }
        }
        // Clancy's program sits in `bin`, its logs and data one folder up.
        if let Some(up) = self.game_dir().and_then(|g| g.parent().map(Path::to_owned))
            && !out.contains(&up)
        {
            out.push(up);
        }
        for var in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(base) = env_dir(var) {
                out.extend(self.port.map_or(&[][..], |p| p.app_dirs).iter().map(|d| base.join(d)));
            }
        }
        out
    }

    /// The newest log of a game run: `logs\launcher.log` (VODKA and its forks) or
    /// `logs\play.log` (Clancy, larp) under one of [`Place::bases`].
    pub fn newest_log(&self) -> Option<PathBuf> {
        let mut found: Vec<(std::time::SystemTime, PathBuf)> = self
            .bases()
            .iter()
            .flat_map(|b| ["launcher.log", "play.log", "play.log.err"].map(|n| b.join("logs").join(n)))
            .filter_map(|p| crate::util::modified(&p).map(|t| (t, p)))
            .collect();
        found.sort();
        found.pop().map(|(_, p)| p)
    }

    /// Every save folder found: `data\<title id>\storage` (VODKA, its forks, Clancy) or
    /// `data\<title id>\saves` (larp 1.3 and AURA) under one of [`Place::bases`].
    pub fn saves(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for base in self.bases() {
            let Ok(titles) = std::fs::read_dir(base.join("data")) else { continue };
            for title in titles.flatten() {
                for kind in ["storage", "saves"] {
                    let dir = title.path().join(kind);
                    if dir.is_dir() && !out.contains(&dir) {
                        out.push(dir);
                    }
                }
            }
        }
        out
    }
}

/// The known port in `root`, by its launcher's name.
pub fn identify(root: &Path) -> Option<&'static Port> {
    PORTS.iter().find(|p| find_in(root, p.launchers).is_some())
}

/// Folders below the user's Desktop, Downloads, Documents and `C:\Games` (two levels down)
/// that hold a game program of larp or a port of it.
pub fn scan() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = env_dir("USERPROFILE") {
        for d in ["Desktop", "Downloads", "Documents", "OneDrive\\Desktop", "OneDrive\\Área de Trabalho"] {
            roots.push(home.join(d));
        }
    }
    roots.push(PathBuf::from("C:\\Games"));
    let mut found = Vec::new();
    for root in roots {
        let Ok(level1) = std::fs::read_dir(&root) else { continue };
        for d in level1.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
            if find_in(&d, &GAME_NAMES).is_some() && !found.contains(&d) {
                found.push(d);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_port_knows_its_own_package_only() {
        let names = ["vodka-win64.zip", "whiskey-win64.zip", "Sherex-AMD-1.15.28-win64.zip", "Clancy-1.8.0.zip"];
        for (port, own) in PORTS.iter().take(4).zip([0, 1, 2, 3]) {
            for (i, name) in names.iter().enumerate() {
                assert_eq!((port.asset)(name), i == own, "{} {name}", port.id);
            }
        }
        assert!(!sherex_asset("Sherex-AMD-1.15.28-update.zip"));
        assert!(!sherex_asset("Sherex-RDNA-1.13.28-win64.zip"));
        assert!(!clancy_asset("Clancy-1.7.0-test.1.zip"));
        assert!(!vodka_asset("whiskey-source.zip"));
        assert!(san_asset("San-AMD-Enhanced-1.3.1-Portable.zip") && !san_asset("San-AMD-Enhanced-1.3.1-Setup.exe"));
        assert!(aura_asset("AURA-v1.0.3-windows-FULL.zip") && !aura_asset("aura-source.zip"));
        let (amd, nv) = (by_id("aura-amd").unwrap(), by_id("aura").unwrap());
        assert!((amd.tag)("v1.0.3-amd") && !(amd.tag)("v1.0.3") && (nv.tag)("v1.0.3") && !(nv.tag)("v1.0.3-amd"));
    }

    #[test]
    fn programs_are_found_in_the_folder_or_one_below() {
        let dir = std::env::temp_dir().join(format!("porthub-test-{}", std::process::id()));
        let inner = dir.join("vodka-win64");
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("VODKA.exe"), b"MZ").unwrap();
        let vodka = Place::known(by_id("vodka").unwrap(), dir.clone());
        assert_eq!(vodka.game_dir(), Some(inner.clone()));
        assert_eq!(vodka.launcher(), None);
        std::fs::write(inner.join("Porto Launcher.exe"), b"MZ").unwrap();
        let other = Place::custom("Porto".into(), dir.clone());
        assert!(other.port.is_none());
        assert_eq!(other.launcher(), Some(inner.join("Porto Launcher.exe")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
