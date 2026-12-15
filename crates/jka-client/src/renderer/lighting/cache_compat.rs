//! Cache compatibility is independent of the map and lighting settings.
use std::{io, path::Path};

pub(super) fn fingerprint(parts: &[&[u8]]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for part in parts {
        // Retention policy is not part of the GI solver or disk format. Strip
        // explicitly marked call sites only from cached_world.rs, preserving
        // the exact previous bytes (including line endings) for existing keys.
        let normalized;
        let part = if part.starts_with(b"//! Storage for a fully converged, camera-independent World GI bake.") {
            normalized = part.split_inclusive(|&b| b == b'\n')
                .filter(|line| {
                    let line = line.strip_suffix(b"\n").unwrap_or(line);
                    let line = line.strip_suffix(b"\r").unwrap_or(line);
                    !line.ends_with(b"// GI_CACHE_POLICY_ONLY")
                })
                .flatten().copied().collect::<Vec<u8>>();
            normalized.as_slice()
        } else { *part };
        for b in (part.len() as u64).to_le_bytes().iter().chain(part.iter()) {
            h = (h ^ u64::from(*b)).wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Remove only recognized files in a cache-owned directory, with an obsolete
/// implementation namespace (or the exact pre-namespace filename pattern).
/// Never remove current-version files just because their settings differ.
pub(super) fn prune_versions(directory: &Path, extension: &str, version: u64, legacy: impl Fn(&str) -> bool) {
    let Ok(entries) = std::fs::read_dir(directory) else { return; };
    let current = format!("v{version:016x}-");
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_file()) || path.extension().and_then(|s| s.to_str()) != Some(extension) { continue; }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue; };
        if stem.starts_with(&current) { continue; }
        let old = stem.strip_prefix('v').and_then(|s| s.split_once('-')).is_some_and(|(v, rest)| hex16(v) && legacy(rest));
        if (old || legacy(stem)) && std::fs::remove_file(&path).is_ok() { removed += 1; }
    }
    if removed != 0 { eprintln!("[RELIGHT CACHE] removed {removed} incompatible .{extension} file(s) from {}", directory.display()); }
}
pub(super) fn hex16(s: &str) -> bool { s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()) }
pub(super) fn named_key(stem: &str) -> bool {
    let mut p = stem.rsplitn(3, '-');
    matches!((p.next(), p.next(), p.next()), (Some(a), Some(b), Some(name)) if hex16(a) && hex16(b) && !name.is_empty())
}
pub(super) fn remove_invalid(path: &Path, error: &io::Error) {
    if matches!(error.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) {
        discard(path);
    }
}
pub(super) fn discard(path: &Path) {
    if std::fs::remove_file(path).is_ok() { eprintln!("[RELIGHT CACHE] removed invalid {}", path.display()); }
}


// Combined compressed on-disk budget for world atlases and entity probe
// volumes, across all maps and lighting settings. No arbitrary file-count limit.
const GI_ILLUMINATION_DISK_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const GI_PROBE_LAYOUT_XOR: u64 = 0x50524f424553;
type GiGeneration = (u64, u64, u64);

/// The probe key in cached_bake.rs differs from the world key by a fixed
/// layout XOR and the atlas dimensions. Group both files so we never retain
/// an unusable half-generation merely because one component is older.
fn gi_generation(path: &Path, version: u64) -> Option<GiGeneration> {
    if path.extension()?.to_str()? != "gi1" { return None; }
    let stem = path.file_stem()?.to_str()?;
    let mut fields = stem.split('-');
    let prefix = fields.next()?.strip_prefix('v')?;
    if !hex16(prefix) || u64::from_str_radix(prefix, 16).ok()? != version { return None; }
    let mut next_hash = || {
        let value = fields.next()?;
        if !hex16(value) { return None; }
        u64::from_str_radix(value, 16).ok()
    };
    let map = next_hash()?;
    let lighting = next_hash()?;
    let layout = next_hash()?;
    let (w, h) = fields.next()?.split_once('x')?;
    if w.parse::<u32>().ok()? == 0 || h.parse::<u32>().ok()? == 0 || fields.next().is_some() { return None; }
    Some((map, lighting, layout.min(layout ^ GI_PROBE_LAYOUT_XOR)))
}

/// Successful reads and atomic publishes call this from the existing cache
/// workers. Use mtime as an explicit last-use timestamp, just like .direct.
/// No render-thread scan, no changes to geometry/transport/direct caches.
pub(super) fn gi_illumination_access(keep: &Path, version: u64) {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(keep_key) = gi_generation(keep, version) else { return; };
    let Some(dir) = keep.parent() else { return; };
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(keep) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    // One budget across every illumination/<map> folder (and legacy flat
    // files in the root), so disk use does not grow with the number of maps.
    let mut dirs = vec![dir.to_path_buf()];
    if let Some(root) = dir.parent().filter(|r| r.file_name().is_some_and(|n| n == "illumination")) {
        dirs = vec![root.to_path_buf()];
        if let Ok(entries) = std::fs::read_dir(root) {
            dirs.extend(entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()));
        }
    }
    let entries = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|e| e.flatten());
    struct Generation {
        last_used: std::time::SystemTime,
        files: Vec<(std::path::PathBuf, u64)>,
    }
    let mut groups = std::collections::BTreeMap::<GiGeneration, Generation>::new();
    let mut bytes = 0u64;
    for entry in entries {
        if !entry.file_type().is_ok_and(|t| t.is_file()) { continue; }
        let path = entry.path();
        let Some(key) = gi_generation(&path, version) else { continue; };
        let Ok(meta) = entry.metadata() else { continue; };
        let used = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        bytes = bytes.saturating_add(meta.len());
        let group = groups.entry(key).or_insert_with(|| Generation { last_used: used, files: Vec::new() });
        group.last_used = group.last_used.max(used);
        group.files.push((path, meta.len()));
    }
    if bytes <= GI_ILLUMINATION_DISK_BYTES { return; }
    let mut candidates: Vec<_> = groups.into_iter().filter(|(key, _)| *key != keep_key).collect();
    candidates.sort_by_key(|(key, group)| (group.last_used, *key));
    let mut removed = 0usize;
    let mut freed = 0u64;
    for (_, group) in candidates {
        if bytes <= GI_ILLUMINATION_DISK_BYTES { break; }
        for (path, size) in group.files {
            if std::fs::remove_file(path).is_ok() {
                bytes = bytes.saturating_sub(size);
                freed = freed.saturating_add(size);
                removed += 1;
            }
        }
    }
    if removed != 0 || bytes > GI_ILLUMINATION_DISK_BYTES {
        eprintln!("[WorldGI] illumination LRU: removed {removed} .gi1 file(s), freed {:.1} MiB, {:.1}/{:.1} MiB retained",
            freed as f64 / 1048576.0, bytes as f64 / 1048576.0, GI_ILLUMINATION_DISK_BYTES as f64 / 1048576.0);
    }
}
