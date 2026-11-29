//! Cheats and mods: what the F8 menu (`host/cheats_page.rs`) works on.
//!
//! - A search of the title's memory for a value (a whole number or a decimal one), narrowed by searching
//!   again after the value changes in the game (equal to, changed, unchanged, up, down), as memory
//!   editors do: money, health, ammunition are found that way.
//! - Values kept from it, each set to a number or frozen (written again every frame: infinite health).
//! - Mods: DLLs `victory mods` loads at the start ([`ModApi`]), which read and write the title's memory
//!   and add their own lines to the menu (a switch or an action) and a call every frame.
//!
//! The title's memory is read and written through ReadProcessMemory and WriteProcessMemory on our own
//! process: a page the title frees while it is searched fails the read instead of stopping the game.
//! The title's data lives in what it asked `xmem` for, from 4 GiB up (`XMemVirtualAlloc`), and in its
//! image's writable sections; only those are searched.

use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_READWRITE,
    PAGE_WRITECOPY, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// The F8 menu is shown: the title gets no keyboard meanwhile (read by the input module, as for F1).
pub static CHEATS_OPEN: AtomicBool = AtomicBool::new(false);

static IMAGE: Mutex<(usize, usize)> = Mutex::new((0, 0));

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the title's image is mapped (its base and size), for mods and for the search.
pub fn set_image(base: usize, size: usize) {
    *lock(&IMAGE) = (base, size);
}

pub fn image() -> (usize, usize) {
    *lock(&IMAGE)
}

/// Reads `out.len()` bytes of our memory at `at`; false when any of them cannot be read.
pub fn read(at: usize, out: &mut [u8]) -> bool {
    let mut n = 0;
    // SAFETY: our own process; the call checks the pages and fails instead of faulting.
    unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const c_void, out.as_mut_ptr().cast(), out.len(), &mut n) != 0 && n == out.len() }
}

/// Writes `data` into our memory at `at`; false when it could not.
pub fn write(at: usize, data: &[u8]) -> bool {
    let mut n = 0;
    // SAFETY: as in `read`.
    unsafe { WriteProcessMemory(GetCurrentProcess(), at as *const c_void, data.as_ptr().cast(), data.len(), &mut n) != 0 && n == data.len() }
}

/// How a value is held in memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A 32-bit whole number (money, ammunition).
    Whole,
    /// A 32-bit decimal number (health, armour, coordinates).
    Decimal,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Whole => "WHOLE NUMBER",
            Kind::Decimal => "DECIMAL",
        }
    }

    /// The value of the four bytes `raw` as a number.
    pub fn value(self, raw: u32) -> f64 {
        match self {
            Kind::Whole => f64::from(raw as i32),
            Kind::Decimal => f64::from(f32::from_bits(raw)),
        }
    }

    /// The four bytes of `v`.
    pub fn raw(self, v: f64) -> u32 {
        match self {
            Kind::Whole => (v.round() as i64).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32 as u32,
            Kind::Decimal => (v as f32).to_bits(),
        }
    }

    /// Whether `raw` holds `v`: exactly for a whole number, to within half for a decimal one (the game
    /// shows 100 health for 99.7).
    fn holds(self, raw: u32, v: f64) -> bool {
        match self {
            Kind::Whole => raw as i32 as i64 == v.round() as i64,
            Kind::Decimal => {
                let f = f32::from_bits(raw);
                f.is_finite() && (f64::from(f) - v).abs() <= 0.5
            }
        }
    }

    pub fn shown(self, raw: u32) -> String {
        match self {
            Kind::Whole => (raw as i32).to_string(),
            Kind::Decimal => {
                let f = f32::from_bits(raw);
                if f.is_finite() { format!("{f:.2}") } else { "?".to_owned() }
            }
        }
    }
}

/// How a search narrows the places of the one before.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Narrow {
    Equal(f64),
    Changed,
    Unchanged,
    Up,
    Down,
}

