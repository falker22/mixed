//! The title's missing free-roam rain, build 1.0.2.1 only: the settings'
//! `rain_fix` row (`CLANCY_RAIN_FIX`), off by default, switched live.
//!
//! In free roam a wet weather type (rain, shower, thunderstorm...) can
//! carry a preset whose rain amount is zero, so the sky is wet and no
//! rain falls. While the option is on, after each of the title's dynamic
//! weather updates, the two weather types being blended are re-read: a
//! wet type whose preset is dry is pointed at the working rainy preset
//! of its kind (the base type that rains for it), and the falling-rain
//! intensity override is driven with the blend's rain amount, so the
//! drops follow the transition. Everything put in is taken back out:
//! turning the option off, dry weather, a mission or a cutscene
//! restoring the original preset pointers and the override's own value,
//! exactly, and only where they still hold what was written -- a value
//! the title or another piece put there since is left alone. A story
//! mission or a cutscene atmosphere manager owns the weather and is
//! never touched; a weather a script forced or froze in free roam still
//! gets its rain.
//!
//! This is not the stuck-weather fix (`crate::weather`, `weather_fix`):
//! that one puts the schedule right (expired holds, locks left behind,
//! the story's season) and is read at the start; this one only makes
//! the weather the title already picked rain, and switches live. The
//! two coexist on one hook: `crate::weather` places the single entry
//! hook on the title's weather update (`+0x2370f50`, always, so this
//! row can switch live; with both off the hook only returns), runs its
//! own look before the update while `weather_fix` is on, and takes the
//! update's return so [`tick`] runs after it while `rain_fix` is on or
//! still has something of its to take back. Neither writes the other's
//! state: the weather fix never touches presets or the rain override,
//! and this never touches holds, locks or seasons. The rain height
//! range (`crate::rainrange`, always on) is a third, unrelated piece:
//! it only keeps a height map's range with its view.
//!
//! The offsets are the title's globals in build 1.0.2.1 (BLAKE3
//! `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`,
//! the same build `crate::weather` checks instruction by instruction
//! before placing the shared hook). The globals only this piece uses
//! have no instruction of the title's checked for them here; they are
//! taken from the port below and are range-, alignment- and
//! mapping-checked at install ([`ranges_ok`]), and every pointer behind
//! them is checked through `VirtualQuery` (cached, so steady-state
//! ticks make no syscall) before it is read or written. One difference
//! leaves this piece out and the weather fix still runs.
//!
//! Credits. Ported from VODKA 0.7.5 (`apps/larp/src/rain.rs`, GPL-3.0;
//! Mixed is GPL-3.0 too), adapted: the direct offsets above in place of
//! its `WeatherGlobals` table, the shared hook in place of its own
//! detour, and the live switch in place of its launcher default. As its
//! header has it: adapted from @kGierek's rebase (#2326, originally
//! #1652) of Enlil's rain fix (GPL-3.0-or-later), based on
//! KetcappDev's Larp Universal Rain Fix (MIT,
//! <https://github.com/KetcappDev/Larp-Universal-Rain-Fix>).
//! See `docs/weather.md`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Whether the fix is on where the settings file and `CLANCY_RAIN_FIX`
/// say nothing. Off: it changes which preset a wet type draws with, so
/// it is the player's to turn on (live, in the menu).
pub const DEFAULT_ON: bool = false;

/// The title globals only this piece reads, by offset in the image
/// (build 1.0.2.1; the port's `WeatherGlobals` values, copied exactly).
/// A byte: a story mission owns the weather.
const ON_MISSION_FLAG: usize = 0x9E4_0E38;
/// The cutscene atmosphere preset manager pointer.
const ATMOS_PRESET_MGR_PTR: usize = 0x856_E340;
/// The weather type a script forced, -1 none (the weather fix's
/// `FORCED_TYPE` too; read here, never written).
const FORCE_TYPE_IDX: usize = 0xAB4_61CC;
/// The weather type an override picks over the forced one, -1 none.
const OVERRIDE_TYPE_IDX: usize = 0xAB4_6418;

/// The option's value (`crate::settings`), read on the weather thread
/// after every update, so a menu change is live.
static ON: AtomicBool = AtomicBool::new(DEFAULT_ON);
/// The shared hook is placed and this piece's globals checked out
/// (`crate::weather::install`): without it the row does nothing.
static AVAILABLE: AtomicBool = AtomicBool::new(false);
/// Something of ours is in the title (a preset patch or the intensity
/// override), so ticks must keep running after the option is turned
/// off until it is all taken back.
static DIRTY: AtomicBool = AtomicBool::new(false);

