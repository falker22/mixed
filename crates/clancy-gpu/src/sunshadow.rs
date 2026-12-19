//! Mixed: the GPU side of the sun's directional shadows, reimplemented
//! for host D3D12 from PengVIn 0.3.0's directional shadows
//! (`crates/pengvin-gpu/src/d3d12x/c2.rs`, `c2_draw.rs` and
//! `crates/pengvin-shader/src/spirv/c2.rs`, lobomfz/PengVIn,
//! GPL-3.0-or-later, commit 9293224). The game's side (the sizing and
//! fit hooks, `clancy_hle::sun_shadows`) is not here; this module reads
//! the same preset and publishes the same state for it
//! ([`configure`], [`set_sun_fit`]).
//!
//! The preset is `MIXED_SUN_SHADOWS` (else `CLANCY_SUN_SHADOWS`), off
//! by default: `mixed` asks the game for a 4096-wide atlas of four
//! cascade tiles and the GPU side leaves it as it is; `ultra` also
//! renders the third cascade (C2, the tile at y 8192) into a private
//! 8192x8192 depth target of ours and publishes it back into the atlas
//! tile (nearest, as PengVIn's compatibility blit) before anything
//! reads the atlas, so every reader the title has keeps working on the
//! atlas it knows. `+long` is the game side's outer fit; here it only
//! arms the program recognition below.
//!
//! What is not done, declared: PengVIn's shader-side rewrites (the
//! mask, caster and resolve programs sampling the private tile
//! directly, with the fit words in push constants) have no channel in
//! this tree's DXIL translator yet — there is no root-constant block a
//! translated program reads besides its user data, and no site-rewrite
//! hook in the lowering for these programs. The programs are
//! recognised ([`classify`], by the same FNV-1a of the console code
//! PengVIn keys on) and said in the log, so a run proves the
//! identification on this tree; until the translator grows the
//! channel, the resolve reads the published atlas tile, which is the
//! fallback PengVIn itself uses when its descriptor does not match.
//! The private target is therefore a supersampled C2, not yet a
//! directly sampled one.
//!
//! Every failure falls back to the atlas: no private target (the
//! device refused it, an unknown depth format, a viewport or scissor
//! that is not exactly the cascade tile) leaves the title's draws
//! where the title put them, and is said once in the log. The declared
//! cost is logged with the preset: the private target's VRAM and the
//! publish pass's traffic with its estimated milliseconds at an
//! assumed bandwidth, labelled an estimate; the counts of redirected
//! draws, mirrored clears and publishes are logged as they grow.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use crate::host::{HostList, host};
use crate::object::This;

/// The atlas tile's width the game is asked for, both enhanced
/// presets: the atlas is this wide and four tiles tall (the game
/// side's `ATLAS_TILE`).
pub const ATLAS_TILE: u32 = 4096;
/// The cascade the private target sharpens in `ultra` (C2), its tile
/// index in the atlas.
const PRIVATE_SLOT: u32 = 2;
/// The private target's side in `ultra`: twice the tile.
const PRIVATE_SIDE: u32 = 2 * ATLAS_TILE;
/// Legacy states of the private target, which is ours alone.
const DEPTH_WRITE: u32 = 0x10;
const PIXEL_SHADER_RESOURCE: u32 = 0x80;
/// The enhanced-barrier layout of a depth texture being written
/// (`crate::barriers`' LAYOUT_DEPTH_STENCIL_WRITE).
const LAYOUT_DEPTH_WRITE: u32 = 4;

/// Which sun shadow maps a preset asks for (the game side's `Maps`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maps {
    /// The title's own maps; nothing here runs.
    #[default]
    Native,
    /// The enlarged atlas, left as the game renders it.
    Mixed,
    /// The enlarged atlas, its C2 sharpened on the GPU side.
    Ultra,
}

impl Maps {
    /// The preset's name for the log.
    pub const fn label(self) -> &'static str {
        match self {
            Maps::Native => "native",
            Maps::Mixed => "mixed4096",
            Maps::Ultra => "ultra8192",
        }
    }

    /// The side the GPU side works at for this preset: 4096 for
    /// Mixed, 8192 for Ultra, 0 for the title's own.
    pub const fn side(self) -> u32 {
        match self {
            Maps::Native => 0,
            Maps::Mixed => ATLAS_TILE,
            Maps::Ultra => PRIVATE_SIDE,
        }
    }
}

/// A sun shadow preset: the maps, and whether the outer cascade
/// reaches farther (the game side's `Preset`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preset {
    pub maps: Maps,
    pub long: bool,
}

impl Preset {
    /// The preset's name for the log, `ultra8192+long`.
    pub fn label(self) -> String {
        if self.long {
            format!("{}+long", self.maps.label())
        } else {
            self.maps.label().to_owned()
        }
    }
}

/// The preset a `MIXED_SUN_SHADOWS` value asks for; `None` is a value
/// none of the spellings cover (off, and said in the log). The same
/// spellings the game side takes.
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
            "ultra" | "ultra8192" | "8192" => preset.maps = Maps::Ultra,
            "long" | "longo" | "longas" => preset.long = true,
            _ => return None,
        }
        named = true;
    }
    named.then_some(preset)
}

static PRESET: OnceLock<Preset> = OnceLock::new();

