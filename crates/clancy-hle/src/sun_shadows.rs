//! Mixed: the sun's directional shadows enlarged, build 1.0.2.1 only.
//!
//! Ported from PengVIn 0.3.0's directional shadows (`apps/pengvin/src/
//! shadows.rs` and the `shadows` group of its hook table,
//! lobomfz/PengVIn, GPL-3.0-or-later, commit 9293224), adapted to this
//! tree the way the weather and rain fixes are (`crate::weather`): the
//! sites and their expected bytes live here, every byte is compared
//! before anything is written, and one difference — or another build —
//! places nothing and says so in the log. The GPU half (the private
//! atlas, the resolve inset) is not here: this module is the game's
//! side only and publishes its state for it ([`preset`], [`fit_state`],
//! [`set_fit_sink`]).
//!
//! What it does, while a preset is on (off by default; see below):
//!
//! - the four verified atlas sizing calls answer the enlarged atlas
//!   ([`ATLAS_TILE`] wide, four tiles tall) for the title's Series X
//!   sizing policy (preset 2, slots 0 and 1), the secondary's auxiliary
//!   count from the title's own width helper;
//! - the cascade fit stretches the middle cascades (C1 x2, C2 x3.10,
//!   trimmed by [`TRIM`] keeping the forward edge) for the enhanced
//!   presets, and the outer cascade by [`REACH`] with its half-depth by
//!   [`LONG_DEPTH_FACTOR`] for long shadows, each only where the fit
//!   cannot cross the next cascade;
//! - the restriction the title puts on the fourth cascade is lifted
//!   while long shadows are on, and the caster size cutoffs published
//!   after the fit are compensated per enlarged cascade.
//!
//! The preset is read once, at the start: `MIXED_SUN_SHADOWS`, else
//! `CLANCY_SUN_SHADOWS`. Values: `off`/`native` (the default, nothing
//! placed), `mixed`/`4096`/`1`, `ultra`/`8192`, each optionally with
//! `+long` (`mixed+long`, `ultra+long`, or `long` alone for the native
//! maps with the outer fit). Mixed and Ultra ask the game for the same
//! [`ATLAS_TILE`]-wide atlas — four 8192 tiles would pass the 16384
//! texture limit — and differ on the GPU side ([`Maps::side`]). A value
//! that is none of these is off, and is said in the log.
//!
//! While a preset is on the title's own settings are mapped by
//! [`map_settings_block`]: `directionalShadowQuality` is forced to High
//! (the sizing policy the hooks are verified for; PengVIn derives its
//! preset from that quality and so leaves Low alone, here the preset is
//! the toggle's and a Low or Medium left standing would leave the
//! feature silently dead) and `shadowLongShadows` is turned off, so the
//! title's long flag never stacks on the outer fit. Whoever applies the
//! settings block calls it last, after the menu's own values are in.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

/// The retail build these offsets are for (1.0.2.1, the BLAKE3 of the exe).
const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// The enlarged atlas tile's width the sizing calls answer, both
/// enhanced presets: the atlas is this wide and four tiles tall.
pub const ATLAS_TILE: u32 = 4096;
const _: () = assert!(4 * ATLAS_TILE <= 1 << 14);
/// The part of the middle fit's width trimmed away, forward edge kept.
pub const TRIM: f32 = 0.13;
/// How far the outer cascade reaches with long shadows, as a multiple
/// of the title's own far split.
pub const REACH: f32 = 5.0;
/// The outer cascade's half-depth multiple with long shadows. The GPU
/// side undoes this stretch on normalized depth offsets.
pub const LONG_DEPTH_FACTOR: f32 = 6.0;

/// Which sun shadow maps a preset asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maps {
    /// The title's own maps; no sizing call is touched.
    #[default]
    Native,
    /// The enlarged atlas at [`ATLAS_TILE`].
    Mixed,
    /// The enlarged atlas, sharpened on the GPU side.
    Ultra,
}

impl Maps {
    /// The preset's name for the log and the menu.
    pub const fn label(self) -> &'static str {
        match self {
            Maps::Native => "native",
            Maps::Mixed => "mixed4096",
            Maps::Ultra => "ultra8192",
        }
    }

    /// The side the GPU side works at for this preset: 4096 for Mixed,
    /// 8192 for Ultra, 0 for the title's own. The atlas the game is
    /// asked for is [`ATLAS_TILE`] wide either way.
    pub const fn side(self) -> u32 {
        match self {
            Maps::Native => 0,
            Maps::Mixed => 4096,
            Maps::Ultra => 8192,
        }
    }
}

/// A sun shadow preset: the maps, and whether the outer cascade reaches
/// farther (long shadows).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preset {
    pub maps: Maps,
    pub long: bool,
}

impl Preset {
    /// Whether this preset places any hook. The default places none.
    pub const fn needs_hooks(self) -> bool {
        self.long || !matches!(self.maps, Maps::Native)
    }

    /// The preset's name for the log and the menu, `mixed4096+long`.
    pub fn label(self) -> String {
        if self.long {
            format!("{}+long", self.maps.label())
        } else {
            self.maps.label().to_owned()
        }
    }
}

