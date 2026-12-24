//! On-disk GPU pipeline cache (`DinurdoJK/cache/pipeline_cache_*.bin`).
//!
//! Superseded on Vulkan by the per-pipeline files of the patched wgpu-hal
//! (`vulkan/pipeline_disk_cache.rs`, see `install`); this blob remains the
//! `JKA_PIPELINE_CACHE_BLOB=1` fallback.
//!
//! Vulkan only: wgpu's DX12/GL backends have no pipeline cache, and every
//! `cache:` field then stays `None`. The cache object lives in a process-wide
//! slot so the ~100 pipeline builders (many of them free functions running on
//! pipeline-job worker threads) can pass it without threading a handle through.
//! wgpu validates the blob against the adapter/driver and `fallback: true`
//! turns a stale one into an empty cache; the checksum trailer below only
//! guards against torn or truncated files, which the driver must never see.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};

/// The driver blob is opaque and append-only (stale entries from old builds are
/// never evicted, and it reached 840 MiB), so it cannot be trimmed oldest-first.
/// Past this size it is dropped and rebuilt instead.
const MAX_BLOB_BYTES: usize = 256 << 20;

struct Slot {
    cache: wgpu::PipelineCache,
    path: PathBuf,
    /// Checksum of the bytes currently on disk, to skip identical rewrites.
    on_disk: Option<u64>,
}

static SLOT: RwLock<Option<Slot>> = RwLock::new(None);
/// A pipeline was created since the last save, so the blob may have grown.
static DIRTY: AtomicBool = AtomicBool::new(false);
/// Serialises writers (periodic save thread vs shutdown save).
static WRITE: Mutex<()> = Mutex::new(());

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash ^= u64::from_le_bytes(word);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23);
    }
    hash ^ bytes.len() as u64
}

fn read_blob(path: &Path) -> Option<(Vec<u8>, u64)> {
    let mut bytes = std::fs::read(path).ok()?;
    if bytes.len() < 8 {
        return None;
    }
    let tail = bytes.split_off(bytes.len() - 8);
    let stored = u64::from_le_bytes(tail.try_into().ok()?);
    let sum = checksum(&bytes);
    (sum == stored && !bytes.is_empty()).then_some((bytes, sum))
}

/// A `build.ps1 -Faster` / `-CompileCheck` build, marked at compile time so no
/// file name or launch option decides it. Its shader caches live in
/// `cache/test_build`; the player's own are read but never written or deleted.
pub const TEST_BUILD: bool = option_env!("DINURDOJK_TEST_BUILD").is_some();

/// Where this build keeps its shader caches, and the player's cache directory
/// when that is a different one it may only read.
pub fn shader_cache_directories(base: &Path) -> (PathBuf, Option<PathBuf>) {
    let live = jka_assets::pk3::dinurdojk_cache_directory(base);
    if TEST_BUILD { (live.join("test_build"), Some(live)) } else { (live, None) }
}

/// Shared strict isolation check for Vulkan and world SPIR-V.
pub fn shader_test_root(base: &Path) -> Result<Option<PathBuf>, String> {
    Ok(if let Some(path) = std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT") {
        let path = PathBuf::from(path);
        if !path.is_absolute() || !path.is_dir() {
            return Err("DINURDOJK_VK_CACHE_TEST_ROOT requires Vulkan and an existing absolute directory".into());
        }
        let isolated = path.canonicalize().map_err(|e| format!("Vulkan test cache: {e}"))?;
        let install = base.canonicalize().map_err(|e| format!("Cannot verify live install directory: {e}"))?;
        if isolated.starts_with(&install) || install.starts_with(&isolated) {
            return Err("Vulkan test cache overlaps the live install tree".into());
        }
        let live = jka_assets::pk3::dinurdojk_cache_directory(base);
        let game_data = live.parent().ok_or("Vulkan cache has no game data parent")?
            .canonicalize().map_err(|e| format!("Cannot verify live game data directory: {e}"))?;
        if isolated.starts_with(&game_data) || game_data.starts_with(&isolated) {
            return Err("Vulkan test cache overlaps the live game data tree".into());
        }
        if live.exists() {
            let live = live.canonicalize().map_err(|e| format!("Cannot verify live Vulkan cache: {e}"))?;
            if isolated.starts_with(&live) || live.starts_with(&isolated) {
                return Err("Vulkan test cache overlaps the canonical live cache".into());
            }
        }
        Some(isolated)
    } else { None })
}

