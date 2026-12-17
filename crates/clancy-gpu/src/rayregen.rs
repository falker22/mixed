//! Mixed (from vodka-rdna #208): AMD FSR Ray Regeneration, the FidelityFX denoiser
//! (`amd_fidelityfx_denoiser_dx12.dll`, FSR SDK 2.4.0, Ray Regeneration 1.2.1), AMD's
//! counterpart of DLSS Ray Reconstruction ([`crate::dlssd`]).
//!
//! Asked for by `CLANCY_RAYREGEN=1`. The library sits beside the FidelityFX loader (in
//! `CLANCY_FSR_PATH`, else the `fsr` folder beside `clancy.exe`) and is reached through the
//! loader's five calls ([`crate::ffx`]); its descriptions are those of the SDK's
//! `denoisers/include/ffx_denoiser.h`.
//!
//! It runs on RDNA 4 (Radeon RX 9000) and later only: its programs are built on FP8 matrix
//! instructions (`wmma_fp8`). Elsewhere the loader does not list it and a context's creation
//! answers "no provider". [`prepare`] makes one small context to learn whether this device is
//! one it runs on, destroys it, and says so in one line.
//!
//! Unlike Ray Reconstruction it neither upscales nor takes the composed colour: it denoises
//! each lighting signal (the title's ray-traced reflections) at render resolution, before the
//! title composes it. Wiring it into the title's reflection chain is not done yet: until then
//! nothing is denoised.

use std::ffi::c_void;
use std::sync::OnceLock;

use crate::ffx::{self, Header, Library};

/// Description types (`ffx_denoiser.h`: `FFX_API_EFFECT_ID_DENOISER` is `0x0005_0000`).
pub const CREATE_DENOISER: u64 = 0x0005_0001;
pub const QUERY_DENOISER_GPU_MEMORY: u64 = 0x0005_0082;

/// `FFX_DENOISER_VERSION`: `(major << 22) | (minor << 12) | patch`, 1.2.1.
pub const VERSION: u32 = (1 << 22) | (2 << 12) | 1;

/// `FfxApiDenoiserSignalFlags`.
pub const SIGNAL_INDIRECT_SPECULAR: u32 = 1 << 5;

/// `ffxCreateContextDescDenoiser`.
#[repr(C)]
struct CreateDenoiser {
    header: Header,
    version: u32,
    max_render: [u32; 2],
    signal_flags: u32,
    checkerboard_signal_flags: u32,
    flags: u32,
}

/// `FfxApiEffectMemoryUsage`.
#[repr(C)]
#[derive(Default)]
struct MemoryUsage {
    total: u64,
    _aliasable: u64,
}

/// `ffxQueryDescDenoiserGetGPUMemoryUsage`.
#[repr(C)]
struct QueryGpuMemory {
    header: Header,
    device: *mut c_void,
    max_render: [u32; 2],
    signal_flags: u32,
    checkerboard_signal_flags: u32,
    flags: u32,
    usage: *mut MemoryUsage,
}

const _: () = {
    assert!(std::mem::size_of::<CreateDenoiser>() == 40);
    assert!(std::mem::offset_of!(CreateDenoiser, max_render) == 20);
    assert!(std::mem::offset_of!(CreateDenoiser, flags) == 36);
    assert!(std::mem::offset_of!(QueryGpuMemory, max_render) == 24);
    assert!(std::mem::offset_of!(QueryGpuMemory, usage) == 48);
    assert!(std::mem::size_of::<QueryGpuMemory>() == 56);
};

/// The denoiser's library, beside the FidelityFX loader.
const LIBRARY: &str = "amd_fidelityfx_denoiser_dx12.dll";
const NEEDS: &str = "FSR Ray Regeneration needs an AMD Radeon RX 9000 (RDNA 4) or later";

/// The probe's context size: as small as the runtime takes.
const PROBE_SIZE: [u32; 2] = [64, 64];

/// Whether Ray Regeneration is asked for (`CLANCY_RAYREGEN=1`).
pub fn asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var("CLANCY_RAYREGEN").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true")))
}

static PREPARED: OnceLock<Result<String, String>> = OnceLock::new();

/// Loads AMD's FidelityFX runtime ([`ffx::prepare`]) and finds whether it has a denoiser this
/// device runs: Ok, the line to print; Err, why not. Asked once.
pub fn prepare() -> Result<String, String> {
    PREPARED.get_or_init(probe).clone()
}

/// [`prepare`] answered Ok.
pub fn ready() -> bool {
    PREPARED.get().is_some_and(Result::is_ok)
}