/// The preset in force, read once: [`configure`]'s if it came first,
/// else `MIXED_SUN_SHADOWS`, else `CLANCY_SUN_SHADOWS`, else off.
pub fn preset() -> Preset {
    *PRESET.get_or_init(|| {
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
        let preset = match asked {
            None => Preset::default(),
            Some((name, value)) => parse_preset(&value).unwrap_or_else(|| {
                tracing::warn!(
                    "sun shadows (GPU): {name}={value} is no preset (off, mixed, ultra, each optionally +long): off"
                );
                Preset::default()
            }),
        };
        declare(preset);
        preset
    })
}

/// Asks for a preset from the game side instead of the environment.
/// Only the first ask counts, and only before [`preset`] has read it;
/// the environment hands the same value over either way, so a late
/// ask that agrees changes nothing. Returns whether it is in force.
pub fn configure(preset: Preset) -> bool {
    if PRESET.set(preset).is_ok() {
        declare(preset);
        true
    } else {
        PRESET.get() == Some(&preset)
    }
}

/// The declared cost, said once with the preset: the private
/// target's VRAM and the publish pass's traffic, its milliseconds an
/// estimate at an assumed bandwidth, not a measurement.
fn declare(preset: Preset) {
    if preset.maps == Maps::Native && !preset.long {
        return;
    }
    // The private target in the atlas's own depth family: four bytes
    // a texel for the 24-bit stand-in the host holds the console's
    // 16-bit depth in (two if the atlas ever is D16 on the host).
    let vram_mib = u64::from(PRIVATE_SIDE) * u64::from(PRIVATE_SIDE) * 4 / (1 << 20);
    // The publish reads the private tile's depth plane and writes the
    // atlas tile: at the assumed 400 GB/s of a desktop card.
    let traffic_mib = (u64::from(PRIVATE_SIDE) * u64::from(PRIVATE_SIDE) * 4
        + u64::from(ATLAS_TILE) * u64::from(ATLAS_TILE) * 4)
        / (1 << 20);
    let estimate_ms = traffic_mib as f64 / (400.0 * 1024.0) * 1000.0;
    tracing::info!(
        preset = %preset.label(),
        "sun shadows (GPU): atlas {}x{}; declared private C2 target {}x{} = {vram_mib} MiB VRAM, publish traffic {traffic_mib} MiB, ~{estimate_ms:.2} ms estimated at an assumed 400 GB/s (not measured); fallback is the atlas tile",
        ATLAS_TILE,
        4 * ATLAS_TILE,
        PRIVATE_SIDE,
        PRIVATE_SIDE,
    );
}

/// One cascade fit's decisions, published by the game side: whether
/// the middle cascades were stretched and trimmed, and whether the
/// outer one reaches farther. Kept for the shader-side rewrites,
/// which have no channel yet (the module's head); said once when the
/// outer fit first arms, so a run shows the two halves met.
static FIT_MIDDLE: AtomicBool = AtomicBool::new(false);
static FIT_OUTER: AtomicBool = AtomicBool::new(false);

/// The game side's fit sink (`clancy_hle::sun_shadows::set_fit_sink`
/// takes this): a plain store, called on the title's cascade builder
/// thread.
pub fn set_sun_fit(middle: bool, outer: bool) {
    FIT_MIDDLE.store(middle, Ordering::Release);
    if outer && !FIT_OUTER.swap(true, Ordering::Release) {
        tracing::info!(
            "sun shadows (GPU): the outer fit is armed; the mask/caster/resolve rewrites have no translator channel yet, the resolve reads the published atlas (declared)"
        );
    }
    if !outer {
        FIT_OUTER.store(false, Ordering::Release);
    }
}

/// The last fit's decisions, as the resolve would undo them.
pub fn fit() -> (bool, bool) {
    (
        FIT_MIDDLE.load(Ordering::Acquire),
        FIT_OUTER.load(Ordering::Acquire),
    )
}

/// Whether the private C2 target is in play at all.
pub(crate) fn ultra() -> bool {
    preset().maps == Maps::Ultra
}

/// Whether any preset is on (the recognition below runs then).
pub(crate) fn on() -> bool {
    let preset = preset();
    preset.maps != Maps::Native || preset.long
}

// ---------------------------------------------------------------------
// The sun programs, recognised by the console code's FNV-1a, the key
// PengVIn's `program_id` is. The code is the program's GFX10 code as
// stored (`NativeProgram::code`, the same bytes in both trees: the
// mask and caster programs are compute, so no export patch touches
// them). Lengths are checked where PengVIn proves them; the mask
// programs are keyed by the hash alone there, and here.

/// A console program of the sun shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunProgram {
    /// The distant-mask classifiers of the resolve's first half.
    Mask,
    /// The four-region caster culling (tree batch, imposters).
    Caster,
    /// The resolve that samples the atlas.
    Resolve,
    /// The tile classifiers whose paired-pixel bit PengVIn clears.
    Classifier,
}

impl SunProgram {
    fn label(self) -> &'static str {
        match self {
            SunProgram::Mask => "mask",
            SunProgram::Caster => "caster",
            SunProgram::Resolve => "resolve",
            SunProgram::Classifier => "classifier",
        }
    }
}

