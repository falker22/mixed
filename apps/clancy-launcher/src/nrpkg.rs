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
/// The OpenNR Installer (MIT; the OpenNR host it installs is GPL-3.0): sets up the mochizuki runtime DLL and its shaders, from
/// which the user copies those two pieces here (never its downloaded model).
pub const OPENNR_INSTALLER_RELEASES: &str = "https://github.com/zmodelerlover/OpenNR-Installer/releases";
/// lmxxf's port (MIT): source only, no GitHub releases; its `.pak` carries weights.
pub const LMXXF_REPO: &str = "https://github.com/lmxxf/dlss5-on-amd-9070xt-porting";

const BACKENDS: [&str; 2] = ["MochizukiNrRuntime.dll", "LmxxfNrRuntime.dll"];
const MODELS: [&str; 2] = ["dlssnr.bin", "dlssnr-small.bin"];

/// The NVIDIA DLL the user imports their own copy of, by name.
pub const NVIDIA_DLL: &str = "nvngx_dlssnr.dll";
/// The `nvngx_dlssnr.dll` versions the open runtime's model extraction is
/// known for (310.8.0 and 310.9.16 in the official guides): major, minor.
pub const KNOWN_DLL_VERSIONS: [(u16, u16); 2] = [(310, 8), (310, 9)];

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
    /// The user's own `nvngx_dlssnr.dll` imported into `nr\import`, as its
    /// file version (`310.9.16.0`), when one is there and reads as a known
    /// version. Imported is not extracted: the model still comes from the
    /// official extractor run by the user (see [`import_dll`]).
    pub imported_dll: Option<String>,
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
    let imported_dll = dll_version_of(&dir.join("import").join(NVIDIA_DLL))
        .filter(|v| KNOWN_DLL_VERSIONS.contains(&(v.0, v.1)))
        .map(|v| format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3));
    Pieces { dir, runtime, shaders, model, imported_dll }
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
    // A loose `nvngx_dlssnr.dll` beside the launcher: the user's own copy,
    // imported (copied, theirs kept) only where it validates as a known
    // version; an unknown one is left where it is, never guessed at.
    let loose_dll = home.join(NVIDIA_DLL);
    if loose_dll.is_file()
        && !dir.join("import").join(NVIDIA_DLL).exists()
        && import_dll(home, bin, &loose_dll).is_ok()
    {
        moved.push(format!("import\\{NVIDIA_DLL}"));
    }
    std::fs::write(dir.join("README-NR.txt"), README).with_context(|| format!("writing {}", dir.join("README-NR.txt").display()))?;
    Ok((dir, moved))
}