/// Where the denoiser's library would be, if it is there.
fn library_file() -> Option<std::path::PathBuf> {
    let folder = std::env::var("CLANCY_FSR_PATH")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .map(|p| std::path::PathBuf::from(p.trim()))
        .or_else(|| std::env::current_exe().ok()?.parent().map(|d| d.join("fsr")))?;
    Some(folder.join(LIBRARY)).filter(|p| p.is_file())
}

fn probe() -> Result<String, String> {
    ffx::prepare(Library::Amd).map_err(|why| format!("AMD's FidelityFX runtime is not there: {why}"))?;
    let api = ffx::api(Library::Amd).ok_or("AMD's FidelityFX runtime is not loaded")?;
    // The loader lists a denoiser only where its library is and the device is one it runs on;
    // which of the two is missing is told by the file.
    let versions = ffx::versions(Library::Amd, CREATE_DENOISER);
    let Some((_, newest)) = versions.first() else {
        return Err(match library_file() {
            Some(_) => format!("{LIBRARY} does not run on this device; {NEEDS}"),
            None => format!("no {LIBRARY} beside the FidelityFX loader (the fsr folder or CLANCY_FSR_PATH)"),
        });
    };
    let mut backend = ffx::backend().ok_or("no host D3D12 device")?;
    let mut create = CreateDenoiser {
        header: Header::new(CREATE_DENOISER),
        version: VERSION,
        max_render: PROBE_SIZE,
        signal_flags: SIGNAL_INDIRECT_SPECULAR,
        checkerboard_signal_flags: 0,
        flags: 0,
    };
    create.header.next = &mut backend.header;
    let mut context: ffx::Context = std::ptr::null_mut();
    // SAFETY: a chain of descriptions of the SDK's layout (asserted above), alive for the
    // call; no allocator (the runtime's own).
    let made = unsafe { (api.create)(&mut context, &mut create.header, std::ptr::null()) };
    if made != ffx::OK || context.is_null() {
        return Err(format!("{newest} refused this device ({}); {NEEDS}", code_name(made)));
    }
    let provider = ffx::provider(Library::Amd, &mut context).unwrap_or_else(|| newest.clone());
    // SAFETY: the context made above, not used after.
    let destroyed = unsafe { (api.destroy)(&mut context, std::ptr::null()) };
    if destroyed != ffx::OK {
        tracing::warn!(code = destroyed, "FSR Ray Regeneration: the probe context was not destroyed");
    }
    let memory = match gpu_memory([2560, 1440]) {
        Some(bytes) => format!("; {} MiB at 2560x1440", bytes.div_ceil(1 << 20)),
        None => String::new(),
    };
    Ok(format!("{provider} runs on this device{memory} (reflections not wired yet: nothing is denoised)"))
}

/// The card memory a context of this render size would take, as the runtime expects it.
fn gpu_memory(max_render: [u32; 2]) -> Option<u64> {
    let api = ffx::api(Library::Amd)?;
    let backend = ffx::backend()?;
    let mut usage = MemoryUsage::default();
    let mut q = QueryGpuMemory {
        header: Header::new(QUERY_DENOISER_GPU_MEMORY),
        device: backend.device,
        max_render,
        signal_flags: SIGNAL_INDIRECT_SPECULAR,
        checkerboard_signal_flags: 0,
        flags: 0,
        usage: &mut usage,
    };
    // SAFETY: the query with no context, of the SDK's layout; it writes `usage`.
    (unsafe { (api.query)(std::ptr::null_mut(), &mut q.header) } == ffx::OK).then_some(usage.total)
}

/// `FfxApiReturnCodes` by name.
fn code_name(code: u32) -> String {
    match code {
        ffx::OK => "ok".to_owned(),
        ffx::ERROR => "error".to_owned(),
        ffx::UNKNOWN_DESCTYPE => "unknown description type".to_owned(),
        3 => "runtime error".to_owned(),
        4 => "no provider".to_owned(),
        ffx::PARAMETER => "bad parameter".to_owned(),
        other => format!("code {other}"),
    }
}

// ---------------------------------------------------------------------------
// The dispatch (step 3): the descriptions of `ffx_denoiser.h` (FidelityFX SDK, Kits/FidelityFX/
// denoisers/include), for when the title's reflection signal is known (step 2). Inputs it takes:
// signed linear depth (R); motion vectors (RG: previous UV - current UV, B: linear depth delta);
// normals (RG octahedral, B linear roughness, A material type); specular albedo (sqrt-encoded
// unless `DISPATCH_NON_ENCODED_ALBEDO`); the signal (RGB radiance, A ray hit distance) and its
// output; the row-major view and unjittered projection matrices, jitter in pixels, the camera's
// move since the last frame, the render size and a frame index that goes up by one.