/// The FNV-1a (32-bit) of a program's console code: PengVIn's
/// `program_id`.
pub fn program_id(code: &[u8]) -> u32 {
    code.iter().fold(0x811c_9dc5u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Which sun program `code` is, if it is one: the ids and lengths
/// PengVIn's `spirv/c2.rs` and `d3d12x/c2.rs` prove.
pub fn classify(code: &[u8]) -> Option<(SunProgram, u32)> {
    let id = program_id(code);
    let kind = match (code.len(), id) {
        // The caster culling: the tree batch and the imposters.
        (37_184, 0x0d9e_b586) | (17_088, 0x7e44_a88b) => SunProgram::Caster,
        // The resolves, by their proven lengths.
        (16_896, 0x9de7_f4ae)
        | (20_608, 0x8d12_8a5b)
        | (40_000, 0x4b86_febb)
        | (47_680, 0x795c_a349) => SunProgram::Resolve,
        // The tile classifiers.
        (9_152, 0x2f60_4610) | (14_528, 0x3ae2_6685) => SunProgram::Classifier,
        // The mask programs: hash alone in PengVIn, with the site
        // offsets its rewrite keys on as a floor for the length.
        (_, 0xaa03_42dc) if code.len() > 0x0650 => SunProgram::Mask,
        (_, 0x3c49_aa53) if code.len() > 0x066c => SunProgram::Mask,
        (_, 0x3f15_731f) if code.len() > 0x18e8 => SunProgram::Mask,
        _ => return None,
    };
    Some((kind, id))
}

/// A translated program's console code, noted: a sun program is said
/// once per id, so a run proves the identification on this tree (and
/// its absence, by the silence, would prove the opposite). Nothing is
/// rewritten yet (the module's head).
pub(crate) fn note_program(code: &[u8]) {
    if !on() {
        return;
    }
    let Some((kind, id)) = classify(code) else {
        return;
    };
    static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.contains(&id) {
        return;
    }
    seen.push(id);
    tracing::info!(
        program = format_args!("{id:08x}"),
        bytes = code.len(),
        "sun shadows (GPU): recognised the {} program; no shader rewrite yet (declared), the atlas fallback carries it",
        kind.label()
    );
}

// ---------------------------------------------------------------------
// The private C2 target and its publish pass.

/// The depth families the private target can mirror: the atlas's DSV
/// format, and the private texture's typeless format, DSV format and
/// SRV format. The private format is the atlas's own family, so the
/// caster pipelines (whose PSO names the atlas's depth format) draw
/// into it unchanged and the publish is exact.
fn family(dsv_format: u32) -> Option<(u32, u32, u32)> {
    Some(match dsv_format {
        // D24_UNORM_S8_UINT: R24G8_TYPELESS, read R24_UNORM_X8.
        45 => (44, 45, 46),
        // D32_FLOAT: R32_TYPELESS, read R32_FLOAT.
        40 => (39, 40, 41),
        // D16_UNORM: R16_TYPELESS, read R16_UNORM.
        55 => (53, 55, 56),
        _ => return None,
    })
}

/// One private target, for one atlas. Kept for the run, as PengVIn
/// keeps its maps: the atlas is the title's and outlives a frame.
struct Private {
    /// The atlas host texture it publishes into, by address: the key.
    atlas: usize,
    texture: ID3D12Resource,
    /// Its DSV, in a heap of its own (one descriptor).
    _dsv_heap: ID3D12DescriptorHeap,
    dsv: D3D12_CPU_DESCRIPTOR_HANDLE,
    /// The SRV format its depth plane is read as at publish.
    srv_format: u32,
    /// The legacy state the last list left it in. Lists that record
    /// the cascade are the title's own order; a second list recording
    /// the same cascade at the same time would race this, as it would
    /// the atlas itself.
    state: u32,
    /// Draws redirected into it since the last publish.
    dirty: bool,
}

// SAFETY: D3D12 objects are free-threaded; the state beside them is
// only touched under `PRIVATES`' lock.
unsafe impl Send for Private {}

static PRIVATES: Mutex<Vec<Private>> = Mutex::new(Vec::new());
static FAILED: AtomicBool = AtomicBool::new(false);
static REDIRECTED: AtomicU64 = AtomicU64::new(0);
static CLEARED: AtomicU64 = AtomicU64::new(0);
static PUBLISHED: AtomicU64 = AtomicU64::new(0);

/// The private target for `atlas` (its host texture's address),
/// made on first use; `None` is the fallback: the atlas tile, said
/// once.
fn private(atlas: usize, atlas_format: u32) -> Option<usize> {
    let mut privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = privates.iter().position(|p| p.atlas == atlas) {
        return Some(at);
    }
    if FAILED.load(Ordering::Relaxed) || privates.len() >= 2 {
        return None;
    }
    match make_private(atlas, atlas_format) {
        Some(made) => {
            privates.push(made);
            Some(privates.len() - 1)
        }
        None => {
            FAILED.store(true, Ordering::Relaxed);
            tracing::warn!(
                "sun shadows (GPU): no private C2 depth target, using the atlas tile (said once)"
            );
            None
        }
    }
}

fn make_private(atlas: usize, atlas_format: u32) -> Option<Private> {
    let host = host()?;
    let (typeless, dsv_format, srv_format) = family(atlas_format)?;
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Alignment: 0,
        Width: u64::from(PRIVATE_SIDE),
        Height: PRIVATE_SIDE,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT(typeless as i32),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL,
    };
    let clear = D3D12_CLEAR_VALUE {
        Format: DXGI_FORMAT(dsv_format as i32),
        Anonymous: D3D12_CLEAR_VALUE_0 {
            DepthStencil: D3D12_DEPTH_STENCIL_VALUE {
                Depth: 1.0,
                Stencil: 0,
            },
        },
    };
    let mut texture: Option<ID3D12Resource> = None;
    // SAFETY: plain creation; the out pointer is ours.
    let made = unsafe {
        host.device.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATES(DEPTH_WRITE as i32),
            Some(&clear),
            &mut texture,
        )
    };
    if let Err(e) = made {
        tracing::warn!(error = %e, atlas_format, "sun shadows (GPU): the device refused the private C2 target");
        return None;
    }
    let texture = texture?;
    crate::host::name(&texture, || {
        format!("sun shadows private C2 {PRIVATE_SIDE}x{PRIVATE_SIDE} f{dsv_format}")
    });
    // SAFETY: plain heap creation and view creation on a live texture.
    let (dsv_heap, dsv) = unsafe {
        let dsv_heap: ID3D12DescriptorHeap = host
            .device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_DSV,
                NumDescriptors: 1,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                NodeMask: 0,
            })
            .ok()?;
        let dsv = dsv_heap.GetCPUDescriptorHandleForHeapStart();
        let view = D3D12_DEPTH_STENCIL_VIEW_DESC {
            Format: DXGI_FORMAT(dsv_format as i32),
            ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
            Flags: D3D12_DSV_FLAG_NONE,
            Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_DSV { MipSlice: 0 },
            },
        };
        host.device
            .CreateDepthStencilView(&texture, Some(&view), dsv);
        (dsv_heap, dsv)
    };
    let bytes = u64::from(PRIVATE_SIDE) * u64::from(PRIVATE_SIDE) * 4;
    tracing::info!(
        side = PRIVATE_SIDE,
        format = dsv_format,
        "sun shadows (GPU): private C2 depth target made, {} MiB VRAM declared",
        bytes / (1 << 20)
    );
    Some(Private {
        atlas,
        texture,
        _dsv_heap: dsv_heap,
        dsv,
        srv_format,
        state: DEPTH_WRITE,
        dirty: false,
    })
}

