//! The collectible radar (Mixed's own, `CLANCY_RADAR_FILE`): a line under the
//! top of the picture naming the nearest collectible the player has not
//! picked up yet, how far it is and which way, while playing.
//!
//! Only the launcher knows what is still missing: it reads the game's save
//! and matches it to the map's pins. It writes the missing ones to the file
//! `CLANCY_RADAR_FILE` names, one per line, `kind<TAB>x<TAB>y<TAB>name`,
//! in world metres, and rewrites it when the save changes. Here that file
//! is read again when it changes, and the camera's motion
//! ([`crate::motion`]) gives where the player is and which way they face.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// One collectible still to find.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub kind: String,
    pub at: [f32; 2],
    pub name: String,
}

/// Parses the launcher's file. Lines that do not hold four fields with two
/// numbers are skipped.
pub fn parse(text: &str) -> Vec<Item> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let kind = f.next()?.trim();
            let x: f32 = f.next()?.trim().parse().ok()?;
            let y: f32 = f.next()?.trim().parse().ok()?;
            let name = f.next().unwrap_or("").trim();
            (!kind.is_empty() && x.is_finite() && y.is_finite()).then(|| Item {
                kind: kind.to_owned(),
                at: [x, y],
                name: name.to_owned(),
            })
        })
        .collect()
}

/// Which way `target` lies from `from` for someone facing `facing` (a flat
/// unit vector): degrees clockwise from straight ahead, -180..180.
pub fn bearing(from: [f32; 2], facing: [f32; 2], target: [f32; 2]) -> f32 {
    let d = [target[0] - from[0], target[1] - from[1]];
    let ahead = facing[0] * d[0] + facing[1] * d[1];
    // The right of a (x, y) facing seen from above, with y north and x east.
    let right = facing[1] * d[0] - facing[0] * d[1];
    right.atan2(ahead).to_degrees()
}

/// The locale key of a bearing's eight words ("ahead", "ahead right", …).
pub fn bearing_key(deg: f32) -> &'static str {
    const KEYS: [&str; 8] = [
        "radar.ahead",
        "radar.ahead_right",
        "radar.right",
        "radar.behind_right",
        "radar.behind",
        "radar.behind_left",
        "radar.left",
        "radar.ahead_left",
    ];
    let step = (((deg + 360.0 + 22.5) % 360.0) / 45.0) as usize;
    KEYS[step.min(7)]
}

/// The nearest item to `from`, with its flat distance.
pub fn nearest(items: &[Item], from: [f32; 2]) -> Option<(&Item, f32)> {
    items
        .iter()
        .map(|i| {
            (
                i,
                ((i.at[0] - from[0]).powi(2) + (i.at[1] - from[1]).powi(2)).sqrt(),
            )
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

struct State {
    path: PathBuf,
    read: Option<SystemTime>,
    checked: Instant,
    shown: Instant,
    items: Vec<Item>,
    showing: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn path() -> Option<PathBuf> {
    static PATH: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let p = std::env::var_os("CLANCY_RADAR_FILE")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        tracing::info!(file = ?p, "radar: the collectible radar (CLANCY_RADAR_FILE)");
        p
    })
    .clone()
}

/// Once a present: at most four times a second, the radar's line anew.
pub(crate) fn tick() {
    let Some(file) = path() else { return };
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = guard.get_or_insert_with(|| State {
        path: file,
        read: None,
        checked: Instant::now() - Duration::from_secs(10),
        shown: Instant::now() - Duration::from_secs(10),
        items: Vec::new(),
        showing: false,
    });
    if s.checked.elapsed() >= Duration::from_secs(2) {
        s.checked = Instant::now();
        let modified = std::fs::metadata(&s.path).and_then(|m| m.modified()).ok();
        if modified.is_some() && modified != s.read {
            if let Ok(text) = std::fs::read_to_string(&s.path) {
                s.items = parse(&text);
                tracing::info!(
                    missing = s.items.len(),
                    "radar: the launcher's list of collectibles still to find, read"
                );
            }
            s.read = modified;
        }
    }
    if s.shown.elapsed() < Duration::from_millis(250) {
        return;
    }
    s.shown = Instant::now();
    let line = crate::motion::now().and_then(|m| {
        let here = [m.position[0], m.position[1]];
        let (item, metres) = nearest(&s.items, here)?;
        let way = match m.facing {
            Some(f) => clancy_core::i18n::text(bearing_key(bearing(here, f, item.at))).to_owned(),
            None => String::new(),
        };
        let name = if item.name.is_empty() {
            item.kind.clone()
        } else {
            format!("{} ({})", item.kind, item.name)
        };
        let distance = if metres >= 1000.0 {
            format!("{:.1} km", metres / 1000.0)
        } else {
            format!("{metres:.0} m")
        };
        Some(clancy_core::i18n::format(
            "radar.line",
            &[&name, &distance, &way, &s.items.len()],
        ))
    });
    match line {
        Some(text) => {
            use crate::overlay::{Band, Panel, Row, Span, Tone};
            let row = Row {
                band: Band::Plain,
                spans: vec![Span {
                    column: 0,
                    text,
                    tone: Tone::Value,
                }],
            };
            let columns = row.spans[0].text.chars().count().clamp(10, 90) as u16 + 1;
            crate::overlay::show_under(Panel {
                columns,
                rows: vec![row],
            });
            s.showing = true;
        }
        None if s.showing => {
            crate::overlay::hide_under();
            s.showing = false;
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_finds_the_nearest() {
        let items = parse("carta\t100\t0\tTaylor\nbad line\nrevista\t10\t10\t\nx\tnan\t1\ty\n");
        assert_eq!(items.len(), 2);
        let (n, d) = nearest(&items, [0.0, 0.0]).unwrap();
        assert_eq!(n.kind, "revista");
        assert!((d - 200f32.sqrt()).abs() < 1e-3);
    }

    #[test]
    fn bearings_from_the_facing() {
        let north = [0.0, 1.0];
        assert!((bearing([0.0, 0.0], north, [0.0, 10.0])).abs() < 1e-3);
        assert!((bearing([0.0, 0.0], north, [10.0, 0.0]) - 90.0).abs() < 1e-3);
        assert!((bearing([0.0, 0.0], north, [-10.0, 0.0]) + 90.0).abs() < 1e-3);
        assert_eq!(bearing_key(0.0), "radar.ahead");
        assert_eq!(bearing_key(44.0), "radar.ahead_right");
        assert_eq!(bearing_key(90.0), "radar.right");
        assert_eq!(bearing_key(180.0), "radar.behind");
        assert_eq!(bearing_key(-179.0), "radar.behind");
        assert_eq!(bearing_key(-90.0), "radar.left");
        assert_eq!(bearing_key(-30.0), "radar.ahead_left");
    }
}