/// `FFX_API_DISPATCH_DESC_TYPE_DENOISER` and `..._INDIRECT_SPECULAR`.
pub const DISPATCH_DENOISER: u64 = 0x0005_0041;
pub const DISPATCH_INDIRECT_SPECULAR: u64 = 0x0005_0048;
/// `FfxApiDispatchDenoiserFlags`.
pub const DISPATCH_RESET: u32 = 1 << 0;
pub const DISPATCH_NON_ENCODED_ALBEDO: u32 = 1 << 1;

/// `FfxApiMatrix4x4`: four rows of four floats, row vectors (`v' = vM`).
pub type Matrix = [[f32; 4]; 4];

/// `ffxDispatchDescDenoiser`.
#[repr(C)]
#[allow(dead_code)]
pub(crate) struct DispatchDenoiser {
    pub header: Header,
    pub command_list: *mut c_void,
    pub linear_depth: ffx::Resource,
    pub motion_vectors: ffx::Resource,
    pub normals: ffx::Resource,
    pub specular_albedo: ffx::Resource,
    pub diffuse_albedo: ffx::Resource,
    pub motion_vector_scale: [f32; 3],
    pub jitter: [f32; 2],
    pub camera_delta: [f32; 3],
    pub view: Matrix,
    pub projection: Matrix,
    pub depth_bounds: [f32; 2],
    pub render_size: [u32; 2],
    pub frame_index: u32,
    pub flags: u32,
}

/// `FfxApiDenoiserSignal`.
#[repr(C)]
#[allow(dead_code)]
pub(crate) struct Signal {
    pub input: ffx::Resource,
    pub output: ffx::Resource,
    pub checkerboard_origin: u32,
}

/// `ffxDispatchDescDenoiserIndirectSpecular`: chained after [`DispatchDenoiser`].
#[repr(C)]
#[allow(dead_code)]
pub(crate) struct DispatchIndirectSpecular {
    pub header: Header,
    pub signal: Signal,
}

const _: () = {
    assert!(std::mem::size_of::<ffx::Resource>() == 48);
    assert!(std::mem::offset_of!(DispatchDenoiser, linear_depth) == 24);
    assert!(std::mem::offset_of!(DispatchDenoiser, motion_vector_scale) == 264);
    assert!(std::mem::offset_of!(DispatchDenoiser, view) == 296);
    assert!(std::mem::offset_of!(DispatchDenoiser, depth_bounds) == 424);
    assert!(std::mem::offset_of!(DispatchDenoiser, frame_index) == 440);
    assert!(std::mem::size_of::<DispatchDenoiser>() == 448);
    assert!(std::mem::size_of::<Signal>() == 104);
    assert!(std::mem::size_of::<DispatchIndirectSpecular>() == 120);
};

// ---------------------------------------------------------------------------
// Finding the title's reflection chain (step 2)

/// A texture a dispatch names in a table: the table's root slot, the entry's dword in it, and
/// the title resource.
pub(crate) type Named = (u8, u32, usize);

/// How deep the chain from the tracing programs is followed: what they write (1), what reads
/// that and writes (2), and so on.
const DEPTH: u8 = 4;
/// Lines said at most for the programs that read the chain, and for those that trace rays (each
/// tracing program is said even once the readers filled theirs: the first run filled all 80 with
/// readers of one program's buffers in one frame).
const MOST_LINES: u32 = 40;
const MOST_TRACERS: u32 = 24;
/// Frames the chain is followed for once the first tracing dispatch is seen.
const FRAMES: u64 = 4;

#[derive(Default)]
struct Chain {
    /// The frame the first tracing dispatch was seen in (0: none yet).
    began: u64,
    /// Textures in the chain: the title resource, its depth and the program that wrote it.
    textures: std::collections::HashMap<usize, (u8, String)>,
    /// Programs already said.
    said: std::collections::HashSet<String>,
    lines: u32,
    tracers: u32,
    /// Dispatches seen in the frame (`frame`, count) for each line's place in it.
    frame: u64,
    order: u32,
}

