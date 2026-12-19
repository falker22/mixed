//! AMD Neural Rendering, the open runtime: an active pre-upscaler pass.
//!
//! Opt-in (`CLANCY_NR=1`, off by default with zero overhead when off;
//! `CLANCY_NR_SCALE=50|75|100`, default 75, is the model scale; the
//! launcher hands both over at Play and the F10 menu switches them live
//! through [`set`]/[`set_scale`], taking effect at the next dispatch).
//! Three
//! runtimes share the DLSSNR-AMD name and only one has a public ABI: the
//! lmxxf/Mochizuki C ABI (`LmxxfNrGetApi`, ABI version 1, `struct_size`
//! negotiation; lmxxf MIT, mochizuki0323/DLSSNR-AMD MIT, the OpenNR host
//! GPL-3.0 — the header layout here follows that public ABI, credited in
//! NOTICE). The Daniel runtime the user has installed (AMDNR 0.3.5.8.32,
//! Daniel 0.9.0) is proprietary with no published ABI and is never called
//! from here.
//!
//! The pass runs where the runtime is built to run: before the upscaler.
//! At the FSR dispatch the title list is cut in two (`crate::list`):
//! `RecordInputs` lands in the producer part, `RecordOutputs` and the FSR
//! dispatch — reading the job's `private_output` as its colour — in the
//! consumer part, and the queue enqueues the network between the two
//! parts' submissions (`crate::queue`), retiring the job once the
//! consumer has been submitted. Any refusal (no package, no model, ABI
//! mismatch, a failed call) leaves the frame on the plain FSR path with
//! the picture unchanged; a session that fails to start disables NR for
//! the process and says so once.
//!
//! The neural model is NVIDIA's: never redistributed, never downloaded;
//! the user extracts it from their own `nvngx_dlssnr.dll` (310.8.0 or
//! 310.9.16) into `nr\dlssnr-amd\` (see docs/neural-rendering.md).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// The live switch the F10 menu moves: 0 = not moved yet (the launcher's
/// `CLANCY_NR` decides), 1 = off, 2 = on. Read at every dispatch, so a
/// change lands on the next frame the upscaler is dispatched; a job
/// already prepared finishes through enqueue/retire as before.
static LIVE: AtomicU32 = AtomicU32::new(0);
/// The live model scale the menu chose (50, 75 or 100); 0 = not chosen
/// yet (`CLANCY_NR_SCALE` decides). It rides each frame's `model_scale`,
/// so a change needs no new session.
static LIVE_SCALE: AtomicU32 = AtomicU32::new(0);

/// Whether NR is asked for right now: the menu's switch once moved, else
/// `CLANCY_NR=1` from the launcher.
pub fn wanted() -> bool {
    match LIVE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => std::env::var_os("CLANCY_NR").is_some_and(|v| v == "1"),
    }
}

/// The menu's switch: on or off from the next dispatch, no restart.
/// Turning it on probes the package and says in the log why it cannot
/// run when it cannot; a session that failed to start is retried once
/// per switch-on. Turning it off leaves the session standing, unused.
pub fn set(on: bool) {
    LIVE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
    if on {
        DISABLED.store(false, Ordering::Relaxed);
        match package() {
            Package::Ready { .. } => {
                tracing::info!(scale = scale(), "neural rendering: on")
            }
            other => tracing::warn!(
                "neural rendering: asked on but {}; picture unchanged",
                other.why()
            ),
        }
    } else {
        tracing::info!("neural rendering: off");
    }
}

/// The menu's model scale (50, 75 or 100; anything else is 75), from the
/// next dispatch.
pub fn set_scale(pct: u32) {
    let pct = match pct {
        50 | 100 => pct,
        _ => 75,
    };
    LIVE_SCALE.store(pct, Ordering::Relaxed);
    tracing::info!(scale = pct, "neural rendering: model scale set");
}

