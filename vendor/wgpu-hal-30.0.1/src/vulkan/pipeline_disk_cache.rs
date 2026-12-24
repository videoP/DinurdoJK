//! Per-pipeline on-disk Vulkan pipeline cache (DinurdoJK patch).
//!
//! A single `VkPipelineCache` blob is opaque and append-only: stale entries from
//! old builds are never evicted, so it could only be deleted whole once it grew
//! too large, after which every pipeline compiled cold again (a hardware-RT world
//! PSO costs seconds in the NVIDIA driver). Each pipeline keeps its own lookup
//! key and eviction age, but keys with byte-identical driver data share a
//! payload. Entries of 512 KiB or more are split into content-defined chunks,
//! so repeated ranges across opaque driver blobs are stored once. Legacy inline
//! and whole references remain readable and migrate lazily.
//!
//! Used only for pipelines created without an explicit `cache` while
//! `DINURDOJK_VK_PIPELINE_CACHE` names a directory. The key is only a lookup
//! hint: the driver still validates every entry against the full create info,
//! so a collision or a driver update costs a compile, never a wrong pipeline.
//! A checksum trailer rejects torn files before the driver sees them.
//!
//! Entries built from a fragment shader live in `fs-<SPIR-V hash>/`, so the
//! game can drop them all when that shader's source compiles to something new
//! (`retire_fragment`). Nothing scans the cache at launch: collection runs on a
//! background thread after enough writes, counted across sessions.
use alloc::{format, string::String, vec::Vec};
use ash::vk;
use std::collections::hash_map::DefaultHasher;
use std::fs::{self, File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};
use super::pipeline_cache_progress::{Operation, Progress};

const VERSION: u8 = 1;
const REFERENCE_MAGIC: &[u8; 8] = b"DJKVKREF";
const REFERENCE_LEN: usize = 24;
const PAYLOADS: &str = "payloads";
// Versioned separately from lookup keys. Old inline and DJKVKREF entries
// stay readable. New writers share the same payload namespace with native parts.
const CHUNK_MAGIC: &[u8; 8] = b"DJKVKC01";
const CHUNK_HEADER: usize = 28; // magic, full checksum, full length, count
const CHUNK_MIN: usize = 8 << 10;
const CHUNK_MAX: usize = 64 << 10;
const CHUNK_MASK: u64 = (1 << 14) - 1;
const CHUNK_THRESHOLD: usize = 512 << 10;
const MAX_ENTRY_BYTES: usize = MAX_BYTES as usize;
const MAX_CHUNKS: usize = MAX_ENTRY_BYTES / CHUNK_MIN + 1;
const MAX_MANIFEST: usize = CHUNK_HEADER + MAX_CHUNKS * 16 + 8;

// Fixed, deterministic Gear table. The low 14 bits depend on at most the
// previous 14 bytes, so boundary candidates resynchronize after offset shifts.
const fn gear_table() -> [u64; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    let mut state = 0x243f6a8885a308d3u64;
    while i < 256 {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        table[i] = z ^ (z >> 31);
        i += 1;
    }
    table
}
const GEAR: [u64; 256] = gear_table();

fn chunks(data: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = data;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let limit = rest.len().min(CHUNK_MAX);
        let mut end = limit;
        let mut hash = 0u64;
        // Only the last 14 bytes contribute to the low 14 bits at the
        // earliest legal cut. Preserve the exact existing boundaries.
        let start = CHUNK_MIN.min(limit).saturating_sub(CHUNK_MASK.count_ones() as usize);
        for (i, &byte) in rest[..limit].iter().enumerate().skip(start) {
            hash = (hash << 1).wrapping_add(GEAR[byte as usize]);
            if i + 1 >= CHUNK_MIN && hash & CHUNK_MASK == 0 {
                end = i + 1;
                break;
            }
        }
        let (chunk, tail) = rest.split_at(end);
        rest = tail;
        Some(chunk)
    })
}
/// Least-recently-used files are deleted past this many bytes, down to 3/4.
/// Hardware-RT settings make even model pipelines ~1.4-2 MB each, and one cold
/// session of them wrote ~255 MiB; a smaller cap evicted entries still in use.
const MAX_BYTES: u64 = 1 << 30;
/// Re-run eviction after this much write/retirement activity, across sessions.
const EVICT_AFTER_WRITTEN: u64 = 32 << 20;
/// Activity charged for dropping one shader's entries; their payloads stay on
/// disk, marked old, until a collection needs the space.
const RETIRE_ACTIVITY: u64 = 1 << 20;
/// The count on disk is updated once per this much.
const ACTIVITY_STEP: u64 = 1 << 20;
/// Budget of a test build, whose cache only holds what the shared one lacks.
const SHARED_READER_BYTES: u64 = 224 << 20;
const ACTIVITY_FILE: &str = "gc.activity";
const OWNER_PREFIX: &str = "fs-";
/// A file's modification time is its last use, refreshed at most this often.
/// Collection goes by it alone: opening the tens of thousands of files to learn
/// which key uses which payload costs ~3 ms each under a virus scanner.
const AGE_STEP: Duration = Duration::from_secs(600);
/// Created by the first collection. Older payloads carry their write time, so
/// for `AGES_TRUSTED_AFTER` a collection leaves half a budget more on disk.
const AGES_FILE: &str = "gc.ages";
const AGES_TRUSTED_AFTER: Duration = Duration::from_secs(3 * 24 * 3600);