/// The preset a `MIXED_SUN_SHADOWS` value asks for; `None` is a value
/// none of the spellings cover (off, and said in the log).
fn parse_preset(text: &str) -> Option<Preset> {
    let mut preset = Preset::default();
    let mut named = false;
    for token in text
        .trim()
        .to_ascii_lowercase()
        .split(['+', ',', '-', '_', ' '])
        .filter(|t| !t.is_empty())
    {
        match token {
            "off" | "0" | "no" | "false" | "native" | "nativo" => preset.maps = Maps::Native,
            "mixed" | "mixed4096" | "4096" | "high" | "1" | "on" | "yes" | "true" => {
                preset.maps = Maps::Mixed
            }
            "ultra" | "ultra8192" | "8192" | "2" => preset.maps = Maps::Ultra,
            "long" | "longo" | "longas" => preset.long = true,
            _ => return None,
        }
        named = true;
    }
    named.then_some(preset)
}

/// The preset asked for, read once: [`ask`]'s if it came first, else
/// `MIXED_SUN_SHADOWS`, else `CLANCY_SUN_SHADOWS`, else off. The GPU
/// side reads it to configure itself before the title runs.
pub fn preset() -> Preset {
    *REQUESTED.get_or_init(|| {
        let asked = std::env::var("MIXED_SUN_SHADOWS")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(|v| ("MIXED_SUN_SHADOWS", v))
            .or_else(|| {
                std::env::var("CLANCY_SUN_SHADOWS")
                    .ok()
                    .filter(|v| !v.trim().is_empty())
                    .map(|v| ("CLANCY_SUN_SHADOWS", v))
            });
        match asked {
            None => Preset::default(),
            Some((name, value)) => parse_preset(&value).unwrap_or_else(|| {
                tracing::warn!(
                    "sun shadows: {name}={value} is no preset (off, mixed, ultra, each optionally +long): off"
                );
                Preset::default()
            }),
        }
    })
}

/// Asks for a preset from the menu or the launcher instead of the
/// environment. Only the first ask counts, and only before [`preset`]
/// or [`install`] has read it: the hooks are placed once, at the start.
/// Returns whether this ask is the one in force.
pub fn ask(preset: Preset) -> bool {
    REQUESTED.set(preset).is_ok()
}

/// In the title's settings block (`clancy_game::settings`): the
/// `directional_shadow_quality` field (an i32 quality: low 0, medium 1,
/// high 2, ultra 3) and the `shadow_long_shadows` byte.
const DIRECTIONAL_QUALITY_AT: usize = 0x4a0;
const SHADOW_LONG_AT: usize = 0x5a8;
const QUALITY_HIGH: i32 = 2;

/// Maps a settings block for the preset in force (see the module):
/// while a preset is on, the directional quality is forced to High and
/// the title's long shadows are turned off. A block shorter than the
/// title's, or no preset on, is left alone. Returns whether it wrote.
pub fn map_settings_block(block: &mut [u8]) -> bool {
    map_settings_block_with(block, preset())
}

fn map_settings_block_with(block: &mut [u8], preset: Preset) -> bool {
    if !preset.needs_hooks() || block.len() < clancy_game::settings::BLOCK_SIZE {
        return false;
    }
    block[DIRECTIONAL_QUALITY_AT..DIRECTIONAL_QUALITY_AT + 4]
        .copy_from_slice(&QUALITY_HIGH.to_le_bytes());
    block[SHADOW_LONG_AT] = 0;
    true
}

/// [`map_settings_block`] on the title's block, for whoever applies it.
///
/// # Safety
/// `block` is the title's settings block, `BLOCK_SIZE` bytes, writable,
/// on the thread about to hand it to the title.
pub unsafe fn applying_settings_block(block: *mut u8) {
    // SAFETY: the caller's block.
    let block = unsafe { std::slice::from_raw_parts_mut(block, clancy_game::settings::BLOCK_SIZE) };
    map_settings_block(block);
}

/// One cascade fit's decisions, published for the GPU side: whether the
/// middle cascades were stretched and trimmed, and whether the outer
/// one reaches [`REACH`] times as far at [`LONG_DEPTH_FACTOR`] depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FitState {
    pub middle: bool,
    pub outer: bool,
}

static FIT_ACTIVE: AtomicBool = AtomicBool::new(false);
static DEEP: AtomicBool = AtomicBool::new(false);

/// The last fit's decisions, as the resolve must undo them.
pub fn fit_state() -> FitState {
    FitState {
        middle: FIT_ACTIVE.load(Ordering::Acquire),
        outer: DEEP.load(Ordering::Acquire),
    }
}

/// Where each fit's decisions are also pushed, as they are made (the
/// GPU side's `set_sun_fit`): a plain function, called on the title's
/// cascade builder thread, so it must only store.
static FIT_SINK: AtomicUsize = AtomicUsize::new(0);

/// Registers the GPU side's fit sink. One sink; a later call replaces it.
pub fn set_fit_sink(sink: fn(middle: bool, outer: bool)) {
    FIT_SINK.store(sink as usize, Ordering::Release);
}

fn publish_fit(fit: FitState) {
    FIT_ACTIVE.store(fit.middle, Ordering::Release);
    DEEP.store(fit.outer, Ordering::Release);
    let sink = FIT_SINK.load(Ordering::Acquire);
    if sink != 0 {
        // SAFETY: a function pointer `set_fit_sink` stored.
        let sink: fn(bool, bool) = unsafe { std::mem::transmute(sink) };
        sink(fit.middle, fit.outer);
    }
}

/// How the hooks stand, for [`status`].
static PLACED: AtomicU8 = AtomicU8::new(PLACED_NOT_ASKED);
const PLACED_NOT_ASKED: u8 = 0;
const PLACED_OFF: u8 = 1;
const PLACED_YES: u8 = 2;
const PLACED_OTHER_BUILD: u8 = 3;
const PLACED_DIFFERS: u8 = 4;