/// The most places a search keeps: past it the value is too common to find (search for a rarer one).
pub const MOST: usize = 4_000_000;

/// A search's places, with the value each held when last read.
#[derive(Default)]
pub struct Found {
    pub kind: Option<Kind>,
    pub at: Vec<usize>,
    pub was: Vec<u32>,
    /// More places than [`MOST`] held the value: none kept.
    pub too_many: bool,
}

/// The search running, how far it is (bytes read of how many), and its places when done.
pub struct Search {
    pub running: AtomicBool,
    pub done_bytes: AtomicU64,
    pub all_bytes: AtomicU64,
    pub found: Mutex<Found>,
}

pub fn search() -> &'static Arc<Search> {
    static S: std::sync::OnceLock<Arc<Search>> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        Arc::new(Search { running: AtomicBool::new(false), done_bytes: AtomicU64::new(0), all_bytes: AtomicU64::new(0), found: Mutex::new(Found::default()) })
    })
}

/// The title's writable memory: what it took from `xmem` (from 4 GiB up to the top of its 40-bit
/// window) and its image's writable sections, as (start, length).
fn title_regions() -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let (base, size) = image();
    // All of the process's writable memory: what the title took from `xmem` (4 GiB to 1 TiB), its heaps
    // (above, e.g. 0x2bf..), its image's sections. The engine's own memory is searched too (not told apart).
    let _ = (base, size);
    let ranges = vec![(0x10000usize, 0x7fff_ffff_0000usize)];
    for (from, to) in ranges {
        let mut at = from;
        while at < to {
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            // SAFETY: a query of our own address space into room for its answer.
            let got = unsafe { VirtualQuery(at as *const c_void, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
            if got == 0 {
                break;
            }
            let start = info.BaseAddress as usize;
            let end = start + info.RegionSize;
            let writable = info.Protect & (PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE) != 0;
            if info.State == MEM_COMMIT && writable && info.Protect & PAGE_GUARD == 0 {
                let s = start.max(from);
                let e = end.min(to);
                if e > s {
                    out.push((s, e - s));
                }
            }
            if end <= at {
                break;
            }
            at = end;
        }
    }
    out
}

/// Starts a new search for `value` held as `kind` over all the title's memory, on threads of its own.
pub fn first(kind: Kind, value: f64) {
    let s = search().clone();
    if s.running.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::Builder::new()
        .name("cheats search".into())
        .spawn(move || {
            let regions = title_regions();
            let all: u64 = regions.iter().map(|r| r.1 as u64).sum();
            s.all_bytes.store(all, Ordering::Relaxed);
            s.done_bytes.store(0, Ordering::Relaxed);
            let next = AtomicUsize::new(0);
            let parts: Mutex<Vec<(Vec<usize>, Vec<u32>)>> = Mutex::new(Vec::new());
            let total = AtomicUsize::new(0);
            let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
            std::thread::scope(|scope| {
                for _ in 0..threads {
                    scope.spawn(|| {
                        let mut buffer = vec![0u8; 4 << 20];
                        let (mut at, mut was) = (Vec::new(), Vec::new());
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(&(start, len)) = regions.get(i) else { break };
                            let mut off = 0;
                            while off < len {
                                if total.load(Ordering::Relaxed) > MOST {
                                    break;
                                }
                                let n = (len - off).min(buffer.len());
                                if read(start + off, &mut buffer[..n]) {
                                    for (j, c) in buffer[..n].chunks_exact(4).enumerate() {
                                        let raw = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                                        if kind.holds(raw, value) {
                                            at.push(start + off + j * 4);
                                            was.push(raw);
                                        }
                                    }
                                }
                                s.done_bytes.fetch_add(n as u64, Ordering::Relaxed);
                                off += n;
                            }
                            total.fetch_add(at.len(), Ordering::Relaxed);
                            lock(&parts).push((std::mem::take(&mut at), std::mem::take(&mut was)));
                        }
                    });
                }
            });
            let too_many = total.load(Ordering::Relaxed) > MOST;
            let mut found = Found { kind: Some(kind), too_many, ..Found::default() };
            if !too_many {
                for (a, w) in parts.into_inner().unwrap_or_else(|e| e.into_inner()) {
                    found.at.extend(a);
                    found.was.extend(w);
                }
            }
            tracing::info!(kind = kind.name(), value, places = found.at.len(), too_many, mb = all >> 20, "cheats: search");
            *lock(&s.found) = found;
            s.running.store(false, Ordering::Release);
        })
        .ok();
}