fn owner_directory(spirv_hash: u64) -> String {
    format!("{OWNER_PREFIX}{spirv_hash:016x}")
}

/// Cache name of `file`, grouped under its fragment shader when it has one.
pub(super) fn owned_name(owner: Option<u64>, file: &str) -> String {
    match owner {
        Some(hash) => format!("{}/{file}", owner_directory(hash)),
        None => file.into(),
    }
}

/// The cache root holding the entry at `path`.
fn root_of(path: &Path) -> &Path {
    let parent = path.parent().unwrap();
    let owned = parent.file_name().and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(OWNER_PREFIX));
    if owned { parent.parent().unwrap() } else { parent }
}

/// Count write activity and start a collection once enough has built up. Do not
/// hold the payload lock: this has stalled every other save for 2 s. Only a finished collection clears the count:
/// one cut short by the game closing starts again in the next session.
fn note_activity(dir: &Path, activity: u64) {
    static PENDING: AtomicU64 = AtomicU64::new(0);
    // The last fraction of a step is lost when the game closes.
    if PENDING.fetch_add(activity, Ordering::Relaxed) + activity < ACTIVITY_STEP {
        return;
    }
    // Whoever is already updating the file leaves the rest to a later save.
    static UPDATING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_updating) = UPDATING.try_lock() else { return };
    let activity = PENDING.swap(0, Ordering::Relaxed);
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.note_activity");
    let path = dir.join(ACTIVITY_FILE);
    let previous = fs::read(&path).ok()
        .and_then(|bytes| bytes.try_into().ok())
        .map_or(0, u64::from_le_bytes);
    let total = previous.saturating_add(activity);
    let _ = fs::write(path, total.to_le_bytes());
    if total >= EVICT_AFTER_WRITTEN && !COLLECTING.load(Ordering::Relaxed) {
        let dir = dir.to_path_buf();
        let _ = std::thread::Builder::new().name("vk-cache-gc".into()).spawn(move || {
            let _ = evict_oldest(&dir, &dir.join(PAYLOADS));
        });
    }
}

/// Delete every entry built from the fragment shader `words`.
pub(super) fn retire_fragment(words: &[u32]) {
    let Some(dir) = directory() else { return; };
    let payloads = dir.join(PAYLOADS);
    let owned = dir.join(owner_directory(spirv_hash(words)));
    // First in line for eviction. A payload another key shares becomes recent
    // again the next time that key is read.
    let Ok(keys) = fs::read_dir(&owned) else { return; };
    let old = SystemTime::now() - AGES_TRUSTED_AFTER;
    for key in keys.flatten() {
        let Ok(meta) = key.metadata() else { continue };
        for name in referenced_payloads(&key.path(), meta.len()).unwrap_or_default() {
            set_age(&payloads.join(name), old);
        }
    }
    let removed = {
        let Ok(_lock) = lock_payloads(&payloads) else { return; };
        fs::remove_dir_all(owned).is_ok()
    };
    if removed {
        note_activity(dir, RETIRE_ACTIVITY);
    }
}

pub(super) fn spirv_hash(words: &[u32]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct PayloadId {
    checksum: u64,
    len: u64,
}

impl PayloadId {
    fn new(data: &[u8]) -> Self {
        Self { checksum: checksum(data), len: data.len() as u64 }
    }

    fn name(self) -> String {
        format!("{:016x}-{:016x}.bin", self.checksum, self.len)
    }

    fn append(self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&self.checksum.to_le_bytes());
        bytes.extend_from_slice(&self.len.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let id = Self {
            checksum: u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?),
            len: u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?),
        };
        (id.len > 0 && id.len <= MAX_ENTRY_BYTES as u64).then_some(id)
    }

    fn reference(self) -> [u8; REFERENCE_LEN] {
        let mut bytes = [0; REFERENCE_LEN];
        bytes[..8].copy_from_slice(REFERENCE_MAGIC);
        bytes[8..16].copy_from_slice(&self.checksum.to_le_bytes());
        bytes[16..].copy_from_slice(&self.len.to_le_bytes());
        bytes
    }

    fn from_reference(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != REFERENCE_LEN || &bytes[..8] != REFERENCE_MAGIC {
            return None;
        }
        Self::decode(&bytes[8..])
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Inline,
    Whole,
    Chunked,
}

struct ChunkManifest {
    full: PayloadId,
    parts: Vec<PayloadId>,
}

impl ChunkManifest {
    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(CHUNK_HEADER + self.parts.len() * 16 + 8);
        bytes.extend_from_slice(CHUNK_MAGIC);
        self.full.append(&mut bytes);
        bytes.extend_from_slice(&(self.parts.len() as u32).to_le_bytes());
        for part in &self.parts {
            part.append(&mut bytes);
        }
        // Domain-separate from the old inline checksum. An older reader
        // must reject this reference rather than hand manifest bytes to Vulkan.
        let check = !checksum(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        bytes
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        if !bytes.starts_with(CHUNK_MAGIC) || bytes.len() < CHUNK_HEADER + 8 {
            return None;
        }
        let full = PayloadId::decode(&bytes[8..24])?;
        let count = u32::from_le_bytes(bytes[24..28].try_into().ok()?) as usize;
        if count == 0 || count > MAX_CHUNKS || bytes.len() != CHUNK_HEADER + count * 16 + 8 {
            return None;
        }
        let end = bytes.len() - 8;
        if !checksum(&bytes[..end]) != u64::from_le_bytes(bytes[end..].try_into().ok()?) {
            return None;
        }
        let mut parts = Vec::with_capacity(count);
        let mut total = 0u64;
        for (i, encoded) in bytes[CHUNK_HEADER..end].chunks_exact(16).enumerate() {
            let part = PayloadId::decode(encoded)?;
            if part.len > CHUNK_MAX as u64 || (i + 1 < count && part.len < CHUNK_MIN as u64) {
                return None;
            }
            total = total.checked_add(part.len)?;
            if total > full.len {
                return None;
            }
            parts.push(part);
        }
        (total == full.len).then_some(Self { full, parts })
    }
}

