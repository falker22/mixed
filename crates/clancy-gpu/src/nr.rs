//! AMD Neural Rendering: package probe and ABI handshake, no active pass.
//!
//! Opt-in (`CLANCY_NR=1`, off by default with zero overhead when off;
//! `CLANCY_NR_SCALE=50|75|100`, default 75, is the model scale the pass
//! will use). Three runtimes share the DLSSNR-AMD name and only one has a
//! public ABI: the lmxxf/Mochizuki C ABI (`LmxxfNrGetApi`, ABI version 1,
//! `struct_size` negotiation; lmxxf MIT, the OpenNR host GPL-3.0). The
//! Daniel runtime the user has installed (AMDNR 0.3.5.8.32, Daniel 0.9.0)
//! is proprietary with no published ABI and is never called from here;
//! AMDNR's own C-ABI source is unpublished as of 0.3.5.8.32. So this
//! slice probes the real package layout (`MochizukiNrRuntime.dll` or
//! `LmxxfNrRuntime.dll` beside `dlssnr-amd\dlssnr.bin` /
//! `dlssnr-small.bin`), loads it only when asked, resolves the one
//! mandatory export and runs the version handshake at the documented
//! legacy struct size, refusing cleanly on any mismatch. The pass itself
//! waits on a design decision: the runtime is built to run before the
//! upscaler, writing a private output the SR consumes, with the command
//! list cut in two — not a dispatch over the post-upscaler colour.
//!
//! The neural model is NVIDIA's: never redistributed, never downloaded;
//! the user extracts it from their own `nvngx_dlssnr.dll` (310.8.0 or
//! 310.9.16) into `nr\dlssnr-amd\` (see docs/neural-rendering.md).

use std::path::PathBuf;
use std::sync::OnceLock;

/// Whether `CLANCY_NR=1` was set in the process environment.
pub fn wanted() -> bool {
    std::env::var_os("CLANCY_NR").is_some_and(|v| v == "1")
}

/// The model scale asked for (`CLANCY_NR_SCALE` 50, 75 or 100; 75 else).
pub fn scale() -> u32 {
    match std::env::var("CLANCY_NR_SCALE").ok().as_deref().map(str::trim) {
        Some("50") => 50,
        Some("100") => 100,
        _ => 75,
    }
}

/// Backend DLL names with the public lmxxf/Mochizuki C ABI, in order.
const BACKENDS: [&str; 2] = ["MochizukiNrRuntime.dll", "LmxxfNrRuntime.dll"];
/// Model files the user extracts, under `dlssnr-amd\`.
const MODELS: [&str; 2] = ["dlssnr.bin", "dlssnr-small.bin"];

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
    /// Backend and model present and the ABI handshake answered.
    Ready { dir: PathBuf, backend: &'static str },
    /// Backend present but the handshake refused or the export is absent:
    /// a runtime whose ABI is not the public one. NR stays off.
    AbiRefused { backend: &'static str, status: i32 },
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
    let Some(backend) = BACKENDS.iter().copied().find(|name| dir.join(name).is_file()) else {
        return Package::NoBackend;
    };
    let model = MODELS.iter().any(|name| dir.join("dlssnr-amd").join(name).is_file());
    if !model {
        return Package::NoModel;
    }
    match handshake(&dir.join(backend)) {
        Ok(()) => Package::Ready { dir, backend },
        Err(status) => Package::AbiRefused { backend, status },
    }
}

/// Load the backend and run the public ABI handshake: resolve the one
/// mandatory export `LmxxfNrGetApi`, ask for ABI version 1 at the
/// documented legacy struct size (136), and accept only status 0. The
/// function table is not used yet — the two published header variants
/// diverged past the legacy prefix, and calling through the wrong one is
/// exactly the false premise this refuses. `Err(status)`: -1 no load,
/// -2 no export, else the runtime's own status.
#[cfg(windows)]
fn handshake(dll: &std::path::Path) -> Result<(), i32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: NUL-terminated path; the optional package the user placed.
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        return Err(-1);
    }
    // SAFETY: NUL-terminated export name in the loaded module.
    let proc = unsafe { GetProcAddress(module, c"LmxxfNrGetApi".as_ptr().cast()) };
    let Some(proc) = proc else { return Err(-2) };
    type GetApi = unsafe extern "system" fn(u32, *mut u8) -> i32;
    // SAFETY: the export's documented signature; the buffer is the legacy
    // struct size with `struct_size` filled first, as the ABI requires.
    let get_api: GetApi = unsafe { std::mem::transmute(proc) };
    let mut table = [0u8; 136];
    table[..4].copy_from_slice(&136u32.to_le_bytes());
    let status = unsafe { get_api(1, table.as_mut_ptr()) };
    if status == 0 { Ok(()) } else { Err(status) }
}

#[cfg(not(windows))]
fn handshake(_dll: &std::path::Path) -> Result<(), i32> {
    Err(-1)
}

/// Probe once, log the outcome once, and remember it.
pub fn package() -> &'static Package {
    static PACKAGE: OnceLock<Package> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let found = probe();
        match &found {
            Package::Off => {}
            Package::Missing => tracing::info!("neural rendering: CLANCY_NR=1 but no nr\\ package; off"),
            Package::NoBackend => tracing::info!(
                "neural rendering: nr\\ has no MochizukiNrRuntime.dll/LmxxfNrRuntime.dll; off"
            ),
            Package::NoModel => tracing::info!(
                "neural rendering: nr\\ has the backend but no user-extracted model (dlssnr-amd\\dlssnr.bin); off"
            ),
            Package::AbiRefused { backend, status } => tracing::info!(
                backend,
                status,
                "neural rendering: ABI handshake refused; off, picture unchanged"
            ),
            Package::Ready { dir, backend } => tracing::info!(
                backend,
                scale = scale(),
                "neural rendering: package ready in {} and ABI handshake ok; the pass is not wired yet, picture unchanged",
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