/// The option's value (`crate::settings`: the file, or
/// `CLANCY_RAIN_FIX`, which wins at the start; the menu after that);
/// `None` is its default. Live either way.
pub fn set(on: Option<bool>) {
    ON.store(on.unwrap_or(DEFAULT_ON), Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whether a tick after the weather update has anything to do: the
/// option is on, or a patch or override of ours is still in the title
/// to take back. The shared hook takes the update's return only then.
pub(crate) fn needs_tick() -> bool {
    AVAILABLE.load(Ordering::Relaxed) && (on() || DIRTY.load(Ordering::Relaxed))
}

/// The shared hook stands and this piece's globals are as expected, or
/// not (`crate::weather::install`, before the title runs).
pub(crate) fn set_available(available: bool) {
    AVAILABLE.store(available, Ordering::Relaxed);
}

/// The option's line in the menu.
pub fn status() -> String {
    status_of(
        crate::weather::placed(),
        AVAILABLE.load(Ordering::Relaxed),
        on(),
    )
    .to_owned()
}

fn status_of(placed: u8, available: bool, on: bool) -> &'static str {
    use crate::weather::{PLACED_DIFFERS, PLACED_OTHER_BUILD, PLACED_YES};
    match (placed, available, on) {
        (PLACED_YES, true, true) => "active",
        (PLACED_YES, true, false) => "",
        (PLACED_YES, false, _) => {
            "left out: the game's rain globals are not as expected (see the log)"
        }
        (PLACED_OTHER_BUILD, _, _) => "not for this game build (1.0.2.1 only)",
        (PLACED_DIFFERS, _, _) => "left out: the game's code is not as expected (see the log)",
        (_, _, true) => "on from the next start",
        _ => "",
    }
}

/// Every global this piece touches lies inside the image of `size`
/// bytes at `base`, aligned for its type, and mapped (the intensity
/// override writable). Checked once at install, before the shared hook
/// is placed; the pointers behind the globals are checked per tick.
pub(crate) fn ranges_ok(base: usize, size: usize) -> bool {
    let fields = [
        (WEATHER_TYPES_PTR, 8),
        (WEATHER_TYPE_COUNT, 4),
        (PREV_TYPE_IDX, 4),
        (NEXT_TYPE_IDX, 4),
        (INTERP, 4),
        (RAIN_FX_OVERRIDE, 4),
        (ON_MISSION_FLAG, 1),
        (ATMOS_PRESET_MGR_PTR, 8),
        (FORCE_TYPE_IDX, 4),
        (OVERRIDE_TYPE_IDX, 4),
    ];
    base >= 0x10000
        && base.checked_add(size).is_some()
        && fields.into_iter().all(|(rva, len)| {
            rva.checked_add(len).is_some_and(|end| end <= size)
                && (base + rva).is_multiple_of(len)
                && mapped(base + rva, len, rva == RAIN_FX_OVERRIDE)
        })
}

const WEATHER_TYPE_COUNT: usize = 0x0AB4_5E80;
const WEATHER_TYPES_PTR: usize = 0x0AB4_5EB8;
const PREV_TYPE_IDX: usize = 0x0AB4_6190;
const NEXT_TYPE_IDX: usize = 0x0AB4_6194;
const INTERP: usize = 0x0AB4_6198;
/// Negative values let the game sample the weather at the camera.
const RAIN_FX_OVERRIDE: usize = 0x09E6_FFD0;

/// A weather type's record.
const TYPE_STRIDE: usize = 0x38;
const TYPE_PRESET: usize = 0x28;
const TYPE_KIND: usize = 0x30;
const PRESET_RAIN: usize = 0x18;
/// The cycle's types start here; below are the base types (by their own name).
const FIRST_CYCLE_TYPE: usize = 17;
const MAX_TYPES: u32 = 512;

const RAINY_BASE_TYPES: [usize; 5] = [7, 8, 10, 11, 12];

/// The base type that rains for a wet kind (its name hash), if it is one.
fn rainy_base(kind: u32) -> Option<usize> {
    Some(match kind {
        0x54A6_9840 => 8,  // rain -> rain
        0x7D71_0BF6 => 10, // heavyrain -> thunderstorm
        0xE726_79D5 => 12, // shower -> shower
        0x031E_5073 => 12, // showers -> shower
        0xE7CB_5783 => 10, // heavyshower -> thunderstorm
        0x995C_7F44 => 7,  // drizzle -> drizzle
        0x7C1C_4A13 => 10, // thunderstorm -> thunderstorm
        0x6515_D1FA => 11, // tropicalstorm -> hurricane
        0x320D_0951 => 11, // hurricane -> hurricane
        0xB677_829F => 8,  // thunder -> rain (the game's own thunder is dry)
        0x606D_FA69 => 10, // thunderlightning -> thunderstorm
        _ => return None,
    })
}

fn sanitize_interp(interp: f32) -> f32 {
    if interp.is_finite() {
        interp.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn blend_rain(prev: f32, next_idx: i32, next: f32, interp: f32) -> f32 {
    if next_idx < 0 {
        prev
    } else {
        prev * (1.0 - interp) + next * interp
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MappedRegion {
    base: usize,
    end: usize,
    writable: bool,
}

impl MappedRegion {
    const EMPTY: Self = Self {
        base: 0,
        end: 0,
        writable: false,
    };
}

/// Small cache of committed Win32 virtual-memory regions verified via
/// `VirtualQuery`. Avoids calling `VirtualQuery` on every weather tick (which
/// contends on the process-wide Windows VAD lock with GPU page-watch/pager
/// `VirtualProtect`/`VirtualAlloc` calls and stalls the update thread).
/// Invalidated whenever the title's weather table or atmosphere manager root
/// pointer changes or becomes null.
struct MappedCache {
    entries: [MappedRegion; 16],
    len: usize,
    next: usize,
    #[cfg(test)]
    probes: usize,
}

impl MappedCache {
    const fn new() -> Self {
        Self {
            entries: [MappedRegion::EMPTY; 16],
            len: 0,
            next: 0,
            #[cfg(test)]
            probes: 0,
        }
    }

    fn clear(&mut self) {
        self.len = 0;
        self.next = 0;
    }

    fn record(&mut self, region: MappedRegion) {
        for slot in &mut self.entries[..self.len] {
            if slot.base == region.base && slot.end == region.end {
                slot.writable |= region.writable;
                return;
            }
        }
        if self.len < self.entries.len() {
            self.entries[self.len] = region;
            self.len += 1;
        } else {
            self.entries[self.next] = region;
            self.next = (self.next + 1) % self.entries.len();
        }
    }

    fn check(&mut self, addr: usize, len: usize, write: bool) -> bool {
        let Some(end) = addr.checked_add(len) else {
            return false;
        };
        if addr < 0x10000 || len == 0 {
            return false;
        }
        for entry in &self.entries[..self.len] {
            if entry.base <= addr && end <= entry.end && (!write || entry.writable) {
                return true;
            }
        }
        #[cfg(test)]
        {
            self.probes += 1;
        }
        let Some(region) = query_mapped_region(addr, len, write) else {
            return false;
        };
        self.record(region);
        true
    }
}

impl Default for MappedCache {
    fn default() -> Self {
        Self::new()
    }
}

// Check dynamic title pointers before forming references. The weather thread
// owns the lifetime of the active table and its records throughout this hook.
#[cfg(windows)]
fn query_mapped_region(addr: usize, len: usize, write: bool) -> Option<MappedRegion> {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_GUARD, VirtualQuery,
    };
    const READ: u32 = 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80;
    const WRITE: u32 = 0x04 | 0x08 | 0x40 | 0x80;
    let end = addr.checked_add(len)?;
    if addr < 0x10000 || len == 0 {
        return None;
    }
    // SAFETY: plain data filled in by the query.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: VirtualQuery only probes the address; the output has the Win64 layout.
    if unsafe { VirtualQuery(addr as *const _, &mut info, size_of_val(&info)) }
        != size_of_val(&info)
    {
        return None;
    }
    let base = info.BaseAddress as usize;
    let limit = base.checked_add(info.RegionSize)?;
    let writable = info.Protect & WRITE != 0;
    let readable = info.Protect & READ != 0;
    (info.State == MEM_COMMIT
        && info.Protect & PAGE_GUARD == 0
        && if write { writable } else { readable }
        && base <= addr
        && end <= limit)
        .then_some(MappedRegion {
            base,
            end: limit,
            writable,
        })
}

/// The title runs on Windows; off it there is no title memory to probe, and
/// this only keeps the pure logic below testable where it is built.
#[cfg(not(windows))]
fn query_mapped_region(addr: usize, len: usize, _write: bool) -> Option<MappedRegion> {
    let end = addr.checked_add(len)?;
    (addr >= 0x10000 && len != 0).then_some(MappedRegion {
        base: addr,
        end,
        writable: true,
    })
}

fn mapped(addr: usize, len: usize, write: bool) -> bool {
    query_mapped_region(addr, len, write).is_some()
}

/// Read an aligned word from a live, checked title range.
///
/// # Safety
/// `addr` must be 4-byte aligned and readable for the duration of the call.
unsafe fn word(addr: usize) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}

/// # Safety
/// `addr` must be pointer-aligned and readable for the duration of the call.
unsafe fn pointer(addr: usize) -> usize {
    unsafe { (addr as *const usize).read_volatile() }
}

/// # Safety
/// `addr` must be readable for the duration of the call.
unsafe fn byte(addr: usize) -> u8 {
    unsafe { (addr as *const u8).read_volatile() }
}

fn preset_rain_with(preset: usize, cache: &mut MappedCache) -> Option<f32> {
    if preset == 0 {
        return Some(0.0);
    }
    if !preset.is_multiple_of(4) || !cache.check(preset, PRESET_RAIN + 4, false) {
        return None;
    }
    // SAFETY: the weather update holds this preset live, checked through the rain field.
    let value = f32::from_bits(unsafe { word(preset + PRESET_RAIN) });
    value.is_finite().then(|| value.max(0.0))
}

#[cfg(test)]
fn preset_rain(preset: usize) -> Option<f32> {
    let mut cache = MappedCache::new();
    preset_rain_with(preset, &mut cache)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Types {
    table: usize,
    count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Patch {
    index: usize,
    kind: u32,
    original: usize,
    replacement: usize,
}

impl Types {
    fn checked_with(table: usize, count: u32, cache: &mut MappedCache) -> Option<Self> {
        let count = count as usize;
        if count <= FIRST_CYCLE_TYPE || count > MAX_TYPES as usize {
            return None;
        }
        (table.is_multiple_of(align_of::<AtomicUsize>())
            && cache.check(table, count * TYPE_STRIDE, true))
        .then_some(Self { table, count })
    }

    #[cfg(test)]
    fn checked(table: usize, count: u32) -> Option<Self> {
        let mut cache = MappedCache::new();
        Self::checked_with(table, count, &mut cache)
    }

    fn record(&self, index: usize) -> Option<usize> {
        (index < self.count).then(|| self.table + index * TYPE_STRIDE)
    }

    fn kind(&self, index: usize, cache: &mut MappedCache) -> Option<u32> {
        let record = self.record(index)?;
        // SAFETY: checked, aligned record within the current table.
        let named = unsafe { pointer(record + TYPE_KIND) };
        if named == 0 {
            return Some(if index < FIRST_CYCLE_TYPE {
                unsafe { word(record) }
            } else {
                0
            });
        }
        if !named.is_multiple_of(4) || !cache.check(named, 4, false) {
            return None;
        }
        // SAFETY: the kind's name hash is live and readable.
        Some(unsafe { word(named) })
    }

    fn slot(&self, index: usize) -> Option<&AtomicUsize> {
        let record = self.record(index)?;
        // SAFETY: checked for read/write, aligned, and never retained beyond this tick.
        Some(unsafe { AtomicUsize::from_ptr((record + TYPE_PRESET) as *mut usize) })
    }

    fn preset(&self, index: usize) -> Option<usize> {
        Some(self.slot(index)?.load(Ordering::Relaxed))
    }

    // Compute both changes before writing either. If the weather table is
    // partially constructed, retry on the next tick without a partial patch.
    fn sample(
        &self,
        index: usize,
        old: &[Option<Patch>; 2],
        cache: &mut MappedCache,
    ) -> Option<(f32, Option<Patch>)> {
        let current = self.preset(index)?;
        let kind = self.kind(index, cache)?;
        let rain = preset_rain_with(current, cache)?;
        let Some(base) = rainy_base(kind) else {
            return Some((rain, None));
        };
        let ours = old
            .iter()
            .flatten()
            .find(|p| p.index == index && p.kind == kind && p.replacement == current);
        if rain > 0.0 && ours.is_none() {
            return Some((rain, None));
        }
        let original = ours.map_or(current, |p| p.original);
        let replacement = self.preset(base)?;
        let amount = if replacement == current {
            rain
        } else {
            preset_rain_with(replacement, cache)?
        };
        if amount <= 0.0 || (ours.is_some() && preset_rain_with(original, cache)? > 0.0) {
            return None;
        }
        Some((
            amount,
            Some(Patch {
                index,
                kind,
                original,
                replacement,
            }),
        ))
    }

    fn plan(
        &self,
        blend: Blend,
        old: &[Option<Patch>; 2],
        cache: &mut MappedCache,
    ) -> Option<Plan> {
        let (prev, a) = self.sample(usize::try_from(blend.prev).ok()?, old, cache)?;
        let (next, b) = if blend.next == -1 || blend.next == blend.prev {
            (prev, None)
        } else {
            self.sample(usize::try_from(blend.next).ok()?, old, cache)?
        };
        let amount = blend_rain(prev, blend.next, next, sanitize_interp(blend.interp));
        if amount <= 0.0 {
            return None;
        }
        let patches = [a, b];
        if patches != *old && patches.iter().any(Option::is_some) {
            for base in RAINY_BASE_TYPES {
                if preset_rain_with(self.preset(base)?, cache)? <= 0.0 {
                    return None;
                }
            }
        }
        Some(Plan {
            patches,
            intensity: amount.min(1.0),
        })
    }

    fn restore(&self, patch: Patch, cache: &mut MappedCache) {
        // A load can rebuild a table in place. Never replace a different kind,
        // a new game-owned preset or a pointer whose old allocation is gone.
        if self.kind(patch.index, cache) == Some(patch.kind)
            && let Some(slot) = self.slot(patch.index)
            && slot.load(Ordering::Relaxed) == patch.replacement
            && preset_rain_with(patch.original, cache).is_some()
        {
            let _ = slot.compare_exchange(
                patch.replacement,
                patch.original,
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Blend {
    prev: i32,
    next: i32,
    interp: f32,
}

struct Plan {
    patches: [Option<Patch>; 2],
    intensity: f32,
}

#[derive(Default)]
struct State {
    table: Option<Types>,
    patches: [Option<Patch>; 2],
    // Original and last written bits, so even a nonstandard override round-trips exactly.
    fx: Option<(u32, u32)>,
    // Last logged engagement state: Some((prev, next, patched_count)) when active, None when idle.
    logged_active: Option<(i32, i32, u8)>,
    // Root pointers (`WEATHER_TYPES_PTR`, `atmos_preset_mgr_ptr`) for `mapped_cache` invalidation.
    last_roots: (usize, usize),
    mapped_cache: MappedCache,
}

impl State {
    fn release_fx(&mut self, fx: &AtomicU32) {
        if let Some((original, mine)) = self.fx.take() {
            let _ = fx.compare_exchange(mine, original, Ordering::Relaxed, Ordering::Relaxed);
        }
    }

    fn update(&mut self, types: Option<Types>, blend: Option<Blend>, fx: &AtomicU32) {
        let Some(types) = types else {
            // A transient invalid table or count drops our FX override but keeps
            // remembered preset patches so disabling later can still restore them
            // if the same table returns.
            self.release_fx(fx);
            return;
        };
        if self.table.is_some_and(|old| old.table != types.table) {
            self.release_fx(fx);
            self.patches = [None; 2];
        }
        self.table = Some(types);
        let plan = blend.and_then(|b| types.plan(b, &self.patches, &mut self.mapped_cache));
        let wanted = plan.as_ref().map_or([None; 2], |p| p.patches);
        let mut kept_unresolved = [None; 2];
        let mut unresolved_n = 0usize;
        for &patch in self.patches.iter().flatten() {
            if !wanted.contains(&Some(patch)) {
                if patch.index < types.count {
                    types.restore(patch, &mut self.mapped_cache);
                } else if unresolved_n < kept_unresolved.len() {
                    kept_unresolved[unresolved_n] = Some(patch);
                    unresolved_n += 1;
                }
            }
        }
        if unresolved_n != 0 {
            // A transiently shrunk count hid an owned patch at the same table
            // address. Restore any remaining owned patches that are still in
            // bounds, release FX, and keep only the unresolved patches until
            // the table count recovers so disabling/missions can still restore
            // every slot we touched.
            for &patch in self.patches.iter().flatten() {
                if wanted.contains(&Some(patch)) && patch.index < types.count {
                    types.restore(patch, &mut self.mapped_cache);
                }
            }
            self.patches = kept_unresolved;
            self.release_fx(fx);
            return;
        }
        for (i, change) in wanted.iter().enumerate() {
            let Some(patch) = *change else { continue };
            let Some(slot) = types.slot(patch.index) else {
                continue;
            };
            if self.patches.contains(&Some(patch))
                && slot.load(Ordering::Relaxed) == patch.replacement
            {
                continue;
            }
            if slot
                .compare_exchange(
                    patch.original,
                    patch.replacement,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_err()
            {
                // Roll back only slots we acquired or already owned. A game
                // write that won this comparison must be left alone.
                for &p in wanted[..i].iter().chain(&self.patches).flatten() {
                    types.restore(p, &mut self.mapped_cache);
                }
                self.patches = [None; 2];
                self.release_fx(fx);
                return;
            }
        }
        self.patches = wanted;
        let Some(plan) = plan else {
            self.release_fx(fx);
            return;
        };
        let now = fx.load(Ordering::Relaxed);
        let owned = self.fx.filter(|&(_, mine)| mine == now);
        if owned.is_none() {
            self.fx = None;
            let current = f32::from_bits(now);
            // Acquire only from the game's finite negative inactive sentinel (e.g. -1.0).
            if !(current.is_finite() && current < 0.0) {
                return;
            }
        }
        let original = owned.map_or(now, |(saved, _)| saved);
        let mine = plan.intensity.to_bits();
        if self.fx == Some((original, mine)) && now == mine {
            return;
        }
        if fx
            .compare_exchange(now, mine, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            self.fx = Some((original, mine));
        }
    }
}

/// The title globals this piece reads for ownership and the active
/// blend, as addresses: the image's, or a test's own.
#[derive(Clone, Copy)]
struct Globals {
    on_mission_flag: usize,
    atmos_preset_mgr_ptr: usize,
    force_type_idx: usize,
    override_type_idx: usize,
}

impl Globals {
    fn at(base: usize) -> Self {
        Self {
            on_mission_flag: base + ON_MISSION_FLAG,
            atmos_preset_mgr_ptr: base + ATMOS_PRESET_MGR_PTR,
            force_type_idx: base + FORCE_TYPE_IDX,
            override_type_idx: base + OVERRIDE_TYPE_IDX,
        }
    }

    /// True only when a story mission or cutscene atmosphere manager owns
    /// weather. Free-roam weather locks (the forced and override type
    /// indices, a freeze) are intentionally allowed so player/trainer
    /// weather selection still receives working rain presets and falling
    /// drops.
    ///
    /// # Safety
    /// The globals are the checked ones ([`ranges_ok`]), or a test's.
    unsafe fn mission_or_cutscene_with(&self, cache: &mut MappedCache) -> bool {
        // SAFETY: the caller's globals.
        unsafe {
            if byte(self.on_mission_flag) != 0 {
                return true;
            }
            let mgr = pointer(self.atmos_preset_mgr_ptr);
            mgr != 0
                && (!mgr.is_multiple_of(4) || !cache.check(mgr, 8, false) || word(mgr + 4) != 0)
        }
    }

    #[cfg(test)]
    fn mission_or_cutscene(&self) -> bool {
        let mut cache = MappedCache::new();
        // SAFETY: a test's globals.
        unsafe { self.mission_or_cutscene_with(&mut cache) }
    }

    /// The active weather blend, honoring the override and forced type
    /// indices before the dynamic cycle's prev/next/interp fields.
    ///
    /// # Safety
    /// As [`Globals::mission_or_cutscene_with`], and `base` is the image
    /// the blend fields were checked in.
    unsafe fn active_blend(&self, base: usize) -> Blend {
        // SAFETY: the caller's globals and image.
        unsafe {
            let override_idx = word(self.override_type_idx) as i32;
            if override_idx >= 0 {
                return Blend {
                    prev: override_idx,
                    next: -1,
                    interp: 0.0,
                };
            }
            let force_idx = word(self.force_type_idx) as i32;
            if force_idx >= 0 {
                return Blend {
                    prev: force_idx,
                    next: -1,
                    interp: 0.0,
                };
            }
            Blend {
                prev: word(base + PREV_TYPE_IDX) as i32,
                next: word(base + NEXT_TYPE_IDX) as i32,
                interp: f32::from_bits(word(base + INTERP)),
            }
        }
    }
}

static STATE: Mutex<State> = Mutex::new(State {
    table: None,
    patches: [None; 2],
    fx: None,
    logged_active: None,
    last_roots: (0, 0),
    mapped_cache: MappedCache::new(),
});

/// After the title's dynamic weather update, on its thread (the shared
/// hook in `crate::weather` took the update's return): re-read the two
/// records being blended and put the rain in, or take ours back out.
/// Only this tick touches the title's weather table and presets.
///
/// # Safety
/// `base` is the checked image ([`ranges_ok`] passed), called
/// synchronously on the title's weather thread immediately after its
/// dynamic weather update, while it owns and keeps the active records
/// live.
pub(crate) unsafe fn tick(base: usize) {
    let enabled = on();
    // A tick already running (a nested update) keeps the state; the
    // next update re-reads everything, so skipping loses nothing.
    let Ok(mut state) = STATE.try_lock() else {
        return;
    };
    if !enabled && state.fx.is_none() && state.patches == [None; 2] {
        DIRTY.store(false, Ordering::Relaxed);
        return;
    }
    let globals = Globals::at(base);
    // SAFETY: on the weather thread after its update. All globals were
    // checked at install. Only this tick holds references into the live
    // weather table.
    unsafe {
        let raw_table = pointer(base + WEATHER_TYPES_PTR);
        let raw_mgr = pointer(globals.atmos_preset_mgr_ptr);
        if raw_table == 0 || (raw_table, raw_mgr) != state.last_roots {
            state.mapped_cache.clear();
            state.last_roots = (raw_table, raw_mgr);
        }
        let types = Types::checked_with(
            raw_table,
            word(base + WEATHER_TYPE_COUNT),
            &mut state.mapped_cache,
        );
        let mission = globals.mission_or_cutscene_with(&mut state.mapped_cache);
        let blend = (enabled && !mission).then(|| globals.active_blend(base));
        let fx = AtomicU32::from_ptr((base + RAIN_FX_OVERRIDE) as *mut u32);
        state.update(types, blend, fx);
        DIRTY.store(
            state.fx.is_some() || state.patches.iter().any(Option::is_some),
            Ordering::Relaxed,
        );
        let active_key = state.fx.map(|(_, mine)| {
            let b = blend.unwrap_or(Blend {
                prev: -1,
                next: -1,
                interp: 0.0,
            });
            let patched = state.patches.iter().flatten().count() as u8;
            (b.prev, b.next, patched, f32::from_bits(mine))
        });
        let compact = active_key.map(|(p, n, c, _)| (p, n, c));
        if compact != state.logged_active {
            state.logged_active = compact;
            if let Some((prev, next, patched, intensity)) = active_key {
                tracing::info!(
                    prev,
                    next,
                    patched,
                    intensity,
                    "rain fix: driving falling rain"
                );
            } else {
                let reason = if !enabled {
                    "disabled"
                } else if mission {
                    "mission_or_cutscene"
                } else {
                    "dry_or_external"
                };
                tracing::info!(reason, "rain fix: released");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interp_and_missing_next_type_preserve_rain() {
        assert_eq!(sanitize_interp(f32::NAN), 0.0);
        assert_eq!(sanitize_interp(1.5), 1.0);
        assert_eq!(sanitize_interp(-0.2), 0.0);
        assert_eq!(blend_rain(0.75, -1, 0.0, 1.0), 0.75);
        assert_eq!(blend_rain(0.75, 8, 0.25, 0.5), 0.5);
    }

    #[test]
    fn every_wet_kind_has_a_rainy_base_type() {
        for kind in [
            0x54A6_9840,
            0x7D71_0BF6,
            0xE726_79D5,
            0x995C_7F44,
            0x7C1C_4A13,
            0x6515_D1FA,
            0xB677_829F,
            0x606D_FA69,
        ] {
            assert!(
                rainy_base(kind).is_some_and(|b| (7..=12).contains(&b) && b != 9),
                "{kind:#x}"
            );
        }
        assert_eq!(rainy_base(0x614A_1F91), None); // Sunny
    }

    const WET: Blend = Blend {
        prev: 17,
        next: -1,
        interp: 1.0,
    };
    const DRY: Blend = Blend {
        prev: 0,
        next: -1,
        interp: 0.0,
    };

    // Synthetic title layout, including real pointers and the field offsets used by the hook.
    struct World {
        records: [AtomicUsize; 19 * TYPE_STRIDE / 8],
        wet: [AtomicU32; 7],
        dry: [AtomicU32; 7],
        kind: AtomicU32,
        fx: AtomicU32,
    }

    impl World {
        fn new() -> Self {
            Self {
                records: std::array::from_fn(|_| AtomicUsize::new(0)),
                wet: std::array::from_fn(|_| AtomicU32::new(0.75f32.to_bits())),
                dry: std::array::from_fn(|_| AtomicU32::new(0)),
                kind: AtomicU32::new(0x54A6_9840),
                fx: AtomicU32::new((-1.0f32).to_bits()),
            }
        }

        fn init(&self) -> Types {
            let table = self.records.as_ptr() as usize;
            let types = Types::checked(table, 19).unwrap();
            for i in RAINY_BASE_TYPES {
                types
                    .slot(i)
                    .unwrap()
                    .store(self.wet.as_ptr() as usize, Ordering::Relaxed);
            }
            for i in [17, 18] {
                self.records[(i * TYPE_STRIDE + TYPE_KIND) / 8]
                    .store(self.kind.as_ptr() as usize, Ordering::Relaxed);
                types
                    .slot(i)
                    .unwrap()
                    .store(self.dry.as_ptr() as usize, Ordering::Relaxed);
            }
            types
        }

        fn intensity(&self) -> f32 {
            f32::from_bits(self.fx.load(Ordering::Relaxed))
        }
    }

    #[test]
    fn checked_addresses_only() {
        // The globals' ranges: an image too small, or a base that is no
        // image, is refused without reading it.
        assert!(!ranges_ok(usize::MAX - 1, usize::MAX));
        assert!(!ranges_ok(0x10000, 32));
        assert!(!ranges_ok(0, 0xB00_0000));
        for addr in [0, 1, 0x10000 - 8, usize::MAX - 7, usize::MAX] {
            assert!(Types::checked(addr, 19).is_none());
        }
        let world = World::new();
        let types = world.init();
        assert!(Types::checked(types.table, MAX_TYPES + 1).is_none());
        assert!(Types::checked(types.table, 17).is_none());
        assert!(Types::checked(types.table + 1, 19).is_none());
        assert!(types.record(usize::MAX).is_none());
        assert!(types.record(19).is_none());
        assert!(preset_rain(usize::MAX - 3).is_none());
    }

    #[test]
    fn the_default_is_the_one_the_settings_name() {
        let named = clancy_game::settings::Target::RainFix.layer_default();
        assert_eq!(named, Some(if DEFAULT_ON { "on" } else { "off" }));
        // The menu line: live and active only where the shared hook
        // stands and the globals checked out.
        use crate::weather::{PLACED_DIFFERS, PLACED_NOT_ASKED, PLACED_OTHER_BUILD, PLACED_YES};
        assert_eq!(status_of(PLACED_YES, true, true), "active");
        assert_eq!(status_of(PLACED_YES, true, false), "");
        assert!(status_of(PLACED_YES, false, true).starts_with("left out"));
        assert_eq!(
            status_of(PLACED_OTHER_BUILD, false, true),
            "not for this game build (1.0.2.1 only)"
        );
        assert!(status_of(PLACED_DIFFERS, false, true).starts_with("left out"));
        assert_eq!(
            status_of(PLACED_NOT_ASKED, false, true),
            "on from the next start"
        );
        assert_eq!(status_of(PLACED_NOT_ASKED, false, false), "");
        // The offsets are the port's, and distinct.
        let offsets = [
            WEATHER_TYPE_COUNT,
            WEATHER_TYPES_PTR,
            PREV_TYPE_IDX,
            NEXT_TYPE_IDX,
            INTERP,
            RAIN_FX_OVERRIDE,
            ON_MISSION_FLAG,
            ATMOS_PRESET_MGR_PTR,
            FORCE_TYPE_IDX,
            OVERRIDE_TYPE_IDX,
        ];
        let mut sorted = offsets.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), offsets.len());
        assert_eq!(FORCE_TYPE_IDX, 0xAB4_61CC, "the weather fix's forced type");
    }

    #[test]
    fn wet_blend_releases_both_presets_and_fx_on_dry_or_disable() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        for stop in [Some(DRY), None] {
            state.update(
                Some(types),
                Some(Blend {
                    next: 0,
                    interp: 0.5,
                    ..WET
                }),
                &world.fx,
            );
            assert_eq!(world.intensity(), 0.375);
            assert_eq!(types.preset(17), types.preset(8));
            assert_eq!(types.preset(18), Some(world.dry.as_ptr() as usize));
            state.update(Some(types), Some(Blend { next: 18, ..WET }), &world.fx);
            assert_eq!(types.preset(18), types.preset(8));
            assert_eq!(world.intensity(), 0.75);
            state.update(Some(types), stop, &world.fx);
            for index in [17, 18] {
                assert_eq!(types.preset(index), Some(world.dry.as_ptr() as usize));
            }
            assert_eq!(world.intensity(), -1.0);
        }
    }

    #[test]
    fn load_rechecks_rebuilt_records_and_never_restores_into_another_table() {
        let a = World::new();
        let b = World::new();
        let mut state = State::default();
        let first = a.init();
        state.update(Some(first), Some(WET), &a.fx);
        a.init();
        state.update(Some(first), Some(WET), &a.fx);
        assert_eq!(first.preset(17), first.preset(8));
        let second = b.init();
        state.update(Some(second), Some(WET), &a.fx);
        assert_eq!(second.preset(17), second.preset(8));
        state.update(Some(second), None, &a.fx);
        assert_eq!(second.preset(17), Some(b.dry.as_ptr() as usize));
        assert_eq!(first.preset(17), first.preset(8));
        assert_eq!(a.intensity(), -1.0);
        state.update(Some(second), Some(WET), &a.fx);
        state.update(None, None, &a.fx);
        assert_eq!(a.intensity(), -1.0);
    }

    #[test]
    fn shrunk_count_at_same_table_preserves_patch_until_recovery() {
        let world = World::new();
        let full = world.init();
        let mut state = State::default();
        // Patch index 18 at count = 19.
        state.update(
            Some(full),
            Some(Blend {
                prev: 18,
                next: -1,
                interp: 0.0,
            }),
            &world.fx,
        );
        assert_eq!(full.preset(18), full.preset(8));
        assert_eq!(world.intensity(), 0.75);
        // Transiently shrunk count = 18 at the same table address hides index 18.
        let shrunk = Types::checked(full.table, 18).unwrap();
        state.update(Some(shrunk), None, &world.fx);
        assert_eq!(world.intensity(), -1.0);
        // Count recovers to 19 while disabled/in-mission: index 18 restores cleanly.
        state.update(Some(full), None, &world.fx);
        assert_eq!(full.preset(18), Some(world.dry.as_ptr() as usize));
        assert_eq!(world.intensity(), -1.0);
    }

    #[test]
    fn transient_unavailable_table_preserves_patches_until_restore() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        // valid -> unavailable (None) -> same table -> off
        state.update(Some(types), Some(WET), &world.fx);
        assert_eq!(types.preset(17), types.preset(8));
        assert_eq!(world.intensity(), 0.75);
        state.update(None, Some(WET), &world.fx);
        assert_eq!(world.intensity(), -1.0);
        // Same table returns while Rain Fix is now disabled: original preset restores.
        state.update(Some(types), None, &world.fx);
        assert_eq!(types.preset(17), Some(world.dry.as_ptr() as usize));
        assert_eq!(world.intensity(), -1.0);
    }

    #[test]
    fn new_game_owned_values_survive_release_and_wet_updates() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        // Pre-existing external or non-finite FX overrides are never stomped during wet weather.
        for special in [0.25f32, f32::INFINITY, f32::NAN] {
            let bits = special.to_bits();
            world.fx.store(bits, Ordering::Relaxed);
            state.update(Some(types), Some(WET), &world.fx);
            assert_eq!(world.fx.load(Ordering::Relaxed), bits);
            state.update(Some(types), None, &world.fx);
            assert_eq!(world.fx.load(Ordering::Relaxed), bits);
        }

        // Once the game clears its override back to -1.0, Rain Fix drives it,
        // then yields immediately if the game writes a new non-negative value mid-rain.
        world.fx.store((-1.0f32).to_bits(), Ordering::Relaxed);
        state.update(Some(types), Some(WET), &world.fx);
        assert_eq!(world.intensity(), 0.75);
        types.slot(17).unwrap().store(0, Ordering::Relaxed);
        world.fx.store(0.1f32.to_bits(), Ordering::Relaxed);
        state.update(Some(types), Some(WET), &world.fx);
        assert_eq!(types.preset(17), types.preset(8));
        assert_eq!(world.intensity(), 0.1);
        state.update(Some(types), None, &world.fx);
        assert_eq!(types.preset(17), Some(0));
        assert_eq!(world.intensity(), 0.1);
        // Once the game resets FX back to -1.0, Rain Fix resumes cleanly.
        world.fx.store((-1.0f32).to_bits(), Ordering::Relaxed);
        state.update(Some(types), Some(WET), &world.fx);
        assert_eq!(world.intensity(), 0.75);
        state.update(Some(types), None, &world.fx);
        assert_eq!(world.intensity(), -1.0);
        assert_eq!(types.preset(17), Some(0));
    }

    #[test]
    fn invalid_or_partial_weather_never_leaves_a_partial_patch() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        let bad = usize::MAX - 3;
        for index in [12, 18] {
            types.slot(index).unwrap().store(bad, Ordering::Relaxed);
            state.update(Some(types), Some(Blend { next: 18, ..WET }), &world.fx);
            assert_eq!(types.preset(17), Some(world.dry.as_ptr() as usize));
            assert_eq!(world.intensity(), -1.0);
            world.init();
        }
        state.update(Some(types), Some(WET), &world.fx);
        state.update(Some(types), Some(Blend { next: 19, ..WET }), &world.fx);
        assert_eq!(world.intensity(), -1.0);
        assert_eq!(types.preset(17), Some(world.dry.as_ptr() as usize));
        world.wet[6].store(f32::NAN.to_bits(), Ordering::Relaxed);
        state.update(Some(types), Some(WET), &world.fx);
        assert_eq!(world.intensity(), -1.0);
    }

    #[test]
    fn working_rain_is_left_in_place_and_particle_intensity_is_capped() {
        let world = World::new();
        let types = world.init();
        world.wet[6].store(1.5f32.to_bits(), Ordering::Relaxed);
        let mut state = State::default();
        state.update(Some(types), Some(Blend { prev: 8, ..WET }), &world.fx);
        assert_eq!(state.patches, [None; 2]);
        assert_eq!(world.intensity(), 1.0);
        state.update(Some(types), Some(DRY), &world.fx);
        assert_eq!(world.intensity(), -1.0);
    }

    #[test]
    fn mission_and_cutscene_own_weather_while_forced_freeroam_stays_active() {
        use std::sync::atomic::AtomicU8;
        let mission = AtomicU8::new(0);
        let manager = [AtomicU32::new(0), AtomicU32::new(0)];
        let mgr = AtomicUsize::new(manager.as_ptr() as usize);
        let force = AtomicU32::new(17);
        let override_type = AtomicU32::new(u32::MAX);
        let globals = Globals {
            on_mission_flag: mission.as_ptr() as usize,
            atmos_preset_mgr_ptr: mgr.as_ptr() as usize,
            force_type_idx: force.as_ptr() as usize,
            override_type_idx: override_type.as_ptr() as usize,
        };
        // The blend fields are not read while a type is forced or
        // overridden, so no image base is needed here.
        let blend = |g: &Globals| unsafe { g.active_blend(0) };
        // Trainer/player forced weather + freeze in free roam must NOT disable Rain Fix.
        assert!(!globals.mission_or_cutscene());
        assert_eq!(
            blend(&globals),
            Blend {
                prev: 17,
                next: -1,
                interp: 0.0,
            }
        );
        // Override takes precedence over force.
        override_type.store(18, Ordering::Relaxed);
        assert_eq!(
            blend(&globals),
            Blend {
                prev: 18,
                next: -1,
                interp: 0.0,
            }
        );
        // End-to-end: forced regional wet type gets patched and drives FX override.
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        state.update(Some(types), Some(blend(&globals)), &world.fx);
        assert_eq!(types.preset(18), types.preset(8));
        assert_eq!(world.intensity(), 0.75);

        // Mission flag and cutscene atmosphere manager DO yield ownership.
        mission.store(1, Ordering::Relaxed);
        assert!(globals.mission_or_cutscene());
        mission.store(0, Ordering::Relaxed);
        assert!(!globals.mission_or_cutscene());

        manager[1].store(1, Ordering::Relaxed);
        assert!(globals.mission_or_cutscene());
        manager[1].store(0, Ordering::Relaxed);
        assert!(!globals.mission_or_cutscene());

        mgr.store(usize::MAX - 3, Ordering::Relaxed);
        assert!(globals.mission_or_cutscene());
    }

    #[test]
    fn shrink_and_blend_change_with_two_owned_patches_restores_in_bounds_slot() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();
        let orig_17 = types.preset(17);
        let orig_18 = types.preset(18);
        assert_ne!(orig_17, types.preset(8));
        assert_ne!(orig_18, types.preset(8));

        // Acquire two owned patches simultaneously: index 17 and index 18.
        state.update(
            Some(types),
            Some(Blend {
                prev: 17,
                next: 18,
                interp: 0.5,
            }),
            &world.fx,
        );
        assert_eq!(types.preset(17), types.preset(8));
        assert_eq!(types.preset(18), types.preset(8));

        // Same tick: table shrinks to hide index 18 while blend changes to keep
        // only index 17 wanted. Index 17 must be restored before bailing out,
        // and index 18 must remain tracked until the count recovers.
        let shrunk = Types { count: 18, ..types };
        state.update(
            Some(shrunk),
            Some(Blend {
                prev: 17,
                next: -1,
                interp: 0.0,
            }),
            &world.fx,
        );
        assert_eq!(types.preset(17), orig_17);
        assert_eq!(types.preset(18), types.preset(8));
        assert_eq!(world.intensity(), -1.0);

        // Once count recovers and weather clears, index 18 is restored too.
        state.update(
            Some(types),
            Some(Blend {
                prev: 0,
                next: -1,
                interp: 0.0,
            }),
            &world.fx,
        );
        assert_eq!(types.preset(17), orig_17);
        assert_eq!(types.preset(18), orig_18);
    }

    #[test]
    fn mapped_cache_reuses_verified_regions_without_repeat_probes() {
        let world = World::new();
        let types = world.init();
        let mut state = State::default();

        // First wet tick probes the regions once.
        state.update(Some(types), Some(WET), &world.fx);
        let probes_after_first = state.mapped_cache.probes;
        assert!(probes_after_first >= 1);

        // Repeated steady-state ticks (wet and dry) incur zero additional VirtualQuery probes.
        for _ in 0..10 {
            state.update(Some(types), Some(WET), &world.fx);
            state.update(Some(types), Some(DRY), &world.fx);
        }
        assert_eq!(state.mapped_cache.probes, probes_after_first);

        // Read-only cached region must not satisfy a write=true request without probing.
        let mut cache = MappedCache::new();
        cache.record(MappedRegion {
            base: types.table,
            end: types.table + 0x1000,
            writable: false,
        });
        assert!(cache.check(types.table, 8, false));
        assert_eq!(cache.probes, 0);
        assert!(cache.check(types.table, 8, true));
        assert_eq!(cache.probes, 1);

        // Invalid/unmapped addresses are never cached.
        assert!(!cache.check(0, 4, false));
        assert!(!cache.check(usize::MAX - 3, 4, false));

        // Clearing forces a fresh probe.
        let before_clear = cache.probes;
        cache.clear();
        assert!(cache.check(types.table, 8, true));
        assert_eq!(cache.probes, before_clear + 1);
    }
}
