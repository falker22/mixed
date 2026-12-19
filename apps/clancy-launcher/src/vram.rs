//! Mixed: the VRAM estimator of Configurar PC — a pure model, no window
//! and no files, so its calibration is testable on its own.
//!
//! The estimate is a range, never a single figure, and it is anchored on
//! two real logs from Fernando's RX 9070 XT at 2560×1440 (build 22/23):
//!
//! - Além do console as it first shipped — native size, ultra quality,
//!   detail and distant textures at 1.5, full textures, Series X, no
//!   frame generation — ran past the card: 15.8 GB used against a
//!   13.3 GB DXGI budget, with hitching.
//! - FSR Quality with XeSS frame generation 2× (detail 1.25, ultra,
//!   full textures) sat at 10.4–10.9 GB and fit.
//!
//! The coefficients below are chosen so those two combinations land on
//! those numbers; every other combination is interpolation between
//! them, declared as such in the window. Nothing here promises a frame
//! rate: memory only.
//!
//! The budget the verdict compares against is Windows' current limit
//! where it can be read ([`crate::system::vram_budget_gb`],
//! `QueryVideoMemoryInfo` — the limit Windows enforces now, not the
//! card's total: Fernando's card is 16 GB and its current budget is
//! not). Only where DXGI does not answer is the budget estimated from
//! the total at the share the reference log showed (13.3 of 16 GB ≈
//! 0.83), and the window says which of the two it used.

/// The share of a card's total memory taken as its usable budget: the
/// reference log's 13.3 GB budget on a 16 GB card.
pub const BUDGET_SHARE: f64 = 0.83;

/// The upscaler's mode, by the part of the output it draws (the shares
/// the pickers name: native, 77, 67, 58, 50, 33 %).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Native,
    UltraQuality,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
}

impl Mode {
    /// The mode a launcher `upscaler` value names (`fsr quality`,
    /// `dlss native`, `game taa` — the game's own draws native size).
    pub fn of(upscaler: &str) -> Mode {
        match upscaler.rsplit(' ').next().unwrap_or("") {
            _ if upscaler.ends_with("ultra quality") => Mode::UltraQuality,
            _ if upscaler.ends_with("ultra performance") => Mode::UltraPerformance,
            "quality" => Mode::Quality,
            "balanced" => Mode::Balanced,
            "performance" => Mode::Performance,
            _ => Mode::Native,
        }
    }

    /// The part of the output drawn, one side.
    pub fn scale(self) -> f64 {
        match self {
            Mode::Native => 1.0,
            Mode::UltraQuality => 0.77,
            Mode::Quality => 0.67,
            Mode::Balanced => 0.58,
            Mode::Performance => 0.50,
            Mode::UltraPerformance => 0.33,
        }
    }

    /// The next mode down (a smaller part drawn), where there is one.
    pub fn lower(self) -> Option<Mode> {
        match self {
            Mode::Native => Some(Mode::UltraQuality),
            Mode::UltraQuality => Some(Mode::Quality),
            Mode::Quality => Some(Mode::Balanced),
            Mode::Balanced => Some(Mode::Performance),
            Mode::Performance => Some(Mode::UltraPerformance),
            Mode::UltraPerformance => None,
        }
    }

    /// The mode's name as the launcher keeps it after the maker's.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Native => "native",
            Mode::UltraQuality => "ultra quality",
            Mode::Quality => "quality",
            Mode::Balanced => "balanced",
            Mode::Performance => "performance",
            Mode::UltraPerformance => "ultra performance",
        }
    }
}

