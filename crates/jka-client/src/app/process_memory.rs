//! `memory_info` breakdown of the process's private committed memory: which
//! kind of region holds it and how much of it is actually resident. Commit far
//! above the working set means reserved-but-untouched buffers or driver-backed
//! mappings, which this separates without guessing at owners.

/// Resident memory of this process, for the performance overlay.
pub(in crate::app) fn working_set_bytes() -> u64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        };
        // SAFETY: the sized output struct and current-process handle are valid.
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, counters.cb) } != 0 {
            return counters.WorkingSetSize as u64;
        }
    }
    0
}

/// Working set and installed memory in bytes.
pub(in crate::app) fn used_and_installed() -> [u64; 2] {
    static INSTALLED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let installed = *INSTALLED.get_or_init(|| {
        #[cfg(windows)]
        {
            let mut kib = 0u64;
            // SAFETY: writes one u64.
            if unsafe { ffi::GetPhysicallyInstalledSystemMemory(&raw mut kib) } != 0 { return kib * 1024; }
        }
        0
    });
    [working_set_bytes(), installed]
}

#[cfg(windows)]
mod ffi {
    #![allow(non_snake_case, clippy::upper_case_acronyms)]
    // Declared here so no extra windows-sys feature (and dependency rebuild)
    // is needed for a diagnostic.
    #[repr(C)]
    #[derive(Default)]
    pub struct MemoryBasicInformation {
        pub BaseAddress: usize,
        pub AllocationBase: usize,
        pub AllocationProtect: u32,
        pub PartitionId: u16,
        pub RegionSize: usize,
        pub State: u32,
        pub Protect: u32,
        pub Type: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct WorkingSetExInformation {
        pub VirtualAddress: usize,
        pub VirtualAttributes: usize,
    }
    pub const MEM_COMMIT: u32 = 0x1000;
    pub const MEM_PRIVATE: u32 = 0x20000;
    pub const PAGE_NOCACHE: u32 = 0x200;
    pub const PAGE_WRITECOMBINE: u32 = 0x400;
    pub const PAGE_GUARD: u32 = 0x100;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn VirtualQuery(address: *const core::ffi::c_void, buffer: *mut MemoryBasicInformation, length: usize) -> usize;
        pub fn GetCurrentProcess() -> *mut core::ffi::c_void;
        pub fn GetPhysicallyInstalledSystemMemory(kib: *mut u64) -> i32;
        pub fn K32QueryWorkingSetEx(process: *mut core::ffi::c_void, buffer: *mut WorkingSetExInformation, size: u32) -> i32;
        pub fn GetProcessHeaps(count: u32, heaps: *mut *mut core::ffi::c_void) -> u32;
        pub fn ReadProcessMemory(process: *mut core::ffi::c_void, base: *const core::ffi::c_void,
            buffer: *mut core::ffi::c_void, size: usize, read: *mut usize) -> i32;
    }

    /// Copy own-process memory without faulting on a page another thread just
    /// decommitted: the call fails instead of raising an access violation.
    pub fn read_own(address: usize, buffer: &mut [u8]) -> bool {
        let mut read = 0usize;
        // SAFETY: writes at most `buffer.len()` bytes into `buffer`.
        let ok = unsafe {
            ReadProcessMemory(GetCurrentProcess(), address as *const _, buffer.as_mut_ptr().cast(), buffer.len(), &mut read) != 0
        };
        ok && read == buffer.len()
    }

    /// Base addresses of the process heaps; index 0 is the default heap.
    pub fn process_heaps() -> Vec<usize> {
        let mut heaps = vec![std::ptr::null_mut(); 64];
        loop {
            // SAFETY: the buffer holds `heaps.len()` slots.
            let count = unsafe { GetProcessHeaps(heaps.len() as u32, heaps.as_mut_ptr()) } as usize;
            if count <= heaps.len() {
                heaps.truncate(count);
                return heaps.into_iter().map(|heap| heap as usize).collect();
            }
            heaps.resize(count, std::ptr::null_mut());
        }
    }
}

