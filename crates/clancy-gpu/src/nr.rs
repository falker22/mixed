//! AMD Neural Rendering (DLSSNR-AMD): plumbing only, no active pass yet.
//!
//! Opt-in (`CLANCY_NR=1`, off by default with zero overhead when off). The
//! backend is DLSSNR-AMD by mochizuki0323 (MIT), shipped as a separate
//! optional `nr\` package beside the executable — never bundled here. The
//! neural model is NVIDIA's: it is never redistributed and never downloaded;
//! the user extracts it from their own `nvngx_dlssnr.dll` and places it in
//! `nr\` (see docs/neural-rendering.md).
//!
//! This slice probes the package and logs what it found, so the next slice
//! (the pass itself, fed by the depth/motion guides Ray Reconstruction
//! already gathers in [`crate::dlssd`]) starts from a known state. With the
//! switch off nothing here runs; with it on and no package, the game runs
//! exactly as before and the log says why NR stayed off.

use std::path::PathBuf;
use std::sync::OnceLock;

/// Whether `CLANCY_NR=1` was set in the process environment.
pub fn wanted() -> bool {
    std::env::var_os("CLANCY_NR").is_some_and(|v| v == "1")
}

/// The optional package's folder: `CLANCY_NR_PATH`, else `<exe>\nr`.
fn package_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("CLANCY_NR_PATH").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    std::env::current_exe().ok()?.parent().map(|d| d.join("nr"))
}

/// What the probe found, for the log and the next slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Package {
    /// Switch off: nothing probed.
    Off,
    /// Switch on, no `nr\` folder.
    Missing,
    /// Folder there, backend DLL absent.
    NoBackend,
    /// Backend there, user-extracted model absent.
    NoModel,
    /// Backend and model both present; the pass is the next slice.
    Ready { dir: PathBuf },
}

fn probe() -> Package {
    if !wanted() {
        return Package::Off;
    }
    let Some(dir) = package_dir() else {
        return Package::Missing;
    };
    if !dir.is_dir() {
        return Package::Missing;
    }
    if !dir.join("dlssnr_amd.dll").is_file() {
        return Package::NoBackend;
    }
    // The model the user extracted from their own nvngx_dlssnr.dll. Its exact
    // name is the extractor's; any `.bin` in the package counts as present
    // for the probe, and the pass slice will pin the real name and hash.
    let model = std::fs::read_dir(&dir)
        .map(|mut it| it.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "bin"))))
        .unwrap_or(false);
    if !model {
        return Package::NoModel;
    }
    Package::Ready { dir }
}

/// Probe once, log the outcome once, and remember it.
pub fn package() -> &'static Package {
    static PACKAGE: OnceLock<Package> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let found = probe();
        match &found {
            Package::Off => {}
            Package::Missing => tracing::info!("neural rendering: CLANCY_NR=1 but no nr\\ package; off"),
            Package::NoBackend => tracing::info!("neural rendering: nr\\ has no dlssnr_amd.dll; off"),
            Package::NoModel => tracing::info!(
                "neural rendering: nr\\ has the backend but no user-extracted model (.bin); off"
            ),
            Package::Ready { dir } => tracing::info!(
                "neural rendering: package ready in {}; the pass is not wired yet, picture unchanged",
                dir.display()
            ),
        }
        found
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default() {
        // The test process does not set CLANCY_NR; wanted() must say no.
        assert!(!wanted() || std::env::var_os("CLANCY_NR").is_some());
    }
}