/// Everything the estimate reads, as the launcher's own choices and the
/// game's distance options give them. Plain values: the caller resolves
/// the resolution, the files and the defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// The output size drawn to.
    pub out_w: u32,
    pub out_h: u32,
    /// The upscaler's maker as kept (`fsr`, `dlss`, or `game` for the
    /// game's own TAA), so a trim keeps the same maker.
    pub maker: String,
    pub mode: Mode,
    /// `texture_detail`: 0 full, 1 or 2 levels down.
    pub texture_levels_down: u8,
    /// A pinned `stream_budget` in MB; `None` is the automatic one.
    pub stream_budget_mb: Option<u32>,
    /// The console the title runs as: Series S streams from the smaller
    /// pool (3977 MB against Series X's 6236 MB).
    pub series_s: bool,
    pub quality_ultra: bool,
    pub quality_ps5pro: bool,
    /// The game's distance options (`object_detail_distance`,
    /// `texture_distance_all`, `grass_lod`); 1 is the console's.
    pub detail_distance: f64,
    pub texture_distance: f64,
    pub grass_lod: f64,
    /// Crowd and traffic density, as a share (1 is 100 %).
    pub population: f64,
    /// Frame generation's multiplier; 1 is off.
    pub frame_generation: u8,
    /// Neural Rendering on, and its scale as a share (0.5/0.75/1).
    pub nr: bool,
    pub nr_scale: f64,
    /// Mixed: the sun shadow maps' size: 0 native (the title's own),
    /// 4096 Mixed, 8192 Ultra.
    pub sun_shadows: u32,
}

impl Default for Inputs {
    /// The console's own picture at 1440p: the neutral point the
    /// coefficients are read from.
    fn default() -> Inputs {
        Inputs {
            out_w: 2560,
            out_h: 1440,
            maker: "fsr".into(),
            mode: Mode::Quality,
            texture_levels_down: 0,
            stream_budget_mb: None,
            series_s: false,
            quality_ultra: false,
            quality_ps5pro: false,
            detail_distance: 1.0,
            texture_distance: 1.0,
            grass_lod: 1.0,
            population: 1.0,
            frame_generation: 1,
            nr: false,
            nr_scale: 0.75,
            sun_shadows: 0,
        }
    }
}

/// An estimate: the range in GB and where its middle sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub low_gb: f64,
    pub mid_gb: f64,
    pub high_gb: f64,
    /// The middle, by category (the compact card's breakdown, VODKA's
    /// shape): always-there base, streaming/textures, the drawn
    /// picture, and the extras (quality, frame generation, NR, sun
    /// shadows) together.
    pub base_gb: f64,
    pub streaming_gb: f64,
    pub drawn_gb: f64,
    pub extras_gb: f64,
}

/// Whether a combination fits a budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The whole range sits under the budget with headroom to spare.
    Fits,
    /// Inside the budget, but a peak can push it past: hitching country.
    Tight,
    /// The middle of the range is already past the budget.
    Overflows,
}

/// The usable budget estimated from a card's total memory in GB
/// ([`BUDGET_SHARE`]); `None` where the card is not known.
pub fn budget_gb(total_vram_gb: f64) -> Option<f64> {
    (total_vram_gb > 0.0).then(|| total_vram_gb * BUDGET_SHARE)
}

/// The verdict of `estimate` against `budget_gb`: fits only with the
/// top of the range at least 5 % under the budget, overflows once the
/// middle of the range is past it, tight between the two.
pub fn verdict(estimate: Estimate, budget_gb: f64) -> Verdict {
    if estimate.mid_gb > budget_gb {
        Verdict::Overflows
    } else if estimate.high_gb <= budget_gb * 0.95 {
        Verdict::Fits
    } else {
        Verdict::Tight
    }
}

