//! Opt-in developer-only SPIR-V capture/replay for the linker prototype.
//! No normal pipeline, shader input mode, or backend compiler policy changes.
use alloc::{format, string::String, vec::Vec};
use std::{path::PathBuf, sync::{Mutex, OnceLock}};

struct Config {
    directory: PathBuf,
    replay: bool,
    entry: Option<String>,
}

fn config() -> Option<&'static Config> {
    static CONFIG: OnceLock<Option<Config>> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let directory = PathBuf::from(std::env::var_os("DINURDOJK_SPIRV_LINK_LAB")?);
        Some(Config {
            directory,
            replay: std::env::var("DINURDOJK_SPIRV_LINK_REPLAY").as_deref() == Ok("1"),
            entry: std::env::var("DINURDOJK_SPIRV_LINK_ENTRY").ok(),
        })
    }).as_ref()
}

pub(super) fn enabled(stage: naga::ShaderStage, entry: &str, module: &naga::Module) -> bool {
    stage == naga::ShaderStage::Fragment && config().is_some_and(|cfg| {
        cfg.entry.as_deref().is_none_or(|requested| requested == entry)
            && module.functions.iter().any(|(_, function)| {
                matches!(function.name.as_deref(), Some("fresnel_schlick" | "distribution_ggx"))
            })
    })
}

/// Return a replacement only for an exact matching, locally captured shader.
/// The explicit replay flag trusts local developer-produced binaries; this is
/// not a loader for downloaded or untrusted shader files. The offline linker
/// validates the result with spirv-val, but cannot prove semantic equivalence.
pub(super) fn capture_or_replay(words: &[u32], entry: &str) -> Option<Vec<u32>> {
    let cfg = config()?;
    static IO: Mutex<()> = Mutex::new(());
    let _guard = IO.lock().unwrap_or_else(|poison| poison.into_inner());
    let result = (|| -> std::io::Result<Option<Vec<u32>>> {
        std::fs::create_dir_all(&cfg.directory)?;
        let stem = format!("{:016x}", super::pipeline_disk_cache::spirv_hash(words));
        let baseline = cfg.directory.join(format!("{stem}.original.spv"));
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        if baseline.exists() {
            // The hash is a filename hint, not a correctness/identity check.
            if std::fs::read(&baseline)? != bytes {
                eprintln!("[SPIRV LINK LAB] capture identity mismatch: {stem}");
                return Ok(None);
            }
        } else {
            let temp = baseline.with_extension("capture.tmp");
            std::fs::write(&temp, &bytes)?;
            std::fs::rename(&temp, &baseline)?;
            eprintln!("[SPIRV LINK LAB] captured entry={entry} id={stem} bytes={}", bytes.len());
        }
        if !cfg.replay { return Ok(None); }
        let path = cfg.directory.join(format!("{stem}.linked.spv"));
        if !path.exists() { return Ok(None); }
        let linked = std::fs::read(path)?;
        if linked.len() < 20 || linked.len() % 4 != 0 || linked[..4] != [3, 2, 35, 7] {
            eprintln!("[SPIRV LINK LAB] malformed replacement: {stem}");
            return Ok(None);
        }
        let linked_words = linked.chunks_exact(4)
            .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap())).collect();
        eprintln!("[SPIRV LINK LAB] replay entry={entry} id={stem} original={} linked={}", bytes.len(), linked.len());
        Ok(Some(linked_words))
    })();
    match result {
        Ok(words) => words,
        Err(error) => {
            eprintln!("[SPIRV LINK LAB] IO error; retaining original: {error}");
            None
        }
    }
}