/// The model scale asked for right now: the menu's once chosen, else
/// `CLANCY_NR_SCALE` (50, 75 or 100; 75 else).
pub fn scale() -> u32 {
    match LIVE_SCALE.load(Ordering::Relaxed) {
        pct @ (50 | 75 | 100) => pct,
        _ => match std::env::var("CLANCY_NR_SCALE").ok().as_deref().map(str::trim) {
            Some("50") => 50,
            Some("100") => 100,
            _ => 75,
        },
    }
}

/// Backend DLL names with the public lmxxf/Mochizuki C ABI, in order.
const BACKENDS: [&str; 2] = ["MochizukiNrRuntime.dll", "LmxxfNrRuntime.dll"];
/// Model files the user extracts, under `dlssnr-amd\`.
const MODELS: [&str; 2] = ["dlssnr.bin", "dlssnr-small.bin"];

/// The optional package's folder: `CLANCY_NR_PATH`, else `<exe>\nr`.
fn package_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("CLANCY_NR_PATH").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    std::env::current_exe().ok()?.parent().map(|d| d.join("nr"))
}

/// What the probe found, for the log and the menu's status line. Probed
/// whether the switch is on or not, so the menu can say why NR is
/// unavailable before it is ever switched on; the probe is remembered,
/// so a package put in place mid-game is taken at the next start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Package {
    /// No `nr\` folder.
    Missing,
    /// Folder there, backend DLL absent.
    NoBackend,
    /// Backend there, user-extracted model absent.
    NoModel,
    /// Backend and model present; the session starts on first use.
    Ready { dir: PathBuf, backend: &'static str },
}

impl Package {
    /// Why it cannot run, for the log and the menu; empty when ready.
    fn why(&self) -> &'static str {
        match self {
            Package::Missing => "no nr\\ package beside the launcher",
            Package::NoBackend => "nr\\ has no MochizukiNrRuntime.dll/LmxxfNrRuntime.dll",
            Package::NoModel => {
                "nr\\ has the backend but no user-extracted model (dlssnr-amd\\dlssnr.bin)"
            }
            Package::Ready { .. } => "",
        }
    }
}

fn probe() -> Package {
    let Some(dir) = package_dir() else {
        return Package::Missing;
    };
    if !dir.is_dir() {
        return Package::Missing;
    }
    let Some(backend) = BACKENDS.iter().copied().find(|name| dir.join(name).is_file()) else {
        return Package::NoBackend;
    };
    let model = MODELS.iter().any(|name| dir.join("dlssnr-amd").join(name).is_file());
    if !model {
        return Package::NoModel;
    }
    Package::Ready { dir, backend }
}

/// Probe once, log the outcome once, and remember it.
pub fn package() -> &'static Package {
    static PACKAGE: OnceLock<Package> = OnceLock::new();
    PACKAGE.get_or_init(|| {
        let found = probe();
        // Only an asked-for NR logs its absence; the menu's status line
        // carries the reason either way.
        if wanted() {
            match &found {
                Package::Ready { dir, backend } => tracing::info!(
                    backend,
                    scale = scale(),
                    "neural rendering: package ready in {}; the pass runs before the upscaler on the first dispatch",
                    dir.display()
                ),
                other => tracing::info!("neural rendering: {}; off", other.why()),
            }
        }
        found
    })
}

/// How NR stands, for the F10 menu's status line: unavailable with its
/// reason when the package is incomplete, else the switch and scale.
pub fn status() -> String {
    match package() {
        Package::Ready { .. } if DISABLED.load(Ordering::Relaxed) => {
            "unavailable: the session failed to start (see the log); switch it off and on to retry"
                .to_owned()
        }
        Package::Ready { .. } if wanted() => {
            format!("on, model scale {}%, before the upscaler (FSR path)", scale())
        }
        Package::Ready { .. } => "package ready, off".to_owned(),
        other => format!("unavailable: {}", other.why()),
    }
}