/// The estimate for `inputs`, in GB.
///
/// Three pools, each anchored as the module note says:
///
/// - what is always there (geometry, pipelines, the layer's own
///   targets): 1.42 GB;
/// - the streaming pool: 3.8 GB at full textures, Series X and detail
///   1.25, scaled by the texture level (a level down keeps the nearest
///   textures coarser), the console's pool, how far detail is kept,
///   the crowd, and a pinned streaming budget where one is set;
/// - the drawn picture's pool (render targets, ray tracing, the
///   upscaler's and frame generation's own): 9.4 GB at native 1440p,
///   by the part of the output drawn, saturating at 11 GB — past that
///   the engine's own caps, not the output size, decide.
///
/// Ultra quality adds its ray-tracing levels (0.9 GB), the PS5 Pro
/// look a smaller share of the same (the larger of the two, not both),
/// frame generation its extra frames' targets, Neural Rendering its
/// model's working set by scale, and the enlarged sun shadow maps
/// their atlas over the native one (interpolated like the rest: some
/// 0.2 GB at 4096, four times the texels and so some 0.8 GB at 8192).
///
/// The range is ±0.35 GB at the anchored size, wider the farther the
/// output sits from 1440p, where the model is extrapolating.
pub fn estimate(inputs: &Inputs) -> Estimate {
    let out_ratio =
        (f64::from(inputs.out_w.max(1)) * f64::from(inputs.out_h.max(1))) / (2560.0 * 1440.0);
    let detail = (inputs.detail_distance + inputs.texture_distance) / 2.0;
    let texture_factor = match inputs.texture_levels_down {
        0 => 1.0,
        1 => 0.72,
        _ => 0.55,
    };
    let console_factor = if inputs.series_s { 0.72 } else { 1.0 };
    // 1 at detail 1.25 (the fitting anchor), 1.06 at 1.5 (the
    // overflowing one), 0.88 at 0.75 (the Light profile's).
    let detail_factor = 0.70 + 0.24 * detail;
    let grass_factor = 0.97 + 0.03 * inputs.grass_lod.clamp(0.0, 2.0);
    let population_factor = 0.97 + 0.03 * inputs.population.clamp(0.0, 1.0);
    let mut streaming =
        3.8 * texture_factor * console_factor * detail_factor * grass_factor * population_factor;
    if let Some(mb) = inputs.stream_budget_mb {
        // A pinned budget caps the pool it names, with what rides
        // beside it still there.
        streaming = streaming.min(f64::from(mb) / 1024.0 * 0.9 + 0.6);
    }
    let drawn = (9.4 * out_ratio * inputs.mode.scale().powi(2)).min(11.0);
    let quality = if inputs.quality_ultra {
        0.9
    } else if inputs.quality_ps5pro {
        0.5
    } else {
        0.0
    };
    let frames = match inputs.frame_generation {
        0 | 1 => 0.0,
        2 => 0.35,
        3 => 0.55,
        _ => 0.7,
    };
    let nr = if inputs.nr {
        0.6 * inputs.nr_scale.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let sun = match inputs.sun_shadows {
        4096 => 0.2,
        8192 => 0.8,
        _ => 0.0,
    };
    let mid = (1.42 + streaming + drawn + quality + frames + nr + sun).max(3.5);
    let half = (0.35 + 0.15 * (out_ratio - 1.0).abs()).min(0.8);
    Estimate {
        low_gb: mid - half,
        mid_gb: mid,
        high_gb: mid + half,
        base_gb: 1.42,
        streaming_gb: streaming,
        drawn_gb: drawn,
        extras_gb: quality + frames + nr + sun,
    }
}

/// The VRAM guardrail's answer for a combination, against the budget
/// Windows currently gives (`budget_gb`, [`crate::system::vram_budget_gb`]
/// where it answers, else the declared estimate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guardrail {
    /// Not the guarded combination, or it fits the current budget.
    Allow,
    /// The guarded combination at or past the current budget: said, and
    /// Play asks before starting. `situation` records that the situation
    /// quality (`mx_situation`) is on and managing detail itself.
    Warn { estimate: Estimate, budget_gb: Option<f64>, situation: bool },
    /// The guarded combination past the current budget with nothing
    /// managing it down: Play does not start until a choice changes
    /// (or the guardrail toggle is turned off).
    Block { estimate: Estimate, budget_gb: f64 },
}

/// The guardrail for the combination Fernando's logs keep hitting:
/// native size, detail at 1.25 or farther, ultra quality. At 1440p that
/// estimates some 15.5 GB — past the current Windows budget on Fernando's
/// card (12.4 GB real, audited 2026-12-19; not the 13.3 GB the old
/// estimate from the total assumed, and not the card's 16 GB), where
/// the card pages to system memory and frame generation
/// pauses pass 50 ms (build-26 measurements: lighting 7.9 ms, water
/// 2.7, trees 2.7, post 2.2, RT 1.4; ultra alone was +2 fps, so the
/// cost is the memory, not the quality switch). The estimate is judged
/// against the *current* budget, never against the card's total.
///
/// With the situation quality on, the answer is at most [`Guardrail::Warn`]:
/// that piece already manages detail by situation, and the guardrail
/// must not undo its detail or fight it — it declares the estimate and
/// lets the player decide. Without it, an overflowing estimate blocks
/// and a tight one warns. Where no budget is known at all, the guarded
/// combination warns with the estimate alone.
pub fn guardrail(inputs: &Inputs, budget_gb: Option<f64>, situation: bool) -> Guardrail {
    let guarded = inputs.mode == Mode::Native && inputs.detail_distance >= 1.25 && inputs.quality_ultra;
    if !guarded {
        return Guardrail::Allow;
    }
    let estimate = estimate(inputs);
    match budget_gb {
        Some(budget) => match verdict(estimate, budget) {
            Verdict::Fits => Guardrail::Allow,
            Verdict::Tight => Guardrail::Warn { estimate, budget_gb: Some(budget), situation },
            Verdict::Overflows if situation => {
                Guardrail::Warn { estimate, budget_gb: Some(budget), situation }
            }
            Verdict::Overflows => Guardrail::Block { estimate, budget_gb: budget },
        },
        None => Guardrail::Warn { estimate, budget_gb: None, situation },
    }
}

