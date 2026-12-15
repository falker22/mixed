//! Where the camera is in the world, for the map: the title's view constants
//! that Ray Reconstruction reads (`rr::View`), taken on any card at most a
//! few times a second, kept for the log and for whoever asks
//! ([`last`]). The camera follows the player a few metres behind, so its
//! position stands for the player's.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The last position (x, y, z, in the title's world units) and when it was taken.
static LAST: Mutex<Option<([f32; 3], Instant)>> = Mutex::new(None);
/// When the last position was taken, as milliseconds since the first: the
/// draw thread asks this before it reads the constants.
static TAKEN_MS: AtomicU64 = AtomicU64::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// How often the constants are read.
const EVERY: Duration = Duration::from_millis(250);
/// How often the position goes to the log.
const LOG_EVERY: Duration = Duration::from_secs(2);

fn now_ms() -> u64 {
    u64::try_from(START.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Whether it is time to read the view constants again.
pub(crate) fn due() -> bool {
    let now = now_ms();
    let taken = TAKEN_MS.load(Relaxed);
    taken == 0 || now.saturating_sub(taken) >= EVERY.as_millis() as u64
}

/// The view constants of the frame (the words `rr::note_view` reads).
pub(crate) fn note(words: &[u32]) {
    TAKEN_MS.store(now_ms().max(1), Relaxed);
    let Some(view) = crate::rr::View::of_constants(words) else { return };
    let p = view.position;
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let log = last.is_none_or(|(_, at)| at.elapsed() >= LOG_EVERY);
    *last = Some((p, Instant::now()));
    drop(last);
    if log {
        tracing::info!(x = p[0], y = p[1], z = p[2], "whereabouts: camera");
    }
}

/// The last position, if one was taken in the last few seconds.
pub fn last() -> Option<[f32; 3]> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.filter(|(_, at)| at.elapsed() < Duration::from_secs(5)).map(|(p, _)| p)
}