// Never allocate from a cache-provided length without a ceiling. An exact
// read plus EOF check also rejects files that change length during reading.
fn read_bounded(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    read_dated(path, max).map(|(data, _)| data)
}

/// Also returns the file's last recorded use.
fn read_dated(path: &Path, max: usize) -> io::Result<(Vec<u8>, SystemTime)> {
    let mut file = File::open(path)?;
    let meta = file.metadata()?;
    let len = meta.len();
    if len > max as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "oversize Vulkan cache entry"));
    }
    let mut data = Vec::new();
    data.try_reserve_exact(len as usize).map_err(|_| io::Error::other("Vulkan cache allocation"))?;
    data.resize(len as usize, 0);
    file.read_exact(&mut data)?;
    if file.read(&mut [0u8; 1])? != 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Vulkan cache entry grew during read"));
    }
    Ok((data, meta.modified()?))
}

fn set_age(path: &Path, time: SystemTime) {
    let mut options = OpenOptions::new();
    options.write(true);
    // Attribute access only: virus scanners do not rescan the file for it.
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, 0x100); // FILE_WRITE_ATTRIBUTES
    if let Ok(file) = options.open(path) {
        let _ = file.set_modified(time);
    }
}

/// Record a use of the file last used at `modified`.
fn mark_used(path: &Path, modified: SystemTime) {
    let now = SystemTime::now();
    if now.duration_since(modified).is_ok_and(|age| age >= AGE_STEP) {
        set_age(path, now);
    }
}

// Only inspect potential references; don't load every inline blob.
fn referenced_payloads(path: &Path, len: u64) -> io::Result<Vec<String>> {
    if len < 8 || len > MAX_MANIFEST as u64 {
        return Ok(Vec::new());
    }
    let mut file = File::open(path)?;
    let mut magic = [0; 8];
    file.read_exact(&mut magic)?;
    if &magic == CHUNK_MAGIC {
        let data = read_bounded(path, MAX_MANIFEST)?;
        return Ok(ChunkManifest::decode(&data).map_or_else(Vec::new, |manifest| {
            manifest.parts.into_iter().map(PayloadId::name).collect()
        }));
    }
    if len == REFERENCE_LEN as u64 && &magic == REFERENCE_MAGIC {
        let data = read_bounded(path, REFERENCE_LEN)?;
        return Ok(PayloadId::from_reference(&data).map_or_else(Vec::new, |id| {
            alloc::vec![id.name()]
        }));
    }
    Ok(Vec::new())
}

// Publication of references and payload collection use the same lock across
// processes. Reads can race with eviction as they did with inline entries.
fn lock_payloads(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".lock"))?;
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.payload_lock_wait");
    lock.lock()?;
    Ok(lock)
}

/// One collection at a time per process.
static COLLECTING: AtomicBool = AtomicBool::new(false);

/// The scan yields to the game. Restored before every locked deletion, because
/// compile threads would then be waiting for a thread that gets no CPU.
fn set_scan_priority(scanning: bool) {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThread() -> *mut core::ffi::c_void;
            fn SetThreadPriority(thread: *mut core::ffi::c_void, priority: i32) -> i32;
        }
        // THREAD_PRIORITY_LOWEST / THREAD_PRIORITY_NORMAL
        unsafe { SetThreadPriority(GetCurrentThread(), if scanning { -2 } else { 0 }) };
    }
    #[cfg(not(windows))]
    let _ = scanning;
}

/// Bring the cache back under its budget. Runs on its own thread while other
/// threads compile, and every one of their saves needs the payload lock, so only
/// short deletion batches hold it. The caller must not hold the lock.
fn evict_oldest(dir: &Path, payloads: &Path) -> io::Result<()> {
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.gc");
    set_scan_priority(true);
    let mut budget = if shared_directory().is_some() { SHARED_READER_BYTES } else { MAX_BYTES };
    let ages = dir.join(AGES_FILE);
    let since = fs::metadata(&ages).and_then(|meta| meta.modified())
        .or_else(|_| fs::write(&ages, b"").map(|()| SystemTime::now()))?;
    if since.elapsed().is_ok_and(|age| age < AGES_TRUSTED_AFTER) {
        budget += budget / 2;
    }
    let ran = evict_to_budget(dir, payloads, budget);
    // An error clears the count as well, or every later save would retry it.
    if !matches!(ran, Ok(false)) {
        fs::write(dir.join(ACTIVITY_FILE), 0u64.to_le_bytes())?;
    }
    ran.map(|_| ())
}