#[cfg(windows)]
pub(super) fn report_lines() -> Vec<String> {
    use ffi::*;
    use std::collections::HashMap;
    let mib = |bytes: usize| bytes as f64 / (1024.0 * 1024.0);
    // allocation base -> (committed bytes, protection of its largest region, committed ranges)
    let mut allocations: HashMap<usize, (usize, u32, Vec<(usize, usize)>)> = HashMap::new();
    let (mut read_write, mut write_combine, mut other) = (0usize, 0usize, 0usize);
    let mut address = 0usize;
    loop {
        let mut info = MemoryBasicInformation::default();
        // SAFETY: VirtualQuery only reads the address space map into `info`.
        let written = unsafe {
            VirtualQuery(address as *const _, &mut info, std::mem::size_of::<MemoryBasicInformation>())
        };
        if written == 0 || info.RegionSize == 0 {
            break;
        }
        if info.State == MEM_COMMIT && info.Type == MEM_PRIVATE && info.Protect & PAGE_GUARD == 0 {
            if info.Protect & (PAGE_WRITECOMBINE | PAGE_NOCACHE) != 0 {
                write_combine += info.RegionSize;
            } else if info.Protect & 0x04 != 0 {
                read_write += info.RegionSize;
            } else {
                other += info.RegionSize;
            }
            let entry = allocations.entry(info.AllocationBase).or_insert((0, info.Protect, Vec::new()));
            entry.0 += info.RegionSize;
            entry.2.push((info.BaseAddress, info.RegionSize));
        }
        let Some(next) = info.BaseAddress.checked_add(info.RegionSize) else { break };
        address = next;
    }
    let total = read_write + write_combine + other;
    let mut lines = vec![format!(
        "MEMORY process regions: private committed {:.2} MiB = read/write {:.2} + write-combined/uncached (driver mappings) {:.2} + other {:.2}",
        mib(total), mib(read_write), mib(write_combine), mib(other),
    )];

    // No HeapSummary/HeapWalk: walking heaps other threads are using is the
    // suspected cause of a crash right after this report first ran. The
    // read/write share above is the heap-backed (Rust and C runtime) memory.

    let mut buckets = [(0usize, 0usize); 4];
    for (committed, _, _) in allocations.values() {
        let bucket = match *committed {
            size if size < 1 << 20 => 0,
            size if size < 16 << 20 => 1,
            size if size < 256 << 20 => 2,
            _ => 3,
        };
        buckets[bucket].0 += 1;
        buckets[bucket].1 += committed;
    }
    lines.push(format!(
        "MEMORY process allocation sizes: <1 MiB {} = {:.2} MiB; 1-16 MiB {} = {:.2} MiB; 16-256 MiB {} = {:.2} MiB; >=256 MiB {} = {:.2} MiB",
        buckets[0].0, mib(buckets[0].1), buckets[1].0, mib(buckets[1].1),
        buckets[2].0, mib(buckets[2].1), buckets[3].0, mib(buckets[3].1),
    ));

    // Largest allocations with a sampled resident share (QueryWorkingSetEx),
    // their owner kind, and the zero-byte share of sampled resident pages.
    let heaps = process_heaps();
    let mut largest: Vec<_> = allocations.into_iter().collect();
    largest.sort_unstable_by_key(|(_, (committed, _, _))| std::cmp::Reverse(*committed));
    const PAGE: usize = 4096;
    const SAMPLES: usize = 512;
    const ZERO_SAMPLES: usize = 64;
    let mut page = vec![0u8; PAGE];
    for (base, (committed, protect, ranges)) in largest.into_iter().take(16) {
        // An NT heap or one of its extra segments starts with a segment
        // header whose signature sits at +0x10 (0xFFEEFFEE); the segment heap
        // uses 0xDDEEDDEE. Anything else is a direct VirtualAlloc, which
        // includes Rust/CRT blocks above the heap's ~1 MiB direct threshold.
        let owner = if let Some(index) = heaps.iter().position(|&heap| heap == base) {
            format!("process heap #{index}{}", if index == 0 { " (default)" } else { "" })
        } else {
            let mut header = [0u8; 0x14];
            let header_committed = ranges.iter().any(|&(start, _)| start == base);
            match (header_committed && read_own(base, &mut header))
                .then(|| u32::from_le_bytes([header[0x10], header[0x11], header[0x12], header[0x13]]))
            {
                Some(0xFFEE_FFEE) => "NT heap segment".to_owned(),
                Some(0xDDEE_DDEE) => "segment heap".to_owned(),
                Some(_) => "direct VirtualAlloc".to_owned(),
                None => "direct VirtualAlloc (header not committed)".to_owned(),
            }
        };
        let pages = committed / PAGE;
        let stride = (pages / SAMPLES).max(1);
        let mut samples = Vec::with_capacity(SAMPLES);
        let mut index = 0usize;
        'ranges: for (start, size) in &ranges {
            let mut offset = 0usize;
            while offset < *size {
                if index % stride == 0 {
                    samples.push(WorkingSetExInformation { VirtualAddress: start + offset, VirtualAttributes: 0 });
                    if samples.len() == SAMPLES { break 'ranges; }
                }
                index += 1;
                offset += PAGE;
            }
        }
        // SAFETY: the buffer holds `samples.len()` initialized entries.
        let ok = unsafe {
            K32QueryWorkingSetEx(GetCurrentProcess(), samples.as_mut_ptr(),
                (samples.len() * std::mem::size_of::<WorkingSetExInformation>()) as u32)
        } != 0;
        let resident = if ok && !samples.is_empty() {
            let valid = samples.iter().filter(|s| s.VirtualAttributes & 1 != 0).count();
            format!("{:.0}% resident", valid as f64 * 100.0 / samples.len() as f64)
        } else {
            "residency unknown".to_owned()
        };
        // Read only pages already in the working set, so this report does not
        // inflate the figure it measures.
        let resident_pages: Vec<usize> = if ok {
            samples.iter().filter(|s| s.VirtualAttributes & 1 != 0).map(|s| s.VirtualAddress).collect()
        } else {
            Vec::new()
        };
        let (mut zero, mut read) = (0usize, 0usize);
        for &address in resident_pages.iter().step_by((resident_pages.len() / ZERO_SAMPLES).max(1)) {
            if read_own(address, &mut page) {
                zero += page.iter().filter(|&&byte| byte == 0).count();
                read += PAGE;
            }
        }
        let zeros = if read > 0 { format!(", {:.0}% zero bytes", zero as f64 * 100.0 / read as f64) } else { String::new() };
        lines.push(format!(
            "MEMORY process allocation: {:.2} MiB at {base:#x}, {owner}, protect {protect:#x}, {} region(s), {resident}{zeros}",
            mib(committed), ranges.len(),
        ));
    }
    lines
}

#[cfg(not(windows))]
pub(super) fn report_lines() -> Vec<String> {
    Vec::new()
}