// The public C ABI (lmxxf/Mochizuki, ABI 1). Layouts follow the published
// header; `struct_size` negotiation is how the two runtimes tell apart
// what they accept: lmxxf takes FrameInfo only up to the depth fields,
// mochizuki takes all of it.

type Status = i32;
const OK: Status = 0;
const CREATE_ZERO_OUTPUT_FALLBACK: u32 = 1 << 0;
const FRAME_STRENGTH: u32 = 1 << 0;
const FRAME_TEMPORAL: u32 = 1 << 3;

#[repr(C)]
struct Capabilities {
    struct_size: u32,
    abi_version: u32,
    max_input_width: u32,
    max_input_height: u32,
    history_supported: u32,
    overlap_supported: u32,
    graph_supported: u32,
    hip_ready: u32,
    gfx1201_target: u32,
}

#[repr(C)]
struct CreateInfo {
    struct_size: u32,
    device: *mut core::ffi::c_void,
    queue: *mut core::ffi::c_void,
    assets_directory: *const u16,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameInfo {
    struct_size: u32,
    session_id: u64,
    frame_id: u64,
    list_generation: u64,
    command_list: *mut core::ffi::c_void,
    color_width: u32,
    color_height: u32,
    color: *mut core::ffi::c_void,
    color_state: u32,
    flags: u32,
    transfer_strength: f32,
    color_strength: f32,
    debug_view: u32,
    model_scale: f32,
    passes: u32,
    motion: *mut core::ffi::c_void,
    motion_state: u32,
    motion_width: u32,
    motion_height: u32,
    motion_scale_x: f32,
    motion_scale_y: f32,
    reset: u32,
    smooth_threshold: f32,
    smooth_strength: f32,
    style: u32,
    depth: *mut core::ffi::c_void,
    depth_state: u32,
    depth_inverted: u32,
}

#[repr(C)]
struct JobOut {
    struct_size: u32,
    handle: *mut core::ffi::c_void,
    private_output: *mut core::ffi::c_void,
    first_pass_output: *mut core::ffi::c_void,
}

type QueryCapabilities = unsafe extern "system" fn(*mut Capabilities) -> Status;
type Create = unsafe extern "system" fn(*const CreateInfo, *mut *mut core::ffi::c_void) -> Status;
type Destroy = unsafe extern "system" fn(*mut core::ffi::c_void) -> Status;
type PrepareSession = unsafe extern "system" fn(*mut core::ffi::c_void) -> Status;
type PrepareFrame =
    unsafe extern "system" fn(*mut core::ffi::c_void, *const FrameInfo, *mut JobOut) -> Status;
type Record = unsafe extern "system" fn(
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
) -> Status;
type JobCall = unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void) -> Status;
type GetStatus =
    unsafe extern "system" fn(*mut core::ffi::c_void, *mut u8, u32) -> Status;
type GetLastError = unsafe extern "system" fn(*mut u8, u32) -> Status;

#[repr(C)]
#[derive(Clone, Copy)]
struct Api {
    struct_size: u32,
    abi_version: u32,
    query_capabilities: Option<QueryCapabilities>,
    create: Option<Create>,
    destroy: Option<Destroy>,
    prepare_session: Option<PrepareSession>,
    prepare_frame: Option<PrepareFrame>,
    record_inputs: Option<Record>,
    enqueue_hip: Option<Record>,
    record_outputs: Option<Record>,
    execute_after_producer: Option<Record>,
    cancel_unsubmitted: Option<JobCall>,
    poll: Option<unsafe extern "system" fn(*mut core::ffi::c_void, *mut core::ffi::c_void, *mut u32) -> Status>,
    retire: Option<JobCall>,
    reset_history: Option<unsafe extern "system" fn(*mut core::ffi::c_void) -> Status>,
    drain: Option<unsafe extern "system" fn(*mut core::ffi::c_void) -> Status>,
    get_status: Option<GetStatus>,
    get_last_error: Option<GetLastError>,
}