/// Longest a deletion batch holds the payload lock before letting savers in.
const GC_LOCK_SLICE: Duration = Duration::from_millis(4);

/// Run `remove` on each item under the payload lock, in short batches.
fn in_locked_batches<T>(payloads: &Path, items: impl IntoIterator<Item = T>,
                        mut remove: impl FnMut(T) -> bool) -> io::Result<()> {
    let mut items = items.into_iter().peekable();
    let mut more = true;
    set_scan_priority(false);
    while more && items.peek().is_some() {
        let lock = lock_payloads(payloads)?;
        let started = std::time::Instant::now();
        while started.elapsed() < GC_LOCK_SLICE {
            let Some(item) = items.next() else { break };
            more = remove(item);
            if !more { break; }
        }
        drop(lock);
        // File locks are not fair: give waiting savers a real chance.
        std::thread::sleep(GC_LOCK_SLICE);
    }
    set_scan_priority(true);
    Ok(())
}

/// Returns false when a collection was already running.
fn evict_to_budget(dir: &Path, payloads: &Path, budget: u64) -> io::Result<bool> {
    if COLLECTING.swap(true, Ordering::Relaxed) {
        return Ok(false);
    }
    let result = collect(dir, payloads, budget);
    COLLECTING.store(false, Ordering::Relaxed);
    result.map(|()| true)
}

/// Delete the least recently used keys and payloads, going by the directory
/// listing alone. A key that outlives its payload reads as a miss and is
/// written again.
fn collect(dir: &Path, payloads: &Path, budget: u64) -> io::Result<()> {
    let mut folders = alloc::vec![dir.to_path_buf(), payloads.to_path_buf()];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && entry.file_name().to_str().is_some_and(|name| name.starts_with(OWNER_PREFIX))
        {
            folders.push(entry.path());
        }
    }
    let mut files = Vec::new();
    let mut temporary = Vec::new();
    let mut empty = Vec::new();
    let mut total = 0;
    for folder in folders {
        // Retired by a compile thread since the listing above.
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        let mut count = 0;
        for entry in entries {
            let entry = entry?;
            count += 1;
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            match path.extension().and_then(|ext| ext.to_str()) {
                Some("tmp") => temporary.push(path),
                Some("bin") => {
                    let modified = meta.modified()?;
                    // A payload's recorded use may trail its keys' by a step.
                    let age = if folder == payloads { modified + AGE_STEP } else { modified };
                    total += meta.len();
                    files.push((age, modified, meta.len(), path));
                }
                _ => {}
            }
        }
        if count == 0 && folder != dir && folder != payloads {
            empty.push(folder);
        }
    }
    // Every publisher holds the lock while its temporary file exists.
    in_locked_batches(payloads, temporary, |path| { let _ = fs::remove_file(path); true })?;
    // Only succeeds for folders that are still empty.
    in_locked_batches(payloads, empty, |folder| { let _ = fs::remove_dir(folder); true })?;
    if total <= budget {
        return Ok(());
    }
    files.sort_by_key(|file| file.0);
    in_locked_batches(payloads, files, |(_, modified, len, path)| {
        if total <= budget / 4 * 3 {
            return false;
        }
        // Used or replaced since the listing: no longer among the oldest.
        let current = fs::metadata(&path).and_then(|meta| meta.modified());
        if current.is_ok_and(|current| current == modified) && fs::remove_file(&path).is_ok() {
            total -= len;
            if let Some(folder) = path.parent().filter(|folder| *folder != dir && *folder != payloads) {
                let _ = fs::remove_dir(folder);
            }
        }
        true
    })
}

fn directory() -> Option<&'static PathBuf> {
    static DISABLED: OnceLock<bool> = OnceLock::new();
    if *DISABLED.get_or_init(|| std::env::var_os("DINURDOJK_VK_DISK_PERSIST").is_some_and(|v| v == "0")) { return None; }
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    if let Some(dir) = DIR.get() {
        return Some(dir);
    }
    // Pipelines can be created before the game installs its adapter cache.
    // Leave the directory unset so that subsequent lookups can use it.
    let dir = PathBuf::from(std::env::var_os("DINURDOJK_VK_PIPELINE_CACHE")?);
    fs::create_dir_all(&dir).ok()?;
    Some(DIR.get_or_init(|| {
        if std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT").is_some() || super::graphics_libraries::trace() {
            eprintln!("[VK DISK CACHE] resolved directory={}", dir.display());
        }
        dir
    }))
}

/// Another build's cache that this one may only read
/// (`DINURDOJK_VK_PIPELINE_CACHE_SHARED`). Set together with [`directory`].
fn shared_directory() -> Option<&'static PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    directory()?;
    DIR.get_or_init(|| std::env::var_os("DINURDOJK_VK_PIPELINE_CACHE_SHARED").map(PathBuf::from)).as_ref()
}

/// The entry `name` of the shared cache, leaving even its age alone.
fn read_shared(name: &str, max: usize) -> Option<(Vec<u8>, PayloadId, EntryKind)> {
    let dir = shared_directory()?;
    load_entry(&dir.join(name), &dir.join(PAYLOADS), max, false)
}

// Native binaries use driver-provided exact keys, not the legacy hash lookup.
// Keep them in the same directory, payload store, checksum format and budget.
// Callers generate names using only fixed prefixes and hex key bytes.
pub(super) fn binary_directory_available() -> bool {
    directory().is_some()
}