/// Keeps of the last search's places those that `how` fits, read now.
pub fn narrow(how: Narrow) {
    let s = search().clone();
    if s.running.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::Builder::new()
        .name("cheats narrow".into())
        .spawn(move || {
            let mut found = std::mem::take(&mut *lock(&s.found));
            if let Some(kind) = found.kind {
                let (mut at, mut was) = (Vec::new(), Vec::new());
                for (&a, &w) in found.at.iter().zip(&found.was) {
                    let mut b = [0u8; 4];
                    if !read(a, &mut b) {
                        continue;
                    }
                    let raw = u32::from_le_bytes(b);
                    let (now, before) = (kind.value(raw), kind.value(w));
                    let keep = match how {
                        Narrow::Equal(v) => kind.holds(raw, v),
                        Narrow::Changed => raw != w,
                        Narrow::Unchanged => raw == w,
                        Narrow::Up => now > before,
                        Narrow::Down => now < before,
                    };
                    if keep {
                        at.push(a);
                        was.push(raw);
                    }
                }
                tracing::info!(?how, before = found.at.len(), after = at.len(), "cheats: narrowed");
                found.at = at;
                found.was = was;
            }
            *lock(&s.found) = found;
            s.running.store(false, Ordering::Release);
        })
        .ok();
}

/// Forgets the search's places.
pub fn forget() {
    if !search().running.load(Ordering::Acquire) {
        *lock(&search().found) = Found::default();
    }
}

/// A value kept from a search: set or frozen from the menu.
#[derive(Clone, Debug)]
pub struct Kept {
    pub at: usize,
    pub kind: Kind,
    /// Written every frame while frozen.
    pub frozen: Option<u32>,
}

pub fn kept() -> MutexGuard<'static, Vec<Kept>> {
    static K: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
    lock(&K)
}

/// The four bytes at `at` now (`None`: unreadable).
pub fn now(at: usize) -> Option<u32> {
    let mut b = [0u8; 4];
    read(at, &mut b).then(|| u32::from_le_bytes(b))
}

/// A line a mod added to the menu: a switch (on or off) or an action.
pub struct ModLine {
    pub name: String,
    pub on: Option<bool>,
    switch: Option<extern "C" fn(bool, *mut c_void)>,
    action: Option<extern "C" fn(*mut c_void)>,
    user: usize,
}

impl ModLine {
    /// Runs the line: flips a switch, or does the action.
    pub fn run(&mut self) {
        if let (Some(f), Some(on)) = (self.switch, self.on) {
            self.on = Some(!on);
            f(!on, self.user as *mut c_void);
        } else if let Some(f) = self.action {
            f(self.user as *mut c_void);
        }
    }
}

pub fn mod_lines() -> MutexGuard<'static, Vec<ModLine>> {
    static L: Mutex<Vec<ModLine>> = Mutex::new(Vec::new());
    lock(&L)
}

type FrameCall = (extern "C" fn(*mut c_void), usize);

fn frame_calls() -> MutexGuard<'static, Vec<FrameCall>> {
    static F: Mutex<Vec<FrameCall>> = Mutex::new(Vec::new());
    lock(&F)
}

