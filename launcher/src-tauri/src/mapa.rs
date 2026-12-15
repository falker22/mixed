//! The Map tab's files: the map data, tiles and pins of Open GTA 6 Map
//! (<https://github.com/fbritoferreira/gta6>, data CC BY 4.0) and the collectibles of GTAVIMap
//! (<https://jeanropke.github.io/GTAVIMap/>, whose author lets its data be reused), fetched once
//! and kept in `mapa/` beside the launcher's settings; and the person's progress on the map
//! (what they found, hid, corrected), in `mapa/estado.json`. Nothing is sent anywhere.

use std::path::{Path, PathBuf};

use tauri::State;

use crate::Launcher;

/// The two sites, by the short name the page uses.
fn site(name: &str) -> Option<&'static str> {
    match name {
        "open" => Some("https://fbritoferreira.github.io/gta6"),
        "gtavimap" => Some("https://jeanropke.github.io/GTAVIMap"),
        _ => None,
    }
}

/// A path on one of the sites: letters, digits and `-_.,/` only, no `..`, so it stays inside
/// the cache folder too.
fn safe(path: &str) -> bool {
    !path.is_empty()
        && path.len() < 200
        && !path.contains("..")
        && !path.starts_with('/')
        && path.chars().all(|c| c.is_ascii_alphanumeric() || "-_.,/".contains(c))
}

fn dir(base: &Path) -> PathBuf {
    base.join("mapa")
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("Mixed-Launcher")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client.get(url).send().map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("{} ({url})", response.status()));
    }
    Ok(response.bytes().map_err(|e| e.to_string())?.to_vec())
}

/// A file of the map, from the copy kept or, without one (or with `refresh`), from its site.
/// Fetched again but unreachable, the copy kept is used.
#[tauri::command]
pub async fn map_fetch(state: State<'_, Launcher>, site_name: String, path: String, refresh: bool) -> Result<tauri::ipc::Response, String> {
    let Some(root) = site(&site_name) else { return Err(format!("unknown map site {site_name}")) };
    if !safe(&path) {
        return Err(format!("not a map file: {path}"));
    }
    let kept = dir(&state.base).join("cache").join(&site_name).join(&path);
    let url = format!("{root}/{path}");
    tauri::async_runtime::spawn_blocking(move || {
        if !refresh && let Ok(bytes) = std::fs::read(&kept) {
            return Ok(tauri::ipc::Response::new(bytes));
        }
        match get(&url) {
            Ok(bytes) => {
                if let Some(parent) = kept.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&kept, &bytes);
                Ok(tauri::ipc::Response::new(bytes))
            }
            Err(e) => std::fs::read(&kept).map(tauri::ipc::Response::new).map_err(|_| e),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The person's progress on the map, as the page saved it (`{}` before the first save).
#[tauri::command]
pub fn map_state_load(state: State<'_, Launcher>) -> Result<String, String> {
    Ok(std::fs::read_to_string(dir(&state.base).join("estado.json")).unwrap_or_else(|_| "{}".to_owned()))
}

#[tauri::command]
pub fn map_state_save(state: State<'_, Launcher>, json: String) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())?;
    let d = dir(&state.base);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    // Written beside and renamed over, so a crash mid-write never loses the progress.
    let tmp = d.join("estado.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, d.join("estado.json")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_paths_on_the_two_sites() {
        assert!(safe("tiles/day/3/3,12,7.webp"));
        assert!(safe("data/gtavi/native-collectible-cards.json"));
        assert!(!safe("../launcher-config.json"));
        assert!(!safe("/etc/passwd"));
        assert!(!safe("data/x?y=1"));
        assert!(site("open").is_some() && site("gtavimap").is_some() && site("elsewhere").is_none());
    }
}
