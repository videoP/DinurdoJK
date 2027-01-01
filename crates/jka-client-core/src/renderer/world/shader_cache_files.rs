//! The files of `world_spirv` and `world_dx12_hlsl`: how they are packed, and the size limit of the first.
//!
//! A packed file is `DJKPACK1`, a 32-byte checksum, then the deflated data. Older files hold the data itself, then
//! the checksum; they stay readable, and are packed on their next hit or by `tidy`.
use super::{cache_write_lock, write_file};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const MAGIC: &[u8; 8] = b"DJKPACK1";
const HEADER: usize = 8 + 32;
/// No shader comes near this.
const MAX_DATA: u64 = 64 << 20;
/// Of `world_spirv`; what was not used for longest goes first.
const BUDGET: u64 = 1 << 30;
/// A file's date is its last use, to the day: writing it on every hit would slow map loads.
const USED_STEP: Duration = Duration::from_secs(24 * 3600);
/// Map loads and the first pipelines come first.
const TIDY_AFTER: Duration = Duration::from_secs(60);
/// Says that `pack_old` went through everything.
const PACKED: &str = "packed.v1";
/// A slot of `slang_spirv_store.rs` that points into `blobs`.
const REFERENCE_LEN: u64 = 72;

pub fn pack(data: &[u8], checksum: &[u8; 32]) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(HEADER + data.len() / 3);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(checksum);
    let mut deflate = flate2::write::DeflateEncoder::new(out, flate2::Compression::default());
    deflate.write_all(data)?;
    deflate.finish()
}

pub fn is_packed(file: &[u8]) -> bool { file.starts_with(MAGIC) }

/// The data and its checksum, which the caller checks.
pub fn unpack(mut file: Vec<u8>) -> Option<(Vec<u8>, [u8; 32])> {
    if is_packed(&file) {
        let checksum = file.get(8..HEADER)?.try_into().ok()?;
        let mut data = Vec::new();
        flate2::read::DeflateDecoder::new(&file[HEADER..]).take(MAX_DATA + 1).read_to_end(&mut data).ok()?;
        return (data.len() as u64 <= MAX_DATA).then_some((data, checksum));
    }
    let end = file.len().checked_sub(32)?;
    let checksum = file[end..].try_into().ok()?;
    file.truncate(end);
    Some((file, checksum))
}

pub fn touch(path: &Path) {
    let stale = std::fs::metadata(path).and_then(|file| file.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > USED_STEP));
    if stale { set_used(path, SystemTime::now()); }
}

fn set_used(path: &Path, at: SystemTime) {
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) { let _ = file.set_modified(at); }
}

/// Once per launch, in the background.
pub fn tidy(root: PathBuf) {
    let _ = std::thread::Builder::new().name("shader-cache-tidy".into()).spawn(move || {
        std::thread::sleep(TIDY_AFTER);
        crate::map_jobs::lower_vote_prewarm_thread_priority();
        pack_old(&root);
        limit(&root, BUDGET);
    });
}

fn files(folder: &Path) -> impl Iterator<Item = (PathBuf, std::fs::Metadata)> {
    std::fs::read_dir(folder).into_iter().flatten().flatten()
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?))).filter(|(_, file)| file.is_file())
}

fn has_extension(path: &Path, extension: &str) -> bool { path.extension().is_some_and(|e| e == extension) }

fn used(file: &std::fs::Metadata) -> SystemTime { file.modified().unwrap_or(SystemTime::UNIX_EPOCH) }

/// The id a shader file is named after, which is also what its writers lock.
fn id(path: &Path) -> Option<[u8; 32]> {
    let stem = path.file_stem()?.to_str().filter(|stem| stem.len() == 64 && stem.is_ascii())?;
    let mut id = [0; 32];
    for (byte, digits) in id.iter_mut().zip(stem.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
    }
    Some(id)
}

/// Packs what older versions wrote, keeping the dates.
fn pack_old(root: &Path) {
    if root.join(PACKED).exists() { return; }
    let (mut count, mut before, mut after) = (0u32, 0u64, 0u64);
    for folder in [root.to_path_buf(), root.join("slang")] {
        for (path, file) in files(&folder) {
            if !has_extension(&path, "spv") || file.len() == REFERENCE_LEN { continue; }
            let Some(id) = id(&path) else { continue; };
            let Some(bytes) = std::fs::read(&path).ok().filter(|bytes| !is_packed(bytes)) else { continue; };
            let len = bytes.len() as u64;
            let Some(packed) = unpack(bytes).and_then(|(data, checksum)| pack(&data, &checksum).ok()) else { continue; };
            let _lock = cache_write_lock(&id);
            // Written again since it was listed: not an old file any more.
            if std::fs::metadata(&path).is_ok_and(|now| used(&now) == used(&file)) && write_file(&path, &packed) {
                set_used(&path, used(&file));
                (count, before, after) = (count + 1, before + len, after + packed.len() as u64);
            }
        }
    }
    let _ = std::fs::write(root.join(PACKED), []);
    if count != 0 { eprintln!("[SHADER CACHE] packed {count} old files: {} MiB -> {} MiB", before >> 20, after >> 20); }
}

fn limit(root: &Path, budget: u64) {
    let slang = root.join("slang");
    let blobs = slang.join("blobs");
    let mut bytes = 0;
    let mut shaders = Vec::new();
    for (folder, extension) in [(root, "spv"), (&slang, "spv"), (&blobs, "spvz")] {
        for (path, file) in files(folder) {
            bytes += file.len();
            // A slot that points to a blob goes with the blob.
            if has_extension(&path, extension) && file.len() != REFERENCE_LEN { shaders.push((used(&file), file.len(), path)); }
        }
    }
    if bytes <= budget { return; }
    shaders.sort();
    // Some room, so that not every launch has to clean up.
    let target = budget - budget / 8;
    let (mut left, mut removed) = (bytes, 0);
    for (_, len, path) in shaders {
        if left <= target { break; }
        if path.parent() == Some(&*blobs) { remove_slots(&slang, &path); }
        if std::fs::remove_file(&path).is_err() { continue; }
        for extra in ["refs", "key"] { let _ = std::fs::remove_file(path.with_extension(extra)); }
        (left, removed) = (left - len, removed + 1);
    }
    eprintln!("[SHADER CACHE] over {} MiB: removed the {removed} longest unused shaders, {} MiB", budget >> 20, (bytes - left) >> 20);
}

/// The slots that hold this blob's code.
fn remove_slots(slang: &Path, blob: &Path) {
    let content = id(blob);
    for slot in std::fs::read_to_string(blob.with_extension("refs")).unwrap_or_default().lines() {
        let slot = slang.join(format!("{slot}.spv"));
        // It may have moved on to other code.
        let same = std::fs::read(&slot).is_ok_and(|bytes| bytes.len() as u64 == REFERENCE_LEN && bytes.get(8..40) == content.as_ref().map(|id| &id[..]));
        if same {
            let _ = std::fs::remove_file(&slot);
            let _ = std::fs::remove_file(slot.with_extension("key"));
        }
    }
}