const _: () = {
    assert!(std::mem::size_of::<Api>() == 136);
    assert!(std::mem::offset_of!(FrameInfo, depth) == 136);
    assert!(std::mem::size_of::<FrameInfo>() == 152);
    assert!(std::mem::offset_of!(JobOut, first_pass_output) == 24);
};

/// A live session with the open runtime. The module stays loaded for the
/// process; the context is destroyed only on a failed start.
struct Session {
    api: Api,
    context: usize,
    /// lmxxf (HIP) vs mochizuki (Vulkan): FrameInfo size and depth.
    lmxxf: bool,
    frames: AtomicU64,
}

// SAFETY: the runtime's context, used under SESSION's lock for calls that
// record; enqueue/retire take the same lock.
unsafe impl Send for Session {}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static DISABLED: AtomicBool = AtomicBool::new(false);

fn last_error(api: &Api) -> String {
    let mut buf = [0u8; 256];
    if let Some(get) = api.get_last_error {
        // SAFETY: the runtime writes a terminated string into our buffer.
        unsafe { get(buf.as_mut_ptr(), buf.len() as u32) };
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// Load the backend and run the public ABI handshake: resolve the one
/// mandatory export `LmxxfNrGetApi`, ask for ABI version 1 at the full
/// documented struct size (136), and accept only status 0 with every
/// entry point the pass needs present.
#[cfg(windows)]
fn load_api(dll: &std::path::Path) -> Result<Api, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: NUL-terminated path; the optional package the user placed.
    let module = unsafe { LoadLibraryW(wide.as_ptr()) };
    if module.is_null() {
        return Err("the backend DLL did not load".into());
    }
    // SAFETY: NUL-terminated export name in the loaded module.
    let proc = unsafe { GetProcAddress(module, c"LmxxfNrGetApi".as_ptr().cast()) };
    let Some(proc) = proc else {
        return Err("no LmxxfNrGetApi export: not the public ABI".into());
    };
    type GetApi = unsafe extern "system" fn(u32, *mut Api) -> Status;
    // SAFETY: the export's documented signature.
    let get_api: GetApi = unsafe { std::mem::transmute(proc) };
    let mut api = Api {
        struct_size: std::mem::size_of::<Api>() as u32,
        abi_version: 0,
        query_capabilities: None,
        create: None,
        destroy: None,
        prepare_session: None,
        prepare_frame: None,
        record_inputs: None,
        enqueue_hip: None,
        record_outputs: None,
        execute_after_producer: None,
        cancel_unsubmitted: None,
        poll: None,
        retire: None,
        reset_history: None,
        drain: None,
        get_status: None,
        get_last_error: None,
    };
    // SAFETY: our table with struct_size filled, as the ABI requires.
    let status = unsafe { get_api(1, &mut api) };
    if status != OK {
        return Err(format!("ABI handshake refused (status {status})"));
    }
    if api.create.is_none()
        || api.prepare_session.is_none()
        || api.prepare_frame.is_none()
        || api.record_inputs.is_none()
        || api.enqueue_hip.is_none()
        || api.record_outputs.is_none()
        || api.retire.is_none()
        || api.cancel_unsubmitted.is_none()
    {
        return Err("the ABI table lacks an entry point the pass needs".into());
    }
    Ok(api)
}

#[cfg(not(windows))]
fn load_api(_dll: &std::path::Path) -> Result<Api, String> {
    Err("not Windows".into())
}

/// The session, started on first use against the host device and its
/// graphics queue. A failed start disables NR for the process (said
/// once); the frame keeps the plain upscaler path.
fn session() -> Option<std::sync::MutexGuard<'static, Option<Session>>> {
    if DISABLED.load(Ordering::Relaxed) {
        return None;
    }
    let Package::Ready { dir, backend } = package() else {
        return None;
    };
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_some() {
        return Some(slot);
    }
    let fail = |why: String| {
        DISABLED.store(true, Ordering::Relaxed);
        tracing::warn!(backend, "neural rendering: {why}; off for this process, picture unchanged");
        None
    };
    let api = match load_api(&dir.join(backend)) {
        Ok(api) => api,
        Err(why) => return fail(why),
    };
    let Some((device, queue)) = crate::host::host().map(|h| h.nr_device_queue()) else {
        return fail("no host device yet".into());
    };
    #[cfg(windows)]
    let assets: Vec<u16> = {
        use std::os::windows::ffi::OsStrExt;
        dir.as_os_str().encode_wide().chain([0]).collect()
    };
    #[cfg(not(windows))]
    let assets: Vec<u16> = Vec::new();
    let info = CreateInfo {
        struct_size: std::mem::size_of::<CreateInfo>() as u32,
        device: device as *mut core::ffi::c_void,
        queue: queue as *mut core::ffi::c_void,
        assets_directory: assets.as_ptr(),
        flags: CREATE_ZERO_OUTPUT_FALLBACK,
    };
    let mut context: *mut core::ffi::c_void = std::ptr::null_mut();
    // SAFETY: the runtime's Create with our device, queue and package dir.
    let status = unsafe { (api.create.unwrap())(&info, &mut context) };
    if status != OK || context.is_null() {
        return fail(format!("Create refused (status {status}): {}", last_error(&api)));
    }
    // SAFETY: the context Create just made.
    let status = unsafe { (api.prepare_session.unwrap())(context) };
    if status != OK {
        let why = format!("PrepareSession refused (status {status}): {}", last_error(&api));
        if let Some(destroy) = api.destroy {
            // SAFETY: our context, nothing recorded against it.
            unsafe { destroy(context) };
        }
        return fail(why);
    }
    tracing::info!(
        backend,
        scale = scale(),
        "neural rendering: session ready; the pass runs before the upscaler"
    );
    *slot = Some(Session {
        api,
        context: context as usize,
        lmxxf: *backend == "LmxxfNrRuntime.dll",
        frames: AtomicU64::new(0),
    });
    Some(slot)
}

