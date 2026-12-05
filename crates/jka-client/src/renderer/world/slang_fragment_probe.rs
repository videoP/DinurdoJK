//! Opt-in offline compiler experiment for one exact native BSP fragment.
//! External compiler execution is deliberately outside the game. Only use
//! locally generated, reviewed probe artifacts: native passthrough is unsafe
//! for arbitrary files even with SPIR-V validation.
use super::{validate_khronos, word_digest, TargetEnv};
use spirv_tools::val::Validator;
use std::{path::PathBuf, sync::OnceLock};

struct Probe {
    replay: bool,
    target: String,
    dir: PathBuf,
    captured: OnceLock<Result<(), String>>,
    candidate: OnceLock<Result<Vec<u32>, String>>,
}
static PROBE: OnceLock<Option<Probe>> = OnceLock::new();
const MAX_BYTES: u64 = 32 * 1024 * 1024;

fn config() -> Option<&'static Probe> {
    PROBE
        .get_or_init(|| {
            let mode = std::env::var("DINURDOJK_SLANG_PROBE").ok()?;
            let replay = match mode.as_str() {
                "capture" => false,
                "replay" => true,
                _ => {
                    eprintln!("[SLANG PROBE] disabled: expected capture or replay");
                    return None;
                }
            };
            let target = std::env::var("DINURDOJK_SLANG_TARGET")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let dir = std::env::var_os("DINURDOJK_SLANG_DIR").map(PathBuf::from);
            if target.len() != 64
                || !target.bytes().all(|b| b.is_ascii_hexdigit())
                || !dir.as_ref().is_some_and(|p| p.is_absolute())
            {
                eprintln!(
                    "[SLANG PROBE] disabled: set full fragment SHA256 and absolute probe directory"
                );
                return None;
            }
            let dir = dir.unwrap().join(&target);
            eprintln!(
                "[SLANG PROBE] mode={mode} target={target} directory={}",
                dir.display()
            );
            Some(Probe {
                replay,
                target,
                dir,
                captured: OnceLock::new(),
                candidate: OnceLock::new(),
            })
        })
        .as_ref()
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn io(error: std::io::Error) -> String {
    error.to_string()
}

fn capture(
    probe: &Probe,
    original: &[u32],
    entry: &str,
    unoptimized: impl FnOnce() -> Result<Option<Vec<u32>>, String>,
) -> Result<(), String> {
    let unoptimized = unoptimized()?;
    if let Some(raw) = unoptimized.as_deref() {
        validate_khronos(raw)?;
        if super::optimize_words(raw)?.as_slice() != original {
            return Err("raw Naga output does not reproduce captured optimized baseline".into());
        }
    }
    // HAL intermediate stages expose the exact words sent to Vulkan.
    let raw = unoptimized.as_deref().unwrap_or(original);
    std::fs::create_dir_all(&probe.dir).map_err(io)?;
    // Invalidate any old approval before replacing the fixture. The user must
    // re-run the offline ABI gate to approve a new candidate.
    match std::fs::remove_file(probe.dir.join("approved.txt")) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(io(error)),
    }
    std::fs::write(probe.dir.join("baseline.spv"), bytes(original)).map_err(io)?;
    std::fs::write(probe.dir.join("naga_raw.spv"), bytes(raw)).map_err(io)?;
    std::fs::write(probe.dir.join("entry.txt"), entry).map_err(io)?;
    eprintln!(
        "[SLANG PROBE] captured baseline={} raw={} entry={entry}",
        probe.target,
        word_digest(raw)
    );
    Ok(())
}

pub(super) fn load_replacement(
    dir: &std::path::Path,
    receipt_type: &str,
    target: &str,
    original: &[u32],
    entry: &str,
) -> Result<Vec<u32>, String> {
    let receipt = std::fs::read_to_string(dir.join("approved.txt")).map_err(io)?;
    let mut lines = receipt.lines();
    if lines.next() != Some(receipt_type) || lines.next() != Some(target) {
        return Err("approval does not match baseline SHA256".into());
    }
    let expected = lines.next().ok_or("missing candidate digest")?;
    if lines.next() != Some(entry) || lines.next().is_some() {
        return Err("approval does not match fragment entry".into());
    }
    let path = dir.join("candidate.spv");
    let size = std::fs::metadata(&path).map_err(io)?.len();
    if !(20..=MAX_BYTES).contains(&size) || size % 4 != 0 {
        return Err("invalid candidate byte count".into());
    }
    let data = std::fs::read(path).map_err(io)?;
    if data.len() as u64 != size {
        return Err("candidate changed during read".into());
    }
    let words: Vec<u32> = data
        .chunks_exact(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
        .collect();
    let digest = word_digest(&words);
    if digest != expected || digest == target {
        return Err("candidate digest mismatch or identical to baseline".into());
    }
    let env = match original.get(1).copied().unwrap_or_default() {
        0x0001_0600.. => TargetEnv::Vulkan_1_3,
        0x0001_0400.. => TargetEnv::Vulkan_1_2,
        _ => TargetEnv::Vulkan_1_1,
    };
    spirv_tools::val::create(Some(env))
        .validate(&words, None)
        .map_err(|error| error.to_string())?;
    Ok(words)
}

pub(super) fn candidate(
    original: &[u32],
    entry: &str,
    unoptimized: impl FnOnce() -> Result<Option<Vec<u32>>, String>,
) -> Option<Vec<u32>> {
    let probe = config()?;
    if word_digest(original) != probe.target {
        return None;
    }
    if !probe.replay {
        let result = probe
            .captured
            .get_or_init(|| capture(probe, original, entry, unoptimized));
        if let Err(error) = result {
            eprintln!("[SLANG PROBE] capture failed: {error}");
        }
        return None;
    }
    match probe.candidate.get_or_init(|| {
        load_replacement(
            &probe.dir,
            "DJK_SLANG_ABI_V1",
            &probe.target,
            original,
            entry,
        )
    }) {
        Ok(words) => Some(words.clone()),
        Err(error) => {
            eprintln!("[SLANG PROBE] replay rejected; using original Naga: {error}");
            None
        }
    }
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd"
))]
pub(super) fn enabled() -> bool {
    config().is_some()
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd"
))]
pub(super) fn intermediate_candidate(original: &[u32], entry: &str) -> Option<Vec<u32>> {
    candidate(original, entry, || Ok(None))
}