/// Whether the hooks are placed and the preset is live.
pub fn placed() -> bool {
    PLACED.load(Ordering::Acquire) == PLACED_YES
}

/// The option's line in the menu.
pub fn status() -> String {
    match PLACED.load(Ordering::Acquire) {
        PLACED_YES => format!("active ({})", preset().label()),
        PLACED_OTHER_BUILD => "not for this game build (1.0.2.1 only)".to_owned(),
        PLACED_DIFFERS => "left out: the game's code is not as expected (see the log)".to_owned(),
        _ if preset().needs_hooks() => format!("{} from the next start", preset().label()),
        _ => "off".to_owned(),
    }
}

static REQUESTED: OnceLock<Preset> = OnceLock::new();
/// The preset the placed hooks serve; set only once every hook is in,
/// so a shim reached before then forwards the title's own behaviour.
static ACTIVE: OnceLock<Preset> = OnceLock::new();
static AVAILABLE: AtomicBool = AtomicBool::new(false);
static ATTEMPTED: AtomicBool = AtomicBool::new(false);

/// The title functions the shims forward to, by address: the sizing
/// helper, the width helper the secondary's auxiliary count comes from,
/// the depth builder, the restriction writer's callee, the resolution
/// getter the fit follows, and the mode predicate publish follows.
static SIZE: AtomicUsize = AtomicUsize::new(0);
static WIDTH_LEVELS: AtomicUsize = AtomicUsize::new(0);
static DEPTH: AtomicUsize = AtomicUsize::new(0);
static NEXT: AtomicUsize = AtomicUsize::new(0);
static RESOLUTION: AtomicUsize = AtomicUsize::new(0);
static DISABLED: AtomicUsize = AtomicUsize::new(0);
/// The title's fourth-cascade restriction flag byte.
static FLAGS: AtomicUsize = AtomicUsize::new(0);
static DEPTH_FACTOR: f32 = LONG_DEPTH_FACTOR;

/// A direct call in title code: where it is and its five bytes, which
/// also name its target.
#[derive(Clone, Copy, Debug)]
struct CallSite {
    name: &'static str,
    rva: usize,
    bytes: [u8; 5],
}

impl CallSite {
    /// The offset in the image the call reaches.
    const fn target(self) -> usize {
        let disp = i32::from_le_bytes([self.bytes[1], self.bytes[2], self.bytes[3], self.bytes[4]]);
        (self.rva as i64 + 5 + disp as i64) as usize
    }
}

/// The four atlas sizing calls: both depth textures, their companion
/// allocations and the primary scale. Only these share the verified
/// 2:1 Series X sizing policy.
const SIZING: [CallSite; 4] = [
    CallSite {
        name: "sizing_0",
        rva: 0xCC_38E6,
        bytes: [0xE8, 0xC5, 0x52, 0x02, 0x01],
    },
    CallSite {
        name: "sizing_1",
        rva: 0xCC_39E2,
        bytes: [0xE8, 0xC9, 0x51, 0x02, 0x01],
    },
    CallSite {
        name: "sizing_2",
        rva: 0x5A4_0F85,
        bytes: [0xE8, 0x26, 0x7C, 0x2A, 0xFC],
    },
    CallSite {
        name: "sizing_3",
        rva: 0x5AD_0AAE,
        bytes: [0xE8, 0xFD, 0x80, 0x21, 0xFC],
    },
];
/// A call of the title's width helper, whose target answers the
/// secondary slot's auxiliary count for a width.
const LEVELS: CallSite = CallSite {
    name: "levels",
    rva: 0x1CE_8C0B,
    bytes: [0xE8, 0x70, 0x6A, 0x5A, 0x01],
};
/// The cascade builder's depth call, where the fit boxes and the outer
/// half-depth are adjusted.
const DEPTH_SITE: CallSite = CallSite {
    name: "depth",
    rva: 0x97_E579,
    bytes: [0xE8, 0xD2, 0x1B, 0x00, 0x00],
};
/// The call after the selector writer, where the fourth cascade's
/// restriction is lifted.
const RESTRICTION: CallSite = CallSite {
    name: "restriction",
    rva: 0x98_0721,
    bytes: [0xE8, 0xFA, 0xB7, 0x4E, 0x04],
};
/// The writer of the restriction flag itself (`setl` into it), checked
/// with the call that follows it.
const RESTRICTION_WRITER: (usize, [u8; 7]) =
    (0x98_06FD, [0x0F, 0x9C, 0x05, 0x20, 0xD8, 0xB5, 0x07]);
/// The resolution query before the cameras are fitted.
const FIT: CallSite = CallSite {
    name: "fit",
    rva: 0x97_E023,
    bytes: [0xE8, 0x98, 0x25, 0x00, 0x00],
};
/// The mode predicate after the caster filtering parameters are computed.
const PUBLISH: CallSite = CallSite {
    name: "publish",
    rva: 0x97_F542,
    bytes: [0xE8, 0x39, 0x0D, 0xA5, 0x04],
};
/// The restriction flag the writer writes.
const FLAGS_RVA: usize = 0x84D_DF24;

