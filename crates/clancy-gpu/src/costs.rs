//! "What is heavy now" for the performance overlay (Mixed's own): the card's
//! time by render phase that [`crate::cardzones`] measures with
//! `CLANCY_CARD_TIMES`, kept from its last report, with each phase tied to
//! the setting of `settings.ini` that sets how much it costs. The overlay
//! shows the heaviest few, so a player sees which option to lower in F10
//! instead of guessing; and the time the card waited between lists, which
//! no setting lowers (it is the layer's to close).

use std::sync::Mutex;

/// One phase's cost.
#[derive(Debug, Clone, PartialEq)]
pub struct Cost {
    /// The locale key of the phase's short name (`cost.<id>`).
    pub label: &'static str,
    /// The `settings.ini` option that controls it, if one does.
    pub setting: Option<&'static str>,
    /// Card time a frame, ms (the queues added up).
    pub ms: f64,
}

struct Last {
    costs: Vec<Cost>,
    idle_ms: f64,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// What a render phase's name (as [`crate::cardzones`] says it: `phase 25:
/// cascade shadows 2 (compute queue)`) is, and the option behind it. In
/// order: the first whose words the name holds.
const TABLE: &[(&str, &str, Option<&str>)] = &[
    (
        "ray-tracing structures",
        "cost.rt_structures",
        Some("bvh_quality"),
    ),
    ("lighting", "cost.lighting", Some("lighting_quality")),
    ("trees", "cost.trees", Some("tree_quality")),
    ("grass", "cost.grass", Some("shadow_grass_shadows")),
    ("water", "cost.water", Some("water_quality")),
    ("post effects", "cost.post", Some("motion_blur")),
    (
        "cascade shadows",
        "cost.sun_shadows",
        Some("directional_shadow_quality"),
    ),
    (
        "paraboloid shadows",
        "cost.local_shadows",
        Some("local_shadow_quality"),
    ),
    (
        "reflection map",
        "cost.reflections",
        Some("reflection_quality"),
    ),
    ("decals", "cost.decals", Some("decal_quality")),
    ("hair", "cost.hair", Some("hair_simulation_quality")),
    (
        "sky and environment",
        "cost.sky",
        Some("volumetrics_quality"),
    ),
    ("g-buffer", "cost.geometry", Some("lod_scale")),
];

fn classify(name: &str) -> Option<(&'static str, Option<&'static str>)> {
    TABLE
        .iter()
        .find(|(words, ..)| name.contains(words))
        .map(|&(_, label, setting)| (label, setting))
}

/// From [`crate::cardzones::report`]: each phase's ms a frame by its name,
/// and the graphics queue's time between lists, ms a frame.
pub(crate) fn note(phases: &[(f64, String)], idle_ms: f64) {
    let mut costs: Vec<Cost> = Vec::new();
    for (ms, name) in phases {
        let Some((label, setting)) = classify(name) else {
            continue;
        };
        match costs.iter_mut().find(|c| c.label == label) {
            Some(c) => c.ms += ms,
            None => costs.push(Cost {
                label,
                setting,
                ms: *ms,
            }),
        }
    }
    costs.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(Last { costs, idle_ms });
}

/// The heaviest `n` phases and the card's wait between lists, if measured.
pub fn heaviest(n: usize) -> Option<(Vec<Cost>, f64)> {
    let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    last.as_ref()
        .map(|l| (l.costs.iter().take(n).cloned().collect(), l.idle_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_add_up_by_what_they_are() {
        note(
            &[
                (6.2, "phase 1: lighting".into()),
                (0.05, "phase 1: lighting (compute queue)".into()),
                (1.0, "phase 25: cascade shadows 2".into()),
                (0.3, "phase 24: cascade shadows 1".into()),
                (
                    1.6,
                    "phase 78: g-buffer, ray-tracing structures (compute queue)".into(),
                ),
                (2.5, "phase 76: g-buffer, trees".into()),
                (0.7, "phase 75".into()),
            ],
            9.5,
        );
        let (top, idle) = heaviest(3).unwrap();
        assert_eq!(idle, 9.5);
        assert_eq!(top[0].label, "cost.lighting");
        assert!((top[0].ms - 6.25).abs() < 1e-9);
        assert_eq!(top[1].label, "cost.trees");
        assert_eq!(top[2].label, "cost.rt_structures");
        assert_eq!(top[2].setting, Some("bvh_quality"));
        let shadows = heaviest(9)
            .unwrap()
            .0
            .into_iter()
            .find(|c| c.label == "cost.sun_shadows")
            .unwrap();
        assert!((shadows.ms - 1.3).abs() < 1e-9);
    }
}
