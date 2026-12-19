//! Mixed: where pipeline waits happen (`CLANCY_REGION_WAITS`, off by default).
//!
//! Each time a draw waits for a pipeline in play (`pipeline::make`), the
//! player's world position (`motion`), the wait and the pipeline's key are
//! appended to `mixed-engasgos.tsv` in the data folder: `x\ty\tms\tkey`.
//! The first step of shaders prepared by region: it shows where the
//! pipelines still made at first draw are, so a later build can make them
//! ahead when the player heads there. Nothing is made ahead yet.

use std::io::Write;
use std::sync::Mutex;

static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("CLANCY_REGION_WAITS").is_ok_and(|v| v == "1");
        if on {
            let path = std::env::var_os("CLANCY_DATA_DIR").map(|d| std::path::PathBuf::from(d).join("mixed-engasgos.tsv"));
            let file = path.as_ref().and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok());
            tracing::info!(file = ?path, opened = file.is_some(), "region waits (CLANCY_REGION_WAITS): where pipelines are waited for in play");
            *FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
        }
        on
    })
}

/// A draw waited `ms` for the pipeline `key` in play.
pub(crate) fn note(ms: u64, key: &str) {
    if !on() {
        return;
    }
    let Some(m) = crate::motion::now() else {
        return;
    };
    if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{:.1}\t{:.1}\t{ms}\t{key}", m.position[0], m.position[1]);
    }
}
