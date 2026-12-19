//! Guided submissions (`CLANCY_GUIDED_SUBMITS`): the join of graphics
//! submissions ([`crate::perf_flags::join_submits`]) led by how fast this
//! card really works through them, in place of fixed numbers.
//!
//! The fixed join holds a submission whenever the card is three signals
//! behind and keeps it at most 1.5 ms. Three signals can be 0.3 ms of work
//! or 12 ms; holding against the first starves the card (the idle gap the
//! measurements show), holding against the second wastes the chance to
//! batch more. Here the card's own pace is measured: each time the queue is
//! looked at, the graphics fence's progress over the time since the last
//! look, while the card had work, gives the card's time per submission
//! (smoothed). The work still queued is then `behind * that time`. A
//! submission is held only while the card has at least [`KEEP_US`] of work
//! ahead of it, and only for half of what it has queued, so the batch always
//! goes out while the card is still busy: it is never the reason the card
//! waits.

use std::time::Instant;

/// The card must have at least this much work queued (µs) for anything to
/// be held.
pub(crate) const KEEP_US: f32 = 2500.0;
/// The shortest and longest hold (µs).
pub(crate) const LEAST_HOLD_US: f32 = 150.0;
pub(crate) const MOST_HOLD_US: f32 = 4000.0;
/// Weight of the newest pace sample.
const SMOOTH: f32 = 0.2;

/// When a held batch must go out: this submission's hold from `now`,
/// or the deadline a batch already held carries, whichever is first.
/// The plain join passes its fixed hold, so its deadline is unchanged
/// from the old `since + most` (tested below).
pub(crate) fn deadline(now: Instant, hold: std::time::Duration, held: Option<Instant>) -> Instant {
    held.map_or(now + hold, |until| until.min(now + hold))
}

/// The card's measured pace on one queue.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Pace {
    last: Option<(u64, Instant, bool)>,
    /// Card time per submission, µs (0 until measured).
    pub(crate) us_per_submission: f32,
}

/// The graphics queue's pace, shared by the submitting thread and the
/// watcher that sends held batches.
pub(crate) static GRAPHICS: std::sync::Mutex<Pace> = std::sync::Mutex::new(Pace::new());

impl Pace {
    pub(crate) const fn new() -> Self {
        Self {
            last: None,
            us_per_submission: 0.0,
        }
    }

    /// A look at the queue: `submitted` signals sent, `done` reached, at `now`.
    pub(crate) fn look(&mut self, submitted: u64, done: u64, now: Instant) {
        if let Some((was_done, then, had_work)) = self.last {
            let steps = done.saturating_sub(was_done);
            let dt = now.saturating_duration_since(then).as_secs_f32() * 1e6;
            // Only a stretch in which the card had work all along measures its
            // pace; one in which it ran dry measures how fast we fed it.
            let still_work = submitted > done;
            if had_work && still_work && steps > 0 && dt > 50.0 {
                let sample = (dt / steps as f32).min(50_000.0);
                self.us_per_submission = if self.us_per_submission == 0.0 {
                    sample
                } else {
                    self.us_per_submission * (1.0 - SMOOTH) + sample * SMOOTH
                };
            }
        }
        self.last = Some((done, now, submitted > done));
    }

    /// Work the card still has queued, µs, if its pace is known.
    pub(crate) fn queued_us(&self, submitted: u64, done: u64) -> Option<f32> {
        (self.us_per_submission > 0.0)
            .then(|| submitted.saturating_sub(done) as f32 * self.us_per_submission)
    }

    /// How long a new submission may be held, µs, or `None` to send it now.
    pub(crate) fn hold_us(&self, submitted: u64, done: u64) -> Option<f32> {
        let queued = self.queued_us(submitted, done)?;
        (queued >= KEEP_US).then(|| (queued / 2.0).clamp(LEAST_HOLD_US, MOST_HOLD_US))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_pace_is_measured_only_while_the_card_has_work() {
        let mut p = Pace::default();
        let t = Instant::now();
        p.look(10, 5, t);
        // 1 ms later two more done, still work queued: 500 µs each.
        p.look(12, 7, t + Duration::from_micros(1000));
        assert!((p.us_per_submission - 500.0).abs() < 1.0);
        // Ran dry: not a pace sample.
        p.look(12, 12, t + Duration::from_micros(5000));
        p.look(13, 13, t + Duration::from_micros(9000));
        assert!((p.us_per_submission - 500.0).abs() < 1.0);
    }

    #[test]
    fn the_join_deadline_is_the_old_since_plus_most() {
        // The plain join (guided off): first submission held at t0 with
        // the fixed hold, the next joins at t0+1 ms: the batch still
        // goes out at t0+most, never later, and the watcher sends it
        // exactly when now reaches that deadline.
        let t0 = Instant::now();
        let most = std::time::Duration::from_micros(crate::perf_flags::JOIN_MOST_US);
        let first = deadline(t0, most, None);
        assert_eq!(first, t0 + most);
        let joined = deadline(t0 + std::time::Duration::from_millis(1), most, Some(first));
        assert_eq!(joined, first);
        assert!(t0 + most - std::time::Duration::from_micros(1) < joined);
        assert!(t0 + most >= joined);
        // A guided hold shorter than the held deadline wins.
        let guided = deadline(t0, std::time::Duration::from_micros(200), Some(first));
        assert_eq!(guided, t0 + std::time::Duration::from_micros(200));
    }

    #[test]
    fn holds_only_against_enough_queued_work() {
        let p = Pace {
            last: None,
            us_per_submission: 500.0,
        };
        assert_eq!(p.hold_us(12, 10), None); // 1 ms queued
        assert_eq!(p.hold_us(16, 10), Some(1500.0)); // 3 ms queued
        assert_eq!(p.hold_us(60, 10), Some(MOST_HOLD_US));
        assert_eq!(Pace::default().hold_us(60, 10), None); // pace unknown
    }
}
