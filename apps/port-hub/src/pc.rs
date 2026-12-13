//! Checks of the PC that changed how the ports ran (December 2026, an RX 9070 XT with 32 GB):
//! a page file Windows managed at 5 GB gave stalls of 1-3 s, which a fixed 32 GB ended.

/// The RAM and the commit limit (RAM and page files), in GB.
pub fn memory_gb() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: a sized structure.
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return (0.0, 0.0);
    }
    let gb = |b: u64| b as f64 / f64::from(1u32 << 30);
    (gb(m.ullTotalPhys), gb(m.ullTotalPageFile))
}

/// As the Clancy launcher says it: under 56 GB of commit limit a long run is likely to stall;
/// the fixed page file to set (MB, initial and maximum alike) makes 64 GB with the RAM, 16 GB at
/// the least and 48 GB at the most.
pub fn page_file_advice(ram_gb: f64, limit_gb: f64) -> Option<u64> {
    if ram_gb <= 0.0 || limit_gb >= 56.0 {
        return None;
    }
    Some(((64.0 - ram_gb.round()).clamp(16.0, 48.0) as u64) * 1024)
}

/// Programs that weigh on a test when they run beside the game, by process name.
pub const HEAVY: [(&str, &str); 6] = [
    ("brave.exe", "Brave"),
    ("chrome.exe", "Chrome"),
    ("msedge.exe", "Edge"),
    ("firefox.exe", "Firefox"),
    ("opera.exe", "Opera"),
    ("obs64.exe", "OBS"),
];

/// Which of [`HEAVY`] are running now.
pub fn heavy_running() -> Vec<&'static str> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    let mut found = Vec::new();
    // SAFETY: a snapshot of the processes, walked and closed here.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..len]);
            for (exe, label) in HEAVY {
                if name.eq_ignore_ascii_case(exe) && !found.contains(&label) {
                    found.push(label);
                }
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_file_advice_matches_the_launcher_s() {
        assert_eq!(page_file_advice(32.0, 37.8), Some(32768));
        assert_eq!(page_file_advice(32.0, 64.0), None);
        assert_eq!(page_file_advice(16.0, 20.0), Some(49152));
    }
}