/// One change a trim makes, as the setting it touches: the launcher's
/// own key, or the game's option where `game` is set. The caller
/// writes each through the path that setting already has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub key: &'static str,
    pub value: String,
    pub game: bool,
}

/// A trim's outcome: the inputs it lands on, the changes in the order
/// they were made, and whether the result fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Trim {
    pub inputs: Inputs,
    pub changes: Vec<Change>,
    pub fits: bool,
}

/// The detail steps a trim walks down, farthest first.
const DETAIL_STEPS: [f64; 4] = [1.5, 1.25, 1.0, 0.75];

fn step_down(value: f64) -> Option<f64> {
    DETAIL_STEPS.iter().copied().find(|s| *s < value - 0.001)
}

fn num(value: f64) -> String {
    if (value - value.round()).abs() < 0.001 {
        format!("{:.0}", value)
    } else {
        format!("{value}")
    }
}

/// "Adjust to fit": the smallest cuts that bring `inputs` inside
/// `budget_gb`, detail first — how far detail and distant textures are
/// kept, down to the console's 1, then the part of the output drawn
/// down to quality, a texture level, a smaller part still, the second
/// texture level, detail below the console's, and only then frame
/// generation, Neural Rendering, the quality switches and the console
/// itself. One step at a time, re-estimated after each, stopping as
/// soon as the whole range fits with headroom ([`Verdict::Fits`]).
/// Where even every cut does not fit, the cuts are still returned with
/// `fits` false: the best there is, declared.
pub fn trim(inputs: &Inputs, budget_gb: f64) -> Trim {
    let mut at = inputs.clone();
    let mut changes = Vec::new();
    let fits = |at: &Inputs| verdict(estimate(at), budget_gb) == Verdict::Fits;
    // A distance cut towards `floor`, where it stands above it.
    let distance = |value: f64, floor: f64| {
        step_down(value)
            .map(|v| v.max(floor))
            .filter(|v| *v < value - 0.001)
    };
    // Each pass makes the first cut still available, in the order
    // above; the loop ends when it fits or nothing is left to cut.
    while !fits(&at) {
        let mode_cut = |at: &mut Inputs| {
            let mode = at.mode.lower()?;
            at.mode = mode;
            // The game's own TAA has no smaller part to draw: the trim
            // hands it to FSR, as the profiles do on a card without DLSS.
            if at.maker != "fsr" && at.maker != "dlss" {
                at.maker = "fsr".into();
            }
            Some(Change {
                key: "upscaler",
                value: format!("{} {}", at.maker, mode.name()),
                game: false,
            })
        };
        let texture_cut = |at: &mut Inputs| {
            at.texture_levels_down += 1;
            let value = if at.texture_levels_down == 1 {
                "1 level down"
            } else {
                "2 levels down"
            };
            Change {
                key: "texture_detail",
                value: value.into(),
                game: false,
            }
        };
        let cut = if let Some(v) = distance(at.detail_distance, 1.0) {
            at.detail_distance = v;
            Change {
                key: "object_detail_distance",
                value: num(v),
                game: true,
            }
        } else if let Some(v) = distance(at.texture_distance, 1.0) {
            at.texture_distance = v;
            Change {
                key: "texture_distance_all",
                value: num(v),
                game: true,
            }
        } else if let Some(v) = distance(at.grass_lod, 1.0) {
            at.grass_lod = v;
            Change {
                key: "grass_lod",
                value: num(v),
                game: true,
            }
        } else if matches!(at.mode, Mode::Native | Mode::UltraQuality) {
            mode_cut(&mut at).expect("a mode above quality lowers")
        } else if at.texture_levels_down < 1 {
            texture_cut(&mut at)
        } else if at.mode == Mode::Quality {
            mode_cut(&mut at).expect("quality lowers")
        } else if at.texture_levels_down < 2 {
            texture_cut(&mut at)
        } else if let Some(v) = distance(at.detail_distance, 0.75) {
            at.detail_distance = v;
            Change {
                key: "object_detail_distance",
                value: num(v),
                game: true,
            }
        } else if let Some(v) = distance(at.texture_distance, 0.75) {
            at.texture_distance = v;
            Change {
                key: "texture_distance_all",
                value: num(v),
                game: true,
            }
        } else if let Some(v) = distance(at.grass_lod, 0.5) {
            at.grass_lod = v;
            Change {
                key: "grass_lod",
                value: num(v),
                game: true,
            }
        } else if let Some(cut) = mode_cut(&mut at) {
            cut
        } else if at.frame_generation > 1 {
            at.frame_generation = 1;
            Change {
                key: "frame_generation",
                value: "off".into(),
                game: false,
            }
        } else if at.nr {
            at.nr = false;
            Change {
                key: "mx_nr",
                value: "off".into(),
                game: false,
            }
        } else if at.sun_shadows > 0 {
            // One step down at a time: Ultra to Mixed, Mixed to native.
            at.sun_shadows = if at.sun_shadows > 4096 { 4096 } else { 0 };
            Change {
                key: "mx_sun_shadows",
                value: match at.sun_shadows {
                    4096 => "mixed".into(),
                    _ => "native".into(),
                },
                game: false,
            }
        } else if at.quality_ps5pro {
            at.quality_ps5pro = false;
            Change {
                key: "quality_ps5pro",
                value: "off".into(),
                game: false,
            }
        } else if at.quality_ultra {
            at.quality_ultra = false;
            Change {
                key: "quality_ultra",
                value: "off".into(),
                game: false,
            }
        } else if !at.series_s {
            at.series_s = true;
            Change {
                key: "console",
                value: "series-s".into(),
                game: false,
            }
        } else {
            break;
        };
        // A setting cut twice is one change, to where it lands.
        match changes.iter_mut().find(|c: &&mut Change| c.key == cut.key) {
            Some(held) => held.value = cut.value,
            None => changes.push(cut),
        }
    }
    let fits = fits(&at);
    Trim {
        inputs: at,
        changes,
        fits,
    }
}

