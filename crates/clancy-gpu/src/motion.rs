//! How the camera moves through the world, made from the positions
//! [`crate::whereabouts`] reads a few times a second: its velocity, its speed
//! and the way it faces, for the parts that look ahead of the player
//! (preloading the road ahead, the quality governor, the collectible radar).
//!
//! The view constants give the camera's three axes but not which of them is
//! "forward" in the title's convention, nor its sign. That is learned: while
//! the camera moves fast enough, each of the six candidates (three axes, two
//! signs) scores how well its flat (x, y) part agrees with the flat
//! direction of travel; once enough samples agree, the best one is used.
//! Until then the direction of travel stands in for the facing.

use std::sync::Mutex;
use std::time::Instant;

/// One reading of the camera's motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// World position (x, y, z), in metres.
    pub position: [f32; 3],
    /// Velocity, metres a second, smoothed over the last readings.
    pub velocity: [f32; 3],
    /// Flat speed (x, y), metres a second.
    pub speed: f32,
    /// The flat (x, y) unit direction the camera faces, once learned; else
    /// the direction of travel; `None` while neither is known.
    pub facing: Option<[f32; 2]>,
    /// Whether `facing` comes from the camera's own axes.
    pub facing_learned: bool,
}

impl Motion {
    /// Where the camera will be in `seconds` if it keeps its velocity.
    pub fn ahead(&self, seconds: f32) -> [f32; 3] {
        std::array::from_fn(|i| self.position[i] + self.velocity[i] * seconds)
    }
}

/// Speeds above this (m/s) teach the facing; slower ones are noise.
const LEARN_SPEED: f32 = 4.0;
/// Samples needed, and the lead the best candidate must hold, to trust it.
const LEARN_SAMPLES: u32 = 24;
const LEARN_LEAD: f32 = 0.6;
/// A jump larger than this between two readings is a teleport or a cut:
/// the velocity starts again.
const JUMP_M: f32 = 200.0;
/// Weight of the newest velocity sample.
const SMOOTH: f32 = 0.35;