/// One prepared NR job: the runtime's handle and the private output the
/// upscaler reads as its colour. Travels with the cut list part; the
/// queue enqueues it between the producer and consumer submissions and
/// retires it once the consumer has been submitted.
pub(crate) struct Job {
    handle: usize,
}

// SAFETY: the runtime's job handle, enqueued and retired under the
// session lock on the submitting thread.
unsafe impl Send for Job {}

impl Job {
    /// The same job again: enqueue and retire name one handle, and the
    /// queue holds both steps.
    pub(crate) fn again(&self) -> Job {
        Job { handle: self.handle }
    }
}

/// What one dispatch hands the upscaler: the job to cut the list with and
/// the private output resource (raw `ID3D12Resource*`).
pub(crate) struct Prepared {
    pub(crate) job: Job,
    pub(crate) output: usize,
}

/// The guides one dispatch gives the pass, as host resources (raw
/// pointers) and their legacy D3D12 states at RecordInputs.
pub(crate) struct Guides {
    pub(crate) color: usize,
    pub(crate) color_state: u32,
    pub(crate) motion: usize,
    pub(crate) motion_state: u32,
    pub(crate) motion_scale: [f32; 2],
    pub(crate) depth: usize,
    pub(crate) depth_state: u32,
    pub(crate) depth_inverted: bool,
    pub(crate) render: [u32; 2],
    pub(crate) reset: bool,
}

