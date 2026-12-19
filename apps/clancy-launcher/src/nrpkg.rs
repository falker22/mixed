//! Mixed: the open Neural Rendering package's preparer (Advanced page).
//!
//! The package the game probes (`clancy_gpu::nr`) is an `nr` folder holding a backend DLL with
//! the public lmxxf/Mochizuki C ABI (`MochizukiNrRuntime.dll` or `LmxxfNrRuntime.dll`), its
//! shaders (`dlssnr-amd\shaders\`, or `LmxxfNrRuntime.pak` beside the lmxxf DLL) and the model
//! the user extracted from their own NVIDIA DLL (`dlssnr-amd\dlssnr.bin`).
//!
//! There is no trustworthy direct download for that package, so nothing here downloads: the
//! official mochizuki0323/DLSSNR-AMD releases (MIT) ship the add-on routes, not the public-ABI
//! runtime DLL; lmxxf's port (MIT) publishes no GitHub releases and its `.pak` carries model
//! weights; the ABI DLL and its shaders are built by the OpenNR host (GPL-3.0) and set up by the
//! OpenNR Installer from a mutable dataset that also carries weights and the proprietary Daniel
//! runtime, which Mixed never touches. The model is NVIDIA's and is never downloaded either.
//! What the preparer does instead: it reports each piece as found, builds the `nr\` structure
//! beside the launcher, pulls in loose pieces the user already placed beside the launcher, and
//! leaves a README in `nr\` with the official links, the licences and the extraction steps.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Official mochizuki releases (MIT): the Windows package carries
/// `model-tools\dlssnr_extract_model.exe`, which extracts the model from the user's own
/// `nvngx_dlssnr.dll`; it does not carry the public-ABI runtime DLL.
pub const MOCHIZUKI_RELEASES: &str = "https://github.com/mochizuki0323/DLSSNR-AMD/releases";
/// The OpenNR Installer (GPL-3.0): sets up the mochizuki runtime DLL and its shaders, from
/// which the user copies those two pieces here (never its downloaded model).
pub const OPENNR_INSTALLER_RELEASES: &str = "https://github.com/zmodelerlover/OpenNR-Installer/releases";
/// lmxxf's port (MIT): source only, no GitHub releases; its `.pak` carries weights.
pub const LMXXF_REPO: &str = "https://github.com/lmxxf/dlss5-on-amd-9070xt-porting";

const BACKENDS: [&str; 2] = ["MochizukiNrRuntime.dll", "LmxxfNrRuntime.dll"];
const MODELS: [&str; 2] = ["dlssnr.bin", "dlssnr-small.bin"];

/// The package piece by piece, as found in one `nr` folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pieces {
    /// The folder inspected (an existing `nr`, or where preparing would put it).
    pub dir: PathBuf,
    /// The backend DLL's name, when present.
    pub runtime: Option<&'static str>,
    /// Shader files in `dlssnr-amd\shaders`, or 1 for a present `LmxxfNrRuntime.pak`.
    pub shaders: usize,
    /// The user-extracted model's name, when present.
    pub model: Option<&'static str>,
}

impl Pieces {
    /// Every piece present (the ABI handshake itself is the game's, at Play).
    pub fn complete(&self) -> bool {
        self.runtime.is_some() && self.shaders > 0 && self.model.is_some()
    }
}

/// Where the package lives: an existing `bin\nr` or `nr` beside the launcher, else the latter
/// (where [`prepare`] builds it, handed to the game by `CLANCY_NR_PATH`).
pub fn dir_for(home: &Path, bin: &Path) -> PathBuf {
    [bin.join("nr"), home.join("nr")].into_iter().find(|d| d.is_dir()).unwrap_or_else(|| home.join("nr"))
}

/// The pieces in the package for this install, as found.
pub fn inspect(home: &Path, bin: &Path) -> Pieces {
    let dir = dir_for(home, bin);
    let runtime = BACKENDS.iter().copied().find(|n| dir.join(n).is_file());
    let shaders = count_files(&dir.join("dlssnr-amd").join("shaders"))
        + usize::from(dir.join("LmxxfNrRuntime.pak").is_file());
    let model = MODELS.iter().copied().find(|n| dir.join("dlssnr-amd").join(n).is_file());
    Pieces { dir, runtime, shaders, model }
}

fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |entries| entries.flatten().filter(|e| e.path().is_file()).count())
}

/// Builds the `nr\` structure beside the launcher (or completes the existing one), pulls in
/// loose pieces already beside the launcher — a backend DLL, its `.pak`, an extracted model, or
/// a whole `dlssnr-amd` folder — without ever overwriting a piece already in place, and writes
/// `nr\README-NR.txt` with the official links, licences and extraction steps. Downloads
/// nothing; the model only ever moves from where the user put it. Returns the folder and the
/// names pulled in.
pub fn prepare(home: &Path, bin: &Path) -> Result<(PathBuf, Vec<String>)> {
    let dir = dir_for(home, bin);
    let amd = dir.join("dlssnr-amd");
    std::fs::create_dir_all(amd.join("shaders")).with_context(|| format!("creating {}", amd.display()))?;
    let mut moved = Vec::new();
    // Loose pieces beside the launcher, each to its place in the package.
    for name in BACKENDS.iter().chain(["LmxxfNrRuntime.pak"].iter()) {
        pull(&home.join(name), &dir.join(name), name, &mut moved)?;
    }
    for name in MODELS {
        pull(&home.join(name), &amd.join(name), name, &mut moved)?;
    }
    // A loose `dlssnr-amd` beside the launcher: its model and shaders, piece by piece.
    let loose = home.join("dlssnr-amd");
    if loose.is_dir() && loose != amd {
        for name in MODELS {
            pull(&loose.join(name), &amd.join(name), name, &mut moved)?;
        }
        if let Ok(entries) = std::fs::read_dir(loose.join("shaders")) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                pull(&entry.path(), &amd.join("shaders").join(&name), &format!("shaders\\{name}"), &mut moved)?;
            }
        }
    }
    std::fs::write(dir.join("README-NR.txt"), README).with_context(|| format!("writing {}", dir.join("README-NR.txt").display()))?;
    Ok((dir, moved))
}

/// Moves `from` to `to` when `from` is a file and `to` is free; records `label` when moved.
fn pull(from: &Path, to: &Path, label: &str, moved: &mut Vec<String>) -> Result<()> {
    if !from.is_file() || to.exists() {
        return Ok(());
    }
    std::fs::rename(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ()))
        .with_context(|| format!("moving {} into {}", from.display(), to.display()))?;
    moved.push(label.to_owned());
    Ok(())
}