/// Create the cache for this device. Call once per device, right after it is
/// created; a later call (backend restart) replaces the slot.
pub fn install(device: &wgpu::Device, info: &wgpu::AdapterInfo, base: &Path) -> Result<(), String> {
    // Explicit diagnostic-only override; require an existing absolute directory
    // outside the canonical live game data tree. Never silently fall back to
    // the production cache when an isolation request fails.
    let test_root = shader_test_root(base)?;
    if test_root.is_some() && info.backend != wgpu::Backend::Vulkan {
        return Err("DINURDOJK_VK_CACHE_TEST_ROOT requires Vulkan".into());
    }
    if test_root.is_some() && std::env::var_os("JKA_PIPELINE_CACHE_BLOB").is_some_and(|v| v == "1") {
        return Err("Shader benchmark requires per-pipeline cache mode".into());
    }
    if std::env::var_os("DINURDOJK_VK_DISK_PERSIST").is_some_and(|v| v == "0") {
        *SLOT.write().unwrap_or_else(|e| e.into_inner()) = None;
        std::env::remove_var("DINURDOJK_VK_PIPELINE_CACHE");
        eprintln!("[PIPELINE CACHE] diagnostic Vulkan disk persistence disabled");
        return Ok(());
    }
    if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return if test_root.is_some() { Err("Vulkan test cache unavailable on this device".into()) } else { Ok(()) };
    }
    let Some(key) = wgpu::util::pipeline_cache_key(info) else {
        return if test_root.is_some() { Err("Vulkan test cache adapter key unavailable".into()) } else { Ok(()) };
    };
    // Default: the patched wgpu-hal keeps one small cache file per pipeline in
    // DinurdoJK/cache/vulkan/<adapter> and deletes the least recently used
    // ones past its size cap, instead of this single blob, which could only be
    // deleted whole (every pipeline then compiled cold, seconds each with RT).
    // Pipelines get `cache: None` (the slot stays empty) and the HAL picks the
    // file. Must run before the first pipeline: the HAL reads the variable once.
    // `JKA_PIPELINE_CACHE_BLOB=1` restores the single blob for A/B.
    if info.backend == wgpu::Backend::Vulkan
        && std::env::var("JKA_PIPELINE_CACHE_BLOB").map_or(true, |value| value.trim() != "1")
    {
        let (own, shared) = shader_cache_directories(base);
        let dir = test_root.clone().unwrap_or_else(|| own.join("vulkan").join(&key));
        // Read-only second lookup of a test build; an isolated run has none.
        match shared.filter(|_| test_root.is_none()) {
            Some(shared) => {
                let shared = shared.join("vulkan").join(&key);
                eprintln!("[PIPELINE CACHE] test build: writes {}, only reads {}", dir.display(), shared.display());
                std::env::set_var("DINURDOJK_VK_PIPELINE_CACHE_SHARED", shared);
            }
            None => std::env::remove_var("DINURDOJK_VK_PIPELINE_CACHE_SHARED"),
        }
        rverbose!(1, "[PIPELINE CACHE] per-pipeline files in {}", dir.display());
        if test_root.is_some() {
            eprintln!("[PIPELINE CACHE] isolated Vulkan test directory={}", dir.display());
        }
        std::env::set_var("DINURDOJK_VK_PIPELINE_CACHE", dir);
        *SLOT.write().unwrap_or_else(|e| e.into_inner()) = None;
        return Ok(());
    }
    let path = test_root.clone().unwrap_or_else(|| shader_cache_directories(base).0).join(format!("{key}.bin"));
    if test_root.is_some() {
        // Some pipeline descriptors have no explicit cache even in blob mode.
        // Give them an isolated per-pipeline directory too.
        let dir = test_root.as_ref().unwrap();
        std::env::set_var("DINURDOJK_VK_PIPELINE_CACHE", dir);
        eprintln!("[PIPELINE CACHE] isolated Vulkan blob={} per-pipeline directory={}", path.display(), dir.display());
    }
    let started = std::time::Instant::now();
    let mut loaded = read_blob(&path);
    if loaded.as_ref().is_some_and(|(bytes, _)| bytes.len() > MAX_BLOB_BYTES) {
        rverbose!(1, "[PIPELINE CACHE] {} is over {} MiB; starting empty", path.display(), MAX_BLOB_BYTES >> 20);
        loaded = None;
    }
    let size = loaded.as_ref().map_or(0, |(bytes, _)| bytes.len());
    // SAFETY: `data` is either None or bytes previously returned by
    // `PipelineCache::get_data` that passed the checksum above; wgpu itself
    // rejects data from a different adapter or driver (fallback: true).
    let cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("DinurdoJK pipeline cache"),
            data: loaded.as_ref().map(|(bytes, _)| bytes.as_slice()),
            fallback: true,
        })
    };
    rverbose!(
        1,
        "[PIPELINE CACHE] {} ({} KiB) {:.1} ms",
        path.display(), size / 1024, started.elapsed().as_secs_f64() * 1000.0
    );
    DIRTY.store(false, Ordering::Relaxed);
    let slot = Slot { cache, path, on_disk: loaded.map(|(_, sum)| sum) };
    *SLOT.write().unwrap_or_else(|e| e.into_inner()) = Some(slot);
    Ok(())
}