/// Prepare one frame and record its inputs into `list` (the producer
/// part). `None`: NR off or refused this frame; the caller keeps the
/// plain colour. The caller then cuts the list with the job, records
/// outputs into the consumer part ([`record_outputs`]) and feeds
/// `output` to the upscaler.
pub(crate) fn prepare(list: usize, guides: &Guides) -> Option<Prepared> {
    if !wanted() {
        return None;
    }
    let mut slot = session()?;
    let session = slot.as_mut()?;
    let frame_id = session.frames.fetch_add(1, Ordering::Relaxed) + 1;
    let temporal = guides.motion != 0;
    let info = FrameInfo {
        struct_size: if session.lmxxf {
            std::mem::offset_of!(FrameInfo, depth) as u32
        } else {
            std::mem::size_of::<FrameInfo>() as u32
        },
        session_id: 0,
        frame_id,
        list_generation: 0,
        command_list: list as *mut core::ffi::c_void,
        color_width: guides.render[0],
        color_height: guides.render[1],
        color: guides.color as *mut core::ffi::c_void,
        color_state: guides.color_state,
        flags: FRAME_STRENGTH | if temporal { FRAME_TEMPORAL } else { 0 },
        transfer_strength: 1.0,
        color_strength: 1.0,
        debug_view: 0,
        model_scale: scale() as f32 / 100.0,
        passes: 1,
        motion: guides.motion as *mut core::ffi::c_void,
        motion_state: guides.motion_state,
        motion_width: 0,
        motion_height: 0,
        motion_scale_x: guides.motion_scale[0],
        motion_scale_y: guides.motion_scale[1],
        reset: u32::from(guides.reset),
        smooth_threshold: 0.0,
        smooth_strength: 0.0,
        style: 0,
        depth: if session.lmxxf { std::ptr::null_mut() } else { guides.depth as *mut core::ffi::c_void },
        depth_state: guides.depth_state,
        depth_inverted: u32::from(guides.depth_inverted),
    };
    let mut out = JobOut {
        struct_size: std::mem::offset_of!(JobOut, first_pass_output) as u32,
        handle: std::ptr::null_mut(),
        private_output: std::ptr::null_mut(),
        first_pass_output: std::ptr::null_mut(),
    };
    // SAFETY: the session's context and a FrameInfo of the size this
    // runtime accepts, naming live host resources.
    let status = unsafe {
        (session.api.prepare_frame.unwrap())(
            session.context as *mut core::ffi::c_void,
            &info,
            &mut out,
        )
    };
    if status != OK || out.handle.is_null() || out.private_output.is_null() {
        static SAID: AtomicU64 = AtomicU64::new(0);
        let n = SAID.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 3 || n % 300 == 0 {
            tracing::warn!(
                status,
                frame = frame_id,
                "neural rendering: PrepareFrame refused ({}); this frame keeps the plain colour",
                last_error(&session.api)
            );
        }
        if !out.handle.is_null() {
            cancel(session, out.handle as usize);
        }
        return None;
    }
    // SAFETY: the job PrepareFrame made; RecordInputs records into the
    // producer list and does not execute it.
    let status = unsafe {
        (session.api.record_inputs.unwrap())(
            session.context as *mut core::ffi::c_void,
            out.handle,
            list as *mut core::ffi::c_void,
        )
    };
    if status != OK {
        tracing::warn!(status, "neural rendering: RecordInputs refused; this frame keeps the plain colour");
        cancel(session, out.handle as usize);
        return None;
    }
    if frame_id == 1 {
        tracing::info!(
            scale = scale(),
            render = format_args!("{}x{}", guides.render[0], guides.render[1]),
            temporal,
            "neural rendering: first frame prepared; the network runs between the producer and consumer lists"
        );
    }
    Some(Prepared {
        job: Job { handle: out.handle as usize },
        output: out.private_output as usize,
    })
}

fn cancel(session: &Session, handle: usize) {
    // SAFETY: a job of this session that will not be submitted.
    unsafe {
        (session.api.cancel_unsubmitted.unwrap())(
            session.context as *mut core::ffi::c_void,
            handle as *mut core::ffi::c_void,
        )
    };
}