pub(super) fn read_binary_bounded(name: &str, max: usize) -> Option<Vec<u8>> {
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_read_reconstruct");
    let dir = directory()?;
    read_entry_bounded(&dir.join(name), &dir.join(PAYLOADS), max)
        .or_else(|| read_shared(name, max)).map(|(data, _, _)| data)
}

pub(super) fn write_binary(name: &str, data: &[u8]) -> io::Result<()> {
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_write_total");
    let dir = directory().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Vulkan cache directory"))?;
    let path = dir.join(name);
    if data.is_empty() || data.len() > MAX_ENTRY_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid Vulkan cache payload size"));
    }
    let compare = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_compare_existing");
    let migrate = match read_entry_bounded(&path, &dir.join(PAYLOADS), data.len()) {
        Some((old, _, kind)) if old == data => {
            if !should_chunk(data.len()) || kind == EntryKind::Chunked {
                return Ok(());
            }
            true
        }
        None if read_shared(name, data.len()).is_some_and(|(old, _, _)| old == data) => return Ok(()),
        _ => false,
    };
    drop(compare);
    let hash = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_hash");
    let id = PayloadId::new(data);
    drop(hash);
    if store(&path, data, id, migrate)?
        || read_entry_bounded(&path, &dir.join(PAYLOADS), data.len()).is_some_and(|(old, _, _)| old == data) {
        Ok(())
    } else {
        Err(io::Error::other("Vulkan cache key changed during publication"))
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// A temporary cache seeded from one pipeline's file.
pub(super) struct Slot {
    pub(super) cache: vk::PipelineCache,
    path: PathBuf,
    loaded: Option<PayloadId>,
    kind: Option<EntryKind>,
}

impl Slot {

    pub(super) fn file_name(&self) -> &str {
        self.path.file_name().and_then(|name| name.to_str()).unwrap_or("-")
    }
    pub(super) fn seeded(&self) -> bool {
        self.loaded.is_some()
    }
}

fn checked_payload(mut bytes: Vec<u8>, expected: Option<PayloadId>) -> Option<(Vec<u8>, PayloadId)> {
    let len = bytes.len().checked_sub(8)?;
    if len == 0 || len > MAX_ENTRY_BYTES {
        return None;
    }
    let stored_checksum = u64::from_le_bytes(bytes[len..].try_into().ok()?);
    bytes.truncate(len);
    let id = PayloadId::new(&bytes);
    (stored_checksum == id.checksum && expected.is_none_or(|expected| expected == id))
        .then_some((bytes, id))
}

fn read_payload(payloads: &Path, id: PayloadId, used: bool) -> Option<Vec<u8>> {
    let path = payloads.join(id.name());
    let (bytes, modified) = read_dated(&path, id.len as usize + 8).ok()?;
    let (data, _) = checked_payload(bytes, Some(id))?;
    if used { mark_used(&path, modified); }
    Some(data)
}

fn read_entry(path: &Path, payloads: &Path) -> Option<(Vec<u8>, PayloadId, EntryKind)> {
    read_entry_bounded(path, payloads, MAX_ENTRY_BYTES)
}

fn read_entry_bounded(path: &Path, payloads: &Path, max: usize) -> Option<(Vec<u8>, PayloadId, EntryKind)> {
    load_entry(path, payloads, max, true)
}

/// `used` records the read in the ages of the key and its payloads.
fn load_entry(path: &Path, payloads: &Path, max: usize, used: bool) -> Option<(Vec<u8>, PayloadId, EntryKind)> {
    let max = max.min(MAX_ENTRY_BYTES);
    // Bound reference metadata by the maximum possible number of chunks for
    // this caller's payload, not the global legacy limit.
    let manifest_max = CHUNK_HEADER + (max / CHUNK_MIN + 1) * 16 + 8;
    let (entry, modified) = read_dated(path, (max + 8).max(REFERENCE_LEN).max(manifest_max)).ok()?;
    let manifest = if entry.starts_with(CHUNK_MAGIC) {
        ChunkManifest::decode(&entry)
    } else {
        None
    };
    let (data, id, kind) = if let Some(manifest) = manifest {
        if manifest.full.len > max as u64 { return None; }
        let mut data = Vec::new();
        data.try_reserve_exact(manifest.full.len as usize).ok()?;
        for part in manifest.parts {
            data.extend_from_slice(&read_payload(payloads, part, used)?);
        }
        // Per-chunk checks alone cannot detect a wrong order or missing part.
        if PayloadId::new(&data) != manifest.full {
            return None;
        }
        (data, manifest.full, EntryKind::Chunked)
    } else if let Some(id) = PayloadId::from_reference(&entry) {
        if id.len > max as u64 { return None; }
        (read_payload(payloads, id, used)?, id, EntryKind::Whole)
    } else {
        if entry.len() > max + 8 { return None; }
        let (data, id) = checked_payload(entry, None)?;
        (data, id, EntryKind::Inline)
    };
    if used { mark_used(path, modified); }
    Some((data, id, kind))
}

/// `key` must hash everything that selects the pipeline: stage SPIR-V hashes,
/// entry points and fixed-function state.
pub(super) fn open(raw: &ash::Device, validation_key: [u8; 16], owner: Option<u64>,
                   key: impl Hash) -> Option<Slot> {
    let dir = directory()?;
    let mut lanes = [0u64; 2];
    for (lane, seed) in lanes.iter_mut().zip([0x3cu8, 0xd9]) {
        let mut hasher = DefaultHasher::new();
        (VERSION, seed, validation_key).hash(&mut hasher);
        key.hash(&mut hasher);
        *lane = hasher.finish();
    }
    let name = owned_name(owner, &format!("{:016x}{:016x}.bin", lanes[0], lanes[1]));
    let path = dir.join(&name);
    let loaded = read_entry(&path, &dir.join(PAYLOADS))
        .or_else(|| read_shared(&name, MAX_ENTRY_BYTES));
    let mut info = vk::PipelineCacheCreateInfo::default();
    if let Some((bytes, _, _)) = &loaded {
        info = info.initial_data(bytes);
    }
    let cache = unsafe { raw.create_pipeline_cache(&info, None) }.ok()?;
    Some(Slot {
        cache,
        path,
        loaded: loaded.as_ref().map(|(_, id, _)| *id),
        kind: loaded.map(|(_, _, kind)| kind),
    })
}

/// Persist the cache if the driver added to it (a miss), then destroy it.
pub(super) fn close_reported(
    raw: &ash::Device,
    slot: Slot,
    pipeline_created: bool,
    progress: Progress,
) {
    let start = progress.begin("Saving to Vulkan disk cache");
    if let Some(operation) = persist(raw, slot, pipeline_created) {
        progress.end(start, operation);
    }
}

fn write_atomic(path: &Path, bytes: &[u8], durable: bool) -> io::Result<()> {
    write_atomic_parts(path, bytes, &[], durable)
}

fn write_atomic_parts(path: &Path, bytes: &[u8], trailer: &[u8], durable: bool) -> io::Result<()> {
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.file_publish");
    let thread = format!("{:?}", std::thread::current().id()).replace(['(', ')'], "");
    let temp = path.with_extension(format!("{}-{thread}.tmp", std::process::id()));
    let result = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        file.write_all(trailer)?;
        if durable {
            let _sync = super::pipeline_cache_progress::ShaderProfile::new("vk.file_sync");
            file.sync_all()?;
        }
        drop(file); // Windows rename must not depend on an open temporary handle.
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub(super) fn should_chunk(len: usize) -> bool {
    len >= CHUNK_THRESHOLD && len <= MAX_ENTRY_BYTES
}

// Caller holds the cross-process lock. Every reused chunk must compare equal
// byte-for-byte, not merely have the same checksum and length. A collision or
// unavailable chunk aborts this representation; the legacy path still works.
fn publish_chunks(path: &Path, payloads: &Path, mut data: &[u8], manifest: &ChunkManifest,
                  written: &mut u64) -> io::Result<()> {
    let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.chunk_publish_total");
    for &part in &manifest.parts {
        let (chunk, rest) = data.split_at(part.len as usize);
        data = rest;
        let blob = payloads.join(part.name());
        match read_dated(&blob, chunk.len() + 8) {
            Ok((existing, modified)) if existing.len() == chunk.len() + 8
                && &existing[..chunk.len()] == chunk
                && existing[chunk.len()..] == part.checksum.to_le_bytes() => mark_used(&blob, modified),
            Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "Vulkan chunk collision or corruption")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                write_atomic_parts(&blob, chunk, &part.checksum.to_le_bytes(), true)?;
                *written += part.len + 8;
            }
            Err(error) => return Err(error),
        }
    }
    // Persist the new directory entries before publishing the reference on
    // Unix. Windows has no portable std directory fsync; a power-loss gap is
    // handled as a cache miss by reconstruction, not as trusted driver bytes.
    #[cfg(unix)]
    if *written != 0 {
        File::open(payloads)?.sync_all()?;
    }
    let manifest = manifest.encode();
    write_atomic(path, &manifest, true)?;
    *written += manifest.len() as u64;
    Ok(())
}

