//! Where the camera is in the world, for the map: the title's view constants
//! that Ray Reconstruction reads (program `71883e40620a567a`), taken on any card at most a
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
    let Some((p, rows)) = view_of(words) else {
        // Not a camera view this time: look again at the next run of the program, soon.
        TAKEN_MS.store(now.saturating_sub(EVERY.as_millis() as u64 - 50).max(1), Relaxed);
        return;
    };
    TAKEN_MS.store(now, Relaxed);
    PARSED.fetch_add(1, Relaxed);
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((p, Instant::now()));
    crate::motion::note(p, rows);
    let logged = LOGGED_MS.load(Relaxed);
    if (logged == 0 || now.saturating_sub(logged) >= LOG_EVERY.as_millis() as u64)
        && LOGGED_MS.compare_exchange(logged, now, Relaxed, Relaxed).is_ok()
    {
        tracing::info!(x = p[0], y = p[1], z = p[2], "whereabouts: camera");
    }
}

/// The camera's world position in the view constants: a rotation (words 0..16)
/// whose inverse (words 32..48) is its transpose, then the position (48..51).
/// Anything else (another view, a frame without one) is no position.
#[cfg(test)]
fn position_of(words: &[u32]) -> Option<[f32; 3]> {
    view_of(words).map(|(p, _)| p)
}

/// [`position_of`]'s position with the view's three rotation rows (the
/// camera's axes in the world, in an order [`crate::motion`] learns).
fn view_of(words: &[u32]) -> Option<([f32; 3], [[f32; 3]; 3])> {
    if words.len() < 51 {
        return None;
    }
    let w = |i: usize| f32::from_bits(words[i]);
    let block = |at: usize| -> [[f32; 4]; 4] { std::array::from_fn(|r| std::array::from_fn(|c| w(at + r * 4 + c))) };
    let (rotation, inverse) = (block(0), block(32));
    let dot = |a: &[f32; 4], b: &[f32; 4]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let rotation_rows = (0..3).all(|i| {
        (0..3).all(|j| (dot(&rotation[i], &rotation[j]) - f32::from(u8::from(i == j))).abs() < 1e-3) && rotation[i][3] == 0.0
    });
    let no_translation = rotation[3] == [0.0, 0.0, 0.0, 1.0] && inverse[3] == [0.0, 0.0, 0.0, 1.0];
    let transposed = (0..3).all(|i| (0..3).all(|j| (rotation[i][j] - inverse[j][i]).abs() < 1e-4));
    let position = [w(48), w(49), w(50)];
    let rows = std::array::from_fn(|r| [rotation[r][0], rotation[r][1], rotation[r][2]]);
    (rotation_rows && no_translation && transposed && position.iter().all(|p| p.is_finite())).then_some((position, rows))
}

/// The last position and how many seconds ago it was taken, if in the last five minutes.
pub fn last() -> Option<([f32; 3], u64)> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.filter(|(_, at)| at.elapsed() < Duration::from_secs(300)).map(|(p, at)| (p, at.elapsed().as_secs()))
}

#[cfg(test)]
mod tests {
    use super::position_of;

    #[test]
    fn a_camera_view_gives_its_position() {
        let mut words = vec![0u32; 60];
        for i in 0..4 {
            words[i * 4 + i] = 1.0f32.to_bits();
            words[32 + i * 4 + i] = 1.0f32.to_bits();
        }
        words[48] = 120.5f32.to_bits();
        words[49] = (-3.0f32).to_bits();
        words[50] = 7.0f32.to_bits();
        assert_eq!(position_of(&words), Some([120.5, -3.0, 7.0]));
        words[1] = 0.5f32.to_bits();
        assert_eq!(position_of(&words), None);
        assert_eq!(position_of(&words[..40]), None);
    }
}