/// Record the job's outputs into `list` (the consumer part, before the
/// upscaler dispatch that reads the private output). False: refused; the
/// caller cancels and keeps the plain colour — but the list is already
/// cut, so the consumer part simply runs without NR colour.
pub(crate) fn record_outputs(job: &Job, list: usize) -> bool {
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = slot.as_mut() else { return false };
    // SAFETY: the job's consumer list, recorded not executed.
    let status = unsafe {
        (session.api.record_outputs.unwrap())(
            session.context as *mut core::ffi::c_void,
            job.handle as *mut core::ffi::c_void,
            list as *mut core::ffi::c_void,
        )
    };
    if status != OK {
        tracing::warn!(status, "neural rendering: RecordOutputs refused ({})", last_error(&session.api));
    }
    status == OK
}

/// Enqueue the network on the host graphics queue. Called by the queue
/// between the producer part's submission and the consumer part's: the
/// runtime waits for the producer on that queue and the consumer waits
/// for the network. A failed enqueue leaves the zeroed output
/// (`CREATE_ZERO_OUTPUT_FALLBACK`), which the runtime's decoder turns
/// back into the frame; said once, counted.
pub(crate) fn enqueue(job: &Job) {
    static FAILED: AtomicU64 = AtomicU64::new(0);
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = slot.as_mut() else { return };
    let Some((_, queue)) = crate::host::host().map(|h| h.nr_device_queue()) else {
        return;
    };
    // SAFETY: the job, its session and the queue the producer ran on.
    let status = unsafe {
        (session.api.enqueue_hip.unwrap())(
            session.context as *mut core::ffi::c_void,
            job.handle as *mut core::ffi::c_void,
            queue as *mut core::ffi::c_void,
        )
    };
    if status != OK {
        let n = FAILED.fetch_add(1, Ordering::Relaxed) + 1;
        if n <= 3 || n % 300 == 0 {
            tracing::warn!(
                status,
                failed = n,
                "neural rendering: EnqueueHip failed ({}); the zeroed-output fallback carries the frame",
                last_error(&session.api)
            );
        }
    }
}

/// Retire the job once its consumer part has been submitted.
pub(crate) fn retire(job: Job) {
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = slot.as_mut() else { return };
    // SAFETY: the job, its consumer submitted; the runtime drains the
    // consumer queue before reusing the output.
    let status = unsafe {
        (session.api.retire.unwrap())(
            session.context as *mut core::ffi::c_void,
            job.handle as *mut core::ffi::c_void,
        )
    };
    if status != OK {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(status, "neural rendering: Retire refused ({})", last_error(&session.api));
        }
    }
}

/// Cancel a job whose list will not be submitted as cut.
pub(crate) fn cancel_job(job: Job) {
    let mut slot = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = slot.as_mut() {
        cancel(session, job.handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_the_menu_switch_wins() {
        // The test process does not set CLANCY_NR; wanted() must say no.
        assert!(!wanted() || std::env::var_os("CLANCY_NR").is_some());
        // The live state the menu moves, without set()'s probe and log.
        LIVE.store(2, Ordering::Relaxed);
        assert!(wanted());
        LIVE.store(1, Ordering::Relaxed);
        assert!(!wanted());
        LIVE.store(0, Ordering::Relaxed);
        LIVE_SCALE.store(50, Ordering::Relaxed);
        assert_eq!(scale(), 50);
        LIVE_SCALE.store(0, Ordering::Relaxed);
    }

    #[test]
    fn abi_layouts_match_the_published_header() {
        assert_eq!(std::mem::size_of::<Api>(), 136);
        assert_eq!(std::mem::offset_of!(FrameInfo, color), 48);
        assert_eq!(std::mem::offset_of!(FrameInfo, depth), 136);
        assert_eq!(std::mem::size_of::<FrameInfo>(), 152);
        assert_eq!(std::mem::size_of::<CreateInfo>(), 40);
    }
}