/// The sites a preset needs placed, and so checked before anything is
/// written: the sizing calls only for the enhanced maps, the
/// restriction only for long shadows, the rest always.
fn sites(preset: Preset) -> Vec<CallSite> {
    let mut out = Vec::new();
    if preset.maps != Maps::Native {
        out.extend(SIZING);
        out.push(LEVELS);
    }
    out.push(DEPTH_SITE);
    if preset.long {
        out.push(RESTRICTION);
    }
    out.push(FIT);
    out.push(PUBLISH);
    out
}

/// Checks every byte a preset's hooks stand on in the image bytes
/// (`image[rva]` is the byte at that offset), the restriction writer
/// and flag included for long shadows. The first difference is named;
/// nothing is written here.
fn verify(image: &[u8], preset: Preset) -> Result<(), String> {
    let hex = |b: &[u8]| {
        b.iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    for site in sites(preset) {
        match image.get(site.rva..site.rva + site.bytes.len()) {
            Some(found) if found == site.bytes => {}
            Some(found) => {
                return Err(format!(
                    "{} at title+{:#x}: expected {}, found {}",
                    site.name,
                    site.rva,
                    hex(&site.bytes),
                    hex(found)
                ));
            }
            None => {
                return Err(format!(
                    "{} at title+{:#x}: the image has no bytes there",
                    site.name, site.rva
                ));
            }
        }
    }
    if preset.long {
        let (rva, bytes) = RESTRICTION_WRITER;
        match image.get(rva..rva + bytes.len()) {
            Some(found) if found == bytes => {}
            Some(found) => {
                return Err(format!(
                    "restriction_writer at title+{rva:#x}: expected {}, found {}",
                    hex(&bytes),
                    hex(found)
                ));
            }
            None => {
                return Err(format!(
                    "restriction_writer at title+{rva:#x}: the image has no bytes there"
                ));
            }
        }
        if image.get(FLAGS_RVA).is_none() {
            return Err(format!(
                "restriction flag at title+{FLAGS_RVA:#x}: the image has no byte there"
            ));
        }
    }
    Ok(())
}

/// Places the sun shadow hooks in the image at `base` (`size` bytes,
/// BLAKE3 `blake3_hex`) for the preset in force, before the title
/// runs. Off, another build, or one byte not as expected: nothing is
/// placed, the title's shadows stay its own, and the log says which.
/// One line in the log either way.
///
/// # Safety
/// `base` is the mapped title image of `size` bytes; no title thread
/// runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize, size: usize) {
    let preset = preset();
    if !preset.needs_hooks() {
        tracing::info!(
            "sun shadows: off (MIXED_SUN_SHADOWS=mixed|ultra, optionally +long, turns them on)"
        );
        PLACED.store(PLACED_OFF, Ordering::Release);
        return;
    }
    if ATTEMPTED.swap(true, Ordering::AcqRel) {
        tracing::warn!("sun shadows: install asked twice; the first answer stands");
        return;
    }
    if !blake3_hex.eq_ignore_ascii_case(RETAIL_BUILD) {
        tracing::warn!(
            preset = preset.label(),
            "sun shadows: not for this game build (1.0.2.1 only), nothing placed; the title's shadows stay its own"
        );
        PLACED.store(PLACED_OTHER_BUILD, Ordering::Release);
        return;
    }
    // SAFETY: the caller's image, read only.
    let image = unsafe { std::slice::from_raw_parts(base as *const u8, size) };
    if let Err(why) = verify(image, preset) {
        tracing::warn!(
            preset = preset.label(),
            "sun shadows: left out, nothing placed: {why}; the title's shadows stay its own"
        );
        PLACED.store(PLACED_DIFFERS, Ordering::Release);
        return;
    }
    RESOLUTION.store(base + FIT.target(), Ordering::Release);
    DISABLED.store(base + PUBLISH.target(), Ordering::Release);
    SIZE.store(base + SIZING[0].target(), Ordering::Release);
    WIDTH_LEVELS.store(base + LEVELS.target(), Ordering::Release);
    DEPTH.store(base + DEPTH_SITE.target(), Ordering::Release);
    NEXT.store(base + RESTRICTION.target(), Ordering::Release);
    FLAGS.store(base + FLAGS_RVA, Ordering::Release);
    // Until every call is redirected the shims forward the original
    // (`AVAILABLE` is false and no preset is active), so a failure
    // part-way leaves inert hooks, not half a feature.
    let place = |site: CallSite, hook: usize| -> Result<(), String> {
        // SAFETY: the image's bytes at the site were compared above,
        // the hook has the called function's signature (or keeps its
        // registers and stack, for the naked shims), and no title
        // thread runs yet.
        unsafe { clancy_loader::call_site(base + site.rva, &site.bytes, hook) }
            .map_err(|e| format!("{} at title+{:#x} not placed: {e}", site.name, site.rva))
    };
    let placed = (|| -> Result<(), String> {
        if preset.maps != Maps::Native {
            for site in SIZING {
                place(site, size_hook as *const () as usize)?;
            }
        }
        place(DEPTH_SITE, before_depth as *const () as usize)?;
        // The restriction writer runs inside the resolution getter,
        // before the fit. It must not depend on the previous frame's
        // depth flag.
        if preset.long {
            place(RESTRICTION, after_count as *const () as usize)?;
        }
        place(FIT, before_fit as *const () as usize)?;
        place(PUBLISH, before_publish as *const () as usize)?;
        Ok(())
    })();
    match placed {
        Ok(()) => {
            let _ = ACTIVE.set(preset);
            AVAILABLE.store(true, Ordering::Release);
            PLACED.store(PLACED_YES, Ordering::Release);
            tracing::info!(
                preset = preset.label(),
                tile = ATLAS_TILE,
                side = preset.maps.side(),
                long = preset.long,
                "sun shadows: placed for build 1.0.2.1 (directionalShadowQuality forced High, shadowLongShadows off, while on)"
            );
        }
        Err(why) => {
            tracing::warn!(
                preset = preset.label(),
                "sun shadows: left out, disabled: {why}; the title's shadows stay its own"
            );
            PLACED.store(PLACED_DIFFERS, Ordering::Release);
        }
    }
}