/// The private target at `at` taken to legacy state `wanted` on
/// `list`, if it is not there. The caller holds no lock of ours.
fn private_to(list: &HostList, at: usize, wanted: u32) {
    let barrier = {
        let mut privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(p) = privates.get_mut(at) else {
            return;
        };
        if p.state == wanted {
            return;
        }
        let barrier = crate::host::transition(
            &p.texture,
            D3D12_RESOURCE_STATES(p.state as i32),
            D3D12_RESOURCE_STATES(wanted as i32),
        );
        p.state = wanted;
        barrier
    };
    // SAFETY: an open list; the private target lives for the run.
    unsafe { list.list.ResourceBarrier(&[barrier]) };
}

/// The cascade tile a viewport covers exactly, if it covers one:
/// the whole tile, either way up (a negative height is the console's
/// flip, which PengVIn's Vulkan viewport carries).
fn cascade_slot(viewport: &D3D12_VIEWPORT) -> Option<u32> {
    let tile = ATLAS_TILE as f32;
    if viewport.TopLeftX != 0.0 || viewport.Width != tile {
        return None;
    }
    if viewport.Height == tile && (viewport.TopLeftY / tile).fract() == 0.0 {
        let slot = (viewport.TopLeftY / tile) as u32;
        (slot < 4).then_some(slot)
    } else if viewport.Height == -tile && (viewport.TopLeftY / tile).fract() == 0.0 {
        let slot = (viewport.TopLeftY / tile) as u32;
        (1..=4).contains(&slot).then_some(slot - 1)
    } else {
        None
    }
}

/// A rectangle of the atlas in the private target's coordinates:
/// intersected with the C2 tile first, then scaled outward, as
/// PengVIn's `c2_rect`. `None` where it misses the tile.
fn private_rect(rect: RECT) -> Option<RECT> {
    let tile = ATLAS_TILE as i32;
    let y0 = PRIVATE_SLOT as i32 * tile;
    let axis = |lo: i32, hi: i32, start: i32| {
        let lo = lo.max(start);
        let hi = hi.min(start + tile);
        if hi <= lo {
            return None;
        }
        let scale = PRIVATE_SIDE / ATLAS_TILE;
        Some(((lo - start) * scale as i32, (hi - start) * scale as i32))
    };
    let (left, right) = axis(rect.left, rect.right, 0)?;
    let (top, bottom) = axis(rect.top, rect.bottom, y0)?;
    Some(RECT {
        left,
        top,
        right,
        bottom,
    })
}

/// One list's redirected cascade pass: what the host list was given
/// in place of the title's targets, viewport and scissor, until the
/// publish puts the title's back.
pub(crate) struct Pass {
    /// The private target's index in `PRIVATES`.
    at: usize,
    /// The atlas host copy, for the publish's bracket.
    atlas: Arc<crate::resource::HostTexture>,
    /// The atlas's DSV format, the publish pipeline's.
    atlas_format: u32,
    /// The title viewport and scissor the pass was entered under:
    /// while they stand, the host list already holds the scaled ones.
    viewport: D3D12_VIEWPORT,
    scissor: RECT,
    /// The host list holds the scaled state now (not after a cut, a
    /// foreign pass, or the title setting its own again).
    applied: bool,
}

impl Pass {
    /// The host list no longer holds the scaled state.
    pub(crate) fn unapplied(&mut self) {
        self.applied = false;
    }
}

