//! Opt-in trusted-local SPIR-V cache, before override specialization. Never
//! use a shared/downloaded cache. Keys contain exact source and compiler policy;
//! filename hashes are lookup hints, not authority. Driver cache is separate.
use alloc::{format, string::String, vec::Vec};
use std::{collections::hash_map::DefaultHasher, fs, hash::{Hash, Hasher},
    io::{Read, Write}, path::{Path, PathBuf}, sync::{Mutex, OnceLock},
    sync::atomic::{AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};
use naga::back::spv;

const MAGIC: &[u8; 8] = b"DJKSPV03";
const REF_MAGIC: &[u8; 8] = b"DJKREF01";
const SOURCE_MAGIC: &[u8; 8] = b"DJKSRC03";
const MAX_KEY: usize = 4 << 20;
const MAX_WORDS: usize = 16 << 20;
const MAX_FILE: usize = 24 + MAX_KEY + MAX_WORDS * 4 + 16;
const MAX_DISK: u64 = 256 << 20;
const MAX_MEMORY: usize = 32 << 20;
static WRITTEN: AtomicU64 = AtomicU64::new(0);
static SERIAL: AtomicU64 = AtomicU64::new(0);
static CACHE: OnceLock<Option<Cache>> = OnceLock::new();
struct Cache { dir: PathBuf, pack: Option<PathBuf>, portable: bool, disk_budget: u64, compiler: String, memory: Mutex<Memory>, io: Mutex<()> }
#[derive(Default)]
struct Memory { entries: Vec<Entry>, bytes: usize }
struct Entry { key: String, words: Vec<u32> }
impl Entry { fn bytes(&self) -> usize { self.key.capacity() + self.words.capacity() * 4 } }

// Two domain-separated non-cryptographic checksums. Not an authenticity
// mechanism. The full stage/library key is compared on every lookup.
fn checksum(bytes: &[u8]) -> [u8; 16] {
    let mut out = [0; 16];
    for (i, seed) in [0x34u8, 0xa7].into_iter().enumerate() {
        let mut h = DefaultHasher::new(); seed.hash(&mut h); bytes.hash(&mut h);
        out[i*8..i*8+8].copy_from_slice(&h.finish().to_le_bytes());
    }
    out
}
fn hex(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().concat() }

/// Conservative executable-content fingerprint: any changed game or DLL
/// invalidates its output. Read once per process, only when opted in.
pub(super) fn fingerprint(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut a = DefaultHasher::new(); let mut b = DefaultHasher::new();
    0x39u8.hash(&mut a); 0xc2u8.hash(&mut b);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?; if n == 0 { break; }
        a.write(&buf[..n]); b.write(&buf[..n]);
    }
    Some(format!("{:016x}{:016x}", a.finish(), b.finish()))
}
fn cache() -> Option<&'static Cache> {
    CACHE.get_or_init(|| {
        let root = PathBuf::from(std::env::var_os("DINURDOJK_SPIRV_LINK_CACHE")?);
        if !root.is_absolute() { eprintln!("[SPIRV CACHE] expected absolute private directory"); return None; }
        // Own dedicated child; never evict driver-cache files or other data.
        let dir = root.join("djk-spv-v3");
        let started = std::time::Instant::now();
        let compiler = fingerprint(&std::env::current_exe().ok()?)?;
        fs::create_dir_all(&dir).ok()?;
        // Coverage captures can explicitly request a larger budget. Normal
        // runtime caches keep the original 256 MiB target.
        let disk_budget = std::env::var("DINURDOJK_SPIRV_CACHE_MIB").ok()
            .and_then(|v| v.parse::<u64>().ok()).filter(|v| (256..=2048).contains(v))
            .map_or(MAX_DISK, |v| v << 20);
        evict(&dir, disk_budget);
        // Only an explicitly installed, trusted pack from this exact game build.
        // The ordinary private cache stays separate and writable. Do not search
        // mod paths, network locations or downloaded PK3 files for bytecode.
        let pack = std::env::var_os("DINURDOJK_SPIRV_LINK_PACK").and_then(|value| {
            let path = PathBuf::from(value);
            if !path.is_absolute() { return None; }
            let path = path.canonicalize().ok()?;
            let local = dir.canonicalize().ok()?;
            if path.starts_with(&local) || local.starts_with(&path) || !path.is_dir() { return None; }
            let marker = read_bounded(&path.join("format"), 64)?;
            (marker.as_slice() == b"DJK shader pack v1\n").then_some(path)
        });
        if std::env::var_os("DINURDOJK_SPIRV_LINK_PACK").is_some() && pack.is_none() {
            eprintln!("[SPIRV PACK] unavailable or invalid; using private cache/compiler");
        }
        eprintln!("[SPIRV CACHE] initialized compiler={} ms={:.3}", compiler, started.elapsed().as_secs_f64()*1000.0);
        let portable = std::env::var("DINURDOJK_SPIRV_PACK_PORTABLE").as_deref() == Ok("1");
        if portable { eprintln!("[SPIRV PACK] matching-options profile enabled (experimental)"); }
        Some(Cache { dir, pack, portable, disk_budget, compiler, memory: Mutex::new(Memory::default()), io: Mutex::new(()) })
    }).as_ref()
}