/// The cache to put in a pipeline descriptor (`cache: pipeline_cache::get().as_ref()`).
/// Cheap: a read lock and a handle clone. Marks the cache dirty because the
/// caller is about to create a pipeline.
pub fn get() -> Option<wgpu::PipelineCache> {
    let slot = SLOT.read().unwrap_or_else(|e| e.into_inner());
    let cache = slot.as_ref().map(|slot| slot.cache.clone());
    if cache.is_some() {
        DIRTY.store(true, Ordering::Relaxed);
    }
    cache
}

/// Write the cache to disk if new pipelines were created since the last save.
/// Atomic (temp file + rename) so a crash never leaves a torn blob.
pub fn save() {
    if !DIRTY.swap(false, Ordering::Relaxed) {
        return;
    }
    let _writer = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let (cache, path, on_disk) = {
        let slot = SLOT.read().unwrap_or_else(|e| e.into_inner());
        let Some(slot) = slot.as_ref() else { return; };
        (slot.cache.clone(), slot.path.clone(), slot.on_disk)
    };
    let Some(mut data) = cache.get_data() else { return; };
    if data.len() > MAX_BLOB_BYTES {
        // Reset: the next launch rebuilds a fresh, small cache.
        let _ = std::fs::remove_file(&path);
        rverbose!(1, "[PIPELINE CACHE] {} KiB exceeds the cap; removed {}", data.len() / 1024, path.display());
        if let Some(slot) = SLOT.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
            slot.on_disk = None;
        }
        return;
    }
    let sum = checksum(&data);
    if on_disk == Some(sum) {
        return;
    }
    data.extend_from_slice(&sum.to_le_bytes());
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temp = path.with_extension("tmp");
    let written = std::fs::write(&temp, &data).and_then(|()| std::fs::rename(&temp, &path));
    match written {
        Ok(()) => {
            rverbose!(1, "[PIPELINE CACHE] saved {} KiB", data.len() / 1024);
            if let Some(slot) = SLOT.write().unwrap_or_else(|e| e.into_inner()).as_mut() {
                if slot.path == path {
                    slot.on_disk = Some(sum);
                }
            }
        }
        Err(error) => {
            eprintln!("[PIPELINE CACHE] could not write {}: {error}", path.display());
            let _ = std::fs::remove_file(&temp);
            DIRTY.store(true, Ordering::Relaxed);
        }
    }
}

/// `save()` off the render thread (get_data + a multi-MiB write).
pub fn save_in_background() {
    if !DIRTY.load(Ordering::Relaxed) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("pipeline-cache-save".into())
        .spawn(save);
}

/// Save and release the cache so it no longer keeps the device alive.
pub fn shutdown() {
    save();
    *SLOT.write().unwrap_or_else(|e| e.into_inner()) = None;
}