/// The file version of a Windows DLL's bytes, from its `VS_FIXEDFILEINFO`
/// (signature `0xFEEF04BD`), where the bytes are a 64-bit PE image at all:
/// `MZ`, the PE signature at `e_lfanew`, machine `0x8664` (x86-64). Pure,
/// so the validation is testable without a real NVIDIA DLL — which Mixed
/// never ships, downloads or redistributes.
pub fn dll_version(bytes: &[u8]) -> Option<(u16, u16, u16, u16)> {
    let word = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let dword = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if word(0)? != 0x5A4D {
        return None; // not MZ
    }
    let pe = dword(0x3C)? as usize;
    if dword(pe)? != 0x0000_4550 || word(pe + 4)? != 0x8664 {
        return None; // not PE, or not x86-64
    }
    // The fixed file info sits in the version resource; its signature is
    // distinctive enough to find without walking the resource tree, and
    // the two version dwords follow it (dwFileVersionMS, dwFileVersionLS).
    let sig = 0xFEEF_04BDu32.to_le_bytes();
    let at = bytes.windows(4).position(|w| w == sig)?;
    let (ms, ls) = (dword(at + 8)?, dword(at + 12)?);
    Some(((ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16))
}

/// [`dll_version`] of the file at `path`, where it can be read.
fn dll_version_of(path: &Path) -> Option<(u16, u16, u16, u16)> {
    dll_version(&std::fs::read(path).ok()?)
}

/// Validates the user's own `nvngx_dlssnr.dll` at `src` for import: that
/// name, a 64-bit PE image, and a file version the extraction is known
/// for ([`KNOWN_DLL_VERSIONS`]: 310.8.x, 310.9.x). Anything else is
/// refused in words, never imported on a guess.
pub fn validate_dll(src: &Path) -> Result<(u16, u16, u16, u16), String> {
    let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if !name.eq_ignore_ascii_case(NVIDIA_DLL) {
        return Err(format!("{name} is not {NVIDIA_DLL}"));
    }
    let bytes = std::fs::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
    let version = dll_version(&bytes)
        .ok_or_else(|| format!("{} is not a 64-bit Windows DLL with a file version", src.display()))?;
    if !KNOWN_DLL_VERSIONS.contains(&(version.0, version.1)) {
        return Err(format!(
            "{NVIDIA_DLL} {}.{}.{}.{} is not a known version (310.8.x or 310.9.x): not imported",
            version.0, version.1, version.2, version.3
        ));
    }
    Ok(version)
}

/// Imports the user's own `nvngx_dlssnr.dll` (`src`, on their PC) into
/// `nr\import\`: validated by [`validate_dll`], copied — the original is
/// kept, nothing is downloaded and the copy never leaves the PC (it is
/// NVIDIA's, and Mixed does not redistribute it; the package folder is
/// the user's own). Returns where it landed and its version.
///
/// The model inside it is *not* extracted here, declared plainly: the
/// container format of the weights in the DLL is not documented for us,
/// and inventing an extractor would risk a corrupt or wrong model. The
/// extraction stays the official tool's (`model-tools\\dlssnr_extract_model.exe`
/// from mochizuki's Windows package, run by the user), with the imported
/// copy as its input and `nr\dlssnr-amd` as its output — the exact steps
/// are in `nr\README-NR.txt`, which [`prepare`] writes.
pub fn import_dll(home: &Path, bin: &Path, src: &Path) -> Result<(PathBuf, (u16, u16, u16, u16)), String> {
    let version = validate_dll(src)?;
    let dir = dir_for(home, bin).join("import");
    std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    let to = dir.join(NVIDIA_DLL);
    // The imported copy is ours to replace (a newer known version over an
    // older); the user's original at `src` is never touched.
    if src != to {
        std::fs::copy(src, &to).map_err(|e| format!("copying {} into {}: {e}", src.display(), to.display()))?;
    }
    Ok((to, version))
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
\r\n\
Importar a DLL / importing the DLL:\r\n\
O botao de importar (Avancado, secao NR) copia a sua nvngx_dlssnr.dll para\r\n\
nr\\import\\ depois de conferir nome, PE 64-bit e versao (310.8.x ou 310.9.x);\r\n\
outra versao e recusada em palavras. A Mixed NAO extrai o modelo: o formato\r\n\
do conteiner dos pesos dentro da DLL nao e documentado para nos, e um extrator\r\n\
inventado arriscaria um modelo errado. A extracao e da ferramenta oficial,\r\n\
rodada por voce, com entrada nr\\import\\nvngx_dlssnr.dll e saida nr\\dlssnr-amd;\r\n\
confira que dlssnr.bin apareceu la e aperte Preparar de novo. A copia importada\r\n\
fica so no seu PC: nunca e baixada, enviada nem redistribuida pela Mixed.\r\n\
The import button (Advanced, NR section) copies your nvngx_dlssnr.dll into\r\n\
nr\\import\\ after checking its name, 64-bit PE shape and version (310.8.x or\r\n\
310.9.x); another version is refused in words. Mixed does NOT extract the\r\n\
model: the weights' container format inside the DLL is not documented for\r\n\
us, and an invented extractor would risk a wrong model. Extraction is the\r\n\
official tool's, run by you, input nr\\import\\nvngx_dlssnr.dll, output\r\n\
nr\\dlssnr-amd; check dlssnr.bin landed there, then press Prepare again. The\r\n\
imported copy stays on your PC only: never downloaded, sent or redistributed\r\n\
by Mixed.\r\n\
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

    /// A minimal 64-bit PE image carrying a `VS_FIXEDFILEINFO` of `version`
    /// — the shape [`dll_version`] reads, without a real NVIDIA DLL.
    fn fake_dll(version: (u16, u16, u16, u16)) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        b[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
        b[0x3C..0x40].copy_from_slice(&128u32.to_le_bytes());
        b[128..132].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        b[132..134].copy_from_slice(&0x8664u16.to_le_bytes());
        b[256..260].copy_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        let ms = (u32::from(version.0) << 16) | u32::from(version.1);
        let ls = (u32::from(version.2) << 16) | u32::from(version.3);
        b[264..268].copy_from_slice(&ms.to_le_bytes());
        b[268..272].copy_from_slice(&ls.to_le_bytes());
        b
    }

    #[test]
    fn the_users_dll_is_validated_by_version_and_imported_by_copy() {
        let home = scratch("import");
        let bin = home.join("bin");
        assert_eq!(dll_version(&fake_dll((310, 9, 16, 0))), Some((310, 9, 16, 0)));
        assert_eq!(dll_version(b"not a dll"), None);
        assert_eq!(dll_version(&fake_dll((310, 8, 0, 0))[..100]), None, "cut short");
        let src = home.join("mine").join(NVIDIA_DLL);
        std::fs::create_dir_all(src.parent().unwrap()).unwrap();
        std::fs::write(&src, fake_dll((310, 9, 16, 0))).unwrap();
        let (to, version) = import_dll(&home, &bin, &src).unwrap();
        assert_eq!(version, (310, 9, 16, 0));
        assert_eq!(to, home.join("nr").join("import").join(NVIDIA_DLL));
        assert!(src.is_file() && to.is_file());
        assert_eq!(inspect(&home, &bin).imported_dll.as_deref(), Some("310.9.16.0"));
        assert!(!inspect(&home, &bin).complete(), "imported is not extracted: no model yet");
        std::fs::write(&src, fake_dll((310, 7, 0, 0))).unwrap();
        assert!(import_dll(&home, &bin, &src).unwrap_err().contains("310.7.0.0"));
        let wrong = home.join("mine").join("other.dll");
        std::fs::write(&wrong, fake_dll((310, 9, 16, 0))).unwrap();
        assert!(import_dll(&home, &bin, &wrong).unwrap_err().contains("is not"));
        let home2 = scratch("import-loose");
        std::fs::write(home2.join(NVIDIA_DLL), fake_dll((310, 8, 0, 0))).unwrap();
        let (_, moved) = prepare(&home2, &home2.join("bin")).unwrap();
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert_eq!(inspect(&home2, &home2.join("bin")).imported_dll.as_deref(), Some("310.8.0.0"));
        let _ = std::fs::remove_dir_all(&home);
        let _ = std::fs::remove_dir_all(&home2);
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