/// BindingMap is a BTreeMap. Capabilities are a set; sort them separately
/// so hash-table ordering does not defeat cross-process reuse. Debug encoding
/// is scoped to the exact executable fingerprint, never a stable interchange ABI.
pub(super) fn options_key(options: &spv::Options<'_>) -> String {
    let mut normalized = options.clone();
    let capabilities = normalized.capabilities.take().map(|set| {
        let mut values: Vec<_> = set.iter().map(|cap| format!("{cap:?}")).collect();
        values.sort_unstable(); values
    });
    // Preserve None (unrestricted) vs Some(empty) explicitly.
    format!("{normalized:?}|caps={:?}", capabilities)
}

pub(super) fn stage_key(source_id: Option<&str>, options: &spv::Options<'_>,
    pipeline: Option<&spv::PipelineOptions>, constants: Option<&naga::back::PipelineConstants>,
    device: [u8; 16], mode: &str) -> Option<String> {
    let source_id = source_id?;
    if options.debug_info.is_some() { return None; }
    let cache = cache()?;
    let mut constants: Vec<_> = constants.into_iter().flat_map(|c| c.iter()).map(|(k,v)| (k.as_str(), v.to_bits())).collect();
    constants.sort_unstable_by(|a,b| a.0.cmp(b.0));
    // Source identity is an exact-content-checked manifest generation, not
    // just a hash. A missing/replaced manifest gets a new generation.
    // SPIR-V is not driver machine code. The experimental profile omits
    // only the opaque driver cache key: exact compiler, frontend context,
    // writer options (including device capability set and physical bindings),
    // entry, checks and constants still match. Keep this namespace distinct.
    let scope = if cache.portable { String::from("matching-options-v1") } else { format!("{device:?}") };
    let key = format!("stage-v3|{}|{mode:?}|{scope}|{source_id:?}|{pipeline:?}|{constants:?}|{}",
        cache.compiler, options_key(options));
    (key.len() <= MAX_KEY).then_some(key)
}
pub(super) fn library_key(key: &str) -> Option<String> {
    let cache = cache()?;
    let key = format!("library-v3|{}|{key}", cache.compiler);
    (key.len() <= MAX_KEY).then_some(key)
}
fn filename(key: &str) -> String { format!("{}.djkspv", hex(&checksum(key.as_bytes()))) }
fn evict(dir: &Path, disk_budget: u64) {
    let Ok(read) = fs::read_dir(dir) else { return };
    let mut files: Vec<_> = read.filter_map(Result::ok).filter_map(|entry| {
        let path = entry.path();
        let name = path.file_name()?.to_str()?;
        let stem = name.strip_suffix(".djkspv").or_else(|| name.strip_prefix("src-")?.strip_suffix(".djkkey"))?;
        if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) || !entry.file_type().ok()?.is_file() { return None; }
        let m = entry.metadata().ok()?;
        Some((m.modified().ok()?, m.len(), path))
    }).collect();
    let mut total = files.iter().fold(0u64, |n, f| n.saturating_add(f.1));
    if total <= disk_budget { return; }
    files.sort_unstable_by_key(|f| f.0);
    for (_, size, path) in files {
        if total <= disk_budget * 3 / 4 { break; }
        if fs::remove_file(path).is_ok() { total = total.saturating_sub(size); }
    }
}
fn read_bounded(path: &Path, max: usize) -> Option<Vec<u8>> {
    if !fs::symlink_metadata(path).ok()?.file_type().is_file() { return None; }
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > max as u64 { return None; }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= max).then_some(bytes)
}
// Record format: magic, LE key length, LE payload byte length, exact key,
// payload, checksum. Keep parsing shared by source and SPIR-V records.
fn decode_record<'a>(bytes: &'a [u8], key: &str, magic: &[u8;8], max_payload: usize) -> Option<&'a [u8]> {
    if bytes.len() < 40 || bytes.len() > MAX_FILE || &bytes[..8] != magic { return None; }
    let key_len = usize::try_from(u64::from_le_bytes(bytes[8..16].try_into().ok()?)).ok()?;
    let payload_len = usize::try_from(u64::from_le_bytes(bytes[16..24].try_into().ok()?)).ok()?;
    if key_len > MAX_KEY || payload_len > max_payload { return None; }
    let end = 24 + key_len + payload_len;
    if bytes.len() != end + 16 || &bytes[24..24+key_len] != key.as_bytes() || checksum(&bytes[..end]).as_slice() != &bytes[end..] { return None; }
    Some(&bytes[24+key_len..end])
}
fn encode_record(key: &str, payload: &[u8], magic: &[u8;8]) -> Option<Vec<u8>> {
    if key.len() > MAX_KEY || payload.len() > MAX_WORDS*4 { return None; }
    let mut bytes = Vec::with_capacity(24 + key.len() + payload.len() + 16);
    bytes.extend_from_slice(magic); bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes()); bytes.extend_from_slice(key.as_bytes());
    bytes.extend_from_slice(payload);
    let sum = checksum(&bytes); bytes.extend_from_slice(&sum); Some(bytes)
}
fn read_file(path: &Path, key: &str) -> Option<Vec<u32>> { decode(&read_bounded(path, MAX_FILE)?, key) }
fn decode(bytes: &[u8], key: &str) -> Option<Vec<u32>> {
    let payload = decode_record(bytes, key, MAGIC, MAX_WORDS*4)?;
    if payload.len() < 20 || payload.len()%4 != 0 { return None; }
    let words: Vec<_> = payload.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    (words[0] == 0x0723_0203).then_some(words)
}
// A pack reference is the original record header and exact key, its original
// record checksum, plus a content-addressed blob name. Decode the reconstructed
// original record; the hash in the filename is NOT a compatibility assertion.
// The installer verifies SHA-256; this local read still checks the full key,
// payload length and original checksum. This is not an authentication boundary.
fn read_pack(pack: &Path, key: &str) -> Option<Vec<u32>> {
    let reference = read_bounded(&pack.join("records").join(filename(key)), MAX_KEY + 112)?;
    if reference.len() < 112 || &reference[..8] != REF_MAGIC { return None; }
    let digest = core::str::from_utf8(&reference[8..72]).ok()?;
    if !digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { return None; }
    let header = &reference[72..reference.len()-16];
    if header.len() < 24 || &header[..8] != MAGIC { return None; }
    let key_len = usize::try_from(u64::from_le_bytes(header[8..16].try_into().ok()?)).ok()?;
    let payload_len = usize::try_from(u64::from_le_bytes(header[16..24].try_into().ok()?)).ok()?;
    if key_len > MAX_KEY || payload_len > MAX_WORDS*4 || header.len() != 24+key_len
        || &header[24..] != key.as_bytes() || payload_len < 20 || payload_len % 4 != 0 { return None; }
    let payload = read_bounded(&pack.join("blobs").join(format!("{digest}.spv")), payload_len)?;
    if payload.len() != payload_len { return None; }
    let mut record = Vec::with_capacity(header.len() + payload.len() + 16);
    record.extend_from_slice(header); record.extend_from_slice(&payload);
    record.extend_from_slice(&reference[reference.len()-16..]);
    decode(&record, key)
}
fn encode(key: &str, words: &[u32]) -> Option<Vec<u8>> {
    if key.len() > MAX_KEY || !(5..=MAX_WORDS).contains(&words.len()) || words[0] != 0x0723_0203 { return None; }
    // Direct encoding avoids a second full-size bytecode allocation.
    let mut bytes = Vec::with_capacity(24 + key.len() + words.len()*4 + 16);
    bytes.extend_from_slice(MAGIC); bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&((words.len()*4) as u64).to_le_bytes()); bytes.extend_from_slice(key.as_bytes());
    for word in words { bytes.extend_from_slice(&word.to_le_bytes()); }
    let sum = checksum(&bytes); bytes.extend_from_slice(&sum); Some(bytes)
}
fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) { let _ = file.set_modified(SystemTime::now()); }
}
// Called under the process-local IO mutex. No persistent file is ever exposed
// half-written; torn records or interrupted writes simply miss on next use.
fn write_record(cache: &Cache, path: &Path, bytes: &[u8]) -> bool {
    let temp = cache.dir.join(format!("{}.{}.tmp", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
    let Ok(mut file) = fs::File::options().write(true).create_new(true).open(&temp) else { return false };
    let written = file.write_all(bytes); drop(file);
    if written.and_then(|()| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(&temp); return false;
    }
    const EVICT_INTERVAL: u64 = 16 << 20;
    let size = bytes.len() as u64;
    let prev = WRITTEN.fetch_add(size, Ordering::Relaxed);
    if prev / EVICT_INTERVAL != prev.saturating_add(size) / EVICT_INTERVAL { evict(&cache.dir, cache.disk_budget); }
    true
}

/// Intern the original WGSL once per shader module. Source manifests retain the
/// exact source plus context, so hundreds of variants need not duplicate it.
/// A missing/corrupt/evicted/colliding manifest is assigned a fresh generation;
/// old stage records cannot be mistaken for the replacement's shader.
pub(super) fn register_source(source: Option<(String, String)>) -> Option<String> {
    let (source, context) = source?;
    let cache = cache()?;
    let key = format!("source-v3|{context:?}|{}\n{source}", source.len());
    if key.len() > MAX_KEY { return None; }
    let stem = hex(&checksum(key.as_bytes()));
    let path = cache.dir.join(format!("src-{stem}.djkkey"));
    let _io = cache.io.lock().unwrap_or_else(|e| e.into_inner());
    // Preserve the source-generation identity that was used when recording
    // the package. Exact source+context equality is required before reuse.
    if let Some(pack) = &cache.pack {
        let packed = pack.join("sources").join(format!("src-{stem}.djkkey"));
        if let Some(bytes) = read_bounded(&packed, MAX_KEY + 68) {
            if let Some(token) = decode_record(&bytes, &key, SOURCE_MAGIC, 28).filter(|p| p.len() == 28) {
                return Some(format!("{stem}-{}", hex(token)));
            }
        }
    }
    if let Some(bytes) = read_bounded(&path, MAX_KEY + 68) {
        if let Some(token) = decode_record(&bytes, &key, SOURCE_MAGIC, 28).filter(|p| p.len() == 28) {
            touch(&path);
            return Some(format!("{stem}-{}", hex(token)));
        }
    }
    // Generation is local non-adversarial identity (not cryptographic).
    // Including time, PID, and a process-local counter avoids reusing an
    // evicted manifest's stage keys even if the filename hash collides.
    let mut token = [0u8;28];
    token[..16].copy_from_slice(&SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos().to_le_bytes());
    token[16..20].copy_from_slice(&std::process::id().to_le_bytes());
    token[20..].copy_from_slice(&SERIAL.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    let bytes = encode_record(&key, &token, SOURCE_MAGIC)?;
    if !write_record(cache, &path, &bytes) { return None; }
    Some(format!("{stem}-{}", hex(&token)))
}

fn remember(cache: &Cache, key: &str, words: &[u32]) {
    if key.len() + words.len()*4 > MAX_MEMORY / 2 { return; }
    let mut mem = cache.memory.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = mem.entries.iter().position(|e| e.key == key) {
        let old = mem.entries.remove(i); mem.bytes -= old.bytes();
    }
    let entry = Entry { key: key.into(), words: words.to_vec() };
    while mem.bytes + entry.bytes() > MAX_MEMORY || mem.entries.len() >= 128 {
        if mem.entries.is_empty() { break; }
        let old = mem.entries.remove(0); mem.bytes -= old.bytes();
    }
    mem.bytes += entry.bytes(); mem.entries.push(entry);
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Hit { Memory, Disk, Pack }
pub(super) fn get(key: &str) -> Option<(Vec<u32>, Hit)> {
    let cache = cache()?;
    {
        let mut mem = cache.memory.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = mem.entries.iter().position(|e| e.key == key) {
            let entry = mem.entries.remove(i); let words = entry.words.clone(); mem.entries.push(entry);
            return Some((words, Hit::Memory));
        }
    }
    let path = cache.dir.join(filename(key));
    let _io = cache.io.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(words) = read_file(&path, key) {
        touch(&path);
        remember(cache, key, &words);
        return Some((words, Hit::Disk));
    }
    // Only exact stage and library records are packaged.
    if !key.starts_with("stage-v3|") && !key.starts_with("library-v3|") { return None; }
    let words = read_pack(cache.pack.as_deref()?, key)?;
    remember(cache, key, &words);
    Some((words, Hit::Pack))
}
pub(super) fn put(key: &str, words: &[u32]) {
    let Some(cache) = cache() else { return };
    let Some(bytes) = encode(key, words) else { return };
    remember(cache, key, words);
    let _io = cache.io.lock().unwrap_or_else(|e| e.into_inner());
    let path = cache.dir.join(filename(key));
    // An exact key mismatch is a miss; replacing the lookup slot is safe.
    if path.exists() { if read_file(&path, key).is_some() { return; } }
    let _ = write_record(cache, &path, &bytes);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_pack_reconstructs_exact_record() {
        let root = std::env::temp_dir().join(format!("djk-pack-test-{}-{}",
            std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
        let _cleanup = Cleanup(root.clone());
        fs::create_dir(root.join("records")).unwrap();
        fs::create_dir(root.join("blobs")).unwrap();
        let key = "stage-v3|test";
        let words = [0x0723_0203, 0x10000, 0, 1, 0];
        let record = encode(key, &words).unwrap();
        let header_end = 24 + key.len();
        // The installer uses real SHA-256. Runtime checks the original exact
        // record checksum independently of the digest-shaped file name.
        let digest = "a".repeat(64);
        let blob = root.join("blobs").join(format!("{digest}.spv"));
        fs::write(&blob, &record[header_end..record.len()-16]).unwrap();
        let mut reference = REF_MAGIC.to_vec();
        reference.extend_from_slice(digest.as_bytes());
        reference.extend_from_slice(&record[..header_end]);
        reference.extend_from_slice(&record[record.len()-16..]);
        let index = root.join("records").join(filename(key));
        fs::write(&index, &reference).unwrap();
        assert_eq!(read_pack(&root, key).unwrap(), words);
        assert!(read_pack(&root, "stage-v3|wrong").is_none());
        let mut bad = record[header_end..record.len()-16].to_vec();
        bad[8] ^= 1;
        fs::write(&blob, bad).unwrap();
        assert!(read_pack(&root, key).is_none());
    }
    #[test]
    fn cache_record_exact_and_bounded() {
        let words = [0x0723_0203, 0x10000, 0, 1, 0];
        let bytes = encode("key", &words).unwrap();
        assert_eq!(decode(&bytes, "key").unwrap(), words);
        assert!(decode(&bytes, "different").is_none());
        for n in 0..bytes.len() { assert!(decode(&bytes[..n], "key").is_none()); }
        let mut corrupted = bytes; corrupted[28] ^= 1;
        assert!(decode(&corrupted, "key").is_none());
        let source = encode_record("WGSL source A", &[42;28], SOURCE_MAGIC).unwrap();
        assert_eq!(decode_record(&source, "WGSL source A", SOURCE_MAGIC, 28), Some(&[42u8;28][..]));
        assert!(decode_record(&source, "WGSL source B", SOURCE_MAGIC, 28).is_none());
        assert!(decode(&source, "WGSL source A").is_none());
    }
}