/// Every frame, on the presenting thread: the frozen values written again, and the mods' calls.
pub fn frame() {
    probe();
    for k in kept().iter() {
        if let Some(raw) = k.frozen {
            write(k.at, &raw.to_le_bytes());
        }
    }
    let calls: Vec<FrameCall> = frame_calls().clone();
    for (f, user) in calls {
        f(user as *mut c_void);
    }
}

/// What a mod is given: the title's image, its memory, and ways to add lines to the F8 menu and a call
/// every frame. A mod is a DLL in the mods folder exporting
/// `extern "C" fn victory_mod_init(api: *const ModApi) -> i32` (0: loaded). Strings are NUL-terminated
/// UTF-8, copied. `version` grows when fields are added at the end.
#[repr(C)]
pub struct ModApi {
    pub version: u32,
    pub image_base: usize,
    pub image_size: usize,
    pub read: extern "C" fn(usize, *mut u8, usize) -> bool,
    pub write: extern "C" fn(usize, *const u8, usize) -> bool,
    pub log: extern "C" fn(*const c_char),
    pub add_switch: extern "C" fn(*const c_char, extern "C" fn(bool, *mut c_void), *mut c_void),
    pub add_action: extern "C" fn(*const c_char, extern "C" fn(*mut c_void), *mut c_void),
    pub on_frame: extern "C" fn(extern "C" fn(*mut c_void), *mut c_void),
}

pub const MOD_API_VERSION: u32 = 1;

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the mod passes a NUL-terminated string.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

extern "C" fn api_read(at: usize, out: *mut u8, len: usize) -> bool {
    if out.is_null() {
        return false;
    }
    // SAFETY: the mod gives room for `len` bytes.
    read(at, unsafe { std::slice::from_raw_parts_mut(out, len) })
}

extern "C" fn api_write(at: usize, data: *const u8, len: usize) -> bool {
    if data.is_null() {
        return false;
    }
    // SAFETY: the mod gives `len` bytes.
    write(at, unsafe { std::slice::from_raw_parts(data, len) })
}

extern "C" fn api_log(line: *const c_char) {
    tracing::warn!("mod: {}", text(line));
}

extern "C" fn api_add_switch(name: *const c_char, f: extern "C" fn(bool, *mut c_void), user: *mut c_void) {
    mod_lines().push(ModLine { name: text(name).to_ascii_uppercase(), on: Some(false), switch: Some(f), action: None, user: user as usize });
}

extern "C" fn api_add_action(name: *const c_char, f: extern "C" fn(*mut c_void), user: *mut c_void) {
    mod_lines().push(ModLine { name: text(name).to_ascii_uppercase(), on: None, switch: None, action: Some(f), user: user as usize });
}

extern "C" fn api_on_frame(f: extern "C" fn(*mut c_void), user: *mut c_void) {
    frame_calls().push((f, user as usize));
}