/// Whether the bound targets are the sun atlas with the C2 tile
/// under the viewport and scissor: no colour targets, one viewport
/// covering exactly the C2 tile, one scissor inside it, and a depth
/// texture of the atlas's shape. The atlas copy and its DSV format.
fn cascade(
    targets: usize,
    depth: This,
    depth_desc: Option<&D3D12_DEPTH_STENCIL_VIEW_DESC>,
    viewports: &[D3D12_VIEWPORT],
    scissors: &[RECT],
) -> Option<(Arc<crate::resource::HostTexture>, u32)> {
    if targets != 0 {
        return None;
    }
    let [viewport] = viewports else {
        return None;
    };
    if cascade_slot(viewport) != Some(PRIVATE_SLOT) {
        return None;
    }
    let [scissor] = scissors else {
        return None;
    };
    private_rect(*scissor)?;
    let atlas = crate::resource::host_copy(depth)?;
    // SAFETY: a live host texture.
    let desc = unsafe { atlas.texture.GetDesc() };
    if desc.Width != u64::from(ATLAS_TILE)
        || desc.Height != 4 * ATLAS_TILE
        || desc.MipLevels != 1
        || desc.DepthOrArraySize != 1
        || desc.SampleDesc.Count != 1
    {
        return None;
    }
    // The DSV format the caster pipelines name: the view's, else the
    // texture's own where it is typed.
    let format = depth_desc.map_or(desc.Format.0 as u32, |d| d.Format.0 as u32);
    family(format)?;
    Some((atlas, format))
}

/// Whether a draw about to be recorded is a C2 cascade draw the
/// private target takes: the caller publishes an open pass before
/// binding anything else where this is false, and calls [`enter`]
/// after its bind where it is true.
pub(crate) fn is_cascade(
    targets: usize,
    depth: This,
    depth_desc: Option<&D3D12_DEPTH_STENCIL_VIEW_DESC>,
    viewports: &[D3D12_VIEWPORT],
    scissors: &[RECT],
) -> bool {
    ultra() && cascade(targets, depth, depth_desc, viewports, scissors).is_some()
}

/// Whether an open pass stands under this viewport and scissor on
/// this atlas: the host list already holds the scaled state.
pub(crate) fn standing(
    pass: &Option<Pass>,
    depth: This,
    viewports: &[D3D12_VIEWPORT],
    scissors: &[RECT],
) -> bool {
    let (Some(pass), [viewport], [scissor]) = (pass, viewports, scissors) else {
        return false;
    };
    pass.applied
        && crate::resource::host_copy(depth).is_some_and(|atlas| Arc::ptr_eq(&atlas, &pass.atlas))
        && pass.viewport.TopLeftY.to_bits() == viewport.TopLeftY.to_bits()
        && pass.viewport.Height.to_bits() == viewport.Height.to_bits()
        && pass.scissor == *scissor
}

/// A C2 cascade draw is about to be recorded, its pipeline bound:
/// the host list is given the private target with the scaled
/// viewport and scissor. The title's own state stays what
/// `draw::State` holds, and is put back at the publish. False is
/// the fallback: the atlas tile, as the title set it.
pub(crate) fn enter(
    list: &HostList,
    pass: &mut Option<Pass>,
    targets: usize,
    depth: This,
    depth_desc: Option<&D3D12_DEPTH_STENCIL_VIEW_DESC>,
    viewports: &[D3D12_VIEWPORT],
    scissors: &[RECT],
) -> bool {
    if standing(pass, depth, viewports, scissors) {
        let at = pass.as_ref().expect("standing").at;
        mark_dirty(at);
        return true;
    }
    if let Some(open) = pass.as_mut() {
        // The same pass, its scaled state overwritten since (a cut,
        // a foreign pass, the title setting its own viewport again):
        // put the scaled state back and draw on. Another pass than
        // this draw's was published by the caller before the bind;
        // one still open here that is not this draw's falls back to
        // the atlas and publishes at its next chance.
        let same = crate::resource::host_copy(depth)
            .is_some_and(|atlas| Arc::ptr_eq(&atlas, &open.atlas))
            && viewports.len() == 1
            && scissors.len() == 1
            && open.viewport.TopLeftY.to_bits() == viewports[0].TopLeftY.to_bits()
            && open.viewport.Height.to_bits() == viewports[0].Height.to_bits()
            && open.scissor == scissors[0];
        if !same {
            return false;
        }
        let at = open.at;
        apply_scaled(list, at, &open.viewport, open.scissor);
        open.applied = true;
        mark_dirty(at);
        return true;
    }
    let Some((atlas, format)) = cascade(targets, depth, depth_desc, viewports, scissors) else {
        return false;
    };
    let key = Arc::as_ptr(&atlas) as usize;
    let Some(at) = private(key, format) else {
        return false;
    };
    let viewport = viewports[0];
    let scissor = scissors[0];
    apply_scaled(list, at, &viewport, scissor);
    *pass = Some(Pass {
        at,
        atlas,
        atlas_format: format,
        viewport,
        scissor,
        applied: true,
    });
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        tracing::info!(
            "sun shadows (GPU): C2 cascade draws redirected to the private {}x{} target",
            PRIVATE_SIDE,
            PRIVATE_SIDE
        )
    });
    mark_dirty(at);
    true
}