/// `inputs` with one setting applied, as a profile or the suggestion
/// names it (the launcher's keys and the game's distance options);
/// a key the estimate does not read is left alone. For the preset
/// dialog: what the combination would estimate once applied.
pub fn apply(inputs: &Inputs, key: &str, value: &str) -> Inputs {
    let mut at = inputs.clone();
    match key {
        "upscaler" => {
            at.maker = value.split(' ').next().unwrap_or("fsr").to_owned();
            at.mode = Mode::of(value);
        }
        "texture_detail" => {
            at.texture_levels_down = match value {
                "1 level down" => 1,
                "2 levels down" => 2,
                _ => 0,
            };
        }
        "stream_budget" => at.stream_budget_mb = value.trim().parse().ok(),
        "console" => at.series_s = value == "series-s",
        "quality_ultra" => at.quality_ultra = value == "on",
        "quality_ps5pro" => at.quality_ps5pro = value == "on",
        "frame_generation" => {
            at.frame_generation = value
                .rsplit(' ')
                .next()
                .and_then(|v| v.strip_suffix('x'))
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
        }
        "mx_nr" => at.nr = value == "on",
        "mx_sun_shadows" => {
            at.sun_shadows = match value {
                "mixed" => 4096,
                "ultra" => 8192,
                _ => 0,
            }
        }
        "mx_nr_scale" => {
            at.nr_scale = value
                .trim()
                .parse::<f64>()
                .map_or(at.nr_scale, |v| v / 100.0)
        }
        "resolution" => {
            if let Some((w, h)) = value.split_once('x')
                && let (Ok(w), Ok(h)) = (w.trim().parse(), h.trim().parse())
            {
                at.out_w = w;
                at.out_h = h;
            }
        }
        "object_detail_distance" => {
            at.detail_distance = value.parse().unwrap_or(at.detail_distance)
        }
        "texture_distance_all" => {
            at.texture_distance = value.parse().unwrap_or(at.texture_distance)
        }
        "grass_lod" => at.grass_lod = value.parse().unwrap_or(at.grass_lod),
        "crowd_density" | "traffic_density" => {
            if let Some(v) = value
                .trim()
                .strip_suffix('%')
                .and_then(|v| v.parse::<f64>().ok())
            {
                at.population = v / 100.0;
            }
        }
        _ => {}
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Além do console as it first shipped, the overflowing anchor:
    /// native 1440p, ultra, detail and distant textures 1.5, full
    /// textures, Series X, no frame generation. The log: 15.8 GB used
    /// against a 13.3 GB budget on the 16 GB card.
    fn beyond_native() -> Inputs {
        Inputs {
            mode: Mode::Native,
            quality_ultra: true,
            detail_distance: 1.5,
            texture_distance: 1.5,
            ..Inputs::default()
        }
    }

    /// The fitting anchor: FSR Quality, XeSS frame generation 2×,
    /// detail 1.25, ultra, full textures. The log: 10.4–10.9 GB.
    fn fsr_quality_xess() -> Inputs {
        Inputs {
            quality_ultra: true,
            detail_distance: 1.25,
            texture_distance: 1.25,
            frame_generation: 2,
            ..Inputs::default()
        }
    }

    #[test]
    fn the_anchors_land_on_the_logged_numbers() {
        let over = estimate(&beyond_native());
        assert!(
            (over.mid_gb - 15.8).abs() < 0.2,
            "native ultra detail 1.5: {:.2}",
            over.mid_gb
        );
        assert!(
            over.low_gb <= 15.8 && 15.8 <= over.high_gb,
            "15.8 inside {over:?}"
        );
        let budget = budget_gb(16.0).expect("a known card");
        assert!(
            (budget - 13.3).abs() < 0.1,
            "the 16 GB card's budget: {budget:.2}"
        );
        assert_eq!(verdict(over, budget), Verdict::Overflows);

        let fit = estimate(&fsr_quality_xess());
        assert!(
            (fit.mid_gb - 10.65).abs() < 0.2,
            "FSR quality + XeSS: {:.2}",
            fit.mid_gb
        );
        assert!(
            fit.low_gb <= 10.4 + 0.15 && fit.high_gb >= 10.9 - 0.15,
            "10.4-10.9 covered by {fit:?}"
        );
        assert_eq!(verdict(fit, budget), Verdict::Fits);
    }

    #[test]
    fn every_heavier_choice_estimates_more_and_no_lighter_one_does() {
        let base = estimate(&fsr_quality_xess()).mid_gb;
        let heavier = [
            Inputs {
                mode: Mode::Native,
                ..fsr_quality_xess()
            },
            Inputs {
                mode: Mode::UltraQuality,
                ..fsr_quality_xess()
            },
            Inputs {
                detail_distance: 1.5,
                texture_distance: 1.5,
                ..fsr_quality_xess()
            },
            Inputs {
                out_w: 3840,
                out_h: 2160,
                ..fsr_quality_xess()
            },
            Inputs {
                nr: true,
                ..fsr_quality_xess()
            },
            Inputs {
                frame_generation: 4,
                ..fsr_quality_xess()
            },
            Inputs {
                sun_shadows: 4096,
                ..fsr_quality_xess()
            },
            Inputs {
                sun_shadows: 8192,
                ..fsr_quality_xess()
            },
        ];
        for at in heavier {
            assert!(estimate(&at).mid_gb > base, "{at:?}");
        }
        let lighter = [
            Inputs {
                mode: Mode::Balanced,
                ..fsr_quality_xess()
            },
            Inputs {
                texture_levels_down: 1,
                ..fsr_quality_xess()
            },
            Inputs {
                texture_levels_down: 2,
                ..fsr_quality_xess()
            },
            Inputs {
                series_s: true,
                ..fsr_quality_xess()
            },
            Inputs {
                quality_ultra: false,
                ..fsr_quality_xess()
            },
            Inputs {
                detail_distance: 0.75,
                texture_distance: 0.75,
                ..fsr_quality_xess()
            },
            Inputs {
                out_w: 1920,
                out_h: 1080,
                ..fsr_quality_xess()
            },
            Inputs {
                stream_budget_mb: Some(2800),
                ..fsr_quality_xess()
            },
        ];
        for at in lighter {
            assert!(estimate(&at).mid_gb < base, "{at:?}");
        }
        // The range always brackets its middle, wider away from 1440p.
        let far = estimate(&Inputs {
            out_w: 3840,
            out_h: 2160,
            ..fsr_quality_xess()
        });
        assert!(far.low_gb < far.mid_gb && far.mid_gb < far.high_gb);
        assert!(
            far.high_gb - far.low_gb
                > estimate(&fsr_quality_xess()).high_gb - estimate(&fsr_quality_xess()).low_gb
        );
    }

    #[test]
    fn the_verdict_needs_headroom_to_fit_and_the_middle_past_to_overflow() {
        let at = |mid: f64| Estimate {
            low_gb: mid - 0.35,
            mid_gb: mid,
            high_gb: mid + 0.35,
            base_gb: 0.0,
            streaming_gb: 0.0,
            drawn_gb: 0.0,
            extras_gb: 0.0,
        };
        assert_eq!(verdict(at(10.0), 13.3), Verdict::Fits);
        assert_eq!(verdict(at(12.5), 13.3), Verdict::Tight);
        assert_eq!(verdict(at(13.3), 13.3), Verdict::Tight);
        assert_eq!(verdict(at(13.4), 13.3), Verdict::Overflows);
        assert_eq!(budget_gb(0.0), None);
        assert_eq!(budget_gb(-1.0), None);
    }

    #[test]
    fn a_trim_cuts_detail_first_and_stops_once_it_fits() {
        let budget = budget_gb(16.0).unwrap();
        let trimmed = trim(&beyond_native(), budget);
        assert!(trimmed.fits, "{trimmed:?}");
        assert_eq!(verdict(estimate(&trimmed.inputs), budget), Verdict::Fits);
        // Detail is cut before anything else, and the quality switches
        // and frame generation are not touched where detail and the
        // drawn part already bring it in.
        assert_eq!(trimmed.changes[0].key, "object_detail_distance");
        assert!(trimmed.inputs.detail_distance < 1.5);
        assert!(trimmed.inputs.quality_ultra, "ultra kept: {trimmed:?}");
        // Detail down to the console's 1 and a smaller part drawn bring
        // it in: the textures stay full.
        assert_eq!(trimmed.inputs.texture_levels_down, 0, "{trimmed:?}");
        assert_eq!(trimmed.inputs.detail_distance, 1.0, "{trimmed:?}");
        // One change a setting, to where it lands.
        let mut keys: Vec<&str> = trimmed.changes.iter().map(|c| c.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), trimmed.changes.len());
        // Already fitting: nothing is cut.
        let kept = trim(&fsr_quality_xess(), budget);
        assert!(kept.fits && kept.changes.is_empty());
    }

    #[test]
    fn a_trim_on_a_small_card_cuts_down_to_what_there_is_and_declares_it() {
        // 4K native ultra on an 8 GB card: nearly every cut there is.
        let at = Inputs {
            out_w: 3840,
            out_h: 2160,
            mode: Mode::Native,
            quality_ultra: true,
            detail_distance: 1.5,
            texture_distance: 1.5,
            frame_generation: 2,
            nr: true,
            ..Inputs::default()
        };
        let trimmed = trim(&at, budget_gb(8.0).unwrap());
        assert_eq!(trimmed.inputs.detail_distance, 0.75);
        assert_eq!(trimmed.inputs.texture_levels_down, 2);
        assert_eq!(trimmed.inputs.mode, Mode::UltraPerformance);
        assert!(!trimmed.inputs.quality_ultra && !trimmed.inputs.nr);
        // The console itself is the last cut: here the cuts before it
        // already bring it in, so it is kept.
        assert!(!trimmed.inputs.series_s && trimmed.fits, "{trimmed:?}");
        assert_eq!(
            trimmed.fits,
            verdict(estimate(&trimmed.inputs), budget_gb(8.0).unwrap()) == Verdict::Fits
        );
        // Against a budget nothing can meet, every cut is made — the
        // console last — and the outcome declared not fitting.
        let hopeless = trim(&at, 3.0);
        assert!(!hopeless.fits && hopeless.inputs.series_s, "{hopeless:?}");
        // The game's own TAA is handed to FSR where a smaller part is
        // drawn, the maker kept otherwise.
        let taa = Inputs {
            maker: "game".into(),
            mode: Mode::Native,
            quality_ultra: true,
            detail_distance: 1.5,
            texture_distance: 1.5,
            ..Inputs::default()
        };
        let trimmed = trim(&taa, budget_gb(12.0).unwrap());
        if let Some(up) = trimmed.changes.iter().find(|c| c.key == "upscaler") {
            assert!(up.value.starts_with("fsr "), "{}", up.value);
        }
    }

    #[test]
    fn the_guardrail_judges_native_detail_ultra_against_the_current_budget() {
        // Native, detail 1.25, ultra at 1440p: the guarded combination.
        let guarded = Inputs {
            mode: Mode::Native,
            quality_ultra: true,
            detail_distance: 1.25,
            texture_distance: 1.25,
            ..Inputs::default()
        };
        // Against the real current budget audited on Fernando's PC,
        // 12.4 GB (not the estimated 13.3, not the card's 16): block.
        assert!(matches!(guardrail(&guarded, Some(12.4), false), Guardrail::Block { .. }));
        // The same combination on a card whose current budget holds it: allow.
        assert_eq!(guardrail(&guarded, Some(24.0), false), Guardrail::Allow);
        // Situation quality managing detail: warn only, never block, and
        // the detail it manages is not the guardrail's to undo.
        assert!(matches!(
            guardrail(&guarded, Some(12.4), true),
            Guardrail::Warn { situation: true, .. }
        ));
        // No budget known: warn with the estimate alone.
        assert!(matches!(
            guardrail(&guarded, None, false),
            Guardrail::Warn { budget_gb: None, .. }
        ));
        // Anything lighter is not guarded, whatever the budget: quality
        // size, detail at the console's 1, or ultra off.
        for lighter in [
            Inputs { mode: Mode::Quality, ..guarded.clone() },
            Inputs { detail_distance: 1.0, ..guarded.clone() },
            Inputs { quality_ultra: false, ..guarded.clone() },
        ] {
            assert_eq!(guardrail(&lighter, Some(8.0), false), Guardrail::Allow, "{lighter:?}");
        }
    }

    #[test]
    fn a_profiles_changes_apply_over_the_current_combination() {
        let at = Inputs::default();
        let at = apply(&at, "upscaler", "dlss balanced");
        assert_eq!((at.maker.as_str(), at.mode), ("dlss", Mode::Balanced));
        let at = apply(&at, "object_detail_distance", "1.25");
        let at = apply(&at, "texture_detail", "1 level down");
        let at = apply(&at, "frame_generation", "xess 2x");
        let at = apply(&at, "quality_ultra", "on");
        let at = apply(&at, "console", "series-s");
        let at = apply(&at, "crowd_density", "50%");
        let at = apply(&at, "mx_sun_shadows", "ultra");
        assert_eq!(at.sun_shadows, 8192);
        let at = apply(&at, "mx_sun_shadows", "native");
        assert_eq!(at.sun_shadows, 0);
        assert_eq!(at.detail_distance, 1.25);
        assert_eq!(at.texture_levels_down, 1);
        assert_eq!(at.frame_generation, 2);
        assert!(at.quality_ultra && at.series_s);
        assert_eq!(at.population, 0.5);
        // A key the estimate does not read changes nothing, and the
        // game's TAA is native size.
        assert_eq!(apply(&at, "frame_rate", "30"), at);
        assert_eq!(Mode::of("game taa"), Mode::Native);
        assert_eq!(Mode::of("fsr ultra quality"), Mode::UltraQuality);
        assert_eq!(Mode::of("fsr ultra performance"), Mode::UltraPerformance);
    }
}
