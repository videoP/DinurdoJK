//! Opt-in source migration evidence. No effect on shader selection or caches.
//! Never load a capture file as a native shader. Captures can include mod code.
use alloc::string::String;

#[cfg(any(dx12, vulkan, metal, gles_with_std))]
mod native {
    use super::String;
    use std::{fs, io, path::PathBuf, sync::{Mutex, OnceLock}, hash::{Hash, Hasher}};
    use std::collections::hash_map::DefaultHasher;
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    static IO: Mutex<()> = Mutex::new(());
    fn root() -> Option<&'static PathBuf> {
        ROOT.get_or_init(|| {
            let path = std::env::var_os("DINURDOJK_SLANG_SOURCE_CAPTURE")?;
            if path.is_empty() { return None; }
            let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
            let dir = PathBuf::from(path).join(format!("run-{}-{stamp}", std::process::id()));
            match fs::create_dir_all(&dir) {
                Ok(()) => Some(dir),
                Err(e) => { eprintln!("[SLANG SOURCE CAPTURE] cannot create output: {e}"); None }
            }
        }).as_ref()
    }
    pub fn enabled() -> bool { root().is_some() }

    pub fn naga_use(operation: &str, reason: &str, request: core::fmt::Arguments<'_>) {
        static MODE: OnceLock<(bool, bool)> = OnceLock::new();
        let &(strict, trace) = MODE.get_or_init(|| (
            std::env::var("DINURDOJK_SLANG_STRICT").as_deref() == Ok("1"),
            std::env::var("DINURDOJK_NAGA_TRACE").as_deref() == Ok("1"),
        ));
        if strict {
            panic!("[SLANG STRICT] blocked Naga {operation}: {reason}, {request}");
        }
        if trace {
            eprintln!("[NAGA] {operation}: {reason}, {request}");
        }
    }
    // These names are local capture handles, not trusted cache keys. Compare
    // complete contents on collision; Python computes SHA-256 for the inventory.
    fn store(kind: &str, ext: &str, bytes: &[u8]) -> io::Result<String> {
        let dir = root().ok_or_else(|| io::Error::other("capture disabled"))?;
        let mut h = DefaultHasher::new(); bytes.hash(&mut h);
        let key = h.finish();
        for i in 0u64.. {
            let name = format!("{kind}-{key:016x}-{i}.{ext}");
            let path = dir.join(&name);
            match fs::read(&path) {
                Ok(old) if old == bytes => return Ok(name),
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    let temp = dir.join(format!("{name}.tmp"));
                    fs::write(&temp, bytes)?;
                    fs::rename(temp, path)?;
                    return Ok(name);
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
    pub fn save(kind: &str, ext: &str, bytes: &[u8], metadata: &str) -> Option<String> {
        root()?;
        let _guard = IO.lock().ok()?;
        let result = (|| -> io::Result<String> {
            let name = store(kind, ext, bytes)?;
            if !metadata.is_empty() {
                let record = format!("artifact={name}\n{metadata}\n");
                store("record", "txt", record.as_bytes())?;
            }
            Ok(name)
        })();
        match result {
            Ok(name) => Some(name),
            Err(e) => { eprintln!("[SLANG SOURCE CAPTURE] write failed: {e}"); None }
        }
    }
}
#[cfg(any(dx12, vulkan, metal, gles_with_std))]
pub use native::{enabled, naga_use, save};
#[cfg(not(any(dx12, vulkan, metal, gles_with_std)))]
pub fn enabled() -> bool { false }
#[cfg(not(any(dx12, vulkan, metal, gles_with_std)))]
pub fn save(_: &str, _: &str, _: &[u8], _: &str) -> Option<String> { None }
#[cfg(not(any(dx12, vulkan, metal, gles_with_std)))]
pub fn naga_use(_: &str, _: &str, _: core::fmt::Arguments<'_>) {}

/// Preserve exact floating-point bits and stable order, including named IDs.
pub fn constants(values: &naga::back::PipelineConstants) -> String {
    use alloc::{format, vec::Vec};
    let mut entries: Vec<_> = values.iter().collect();
    entries.sort_by(|a,b| a.0.cmp(b.0));
    format!("{:?}", entries.into_iter().map(|(k,v)| (k, v.to_bits())).collect::<Vec<_>>())
}