/// The private target bound with the scaled viewport and scissor.
fn apply_scaled(list: &HostList, at: usize, viewport: &D3D12_VIEWPORT, scissor: RECT) {
    private_to(list, at, DEPTH_WRITE);
    let dsv = {
        let privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
        privates[at].dsv
    };
    let side = PRIVATE_SIDE as f32;
    let scaled_viewport = D3D12_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: if viewport.Height < 0.0 { side } else { 0.0 },
        Width: side,
        Height: if viewport.Height < 0.0 { -side } else { side },
        MinDepth: viewport.MinDepth,
        MaxDepth: viewport.MaxDepth,
    };
    let scaled_scissor = private_rect(scissor).expect("checked in cascade");
    // SAFETY: an open list; the private DSV lives for the run.
    unsafe {
        list.list.OMSetRenderTargets(0, None, false, Some(&dsv));
        list.list.RSSetViewports(&[scaled_viewport]);
        list.list.RSSetScissorRects(&[scaled_scissor]);
    }
}

fn mark_dirty(at: usize) {
    {
        let mut privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
        privates[at].dirty = true;
    }
    let n = REDIRECTED.fetch_add(1, Ordering::Relaxed) + 1;
    if n.is_power_of_two() && n >= 1024 {
        tracing::info!(
            redirected = n,
            published = PUBLISHED.load(Ordering::Relaxed),
            cleared = CLEARED.load(Ordering::Relaxed),
            "sun shadows (GPU): counts so far"
        );
    }
}

/// The title cleared a depth view: if it is the atlas, the same
/// clear (its C2 tile's part, scaled) is recorded into the private
/// target too, so the private tile starts where the atlas tile
/// starts. The atlas clear itself is the title's and stands.
pub(crate) fn clear_mirror(
    list: &HostList,
    depth: This,
    planes: i32,
    depth_value: f32,
    stencil: u8,
    rects: Option<&[RECT]>,
) {
    if !ultra() || planes & 1 == 0 {
        return;
    }
    let Some(atlas) = crate::resource::host_copy(depth) else {
        return;
    };
    // SAFETY: a live host texture.
    let desc = unsafe { atlas.texture.GetDesc() };
    if desc.Width != u64::from(ATLAS_TILE) || desc.Height != 4 * ATLAS_TILE {
        return;
    }
    let format = desc.Format.0 as u32;
    let format = if family(format).is_some() {
        format
    } else {
        // A typeless atlas: its family by the typeless format.
        match format {
            44 => 45,
            39 => 40,
            53 => 55,
            _ => return,
        }
    };
    let key = Arc::as_ptr(&atlas) as usize;
    let Some(at) = private(key, format) else {
        return;
    };
    let scaled: Vec<RECT> = match rects {
        None => vec![RECT {
            left: 0,
            top: 0,
            right: PRIVATE_SIDE as i32,
            bottom: PRIVATE_SIDE as i32,
        }],
        Some(rects) => rects.iter().filter_map(|&r| private_rect(r)).collect(),
    };
    if scaled.is_empty() {
        return;
    }
    private_to(list, at, DEPTH_WRITE);
    let dsv = {
        let privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
        privates[at].dsv
    };
    // SAFETY: an open list; the private DSV lives for the run. Depth
    // only: the stencil plane of the private target is the casters',
    // and the publish writes no stencil into the atlas (declared).
    unsafe {
        list.list.ClearDepthStencilView(
            dsv,
            D3D12_CLEAR_FLAGS(1),
            depth_value,
            stencil,
            Some(&scaled),
        )
    };
    CLEARED.fetch_add(1, Ordering::Relaxed);
}