// The original helper initializes its two outputs before they are
// inspected. All four mapped call sites use this one signature.
type Size = unsafe extern "system" fn(*mut [u32; 2], u32, u32, u8, *mut u32);
type Levels = unsafe extern "system" fn(u32) -> u32;

static SIZE_SAID: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

/// In place of the atlas sizing helper at its four calls: the helper as
/// it was, then the enlarged atlas for the Series X policy's slots.
unsafe extern "system" fn size_hook(
    out: *mut [u32; 2],
    preset: u32,
    alternate: u32,
    slot: u8,
    aux: *mut u32,
) {
    // SAFETY: all four mapped call sites use the same verified
    // signature, and `install` stored the helper before redirecting.
    unsafe {
        let original = std::mem::transmute::<usize, Size>(SIZE.load(Ordering::Acquire));
        original(out, preset, alternate, slot, aux);
        if !AVAILABLE.load(Ordering::Acquire) || preset != 2 || alternate != 0 || slot > 1 {
            return;
        }
        let w = 2048 >> slot;
        if *out != [w, 4 * w] {
            return;
        }
        if !aux.is_null() {
            // Primary keeps its fixed 7. Secondary uses the title's own
            // width helper.
            if slot == 1 {
                let levels = std::mem::transmute::<usize, Levels>(WIDTH_LEVELS.load(Ordering::Acquire));
                *aux = levels(ATLAS_TILE);
            }
            if !SIZE_SAID[slot as usize].swap(true, Ordering::Relaxed) {
                tracing::info!(
                    slot,
                    width = ATLAS_TILE,
                    height = ATLAS_TILE * 4,
                    auxiliary = *aux,
                    "sun shadow atlas requested"
                );
            }
        }
        *out = [ATLAS_TILE, 4 * ATLAS_TILE];
    }
}

// At the call following the selector writer, EDI still holds the count.
// Keep the original three, lifting only the separate fourth-cascade
// restriction.
#[unsafe(naked)]
unsafe extern "system" fn after_count() {
    core::arch::naked_asm!(
        "cmp byte ptr [rip + {ready}], 0", "je 2f",
        "cmp edi, 3", "jne 2f",
        "mov r10, [rip + {flag}]",
        "cmp byte ptr [r10], 1", "jne 2f",
        "mov byte ptr [r10], 0",
        "2:", "jmp qword ptr [rip + {next}]",
        ready = sym AVAILABLE, flag = sym FLAGS, next = sym NEXT
    );
}

// The fit inputs are world-space boxes. Obtain the horizontal view
// direction from this builder's preceding box, independent of world
// position and yaw.
thread_local! {
    static PREVIOUS: std::cell::Cell<Option<[f32; 2]>> = const { std::cell::Cell::new(None) };
}

fn centre(lo: &[f32; 4], hi: &[f32; 4]) -> [f32; 2] {
    [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5]
}

fn trim_bounds(lo: &mut [f32; 4], hi: &mut [f32; 4], previous: [f32; 2], sphere: &mut [f32; 4]) {
    let span = [hi[0] - lo[0], hi[1] - lo[1]];
    let mid = centre(lo, hi);
    let dx = mid[0] - previous[0];
    let dy = mid[1] - previous[1];
    let distance = dx.hypot(dy);
    if !span.iter().all(|d| d.is_finite() && *d > 0.) || !(0.1..500.).contains(&distance) {
        return;
    }
    // The title builds its light-space containment box from the sphere,
    // separately from the copies passed to the projection builder. Keep
    // the native ratio of caster radius to padded projection width.
    // Otherwise C3 discards objects in a region C2 cannot actually
    // rasterize.
    if !sphere.iter().all(|v| v.is_finite()) || sphere[3] <= 0. {
        return;
    }
    // Retain the forward edge. Clamp the inset on wider fits so that
    // this never removes more than a quarter of the original width.
    let trim = (1.0 - 155.412 / span[0].min(span[1])).clamp(0.0, 0.25);
    let shift = span[0].min(span[1]) * trim * 0.5 / distance;
    for i in 0..2 {
        let inset = span[i] * (trim * 0.5);
        let bias = (mid[i] - previous[i]) * shift;
        sphere[i] += bias;
        lo[i] += inset + bias;
        hi[i] += bias - inset;
    }
    sphere[3] *= 1. - trim;
}

extern "system" fn fit_middle(
    lo: &mut [f32; 4],
    hi: &mut [f32; 4],
    index: usize,
    sphere: &mut [f32; 4],
) {
    if index == 1 {
        PREVIOUS.set(Some(centre(lo, hi)));
        return;
    }
    let Some(previous) = PREVIOUS.take() else {
        return;
    };
    trim_bounds(lo, hi, previous, sphere);
}

