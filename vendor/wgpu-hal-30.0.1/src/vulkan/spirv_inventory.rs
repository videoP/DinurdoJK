//! Opt-in inventory of the exact SPIR-V accepted by vkCreateShaderModule.
//! This is measurement/export only, never a loader or a pipeline cache.
use alloc::{format, vec::Vec};
use std::{fs, io::Write, path::PathBuf, sync::{Mutex, OnceLock}};

const MAX_MODULE: usize = 16 * 1024 * 1024; // words, 64 MiB
const MAX_BYTES: u64 = 512 << 20;
const MAX_FILES: usize = 50_000;
struct Inventory { dir: PathBuf, bytes: u64, files: usize, serial: u64, warned: bool }
static INVENTORY: OnceLock<Option<Mutex<Inventory>>> = OnceLock::new();

fn inventory() -> Option<&'static Mutex<Inventory>> {
    INVENTORY.get_or_init(|| {
        let root = PathBuf::from(std::env::var_os("DINURDOJK_SPIRV_INVENTORY")?);
        if !root.is_absolute() {
            eprintln!("[SPIRV INVENTORY] expected absolute private directory");
            return None;
        }
        let dir = root.join("djk-inventory-v1");
        fs::create_dir_all(&dir).ok()?;
        let mut bytes = 0u64;
        let mut files = 0usize;
        // Count existing captures so restarts don't reset the storage budget.
        for entry in fs::read_dir(&dir).ok()? {
            let entry = entry.ok()?;
            if entry.path().extension().and_then(|s| s.to_str()) != Some("spv") { continue; }
            if !entry.file_type().ok()?.is_file() { continue; }
            bytes = bytes.saturating_add(entry.metadata().ok()?.len());
            files = files.saturating_add(1);
        }
        eprintln!("[SPIRV INVENTORY] initial_files={files} initial_bytes={bytes} dir={}", dir.display());
        Some(Mutex::new(Inventory { dir, bytes, files, serial: 0, warned: false }))
    }).as_ref()
}

pub(super) fn record(words: &[u32]) {
    let Some(state) = inventory() else { return };
    if !(5..=MAX_MODULE).contains(&words.len()) || words[0] != 0x0723_0203 { return; }
    let mut state = state.lock().unwrap_or_else(|e| e.into_inner());
    if state.files >= MAX_FILES || state.bytes >= MAX_BYTES { warn_full(&mut state); return; }
    let stem = format!("{:016x}", super::pipeline_disk_cache::spirv_hash(words));
    let path = state.dir.join(format!("{stem}.spv"));
    let size = (words.len() * 4) as u64;
    if let Ok(meta) = fs::symlink_metadata(&path) {
        // The filename is a hint, not an equality proof. Never overwrite a
        // collision or follow a symlink; it is safer to report missing coverage.
        if !meta.file_type().is_file() || meta.len() != size || !fs::read(&path).is_ok_and(|bytes| {
            bytes.len() == size as usize && bytes.chunks_exact(4).zip(words)
                .all(|(b, w)| b == w.to_le_bytes().as_slice())
        }) {
            eprintln!("[SPIRV INVENTORY] collision/unreadable capture id={stem}; skipped");
        }
        return;
    }
    if state.bytes.saturating_add(size) > MAX_BYTES { warn_full(&mut state); return; }
    // Capture is deliberately excluded from performance runs. Atomic publish
    // in a private, single-writer directory; the application never reads it.
    let serial = state.serial;
    state.serial = state.serial.wrapping_add(1);
    let temp = state.dir.join(format!("{stem}.{}.{}.tmp", std::process::id(), serial));
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        file.write_all(&bytes)?;
        drop(file);
        fs::rename(&temp, &path)
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        eprintln!("[SPIRV INVENTORY] write failed id={stem}: {error}");
        return;
    }
    state.bytes += size;
    state.files += 1;
    eprintln!("[SPIRV INVENTORY] new id={stem} bytes={size} total_files={} total_bytes={}", state.files, state.bytes);
}

fn warn_full(state: &mut Inventory) {
    if !state.warned {
        eprintln!("[SPIRV INVENTORY] storage cap reached; inventory coverage is incomplete");
        state.warned = true;
    }
}