/// The publish pass: the private tile drawn into the atlas's C2
/// tile, nearest, its pixel shader writing the sampled depth as
/// `SV_Depth` with the test always (the plane pass's shape,
/// `crate::host::record_plane_pass`). The atlas is bracketed from
/// the layout this list has it in to DEPTH_STENCIL_WRITE and back,
/// where it is not already there; the caller restores the title's
/// targets, viewport and scissor and forgets its pipeline and heaps.
pub(crate) fn publish(list: &HostList, pass: &mut Option<Pass>) {
    let Some(pass) = pass.take() else {
        return;
    };
    let dirty = {
        let mut privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
        let dirty = privates[pass.at].dirty;
        privates[pass.at].dirty = false;
        dirty
    };
    if !dirty {
        return;
    }
    let Some(host) = host() else {
        return;
    };
    let Some(publish) = publish_pass() else {
        tracing::warn!(
            "sun shadows (GPU): no publish pipeline, the atlas tile keeps what the title drew (said once)"
        );
        return;
    };
    let Some((root, pipeline)) = publish.pipeline(pass.atlas_format) else {
        return;
    };
    // The atlas's layout where this list stands: the cascade's own
    // depth-write where the title has not barriered it away yet, the
    // read layout where it has (a resolve dispatch publishes).
    let layout = list.layout_of_now(&pass.atlas, 0);
    let bracket = layout
        .filter(|&l| l != LAYOUT_DEPTH_WRITE)
        .map(|l| crate::barriers::depth_written_from(&pass.atlas, l));
    crate::query::outside(list, || {
        if let Some([write, _]) = &bracket {
            crate::barriers::record_textures(&list.list, &[*write]);
        }
        private_to(list, pass.at, PIXEL_SHADER_RESOURCE);
        let (texture, srv_format) = {
            let privates = PRIVATES.lock().unwrap_or_else(|e| e.into_inner());
            (
                privates[pass.at].texture.clone(),
                privates[pass.at].srv_format,
            )
        };
        let slot = publish.next.fetch_add(1, Ordering::Relaxed) % PUBLISH_VIEWS;
        let view = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT(srv_format as i32),
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MostDetailedMip: 0,
                    MipLevels: 1,
                    PlaneSlice: 0,
                    ResourceMinLODClamp: 0.0,
                },
            },
        };
        let cpu = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: publish.cpu + slot as usize * publish.step as usize,
        };
        let gpu = D3D12_GPU_DESCRIPTOR_HANDLE {
            ptr: publish.gpu + u64::from(slot) * u64::from(publish.step),
        };
        let tile = ATLAS_TILE as f32;
        let viewport = D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: PRIVATE_SLOT as f32 * tile,
            Width: tile,
            Height: tile,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let scissor = RECT {
            left: 0,
            top: (PRIVATE_SLOT * ATLAS_TILE) as i32,
            right: ATLAS_TILE as i32,
            bottom: ((PRIVATE_SLOT + 1) * ATLAS_TILE) as i32,
        };
        // The atlas's own DSV, in the format its casters name: the
        // whole atlas, the viewport naming the tile.
        let atlas_view = D3D12_DEPTH_STENCIL_VIEW_DESC {
            Format: DXGI_FORMAT(pass.atlas_format as i32),
            ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
            Flags: D3D12_DSV_FLAG_NONE,
            Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_DSV { MipSlice: 0 },
            },
        };
        let atlas_dsv = host.dsv(&pass.atlas.texture, Some(&atlas_view));
        // SAFETY: an open list; the pass's heap, root signature and
        // pipeline live for the process, the private target and the
        // atlas for the run and the title's hold.
        unsafe {
            host.device
                .CreateShaderResourceView(&texture, Some(&view), cpu);
            list.list.SetDescriptorHeaps(&[Some(publish.views.clone())]);
            list.list.SetGraphicsRootSignature(&root);
            list.list.SetPipelineState(&pipeline);
            list.list.IASetPrimitiveTopology(
                windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4),
            );
            list.list
                .OMSetRenderTargets(0, None, false, Some(&atlas_dsv));
            list.list.RSSetViewports(&[viewport]);
            list.list.RSSetScissorRects(&[scissor]);
            list.list.SetGraphicsRootDescriptorTable(0, gpu);
            // Scale and the tile's origin: the source texel of an
            // atlas pixel, nearest.
            let scale = PRIVATE_SIDE as f32 / tile;
            let constants = [scale, 0.0, PRIVATE_SLOT as f32 * tile, 0.0];
            list.list
                .SetGraphicsRoot32BitConstants(1, 4, constants.as_ptr().cast(), 0);
            list.list.DrawInstanced(3, 1, 0, 0);
        }
        private_to(list, pass.at, DEPTH_WRITE);
        if let Some([_, back]) = &bracket {
            crate::barriers::record_textures(&list.list, &[*back]);
        }
    });
    let n = PUBLISHED.fetch_add(1, Ordering::Relaxed) + 1;
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| {
        tracing::info!("sun shadows (GPU): private C2 published into the atlas tile (nearest)")
    });
    let _ = n;
}

/// Views of private targets the publish reads, in a heap of ours
/// used as a ring, as the plane pass's.
const PUBLISH_VIEWS: u32 = 256;

