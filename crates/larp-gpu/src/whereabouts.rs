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
/// Reads of the constants, and how many of them held a camera view: said
/// every 30 s, to see how often the title runs the program they come from.
static SEEN: AtomicU64 = AtomicU64::new(0);
static PARSED: AtomicU64 = AtomicU64::new(0);
static SAID_MS: AtomicU64 = AtomicU64::new(0);
/// When the position last went to the log, as milliseconds since the first.
static LOGGED_MS: AtomicU64 = AtomicU64::new(0);

/// How often the constants are read.
const EVERY: Duration = Duration::from_millis(250);
/// How often the position goes to the log.
const LOG_EVERY: Duration = Duration::from_secs(1);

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
    let now = now_ms().max(1);
    let seen = SEEN.fetch_add(1, Relaxed) + 1;
    let said = SAID_MS.load(Relaxed);
    if now.saturating_sub(said) >= 30_000 && SAID_MS.compare_exchange(said, now, Relaxed, Relaxed).is_ok() {
        tracing::info!(seen, parsed = PARSED.load(Relaxed), words = words.len(), "whereabouts: reads");
    }
    let Some(view) = crate::rr::View::of_constants(words) else {
        // Not a camera view this time: look again at the next run of the program, soon.
        TAKEN_MS.store(now.saturating_sub(EVERY.as_millis() as u64 - 50).max(1), Relaxed);
        return;
    };
    TAKEN_MS.store(now, Relaxed);
    PARSED.fetch_add(1, Relaxed);
    let p = view.position;
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((p, Instant::now()));
    let logged = LOGGED_MS.load(Relaxed);
    if (logged == 0 || now.saturating_sub(logged) >= LOG_EVERY.as_millis() as u64)
        && LOGGED_MS.compare_exchange(logged, now, Relaxed, Relaxed).is_ok()
    {
        tracing::info!(x = p[0], y = p[1], z = p[2], "whereabouts: camera");
    }
}

/// The last position and how many seconds ago it was taken, if in the last five minutes.
pub fn last() -> Option<([f32; 3], u64)> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.filter(|(_, at)| at.elapsed() < Duration::from_secs(300)).map(|(p, at)| (p, at.elapsed().as_secs()))
}