#[derive(Default)]
struct State {
    last: Option<([f32; 3], Instant)>,
    velocity: [f32; 3],
    rows: [[f32; 3]; 3],
    /// Agreement of each candidate (axis * 2 + sign) with the travel.
    score: [f32; 6],
    samples: u32,
    learned: Option<usize>,
    current: Option<Motion>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn flat_unit(v: [f32; 3]) -> Option<[f32; 2]> {
    let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
    (n > 1e-4 && n.is_finite()).then(|| [v[0] / n, v[1] / n])
}

fn candidate(rows: &[[f32; 3]; 3], c: usize) -> [f32; 3] {
    let sign = if c.is_multiple_of(2) { 1.0 } else { -1.0 };
    rows[c / 2].map(|x| x * sign)
}

impl State {
    fn note_at(&mut self, p: [f32; 3], rows: [[f32; 3]; 3], at: Instant) {
        self.rows = rows;
        if let Some((q, then)) = self.last {
            let dt = at.saturating_duration_since(then).as_secs_f32();
            let step: [f32; 3] = std::array::from_fn(|i| p[i] - q[i]);
            let dist = (step[0] * step[0] + step[1] * step[1] + step[2] * step[2]).sqrt();
            if dist > JUMP_M || !dist.is_finite() {
                self.velocity = [0.0; 3];
            } else if dt > 0.02 {
                let v: [f32; 3] = std::array::from_fn(|i| step[i] / dt);
                self.velocity =
                    std::array::from_fn(|i| self.velocity[i] * (1.0 - SMOOTH) + v[i] * SMOOTH);
            }
        }
        self.last = Some((p, at));
        let speed =
            (self.velocity[0] * self.velocity[0] + self.velocity[1] * self.velocity[1]).sqrt();
        if self.learned.is_none()
            && speed > LEARN_SPEED
            && let Some(travel) = flat_unit(self.velocity)
        {
            {
                for c in 0..6 {
                    if let Some(axis) = flat_unit(candidate(&rows, c)) {
                        self.score[c] += axis[0] * travel[0] + axis[1] * travel[1];
                    }
                }
                self.samples += 1;
                if self.samples >= LEARN_SAMPLES {
                    let mut order: Vec<usize> = (0..6).collect();
                    order.sort_by(|a, b| self.score[*b].total_cmp(&self.score[*a]));
                    let (best, next) = (self.score[order[0]], self.score[order[1]]);
                    let n = self.samples as f32;
                    if best / n > LEARN_LEAD && (best - next) / n > 0.2 {
                        self.learned = Some(order[0]);
                        tracing::info!(
                            axis = order[0] / 2,
                            sign = if order[0].is_multiple_of(2) { 1 } else { -1 },
                            "motion: the camera's forward axis learned"
                        );
                    } else {
                        // Mixed driving (reversing, strafing): learn again.
                        self.score = [0.0; 6];
                        self.samples = 0;
                    }
                }
            }
        }
        let facing = match self.learned {
            Some(c) => flat_unit(candidate(&self.rows, c)),
            None if speed > 1.0 => flat_unit(self.velocity),
            None => self.current.and_then(|m| m.facing),
        };
        self.current = Some(Motion {
            position: p,
            velocity: self.velocity,
            speed,
            facing,
            facing_learned: self.learned.is_some(),
        });
    }
}

/// Whether any consumer of the motion is on (the radar, quality by
/// situation, region waits, path prefetch): with none on, nothing is
/// computed and no state is kept.
fn wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| {
        let on = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
        on("CLANCY_SITUATION_QUALITY")
            || on("CLANCY_REGION_WAITS")
            || on("CLANCY_PATH_PREFETCH")
            || std::env::var_os("CLANCY_RADAR_FILE").is_some_and(|p| !p.is_empty())
    })
}

/// A new camera position and its axes, from [`crate::whereabouts`].
pub(crate) fn note(p: [f32; 3], rows: [[f32; 3]; 3]) {
    if !wanted() {
        return;
    }
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.get_or_insert_with(State::default)
        .note_at(p, rows, Instant::now());
}

/// The camera's motion, if read in the last few seconds.
pub fn now() -> Option<Motion> {
    let fresh = crate::whereabouts::last().is_some_and(|(_, secs)| secs <= 3);
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    s.as_ref().and_then(|s| s.current).filter(|_| fresh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn rows_facing(angle: f32) -> [[f32; 3]; 3] {
        // Row 2, negated, is "forward" in this made-up convention.
        let (s, c) = angle.sin_cos();
        [[s, -c, 0.0], [0.0, 0.0, 1.0], [-c, -s, 0.0]]
    }

    #[test]
    fn velocity_and_learned_facing() {
        let mut st = State::default();
        let t0 = Instant::now();
        for i in 0..60 {
            let t = t0 + Duration::from_millis(250 * i);
            let x = 10.0 * 0.25 * i as f32; // 10 m/s along +x
            st.note_at([x, 5.0, 1.0], rows_facing(0.0), t);
        }
        let m = st.current.unwrap();
        assert!((m.speed - 10.0).abs() < 0.5, "{m:?}");
        assert!(m.facing_learned);
        let f = m.facing.unwrap();
        assert!(f[0] > 0.99, "{f:?}");
        let a = m.ahead(2.0);
        assert!((a[0] - (m.position[0] + 20.0)).abs() < 1.5);
    }

    #[test]
    fn a_jump_restarts_the_velocity() {
        let mut st = State::default();
        let t0 = Instant::now();
        st.note_at([0.0; 3], rows_facing(0.0), t0);
        st.note_at(
            [1000.0, 0.0, 0.0],
            rows_facing(0.0),
            t0 + Duration::from_millis(250),
        );
        assert_eq!(st.current.unwrap().speed, 0.0);
    }
}