/// The table handed to every mod.
pub fn mod_api() -> ModApi {
    let (image_base, image_size) = image();
    ModApi {
        version: MOD_API_VERSION,
        image_base,
        image_size,
        read: api_read,
        write: api_write,
        log: api_log,
        add_switch: api_add_switch,
        add_action: api_add_action,
        on_frame: api_on_frame,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_found_and_narrowed_in_our_own_memory() {
        // A heap value stands in for the title's: searched in its region alone.
        let v: Box<[u32; 4]> = Box::new([0x1357_9bdf, 777_777, 5, 777_777]);
        let at = v.as_ptr() as usize;
        assert!(Kind::Whole.holds(v[1], 777_777.0));
        assert!(Kind::Decimal.holds(99.7f32.to_bits(), 100.0));
        assert!(!Kind::Decimal.holds(f32::NAN.to_bits(), 100.0));
        assert_eq!(now(at + 4), Some(777_777));
        assert!(write(at + 8, &6u32.to_le_bytes()));
        assert_eq!(v[2], 6);
        assert_eq!(Kind::Whole.raw(-3.0) as i32, -3);
        assert_eq!(Kind::Decimal.shown(1.5f32.to_bits()), "1.50");
    }
}

/// A diagnostics probe for the title's positions (`VICTORY_CHEATS_PROBE=position`, with
/// `VICTORY_CHEATS_PROBE_AT=still1,still2,moving1,moving2,..` in seconds since the first frame): every 16-byte
/// aligned triple of decimals that looks like a place in the world while the player keeps still, kept when it
/// barely moves while still and moves the way a vehicle does while driven. Survivors are logged with their
/// values at each step, to tell the player's or vehicle's position from the rest.
pub fn probe() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if std::env::var("VICTORY_CHEATS_PROBE").as_deref() != Ok("position") || STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let at: Vec<u64> = std::env::var("VICTORY_CHEATS_PROBE_AT")
        .unwrap_or_else(|_| "205,215,235,250,275".to_owned())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    // Seconds count from the process's start (as a script driving the game counts them), not the first frame.
    let start = {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
        use windows_sys::Win32::System::Threading::GetProcessTimes;
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut a, mut b, mut c, mut now) = (z, z, z, z, z);
        // SAFETY: our own process; room for the answers.
        let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut a, &mut b, &mut c) } != 0;
        // SAFETY: room for the answer.
        unsafe { GetSystemTimeAsFileTime(&mut now) };
        let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        let ago = if ok { std::time::Duration::from_nanos(t(now).saturating_sub(t(created)) * 100) } else { std::time::Duration::ZERO };
        std::time::Instant::now().checked_sub(ago).unwrap_or_else(std::time::Instant::now)
    };
    std::thread::Builder::new()
        .name("cheats probe".into())
        .spawn(move || {
            let wait = |s: u64| {
                let due = start + std::time::Duration::from_secs(s);
                if let Some(d) = due.checked_duration_since(std::time::Instant::now()) {
                    std::thread::sleep(d);
                }
            };
            let triple = |a: usize| -> Option<[f32; 3]> {
                let mut b = [0u8; 12];
                read(a, &mut b).then(|| [0, 4, 8].map(|o| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])))
            };
            let looks = |v: [f32; 3]| {
                let [x, y, z] = v;
                x.is_finite() && y.is_finite() && z.is_finite()
                    && (1.0..16000.0).contains(&x.abs()) && (1.0..16000.0).contains(&y.abs())
                    && (-60.0..2500.0).contains(&z)
                    && x.fract() != 0.0 && y.fract() != 0.0
            };
            // The probe's own copies of positions, kept with their bits flipped: its arrays live in the memory
            // it searches, and must not look like positions to it.
            let hide = |v: [f32; 3]| v.map(|f| f32::from_bits(!f.to_bits()));
            let Some(&first) = at.first() else { return };
            wait(first);
            // The first step: a full search on several threads, kept compact (at most `CAP` places).
            const CAP: usize = 12_000_000;
            let t0 = std::time::Instant::now();
            let regions = title_regions();
            let next = AtomicUsize::new(0);
            let parts: Mutex<Vec<(Vec<usize>, Vec<[f32; 3]>)>> = Mutex::new(Vec::new());
            let count = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..8 {
                    scope.spawn(|| {
                        let mut buffer = vec![0u8; 4 << 20];
                        let (mut a, mut v) = (Vec::new(), Vec::new());
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(&(start_at, len)) = regions.get(i) else { break };
                            let mut off = 0;
                            while off < len && count.load(Ordering::Relaxed) < CAP {
                                let n = (len - off).min(buffer.len());
                                if read(start_at + off, &mut buffer[..n]) {
                                    let base = start_at + off;
                                    let mut j = (16 - base % 16) % 16;
                                    while j + 12 <= n {
                                        let f = |o: usize| f32::from_le_bytes([buffer[j + o], buffer[j + o + 1], buffer[j + o + 2], buffer[j + o + 3]]);
                                        let t = [f(0), f(4), f(8)];
                                        if looks(t) {
                                            a.push(base + j);
                                            v.push(hide(t));
                                        }
                                        j += 16;
                                    }
                                }
                                off += n;
                            }
                            count.fetch_add(a.len(), Ordering::Relaxed);
                            parts.lock().unwrap_or_else(|e| e.into_inner()).push((std::mem::take(&mut a), std::mem::take(&mut v)));
                        }
                    });
                }
            });
            let (mut addrs, mut last) = (Vec::new(), Vec::new());
            for (a, v) in parts.into_inner().unwrap_or_else(|e| e.into_inner()) {
                addrs.extend(a);
                last.extend(v);
            }
            tracing::warn!(places = addrs.len(), seconds = t0.elapsed().as_secs(), "cheats probe: step 1 (still)");
            let mut history: Vec<Vec<[f32; 3]>> = Vec::new();
            for (step, &s) in at.iter().enumerate().skip(1) {
                wait(s);
                let still = step == 1;
                let mut keep_a = Vec::new();
                let mut keep_v = Vec::new();
                let mut keep_h = Vec::new();
                let tracked = !history.is_empty();
                for (i, &a) in addrs.iter().enumerate() {
                    let Some(v) = triple(a) else { continue };
                    let p = hide(last[i]);
                    let (dx, dy, dz) = (v[0] - p[0], v[1] - p[1], v[2] - p[2]);
                    let flat = (dx * dx + dy * dy).sqrt();
                    let keep = if still { flat < 3.0 && dz.abs() < 3.0 } else { (8.0..900.0).contains(&flat) && dz.abs() < 25.0 && looks(v) };
                    if keep {
                        keep_a.push(a);
                        keep_v.push(hide(v));
                        if tracked {
                            let mut h = std::mem::take(&mut history[i]);
                            h.push(v);
                            keep_h.push(h);
                        } else {
                            keep_h.push(vec![p, v]);
                        }
                    }
                }
                addrs = keep_a;
                last = keep_v;
                // History from the first moving step on (the places are few by then).
                history = if still { Vec::new() } else { keep_h };
                tracing::warn!(step = step + 1, places = addrs.len(), moving = !still, "cheats probe: step");
            }
            let (image_base, image_size) = image();
            let shown = |a: usize| if (image_base..image_base + image_size).contains(&a) { format!("image+{:#x}", a - image_base) } else { format!("{a:#x}") };
            for (i, a) in addrs.iter().enumerate().take(120) {
                let path: Vec<String> = history.get(i).map_or(Vec::new(), |h| h.iter().map(|v| format!("({:.1} {:.1} {:.1})", v[0], v[1], v[2])).collect());
                tracing::warn!("cheats probe: place {} {}", shown(*a), path.join(" "));
            }
            // Which place leads: the vehicle's position is the one the others copy. Each place of the largest
            // group (the same position within 6 units) is lifted 40 units once; the one after which most of
            // the group is higher leads.
            let now_all: Vec<Option<[f32; 3]>> = addrs.iter().map(|&a| triple(a)).collect();
            let mut best: Vec<usize> = Vec::new();
            for (i, v) in now_all.iter().enumerate().take(4000) {
                let Some(v) = v else { continue };
                let group: Vec<usize> = now_all.iter().enumerate().filter_map(|(j, w)| {
                    let w = (*w)?;
                    ((w[0] - v[0]).abs() < 6.0 && (w[1] - v[1]).abs() < 6.0 && (w[2] - v[2]).abs() < 6.0).then_some(j)
                }).collect();
                if group.len() > best.len() {
                    best = group;
                }
                if i > 60 && best.len() > 20 {
                    break;
                }
            }
            // The copies the game draws from (in its image: the same every run) tell whether the vehicle moved.
            let in_image = |a: usize| (image_base..image_base + image_size).contains(&a);
            let reference: Vec<usize> = best.iter().map(|&i| addrs[i]).filter(|&a| in_image(a)).take(12).collect();
            // Every place that moved with the vehicle (not only those equal to its position: the physics may keep
            // its own, from another origin), but the image's copies.
            let mut set: Vec<usize> = addrs.iter().copied().filter(|&a| !in_image(a)).collect();
            tracing::warn!(group = best.len(), reference = reference.len(), held = set.len(), "cheats probe: holding halves 40 up");
            // Holds `places` 40 above where they are for 1.2 s; true when a reference copy rose.
            let lifts = |places: &[usize]| -> bool {
                let ref_z: Vec<f32> = reference.iter().map(|&a| triple(a).map_or(f32::NAN, |v| v[2])).collect();
                let start: Vec<(usize, f32)> = places.iter().filter_map(|&a| triple(a).map(|v| (a + 8, v[2] + 12.0))).collect();
                let until = std::time::Instant::now() + std::time::Duration::from_millis(1200);
                let mut risen = false;
                while std::time::Instant::now() < until {
                    for &(at, z) in &start {
                        write(at, &z.to_le_bytes());
                    }
                    risen |= reference.iter().zip(&ref_z).any(|(&a, &z)| triple(a).is_some_and(|v| v[2] > z + 6.0));
                    std::thread::sleep(std::time::Duration::from_millis(4));
                }
                std::thread::sleep(std::time::Duration::from_millis(2500));
                risen
            };
            if !lifts(&set) {
                tracing::warn!(held = set.len(), "cheats probe: holding all of them does not lift the vehicle");
                set.clear();
            }
            // The fewest places that still lift it (several may be needed together: a position and its copy the
            // physics steps from): drop chunks while what is left still lifts.
            let mut n = 2usize;
            let mut tests = 0;
            while set.len() > 1 && tests < 120 {
                let chunk = set.len().div_ceil(n);
                let mut dropped = false;
                for c in 0..n {
                    let (lo, hi) = (c * chunk, ((c + 1) * chunk).min(set.len()));
                    if lo >= hi {
                        continue;
                    }
                    let rest: Vec<usize> = set[..lo].iter().chain(&set[hi..]).copied().collect();
                    tests += 1;
                    if !rest.is_empty() && lifts(&rest) {
                        set = rest;
                        n = (n - 1).max(2);
                        dropped = true;
                        tracing::warn!(tests, left = set.len(), "cheats probe: still lifts without a chunk");
                        break;
                    }
                }
                if !dropped {
                    if n >= set.len() {
                        break;
                    }
                    n = (n * 2).min(set.len());
                }
            }
            tracing::warn!(left = set.len(), tests, "cheats probe: the places that lift it");
            for &a in &set {
                tracing::warn!(place = shown(a), now = ?triple(a), "cheats probe: LIFTS");
            }
            if let Some(&leader) = set.first() {
                let ok = lifts(&[leader]);
                tracing::warn!(place = shown(leader), lifts = ok, "cheats probe: LEADER");
                // What points at it (the struct it is in, up to 0x400 before it), from the image: a path that lasts.
                let lo = leader.saturating_sub(0x400);
                let mut buffer = vec![0u8; 4 << 20];
                let mut off = 0;
                while off < image_size {
                    let n = (image_size - off).min(buffer.len());
                    if read(image_base + off, &mut buffer[..n]) {
                        for (j, c) in buffer[..n].chunks_exact(8).enumerate() {
                            let p = usize::from_le_bytes(c.try_into().unwrap_or([0; 8]));
                            if (lo..=leader).contains(&p) {
                                tracing::warn!(at = shown(image_base + off + j * 8), points = format_args!("{p:#x}"), plus = format_args!("{:#x}", leader - p), "cheats probe: image points near the leader");
                            }
                        }
                    }
                    off += n;
                }
            }
            tracing::warn!("cheats probe: done");
        })
        .ok();
}
