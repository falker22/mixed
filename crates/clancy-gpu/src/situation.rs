//! Mixed: quality by situation (`CLANCY_SITUATION_QUALITY`, off by default).
//!
//! The world's object detail distance (the title's LOD scale, held by
//! `clancy_hle::settings::lod_scale_once`) is eased down a little while the
//! player moves fast AND the frames come slower than the target, and eased
//! back to the asked value as soon as either stops. At speed the far detail
//! that is cut is the least looked at, and it streams in again before the
//! player is standing still. Nothing changes while the player stands or
//! walks, so screenshots and slow play keep the full picture.
//!
//! The factor moves at most [`STEP_PER_SECOND`] a second, never below
//! [`FLOOR`], so a change is never a visible jump.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

/// The lowest factor of the asked detail distance.
pub const FLOOR: f32 = 0.8;
/// How fast the factor moves, either way, per second.
pub const STEP_PER_SECOND: f32 = 0.05;
/// From this speed (m/s, about 90 km/h) the player counts as moving fast.
pub const FAST: f32 = 25.0;
/// Frames slower than this (ms, about 50 fps) count as below the target.
pub const SLOW_FRAME_MS: f32 = 20.0;

struct State {
    factor: f32,
    frame_ms: f32,
    last_present: Option<Instant>,
    last_step: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State {
    factor: 1.0,
    frame_ms: 0.0,
    last_present: None,
    last_step: None,
});
static SAID: AtomicBool = AtomicBool::new(false);

/// Whether the switch is on (read once).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("CLANCY_SITUATION_QUALITY").is_ok_and(|v| v == "1");
        if on {
            tracing::info!(
                "situation quality (CLANCY_SITUATION_QUALITY): detail distance eased to at least {FLOOR} while faster than {FAST} m/s and frames slower than {SLOW_FRAME_MS} ms"
            );
        }
        on
    })
}

/// The title's own frame time behind a shown interval: with frame
/// generation presenting through this layer (not Streamline's own
/// presents, not AMD's swap chain), each shown interval is one of
/// `each` pictures of one title frame, so the base frame is `each`
/// intervals. Otherwise the interval already is the title's.
fn base_frame_ms(shown_ms: f32, each: u32, streamline: bool, amd: bool) -> f32 {
    if each > 1 && !streamline && !amd {
        shown_ms * each as f32
    } else {
        shown_ms
    }
}

/// A frame was shown: its interval feeds the frame time, as the title's
/// base frame (generated frames never make the game look faster than
/// the frame the detail is drawn for).
pub(crate) fn presented() {
    if !on() {
        return;
    }
    let now = Instant::now();
    let (each, _, amd, streamline) = crate::overlay::perf::generation();
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(was) = s.last_present {
        let ms = base_frame_ms((now - was).as_secs_f32() * 1000.0, each, streamline, amd);
        if ms < 500.0 {
            s.frame_ms = if s.frame_ms == 0.0 {
                ms
            } else {
                s.frame_ms * 0.9 + ms * 0.1
            };
        }
    }
    s.last_present = Some(now);
}

/// The target the factor walks to, from the speed and the frame time.
fn target(speed: f32, frame_ms: f32) -> f32 {
    if speed < FAST || frame_ms <= SLOW_FRAME_MS {
        return 1.0;
    }
    // Deeper under the target, lower the detail, down to the floor at 1.5x
    // the slow frame time.
    let under = ((frame_ms - SLOW_FRAME_MS) / (SLOW_FRAME_MS * 0.5)).clamp(0.0, 1.0);
    1.0 - (1.0 - FLOOR) * under
}

/// One walk of `factor` toward `target` over `seconds`.
fn walk(factor: f32, target: f32, seconds: f32) -> f32 {
    let step = STEP_PER_SECOND * seconds.min(1.0);
    if factor < target {
        (factor + step).min(target)
    } else {
        (factor - step).max(target)
    }
}

/// The factor of the asked detail distance for this frame (1.0 when off).
pub fn factor() -> f32 {
    if !on() {
        return 1.0;
    }
    let now = Instant::now();
    let speed = crate::motion::now().map_or(0.0, |m| m.speed);
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let seconds = s.last_step.map_or(0.0, |t| (now - t).as_secs_f32());
    s.last_step = Some(now);
    let was = s.factor;
    s.factor = walk(s.factor, target(speed, s.frame_ms), seconds);
    if was == 1.0 && s.factor < 1.0 && !SAID.swap(true, Relaxed) {
        tracing::info!(
            "situation quality: easing detail distance at {speed:.0} m/s, {:.1} ms a frame",
            s.frame_ms
        );
    }
    s.factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fast_and_slow_together_lower_the_detail() {
        assert_eq!(target(10.0, 40.0), 1.0);
        assert_eq!(target(40.0, 15.0), 1.0);
        assert!(target(40.0, 25.0) < 1.0);
        assert_eq!(target(40.0, 60.0), FLOOR);
    }

    #[test]
    fn generated_frames_do_not_hide_a_slow_base_frame() {
        // 2x generation through this layer: 10 ms shown is a 20 ms base.
        assert_eq!(base_frame_ms(10.0, 2, false, false), 20.0);
        assert_eq!(base_frame_ms(10.0, 4, false, false), 40.0);
        // Streamline/AMD present the generated frames themselves: the
        // interval counted here already is the title's.
        assert_eq!(base_frame_ms(20.0, 2, true, false), 20.0);
        assert_eq!(base_frame_ms(20.0, 2, false, true), 20.0);
        assert_eq!(base_frame_ms(20.0, 0, false, false), 20.0);
        assert_eq!(base_frame_ms(20.0, 1, false, false), 20.0);
    }

    #[test]
    fn the_factor_walks_slowly() {
        let f = walk(1.0, FLOOR, 1.0);
        assert!((f - 0.95).abs() < 1e-6);
        assert_eq!(walk(0.99, 1.0, 1.0), 1.0);
        assert_eq!(walk(1.0, FLOOR, 30.0), 0.95);
    }
}