static CHAIN: std::sync::Mutex<Option<Chain>> = std::sync::Mutex::new(None);
/// The chain was said: dispatches are no longer looked at.
static FOLLOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether dispatches are still looked at for the chain ([`note_dispatch`]).
pub(crate) fn following() -> bool {
    asked() && !FOLLOWED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the first tracing dispatch was seen: before it, a dispatch that traces no rays is not
/// looked at (no table read), so menus and loading cost nothing.
static BEGAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn began() -> bool {
    BEGAN.load(std::sync::atomic::Ordering::Relaxed)
}

/// A texture as the log names it: its address, DXGI format number, size, levels and layers;
/// Whether the title resource is a texture the host has: only those are followed (buffers and
/// resources with no host copy are said, not followed: every pass reads some of them).
fn is_texture(resource: usize) -> bool {
    crate::resource::host_resource(resource as crate::object::This).is_some_and(|r| {
        // SAFETY: a live host resource the title's resource table holds.
        unsafe { r.GetDesc() }.Dimension != windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DIMENSION_BUFFER
    })
}

/// `buffer` for one that is not a texture.
fn describe(resource: usize) -> String {
    match crate::resource::host_resource(resource as crate::object::This) {
        Some(r) => {
            // SAFETY: a live host resource the title's resource table holds.
            let d = unsafe { r.GetDesc() };
            if d.Dimension == windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_DIMENSION_BUFFER {
                format!("{resource:#x} buffer {} bytes", d.Width)
            } else {
                format!("{resource:#x} fmt {} {}x{} mips {} layers {}", d.Format.0, d.Width, d.Height, d.MipLevels, d.DepthOrArraySize)
            }
        }
        None => format!("{resource:#x} (no host copy)"),
    }
}

fn list(named: &[Named]) -> String {
    let all: Vec<String> = named.iter().map(|&(slot, at, r)| format!("t{slot}+{at}: {}", describe(r))).collect();
    if all.is_empty() { "none".to_owned() } else { all.join("; ") }
}

/// A compute dispatch of program `hash` (with [`asked`] on): `traces` when it walks ray
/// tracing structures; `writes`/`reads` the textures its tables name as unordered and shader
/// views. Says, once per program, each tracing program's textures and every program that reads
/// a texture of the chain from them, `DEPTH` steps deep, for a few frames: where the title's
/// reflections are made, filtered and composed, to find the signal Ray Regeneration takes.
pub(crate) fn note_dispatch(hash: &str, traces: bool, writes: &[Named], reads: &[Named]) {
    let frame = crate::queue::presented().saturating_add(1);
    let mut guard = CHAIN.lock().unwrap_or_else(|e| e.into_inner());
    let chain = guard.get_or_insert_with(Chain::default);
    let full = chain.lines >= MOST_LINES && chain.tracers >= MOST_TRACERS;
    if full || (chain.began != 0 && frame > chain.began + FRAMES) {
        if !FOLLOWED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            tracing::info!(programs = chain.said.len(), textures = chain.textures.len(), "FSR Ray Regeneration chain: done");
        }
        return;
    }
    if chain.frame != frame {
        (chain.frame, chain.order) = (frame, 0);
    }
    chain.order += 1;
    let from = reads.iter().filter_map(|&(_, _, r)| chain.textures.get(&r).map(|(d, by)| (*d, by.clone()))).min_by_key(|(d, _)| *d);
    let depth = if traces {
        if chain.began == 0 {
            chain.began = frame;
            BEGAN.store(true, std::sync::atomic::Ordering::Relaxed);
            tracing::info!("FSR Ray Regeneration: following the title's ray-traced chain for {FRAMES} frames (CLANCY_RAYREGEN)");
            // The card is open now (it was not when the hooks were set): whether it runs the
            // denoiser, once, on a thread of its own (the first run held the frame 4 s for it).
            let _ = std::thread::Builder::new().name("clancy-rayregen-probe".into()).spawn(|| match prepare() {
                Ok(line) => tracing::info!("FSR Ray Regeneration: {line}"),
                Err(why) => tracing::warn!("FSR Ray Regeneration not there: {why}"),
            });
        }
        1
    } else {
        match &from {
            Some((d, _)) if *d < DEPTH => d + 1,
            _ => return,
        }
    };
    for &(_, _, r) in writes {
        if is_texture(r) {
            chain.textures.entry(r).or_insert((depth, hash.to_owned()));
        }
    }
    if traces {
        if chain.tracers >= MOST_TRACERS {
            return;
        }
    } else if chain.lines >= MOST_LINES {
        return;
    }
    if !chain.said.insert(hash.to_owned()) {
        return;
    }
    if traces {
        chain.tracers += 1;
    } else {
        chain.lines += 1;
    }
    let after = from.map_or(String::new(), |(d, by)| format!(" after {by} (step {d})"));
    tracing::info!(
        "FSR Ray Regeneration chain: step {depth} program {hash}{} (frame {frame}, dispatch {} of it){after}; writes {}; reads {}",
        if traces { " traces rays" } else { "" },
        chain.order,
        list(writes),
        list(reads),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_1_2_1() {
        assert_eq!(VERSION >> 22, 1);
        assert_eq!((VERSION >> 12) & 0x3ff, 2);
        assert_eq!(VERSION & 0xfff, 1);
    }

    #[test]
    fn description_types_are_the_denoiser_effects() {
        assert_eq!(CREATE_DENOISER & 0xffff_0000, 0x0005_0000);
        assert_eq!(CREATE_DENOISER & 0xffff, 0x01);
        assert_eq!(QUERY_DENOISER_GPU_MEMORY & 0xffff, 0x82);
    }
}
