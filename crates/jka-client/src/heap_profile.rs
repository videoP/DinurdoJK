//! Opt-in sampling heap profiler for memory attribution.
//! (Edited 2026-12-13 to force incremental regeneration after a stale-CGU link error.)
//!
//! Off unless `DINURDOJK_HEAP_PROFILE=<report file>` is set at launch; then
//! the only cost of every allocation is one relaxed atomic load. When on, an
//! allocation is sampled each time the running byte count crosses a
//! `SAMPLE_BYTES` boundary (so every allocation of at least that size is
//! sampled), and its call stack is kept until it is freed. `memory_info`
//! appends the live samples, grouped by stack, to the report file as module +
//! offset frames, resolved offline against the PDB. Windows only.

#[cfg(windows)]
mod imp {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

    const FRAMES: usize = 20;
    /// Open-addressing table slots (power of two). 2^16 x 176 B = 11 MiB,
    /// reserved only when profiling is enabled.
    const SLOTS: usize = 1 << 16;
    const SAMPLE_BYTES: usize = 64 * 1024;

    #[derive(Clone, Copy)]
    #[repr(C)]
    struct Slot {
        ptr: usize,
        size: usize,
        frames: [usize; FRAMES],
    }

    static ENABLED: AtomicBool = AtomicBool::new(false);
    static TABLE: AtomicPtr<Slot> = AtomicPtr::new(std::ptr::null_mut());
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    static LOCK: AtomicBool = AtomicBool::new(false);
    static OUTPUT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn RtlCaptureStackBackTrace(skip: u32, count: u32, trace: *mut *mut c_void, hash: *mut u32) -> u16;
        fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn GetCurrentProcess() -> *mut c_void;
        fn K32EnumProcessModules(process: *mut c_void, modules: *mut *mut c_void, bytes: u32, needed: *mut u32) -> i32;
        fn K32GetModuleInformation(process: *mut c_void, module: *mut c_void, info: *mut ModuleInfo, bytes: u32) -> i32;
        fn K32GetModuleFileNameExW(process: *mut c_void, module: *mut c_void, name: *mut u16, size: u32) -> u32;
    }

    #[repr(C)]
    struct ModuleInfo {
        base: *mut c_void,
        size: u32,
        _entry: *mut c_void,
    }

    struct Guard;
    impl Guard {
        fn lock() -> Self {
            while LOCK.compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
                std::hint::spin_loop();
            }
            Guard
        }
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            LOCK.store(false, Ordering::Release);
        }
    }

    fn home(ptr: usize) -> usize {
        (ptr.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) & (SLOTS - 1)
    }

    /// Record `ptr` if this allocation crosses a sampling boundary.
    fn sample(ptr: *mut u8, size: usize) {
        if ptr.is_null() {
            return;
        }
        let before = COUNTER.fetch_add(size, Ordering::Relaxed);
        if before / SAMPLE_BYTES == before.wrapping_add(size) / SAMPLE_BYTES {
            return;
        }
        let mut frames = [0usize; FRAMES];
        // SAFETY: writes at most FRAMES pointers into `frames`; never allocates.
        unsafe { RtlCaptureStackBackTrace(0, FRAMES as u32, frames.as_mut_ptr().cast(), std::ptr::null_mut()) };
        let table = TABLE.load(Ordering::Acquire);
        let _guard = Guard::lock();
        // Keep the table at most 3/4 full so probes stay short.
        if LIVE.load(Ordering::Relaxed) >= SLOTS / 4 * 3 {
            return;
        }
        let mut index = home(ptr as usize);
        loop {
            // SAFETY: index < SLOTS; the table is only touched under LOCK.
            let slot = unsafe { &mut *table.add(index) };
            if slot.ptr == 0 || slot.ptr == ptr as usize {
                if slot.ptr == 0 {
                    LIVE.fetch_add(1, Ordering::Relaxed);
                }
                *slot = Slot { ptr: ptr as usize, size, frames };
                return;
            }
            index = (index + 1) & (SLOTS - 1);
        }
    }

    /// Remove `ptr` if it was sampled (linear probing, backward-shift delete).
    fn forget(ptr: *mut u8) {
        let table = TABLE.load(Ordering::Acquire);
        let _guard = Guard::lock();
        let mut index = home(ptr as usize);
        loop {
            // SAFETY: as in `sample`.
            let slot = unsafe { &*table.add(index) };
            if slot.ptr == 0 {
                return;
            }
            if slot.ptr == ptr as usize {
                break;
            }
            index = (index + 1) & (SLOTS - 1);
        }
        let mut hole = index;
        let mut next = (hole + 1) & (SLOTS - 1);
        loop {
            // SAFETY: as in `sample`.
            let candidate = unsafe { *table.add(next) };
            if candidate.ptr == 0 {
                break;
            }
            let ideal = home(candidate.ptr);
            // Move `candidate` into the hole unless its home lies cyclically
            // in (hole, next].
            let stays = if hole <= next { ideal > hole && ideal <= next } else { ideal > hole || ideal <= next };
            if !stays {
                // SAFETY: as in `sample`.
                unsafe { *table.add(hole) = candidate };
                hole = next;
            }
            next = (next + 1) & (SLOTS - 1);
        }
        // SAFETY: as in `sample`.
        unsafe { (*table.add(hole)).ptr = 0 };
        LIVE.fetch_sub(1, Ordering::Relaxed);
    }

    pub struct Profiler;

    unsafe impl GlobalAlloc for Profiler {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: forwarded unchanged to the system allocator.
            let ptr = unsafe { System.alloc(layout) };
            if ENABLED.load(Ordering::Relaxed) {
                sample(ptr, layout.size());
            }
            ptr
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: forwarded unchanged to the system allocator.
            let ptr = unsafe { System.alloc_zeroed(layout) };
            if ENABLED.load(Ordering::Relaxed) {
                sample(ptr, layout.size());
            }
            ptr
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if ENABLED.load(Ordering::Relaxed) {
                forget(ptr);
            }
            // SAFETY: forwarded unchanged to the system allocator.
            unsafe { System.dealloc(ptr, layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            let enabled = ENABLED.load(Ordering::Relaxed);
            // Forget first: once freed, another thread may get this address.
            if enabled {
                forget(ptr);
            }
            // SAFETY: forwarded unchanged to the system allocator.
            let new = unsafe { System.realloc(ptr, layout, new_size) };
            if enabled && !new.is_null() {
                sample(new, new_size);
            }
            new
        }
    }

    /// Enable from `main` when `DINURDOJK_HEAP_PROFILE` names a report file.
    pub fn init() {
        let Some(path) = std::env::var_os("DINURDOJK_HEAP_PROFILE") else { return };
        // SAFETY: reserves and commits a fresh zeroed region for the table.
        let table = unsafe {
            VirtualAlloc(std::ptr::null_mut(), SLOTS * std::mem::size_of::<Slot>(), 0x3000, 0x04)
        };
        if table.is_null() {
            return;
        }
        let _ = OUTPUT.set(path.into());
        TABLE.store(table.cast(), Ordering::Release);
        ENABLED.store(true, Ordering::Release);
    }

    /// Append the live samples, grouped by stack, to the report file.
    pub fn write_report(label: &str) -> Option<String> {
        use std::fmt::Write as _;
        let path = OUTPUT.get()?;
        let table = TABLE.load(Ordering::Acquire);
        // Copy under the lock into storage allocated beforehand: allocating
        // while holding the lock would deadlock on a sampled allocation.
        let mut copy: Vec<Slot> = Vec::with_capacity(SLOTS);
        {
            let _guard = Guard::lock();
            for index in 0..SLOTS {
                // SAFETY: as in `sample`.
                let slot = unsafe { *table.add(index) };
                if slot.ptr != 0 {
                    copy.push(slot);
                }
            }
        }
        let mut stacks: std::collections::HashMap<[usize; FRAMES], (u64, u64, u64)> = Default::default();
        let mut total = 0u64;
        for slot in &copy {
            let weight = slot.size.max(SAMPLE_BYTES) as u64;
            total += weight;
            let entry = stacks.entry(slot.frames).or_default();
            entry.0 += weight;
            entry.1 += 1;
            entry.2 += slot.size as u64;
        }
        let mut sorted: Vec<_> = stacks.into_iter().collect();
        sorted.sort_unstable_by_key(|(_, (weight, _, _))| std::cmp::Reverse(*weight));
        let mut text = String::new();
        let _ = writeln!(text, "== HEAPPROF {label} samples={} estimated_live_mib={:.1} sample_bytes={SAMPLE_BYTES}",
            copy.len(), total as f64 / 1048576.0);
        // Module table for offline symbolization.
        let mut modules = vec![std::ptr::null_mut::<c_void>(); 1024];
        let mut needed = 0u32;
        // SAFETY: the buffer holds `modules.len()` handles.
        if unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(),
            (modules.len() * std::mem::size_of::<*mut c_void>()) as u32, &mut needed) } != 0 {
            modules.truncate(needed as usize / std::mem::size_of::<*mut c_void>());
            for module in modules {
                let mut info = ModuleInfo { base: std::ptr::null_mut(), size: 0, _entry: std::ptr::null_mut() };
                let mut name = [0u16; 520];
                // SAFETY: valid module handle from the enumeration; sized buffers.
                let ok = unsafe {
                    K32GetModuleInformation(GetCurrentProcess(), module, &mut info, std::mem::size_of::<ModuleInfo>() as u32) != 0
                };
                // SAFETY: as above.
                let len = unsafe { K32GetModuleFileNameExW(GetCurrentProcess(), module, name.as_mut_ptr(), name.len() as u32) };
                if ok {
                    let _ = writeln!(text, "MODULE {:#x} {:#x} {}", info.base as usize, info.size,
                        String::from_utf16_lossy(&name[..len as usize]));
                }
            }
        }
        for (frames, (weight, count, bytes)) in sorted.iter().take(400) {
            let _ = write!(text, "STACK {weight} {count} {bytes}");
            for frame in frames.iter().filter(|frame| **frame != 0) {
                let _ = write!(text, " {frame:#x}");
            }
            text.push('\n');
        }
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
        file.write_all(text.as_bytes()).ok()?;
        Some(format!("HEAPPROF {label}: {} live samples, ~{:.1} MiB estimated live heap, report appended to {}",
            copy.len(), total as f64 / 1048576.0, path.display()))
    }
}

#[cfg(windows)]
#[global_allocator]
static GLOBAL: imp::Profiler = imp::Profiler;

#[cfg(windows)]
pub(crate) use imp::{init, write_report};

#[cfg(not(windows))]
pub(crate) fn init() {}
#[cfg(not(windows))]
pub(crate) fn write_report(_label: &str) -> Option<String> {
    None
}