/// The guide left in `nr\`: layout, official sources, licences, model extraction. Kept in step
/// with docs/neural-rendering.md.
const README: &str = "\
Mixed - pacote Neural Rendering aberto / open Neural Rendering package\r\n\
======================================================================\r\n\
\r\n\
Layout esperado / expected layout:\r\n\
  nr\\MochizukiNrRuntime.dll        (ou / or LmxxfNrRuntime.dll)\r\n\
  nr\\dlssnr-amd\\shaders\\...        (shaders do runtime / the runtime's shaders)\r\n\
  nr\\dlssnr-amd\\dlssnr.bin         (modelo extraido por voce / model you extracted)\r\n\
\r\n\
Sem download direto / no direct download:\r\n\
A Mixed nao baixa este pacote. As releases oficiais do mochizuki0323/DLSSNR-AMD (MIT)\r\n\
trazem as rotas add-on, sem a DLL de ABI publica; o porte do lmxxf (MIT) nao publica\r\n\
releases no GitHub e o .pak dele carrega pesos do modelo. A DLL de ABI publica e os\r\n\
shaders sao compilados pelo host OpenNR (GPL-3.0) e instalados pelo OpenNR Installer.\r\n\
Mixed does not download this package. The official mochizuki0323/DLSSNR-AMD releases\r\n\
(MIT) ship the add-on routes, not the public-ABI runtime DLL; lmxxf's port (MIT)\r\n\
publishes no GitHub releases and its .pak carries model weights. The public-ABI DLL\r\n\
and its shaders are built by the OpenNR host (GPL-3.0) and set up by the OpenNR\r\n\
Installer.\r\n\
\r\n\
Fontes oficiais / official sources:\r\n\
  mochizuki (MIT):  https://github.com/mochizuki0323/DLSSNR-AMD/releases\r\n\
  OpenNR Installer: https://github.com/zmodelerlover/OpenNR-Installer/releases\r\n\
  lmxxf (MIT):      https://github.com/lmxxf/dlss5-on-amd-9070xt-porting\r\n\
\r\n\
Runtime + shaders:\r\n\
Instale o runtime mochizuki pelo OpenNR Installer num jogo qualquer e copie so\r\n\
MochizukiNrRuntime.dll e a pasta dlssnr-amd\\shaders para esta pasta nr. Nao copie o\r\n\
modelo que o instalador baixa. O runtime proprietario Daniel nunca e usado.\r\n\
Install the mochizuki runtime with the OpenNR Installer into any game and copy only\r\n\
MochizukiNrRuntime.dll and the dlssnr-amd\\shaders folder into this nr folder. Do not\r\n\
copy the model the installer downloads. The proprietary Daniel runtime is never used.\r\n\
\r\n\
Modelo / model (nunca baixado / never downloaded):\r\n\
O modelo e da NVIDIA: extraia da sua propria nvngx_dlssnr.dll (310.8.0 ou 310.9.16)\r\n\
com model-tools\\dlssnr_extract_model.exe do pacote Windows oficial do mochizuki,\r\n\
com a pasta de saida nr\\dlssnr-amd. Gera dlssnr.bin e, da 310.9.16, tambem\r\n\
dlssnr-small.bin.\r\n\
The model is NVIDIA's: extract it from your own nvngx_dlssnr.dll (310.8.0 or\r\n\
310.9.16) with model-tools\\dlssnr_extract_model.exe from mochizuki's official\r\n\
Windows package, output folder nr\\dlssnr-amd. It writes dlssnr.bin and, from\r\n\
310.9.16, dlssnr-small.bin too.\r\n\
";

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("clancy-nrpkg-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        d
    }

    #[test]
    fn pieces_are_reported_one_by_one_and_prepare_builds_the_structure() {
        let home = scratch("pieces");
        let bin = home.join("bin");
        let p = inspect(&home, &bin);
        assert_eq!(p.dir, home.join("nr"));
        assert!(!p.complete() && p.runtime.is_none() && p.shaders == 0 && p.model.is_none());
        let (dir, moved) = prepare(&home, &bin).unwrap();
        assert!(moved.is_empty());
        assert!(dir.join("dlssnr-amd").join("shaders").is_dir());
        assert!(dir.join("README-NR.txt").is_file());
        std::fs::write(dir.join("MochizukiNrRuntime.dll"), b"dll").unwrap();
        std::fs::write(dir.join("dlssnr-amd").join("shaders").join("a.spv"), b"s").unwrap();
        let p = inspect(&home, &bin);
        assert_eq!(p.runtime, Some("MochizukiNrRuntime.dll"));
        assert_eq!(p.shaders, 1);
        assert!(p.model.is_none() && !p.complete());
        std::fs::write(dir.join("dlssnr-amd").join("dlssnr.bin"), b"m").unwrap();
        assert!(inspect(&home, &bin).complete());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn prepare_pulls_loose_pieces_in_without_overwriting() {
        let home = scratch("loose");
        let bin = home.join("bin");
        std::fs::write(home.join("MochizukiNrRuntime.dll"), b"dll").unwrap();
        std::fs::create_dir_all(home.join("dlssnr-amd").join("shaders")).unwrap();
        std::fs::write(home.join("dlssnr-amd").join("dlssnr.bin"), b"model").unwrap();
        std::fs::write(home.join("dlssnr-amd").join("shaders").join("a.spv"), b"s").unwrap();
        let (dir, moved) = prepare(&home, &bin).unwrap();
        assert_eq!(moved.len(), 3, "{moved:?}");
        assert!(inspect(&home, &bin).complete());
        // A second loose DLL never replaces the one in place.
        std::fs::write(home.join("MochizukiNrRuntime.dll"), b"other").unwrap();
        let (_, moved) = prepare(&home, &bin).unwrap();
        assert!(moved.is_empty());
        assert_eq!(std::fs::read(dir.join("MochizukiNrRuntime.dll")).unwrap(), b"dll");
        let _ = std::fs::remove_dir_all(&home);
    }
}