// Preserve all original arguments including the stack arguments. The
// ninth is the address of the fit's broadcast half-depth. Only lane
// zero feeds the fit.
#[unsafe(naked)]
unsafe extern "system" fn before_depth() {
    core::arch::naked_asm!(
        // At the depth site the two by-reference inputs are distinct
        // local float4s. Observe C1, adjust C2 only. Preserve the
        // integer arguments, reserve Win64 home space and maintain
        // 16-byte call alignment.
        "cmp r12, 1", "jne 4f", "cmp r13, 4", "jne 2f", "jmp 5f",
        "4:", "cmp r12, 2", "jne 3f", "cmp r13, 8", "jne 2f", "5:",
        "cmp byte ptr [rip + {fit_active}], 0", "je 2f",
        "lea r10, [rsp + 0x3c8]", "cmp r8, r10", "jne 2f",
        "lea r10, [rsp + 0x3b8]", "cmp r9, r10", "jne 2f",
        "push rcx", "push rdx", "push r8", "push r9",
        // The fit sphere lives at caller RSP+0x290. Account for the
        // return address and four saved registers. The builder reads
        // it after the fit.
        "mov rcx, r8", "mov rdx, r9", "mov r8, r12", "lea r9, [rsp + 0x2b8]",
        "sub rsp, 40", "call {middle}",
        "add rsp, 40", "pop r9", "pop r8", "pop rdx", "pop rcx", "jmp 2f",
        "3:", "cmp r12, 3", "jne 2f", "cmp r13, 12", "jne 2f",
        "cmp byte ptr [rip + {active}], 0", "je 2f",
        "lea r10, [rsp + 0x388]", "cmp [rsp + 0x48], r10", "jne 2f",
        "vmovss xmm4, dword ptr [r10]",
        "vmulss xmm4, xmm4, dword ptr [rip + {factor}]",
        "vmovss dword ptr [r10], xmm4",
        "2:", "jmp qword ptr [rip + {next}]",
        middle = sym fit_middle, fit_active = sym FIT_ACTIVE, active = sym DEEP,
        factor = sym DEPTH_FACTOR, next = sym DEPTH
    );
}

fn fit_planes(planes: &mut [[f32; 4]; 4], preset: Preset) -> FitState {
    let v = planes.map(|p| p[0]);
    if !v.iter().all(|x| x.is_finite() && *x > 0.)
        || !v.windows(2).all(|p| p[0] < p[1])
        || *planes != v.map(|d| [d; 4])
    {
        return FitState::default();
    }
    let outer = preset.long && v[3] * REACH < 2000.;
    if outer {
        planes[3] = [v[3] * REACH; 4];
    }
    // Fit C2 even with long shadows off, but never let a transition
    // cross the next cascade on a shorter or unusual camera.
    let middle = preset.maps != Maps::Native && v[2] * 3.10 < planes[3][0];
    if middle {
        planes[2] = [v[2] * 3.10; 4];
        planes[1] = [v[1] * 2.; 4];
    }
    FitState { middle, outer }
}

type Resolution = extern "system" fn() -> u32;
type Disabled = extern "system" fn(u32) -> u8;

// Tail jumps retain the title's return address and Win64 home space.
// The +8 in each stack offset accounts for the call's return address.
#[unsafe(naked)]
unsafe extern "system" fn before_fit() -> u32 {
    core::arch::naked_asm!("lea rcx, [rsp + 0x188]", "jmp {}", sym fit);
}

unsafe extern "system" fn fit(planes: *mut [[f32; 4]; 4]) -> u32 {
    // SAFETY: `install` stored the verified no-argument getter first.
    let original =
        unsafe { std::mem::transmute::<usize, Resolution>(RESOLUTION.load(Ordering::Acquire)) };
    let result = original();
    // SAFETY: frame +180 through +1bf contains the four far split planes.
    let planes = unsafe { &mut *planes };
    let preset = ACTIVE.get().copied().unwrap_or_default();
    let applied = if AVAILABLE.load(Ordering::Acquire)
        && (preset.maps == Maps::Native || result == ATLAS_TILE)
    {
        fit_planes(planes, preset)
    } else {
        FitState::default()
    };
    publish_fit(applied);
    result
}

#[unsafe(naked)]
unsafe extern "system" fn before_publish(_mode: u32) -> u8 {
    core::arch::naked_asm!("mov rdx, rsi", "lea r8, [rsp + 0xe8]", "jmp {}", sym publish);
}

unsafe extern "system" fn publish(mode: u32, record: *mut u8, selector: *mut i32) -> u8 {
    // SAFETY: the retail mode predicate takes ECX and returns AL, and
    // `install` stored it before redirecting.
    let original =
        unsafe { std::mem::transmute::<usize, Disabled>(DISABLED.load(Ordering::Acquire)) };
    let disabled = original(mode);
    if AVAILABLE.load(Ordering::Acquire) && disabled == 0 {
        // SAFETY: the title owns the aligned record through the outer
        // cutoff, and the selector beside it.
        unsafe { adjust(record, selector, fit_state()) };
    }
    disabled
}