/// Publish payload(s) before their reference. An interrupted write leaves
/// unreferenced files for the next GC, never trusted partial driver data.
fn store(path: &Path, bytes: &[u8], id: PayloadId, migrate: bool) -> io::Result<bool> {
    store_with_policy(path, bytes, id, migrate, should_chunk(id.len as usize))
}

fn store_with_policy(path: &Path, data: &[u8], id: PayloadId, migrate: bool,
                     chunked: bool) -> io::Result<bool> {
    if id.len == 0 || id.len > MAX_ENTRY_BYTES as u64 || data.len() != id.len as usize {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid Vulkan cache payload size"));
    }
    // Compute boundaries and hashes over the caller's immutable data before
    // serializing publication. Append trailers without cloning the payload.
    let manifest = chunked.then(|| {
        let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.chunk_prepare");
        ChunkManifest { full: id, parts: chunks(data).map(PayloadId::new).collect() }
    });
    let dir = root_of(path);
    let payloads = dir.join(PAYLOADS);
    let lock = lock_payloads(&payloads)?;
    let profile = super::pipeline_cache_progress::ShaderProfile::new("vk.store_under_lock");
    fs::create_dir_all(path.parent().unwrap())?;
    let mut old_kind = None;
    if migrate {
        // Another process may have replaced the key while Vulkan was using it.
        // Compare reconstructed bytes while holding the publication lock.
        let Some((old, _, kind)) = read_entry(path, &payloads) else { return Ok(false); };
        if old != data || kind == EntryKind::Chunked || (!chunked && kind != EntryKind::Inline) {
            return Ok(false);
        }
        old_kind = Some(kind);
    }
    let mut written = 0;
    let mut result = Ok(true);
    let mut published = false;
    if let Some(manifest) = manifest {
        published = publish_chunks(path, &payloads, data, &manifest, &mut written).is_ok();
    }
    if !published {
        // If a migration to chunks failed, keep an already-valid old key.
        // A miss still has the existing whole-payload/inline fallback.
        if migrate && chunked {
            result = Ok(false);
        } else {
            let trailer = id.checksum.to_le_bytes();
            let blob = payloads.join(id.name());
            let share = match read_dated(&blob, data.len() + 8) {
                Ok((existing, modified)) => {
                    mark_used(&blob, modified);
                    existing.strip_suffix(&trailer[..]) == Some(data)
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound
                    && old_kind == Some(EntryKind::Inline)
                    && fs::hard_link(path, &blob).is_ok() => true,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if write_atomic_parts(&blob, data, &trailer, false).is_ok() {
                        written += id.len + 8;
                        true
                    } else {
                        false
                    }
                }
                Err(_) => false,
            };
            if share {
                result = write_atomic(path, &id.reference(), false).map(|()| {
                    written += REFERENCE_LEN as u64;
                    true
                });
            } else if migrate {
                result = Ok(false);
            } else {
                result = write_atomic_parts(path, data, &trailer, false).map(|()| {
                    written += id.len + 8;
                    true
                });
            }
        }
    }
    // Account for successful orphan writes too, even if the key failed.
    // Lazy migration can retire a large whole blob while writing only a tiny
    // manifest. Count that activity too so orphaned whole blobs are reclaimed
    // during a session instead of waiting indefinitely for 32 MiB of writes.
    let retired = if published && old_kind == Some(EntryKind::Whole) { id.len + 8 } else { 0 };
    drop(profile);
    drop(lock);
    note_activity(dir, written + retired);
    result
}