const PUBLISH_CORNERS: &str = r#"
float4 corner(uint i : SV_VertexID) : SV_Position {
    return float4(float(i & 1) * 4.0 - 1.0, float(i >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
"#;
const PUBLISH_DEPTH: &str = r#"
Texture2D<float> tile : register(t0);
cbuffer SunPublish : register(b0) { float4 scale_origin; }
float publish(float4 p : SV_Position) : SV_Depth {
    float2 local = p.xy - scale_origin.yz;
    int2 at = int2(floor((local + 0.5) * scale_origin.x));
    return tile.Load(int3(at, 0));
}
"#;

/// What the publish draws with: the heap of its views, and per atlas
/// depth format the root signature and pipeline.
struct PublishPass {
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
    made: Mutex<Vec<(u32, Option<(ID3D12RootSignature, ID3D12PipelineState)>)>>,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for PublishPass {}
unsafe impl Sync for PublishPass {}

fn publish_pass() -> Option<&'static PublishPass> {
    static PASS: OnceLock<Option<PublishPass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = host()?;
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: plain heap creation and queries.
        unsafe {
            let views: ID3D12DescriptorHeap = host
                .device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: PUBLISH_VIEWS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .ok()?;
            Some(PublishPass {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: host.device.GetDescriptorHandleIncrementSize(kind),
                views,
                next: AtomicU32::new(0),
                made: Mutex::default(),
            })
        }
    })
    .as_ref()
}

impl PublishPass {
    fn pipeline(&self, format: u32) -> Option<(ID3D12RootSignature, ID3D12PipelineState)> {
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, pipeline)) = made.iter().find(|m| m.0 == format) {
            return pipeline.clone();
        }
        let pipeline = match Self::make(format) {
            Ok(pipeline) => Some(pipeline),
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    format,
                    "sun shadows (GPU): no publish pipeline for this depth format; the atlas tile stands"
                );
                None
            }
        };
        made.push((format, pipeline.clone()));
        pipeline
    }

    fn make(format: u32) -> windows::core::Result<(ID3D12RootSignature, ID3D12PipelineState)> {
        use windows::core::s;
        let device = &host().ok_or_else(windows::core::Error::empty)?.device;
        let vs = crate::host::compile(PUBLISH_CORNERS, s!("corner"), s!("vs_5_1"))?;
        let ps = crate::host::compile(PUBLISH_DEPTH, s!("publish"), s!("ps_5_1"))?;
        let code = |bytes: &[u8]| D3D12_SHADER_BYTECODE {
            pShaderBytecode: bytes.as_ptr().cast(),
            BytecodeLength: bytes.len(),
        };
        // SAFETY: `range` lives through serialization inside
        // `root_signature_from_params`; the PSO points at live data.
        unsafe {
            let range = D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 1,
                BaseShaderRegister: 0,
                RegisterSpace: 0,
                OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
            };
            let params = [
                D3D12_ROOT_PARAMETER {
                    ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                    Anonymous: D3D12_ROOT_PARAMETER_0 {
                        DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                            NumDescriptorRanges: 1,
                            pDescriptorRanges: &range,
                        },
                    },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
                },
                D3D12_ROOT_PARAMETER {
                    ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                    Anonymous: D3D12_ROOT_PARAMETER_0 {
                        Constants: D3D12_ROOT_CONSTANTS {
                            ShaderRegister: 0,
                            RegisterSpace: 0,
                            Num32BitValues: 4,
                        },
                    },
                    ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
                },
            ];
            let root = crate::host::root_signature_from_params(device, &params)?;
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                VS: code(&vs[..]),
                PS: code(&ps[..]),
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                // Every texel of the tile is written; stencil stays
                // off, so the atlas's stencil plane is untouched.
                DepthStencilState: D3D12_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthWriteMask: D3D12_DEPTH_WRITE_MASK_ALL,
                    DepthFunc: D3D12_COMPARISON_FUNC_ALWAYS,
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                DSVFormat: DXGI_FORMAT(format as i32),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                ..Default::default()
            };
            let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&desc)?;
            Ok((root, pipeline))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_parse_as_the_game_side_takes_them() {
        assert_eq!(parse_preset(""), None);
        assert_eq!(parse_preset("off"), Some(Preset::default()));
        assert_eq!(
            parse_preset("mixed"),
            Some(Preset {
                maps: Maps::Mixed,
                long: false
            })
        );
        assert_eq!(
            parse_preset("1"),
            Some(Preset {
                maps: Maps::Mixed,
                long: false
            })
        );
        assert_eq!(
            parse_preset("ultra+long"),
            Some(Preset {
                maps: Maps::Ultra,
                long: true
            })
        );
        assert_eq!(
            parse_preset("long"),
            Some(Preset {
                maps: Maps::Native,
                long: true
            })
        );
        assert_eq!(parse_preset("banana"), None);
        assert_eq!(Maps::Ultra.side(), 8192);
        assert_eq!(Maps::Mixed.side(), 4096);
    }

    #[test]
    fn program_ids_are_pengvins_fnv() {
        // FNV-1a of no bytes is the offset basis; of one zero byte,
        // the basis folded once.
        assert_eq!(program_id(&[]), 0x811c_9dc5);
        assert_eq!(program_id(&[0]), 0x050c_5d1f);
        // No sun program is all zeroes, whatever its length.
        for len in [
            9_152, 14_528, 16_896, 17_088, 20_608, 37_184, 40_000, 47_680,
        ] {
            assert_eq!(classify(&vec![0; len]), None);
        }
    }

    #[test]
    fn cascade_viewports_name_their_tile_either_way_up() {
        let vp = |y: f32, h: f32| D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: y,
            Width: 4096.0,
            Height: h,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        assert_eq!(cascade_slot(&vp(0.0, 4096.0)), Some(0));
        assert_eq!(cascade_slot(&vp(8192.0, 4096.0)), Some(2));
        assert_eq!(cascade_slot(&vp(12288.0, -4096.0)), Some(2));
        assert_eq!(cascade_slot(&vp(4096.0, -4096.0)), Some(0));
        assert_eq!(cascade_slot(&vp(0.0, -4096.0)), None);
        assert_eq!(cascade_slot(&vp(16384.0, 4096.0)), None);
        assert_eq!(cascade_slot(&vp(8192.0, 2048.0)), None);
    }

    #[test]
    fn private_rects_intersect_the_c2_tile_then_scale() {
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        // The whole atlas clears the whole private tile.
        assert_eq!(
            private_rect(rect(0, 0, 4096, 16384)),
            Some(rect(0, 0, 8192, 8192))
        );
        // The C2 tile alone, and a part of it.
        assert_eq!(
            private_rect(rect(0, 8192, 4096, 12288)),
            Some(rect(0, 0, 8192, 8192))
        );
        assert_eq!(
            private_rect(rect(10, 8202, 20, 8212)),
            Some(rect(20, 20, 40, 40))
        );
        // Neighbouring tiles miss it; a straddle is cut to the tile.
        assert_eq!(private_rect(rect(0, 4096, 4096, 8192)), None);
        assert_eq!(private_rect(rect(0, 12288, 4096, 16384)), None);
        assert_eq!(
            private_rect(rect(0, 12280, 4096, 12296)),
            Some(rect(0, 8176, 8192, 8192))
        );
    }

    #[test]
    fn depth_families_mirror_the_atlas() {
        assert_eq!(family(45), Some((44, 45, 46)));
        assert_eq!(family(40), Some((39, 40, 41)));
        assert_eq!(family(55), Some((53, 55, 56)));
        assert_eq!(family(44), None);
        assert_eq!(family(0), None);
    }
}