// The title rejects small casters by squared projected size.
// Compensate each enlarged cascade independently and match distant
// detail to C2.
unsafe fn adjust(record: *mut u8, selector: *mut i32, fit: FitState) {
    // SAFETY: the mapped publication site supplies the record and
    // selector, valid through the last cutoff at +0x2EB4.
    unsafe {
        if !matches!(*selector, 3 | 4) {
            return;
        }
        let inner = record.add(0x2EB0).cast::<f32>();
        if fit.middle {
            let effective = 3.10 * (1. - TRIM);
            *inner /= effective * effective;
        }
        if fit.outer {
            let outer = record.add(0x2EB4).cast::<f32>();
            let w2 = *record.add(0x2DAC).cast::<f32>();
            let w3 = *record.add(0x2DBC).cast::<f32>();
            if (*outer).is_finite() && *outer > 0. {
                *outer /= REACH * REACH;
                if w2 > 0. && w3 > w2 && w2.is_finite() && w3.is_finite() {
                    let target = *inner * (w3 / w2).powi(2);
                    if target > 0. && target < *outer {
                        *outer = target;
                    }
                }
            }
            *selector = 4;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preset_is_off_by_default_and_named_values_parse() {
        assert_eq!(parse_preset("off"), Some(Preset::default()));
        assert_eq!(parse_preset("native"), Some(Preset::default()));
        assert!(!Preset::default().needs_hooks());
        for (text, maps, long) in [
            ("mixed", Maps::Mixed, false),
            ("4096", Maps::Mixed, false),
            ("1", Maps::Mixed, false),
            ("mixed4096", Maps::Mixed, false),
            ("ultra", Maps::Ultra, false),
            ("8192", Maps::Ultra, false),
            ("ultra8192", Maps::Ultra, false),
            ("mixed+long", Maps::Mixed, true),
            ("ultra+long", Maps::Ultra, true),
            ("long", Maps::Native, true),
            (" Mixed + Long ", Maps::Mixed, true),
        ] {
            let preset = parse_preset(text).unwrap_or_else(|| panic!("{text} is no preset"));
            assert_eq!((preset.maps, preset.long), (maps, long), "{text}");
            assert!(preset.needs_hooks(), "{text}");
        }
        for text in ["", "banana", "mixed+banana", "3"] {
            assert_eq!(parse_preset(text), None, "{text}");
        }
        assert_eq!(
            (Maps::Native.side(), Maps::Mixed.side(), Maps::Ultra.side()),
            (0, 4096, 8192)
        );
        assert_eq!(
            Preset {
                maps: Maps::Ultra,
                long: true
            }
            .label(),
            "ultra8192+long"
        );
    }

    #[test]
    fn the_sites_are_the_verified_calls() {
        // The targets PengVIn's table checks name, from the bytes here.
        assert!(SIZING.iter().all(|site| site.target() == 0x1CE_8BB0));
        assert_eq!(LEVELS.target(), 0x328_F680);
        assert_eq!(DEPTH_SITE.target(), 0x98_0150);
        assert_eq!(RESTRICTION.target(), 0x4E6_BF20);
        assert_eq!(FIT.target(), 0x98_05C0);
        assert_eq!(PUBLISH.target(), 0x53D_0280);
        // A preset checks exactly the sites it places.
        let names = |preset| sites(preset).iter().map(|s| s.name).collect::<Vec<_>>();
        assert_eq!(
            names(Preset {
                maps: Maps::Mixed,
                long: false
            }),
            [
                "sizing_0", "sizing_1", "sizing_2", "sizing_3", "levels", "depth", "fit", "publish"
            ]
        );
        assert_eq!(
            names(Preset {
                maps: Maps::Native,
                long: true
            }),
            ["depth", "restriction", "fit", "publish"]
        );
    }

    #[test]
    fn one_wrong_byte_refuses_before_anything_is_placed() {
        let preset = Preset {
            maps: Maps::Ultra,
            long: true,
        };
        let mut image = vec![0u8; FLAGS_RVA + 1];
        for site in sites(preset) {
            image[site.rva..site.rva + 5].copy_from_slice(&site.bytes);
        }
        let (rva, bytes) = RESTRICTION_WRITER;
        image[rva..rva + bytes.len()].copy_from_slice(&bytes);
        assert_eq!(verify(&image, preset), Ok(()));
        for site in sites(preset) {
            let mut broken = image.clone();
            broken[site.rva + 2] ^= 1;
            let why = verify(&broken, preset).unwrap_err();
            assert!(why.starts_with(site.name), "{why}");
        }
        let mut broken = image.clone();
        broken[rva] ^= 1;
        assert!(
            verify(&broken, preset)
                .unwrap_err()
                .starts_with("restriction_writer")
        );
        // An image too short for a site is a refusal, not a panic.
        assert!(verify(&image[..0x1000], preset).is_err());
        assert!(verify(&[], preset).is_err());
    }

    #[test]
    fn the_settings_block_is_forced_only_while_a_preset_is_on() {
        // The offsets are the settings table's own fields.
        let field = |key: &str| {
            clancy_game::settings::SETTINGS
                .iter()
                .find(|s| s.key == key)
                .unwrap_or_else(|| panic!("{key} is no setting"))
                .target
        };
        assert_eq!(
            field("directional_shadow_quality"),
            clancy_game::settings::Target::Field {
                at: DIRECTIONAL_QUALITY_AT,
                kind: clancy_game::settings::Kind::I32
            }
        );
        assert_eq!(
            field("shadow_long_shadows"),
            clancy_game::settings::Target::Field {
                at: SHADOW_LONG_AT,
                kind: clancy_game::settings::Kind::Bool
            }
        );
        let block = |quality: i32, long: u8| {
            let mut block = vec![0u8; clancy_game::settings::BLOCK_SIZE];
            block[DIRECTIONAL_QUALITY_AT..DIRECTIONAL_QUALITY_AT + 4]
                .copy_from_slice(&quality.to_le_bytes());
            block[SHADOW_LONG_AT] = long;
            block
        };
        let read = |block: &[u8]| {
            (
                i32::from_le_bytes(
                    block[DIRECTIONAL_QUALITY_AT..DIRECTIONAL_QUALITY_AT + 4]
                        .try_into()
                        .unwrap(),
                ),
                block[SHADOW_LONG_AT],
            )
        };
        for quality in [0, 1, 2, 3] {
            let mut b = block(quality, 1);
            assert!(map_settings_block_with(
                &mut b,
                Preset {
                    maps: Maps::Mixed,
                    long: false
                }
            ));
            assert_eq!(read(&b), (QUALITY_HIGH, 0), "quality {quality}");
        }
        let mut b = block(3, 1);
        assert!(!map_settings_block_with(&mut b, Preset::default()));
        assert_eq!(read(&b), (3, 1), "off leaves the title's settings alone");
        let mut short = vec![0u8; 16];
        assert!(!map_settings_block_with(
            &mut short,
            Preset {
                maps: Maps::Ultra,
                long: true
            }
        ));
    }

    #[test]
    fn quality_and_long_distance_move_independent_planes() {
        for maps in [Maps::Native, Maps::Mixed, Maps::Ultra] {
            for long in [false, true] {
                let mut planes = [3.5, 11., 40., 159.].map(|v| [v; 4]);
                let applied = fit_planes(&mut planes, Preset { maps, long });
                let enhanced = maps != Maps::Native;
                assert_eq!(
                    applied,
                    FitState {
                        middle: enhanced,
                        outer: long
                    }
                );
                assert_eq!(planes[0], [3.5; 4]);
                assert_eq!(planes[1], [if enhanced { 22. } else { 11. }; 4]);
                assert_eq!(planes[2], [if enhanced { 124. } else { 40. }; 4]);
                assert_eq!(planes[3], [if long { 795. } else { 159. }; 4]);
            }
        }
    }

    #[test]
    fn reject_invalid_or_overlapping_cameras() {
        let preset = Preset {
            maps: Maps::Mixed,
            long: false,
        };
        let mut planes = [3., 10., 50., 120.].map(|v| [v; 4]);
        let original = planes;
        assert_eq!(fit_planes(&mut planes, preset), FitState::default());
        assert_eq!(planes, original);
        for far in [[50.; 4], [159., 159., 159., 158.], [f32::INFINITY; 4]] {
            planes[3] = far;
            let original = planes;
            assert_eq!(
                fit_planes(
                    &mut planes,
                    Preset {
                        long: true,
                        ..preset
                    }
                ),
                FitState::default()
            );
            assert_eq!(planes, original);
        }
    }

    #[test]
    fn caster_cutoffs_and_fourth_selector_follow_only_their_own_fit() {
        for start in [2, 3, 4] {
            for middle in [false, true] {
                for outer in [false, true] {
                    let mut record = [0f32; 0x2EB8 / 4];
                    record[0x2DAC / 4] = 40.;
                    record[0x2DBC / 4] = 200.;
                    record[0x2EB0 / 4] = 0.01;
                    record[0x2EB4 / 4] = 50.;
                    let mut count = start;
                    // SAFETY: local aligned storage through the last cutoff.
                    unsafe {
                        adjust(
                            record.as_mut_ptr().cast(),
                            &mut count,
                            FitState { middle, outer },
                        )
                    };
                    let c2 = record[0x2EB0 / 4];
                    let c3 = record[0x2EB4 / 4];
                    assert_eq!(c2 < 0.01, middle && start >= 3);
                    assert_eq!(count, if outer && start >= 3 { 4 } else { start });
                    assert_eq!(c3, if outer && start >= 3 { c2 * 25. } else { 50. });
                }
            }
        }
    }

    #[test]
    fn fit_keeps_the_forward_edge_and_light_depth() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 98.];
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert!((centre(&lo, &hi)[0] - sphere[0]).abs() < 1e-5);
        assert!((sphere[3] / (hi[0] - lo[0]) - 0.49).abs() < 1e-6);
        assert_eq!(sphere[2], 10.);
        assert_eq!(hi[0], 100.);
        assert!((hi[0] - lo[0] - 155.412).abs() < 0.001);
        assert_eq!(lo[1], -hi[1]);
        assert_eq!(lo[2..], [-90., 1.]);
        assert_eq!(hi[2..], [110., 2.]);
    }

    #[test]
    fn caster_fit_tracks_diagonal_and_untrimmed_projections() {
        for width in [151.957, 175.7215, 264.] {
            let r = width * 0.5;
            let mut lo = [-2050. - r, -5300. - r, -50., 0.];
            let mut hi = [-2050. + r, -5300. + r, 100., width];
            let mut sphere = [-2050., -5300., 25., r * 0.98855];
            let original = (lo, hi, sphere);
            trim_bounds(&mut lo, &mut hi, [-2080., -5340.], &mut sphere);
            if width < 155.412 {
                assert_eq!((lo, hi, sphere), original);
            }
            for (i, mid) in centre(&lo, &hi).into_iter().enumerate() {
                assert!((mid - sphere[i]).abs() < 0.001);
                assert!(sphere[i] - sphere[3] > lo[i]);
                assert!(sphere[i] + sphere[3] < hi[i]);
                assert!((sphere[3] / (hi[i] - lo[i]) - 0.494275).abs() < 1e-5);
            }
            assert_eq!(sphere[2], 25.);
        }
    }

    #[test]
    fn invalid_caster_radius_leaves_both_inputs_alone() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 0.];
        let original = (lo, hi, sphere);
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert_eq!((lo, hi, sphere), original);
    }
}