fn persist(raw: &ash::Device, slot: Slot, pipeline_created: bool) -> Option<Operation> {
    let data = pipeline_created.then(|| unsafe { raw.get_pipeline_cache_data(slot.cache) });
    unsafe { raw.destroy_pipeline_cache(slot.cache, None) };
    let Some(data) = data else {
        return None;
    };
    let Ok(data) = data else {
        return Some(Operation::SaveFailed);
    };
    if data.is_empty() {
        return Some(Operation::NoDataToSave);
    }
    let id = PayloadId::new(&data);
    let unchanged = slot.loaded == Some(id);
    if unchanged && slot.kind != Some(EntryKind::Inline)
        && !(slot.kind == Some(EntryKind::Whole) && should_chunk(data.len())) {
        return None;
    }
    match store(&slot.path, &data, id, unchanged) {
        Ok(true) => Some(Operation::Saved),
        Ok(false) => None,
        Err(_) => Some(Operation::SaveFailed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!("djk-vk-cache-wp05-{}-{}",
                std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            // Refuse an existing directory rather than deleting anything in it.
            fs::create_dir(&dir).unwrap();
            fs::create_dir(dir.join(PAYLOADS)).unwrap();
            Self(dir)
        }
        fn key(&self, name: &str) -> PathBuf { self.0.join(name) }
        fn payloads(&self) -> PathBuf { self.0.join(PAYLOADS) }
        /// Tests share one process, and only one collection runs at a time.
        fn gc(&self, budget: u64) {
            static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            evict_to_budget(&self.0, &self.payloads(), budget).unwrap();
        }
        fn footprint(&self) -> u64 {
            [&self.0, &self.payloads()].into_iter().flat_map(|dir| {
                fs::read_dir(dir).unwrap().map(|entry| entry.unwrap())
            }).filter_map(|entry| {
                let meta = entry.metadata().unwrap();
                meta.is_file().then_some(meta.len())
            }).sum()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    fn random_bytes(len: usize, mut state: u64) -> Vec<u8> {
        // Deterministic xorshift64, independent from the chunk-boundary table.
        (0..len).map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        }).collect()
    }
    fn encoded(data: &[u8]) -> (PayloadId, Vec<u8>) {
        let id = PayloadId::new(data);
        let mut bytes = data.to_vec();
        bytes.extend_from_slice(&id.checksum.to_le_bytes());
        (id, bytes)
    }
    fn save(fixture: &Fixture, name: &str, data: &[u8], chunked: bool, migrate: bool) -> bool {
        store_with_policy(&fixture.key(name), data, PayloadId::new(data), migrate, chunked).unwrap()
    }
    fn read(fixture: &Fixture, name: &str) -> Option<Vec<u8>> {
        read_entry(&fixture.key(name), &fixture.payloads()).map(|(data, _, _)| data)
    }

    #[test]
    fn bounded_reader_rejects_oversize_in_every_format() {
        let fixture = Fixture::new();
        let data = random_bytes(CHUNK_THRESHOLD + 123, 41);
        fs::write(fixture.key("inline.bin"), encoded(&data).1).unwrap();
        assert!(save(&fixture, "whole.bin", &data, false, false));
        assert!(save(&fixture, "chunks.bin", &data, true, false));
        for name in ["inline.bin", "whole.bin", "chunks.bin"] {
            assert!(read_entry_bounded(&fixture.key(name), &fixture.payloads(), data.len() - 1).is_none());
            assert_eq!(read_entry_bounded(&fixture.key(name), &fixture.payloads(), data.len()).unwrap().0, data);
        }
    }

    #[test]
    fn shifted_shared_block_and_native_part() {
        let fixture = Fixture::new();
        let block = random_bytes(2 << 20, 0xabcdef123);
        let native = "native-part-v1-fixture.bin";
        assert!(save(&fixture, native, &block, true, false));
        let mut distinct = 0u64;
        for i in 0..32 {
            let mut data = random_bytes(113 + i * 517, 19 + i as u64);
            distinct += data.len() as u64;
            data.extend_from_slice(&block);
            let suffix = random_bytes(57 + i * 31, 1000 + i as u64);
            distinct += suffix.len() as u64;
            data.extend_from_slice(&suffix);
            let key = format!("legacy-{i}.bin");
            assert!(save(&fixture, &key, &data, true, false));
            assert!(read(&fixture, &key).unwrap() == data);
        }
        assert!(read(&fixture, native).unwrap() == block);
        let extra = 32 * block.len() as u64;
        let ideal = block.len() as u64 + distinct;
        assert!(fixture.footprint() <= ideal + extra / 20);
    }

    #[test]
    fn old_formats_and_lazy_migration() {
        let fixture = Fixture::new();
        let data = random_bytes(CHUNK_THRESHOLD + 123, 99);
        let (_, bytes) = encoded(&data);
        fs::write(fixture.key("inline.bin"), &bytes).unwrap();
        let magic_inline = b"DJKVKC01 legacy opaque native bytes";
        fs::write(fixture.key("magic-inline.bin"), encoded(magic_inline).1).unwrap();
        assert!(read(&fixture, "magic-inline.bin").unwrap() == magic_inline);
        assert!(save(&fixture, "whole.bin", &data, false, false));
        assert!(read(&fixture, "inline.bin").unwrap() == data);
        assert!(read(&fixture, "whole.bin").unwrap() == data);
        assert!(save(&fixture, "inline.bin", &data, true, true));
        assert!(save(&fixture, "whole.bin", &data, true, true));
        fixture.gc(MAX_BYTES);
        assert!(read(&fixture, "inline.bin").unwrap() == data);
        assert!(read(&fixture, "whole.bin").unwrap() == data);
        assert!(!save(&fixture, "whole.bin", b"new data", true, true));
    }

    #[test]
    fn missing_corrupt_and_misordered_chunks_are_misses() {
        let fixture = Fixture::new();
        let data = random_bytes(CHUNK_THRESHOLD + 123, 98);
        assert!(save(&fixture, "key.bin", &data, true, false));
        let key = fixture.key("key.bin");
        let original = fs::read(&key).unwrap();
        assert!(checked_payload(original.clone(), None).is_none());
        let mut manifest = ChunkManifest::decode(&original).unwrap();
        let part = fixture.payloads().join(manifest.parts[0].name());
        let bytes = fs::read(&part).unwrap();
        fs::remove_file(&part).unwrap();
        assert!(read(&fixture, "key.bin").is_none());
        let mut corrupt = bytes.clone();
        corrupt[0] ^= 1;
        fs::write(&part, &corrupt).unwrap();
        assert!(read(&fixture, "key.bin").is_none());
        // Publishing with this occupied chunk name must fall back without
        // replacing the conflicting file or exposing a wrong reconstructed blob.
        assert!(save(&fixture, "fallback.bin", &data, true, false));
        assert!(read(&fixture, "fallback.bin").unwrap() == data);
        assert!(fs::read(&part).unwrap() == corrupt);
        fs::write(&part, &bytes).unwrap();
        manifest.parts.swap(0, 1);
        fs::write(&key, manifest.encode()).unwrap();
        assert!(read(&fixture, "key.bin").is_none());
        fs::write(&key, &original[..original.len() - 1]).unwrap();
        assert!(read(&fixture, "key.bin").is_none());
        fs::write(&key, original).unwrap();
        assert!(read(&fixture, "key.bin").unwrap() == data);
    }

    #[test]
    fn collection_deletes_the_least_recently_used() {
        let fixture = Fixture::new();
        let (kept, dropped) = (random_bytes(CHUNK_THRESHOLD + 1, 177), random_bytes(CHUNK_THRESHOLD + 1, 178));
        assert!(save(&fixture, "kept.bin", &kept, true, false));
        assert!(save(&fixture, "dropped.bin", &dropped, true, false));
        let tmp = fixture.key("stale.tmp");
        fs::write(&tmp, b"interrupted reference").unwrap();
        let old = SystemTime::now() - 4 * AGE_STEP;
        for dir in [&fixture.0, &fixture.payloads()] {
            for entry in fs::read_dir(dir).unwrap() {
                set_age(&entry.unwrap().path(), old);
            }
        }
        // Reading an entry makes its key and every payload recent again.
        assert!(read(&fixture, "kept.bin").unwrap() == kept);
        fixture.gc(fixture.footprint() * 2);
        assert!(!tmp.exists());
        assert!(fixture.key("dropped.bin").exists());
        fixture.gc(fixture.footprint() - 1);
        assert!(read(&fixture, "dropped.bin").is_none());
        assert!(read(&fixture, "kept.bin").unwrap() == kept);
        fixture.gc(1);
        assert!(read(&fixture, "kept.bin").is_none());
    }
}
