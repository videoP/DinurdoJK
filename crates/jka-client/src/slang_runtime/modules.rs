//! In-memory Slang IR for specialization of trusted renderer templates.
use super::{BTreeMap, Stage};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub(crate) fn module_digest(
    direct: [u8; 32],
    defines: &BTreeMap<String, String>,
) -> Option<[u8; 32]> {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if defines.is_empty()
        || !cfg!(windows)
        || !*ENABLED
            .get_or_init(|| !std::env::var_os("DINURDOJK_SLANG_MODULES").is_some_and(|v| v == "0"))
    {
        return None;
    }
    Some(
        Sha256::new()
            .chain_update(b"djk/slang-ir-v1\0")
            .chain_update(direct)
            .finalize()
            .into(),
    )
}

/// Return whether the validated output belongs under the module digest.
pub(crate) fn compile_validated<T>(
    source: &str,
    entry: &str,
    stage: Stage,
    defines: &BTreeMap<String, String>,
    flags: &[&str],
    profile: &str,
    version: &str,
    use_modules: bool,
    validate: impl Fn(Vec<u8>) -> Result<T, String>,
) -> Result<(T, bool), String> {
    #[cfg(windows)]
    if use_modules {
        if let Some(result) = linked(source, entry, stage, defines, flags, profile, version) {
            match result.and_then(|bytes| {
                verify_entry(&bytes, entry, stage)?;
                validate(bytes)
            }) {
                Ok(value) => {
                    if super::ShaderProfile::enabled() {
                        eprintln!("[SLANG MODULE] entry={entry} linked");
                    }
                    return Ok((value, true));
                }
                Err(error) => eprintln!("[SLANG MODULE] entry={entry} direct fallback: {error}"),
            }
        }
    }
    let bytes = super::compile_stage(source, entry, stage, defines, flags, profile, version)?;
    Ok((validate(bytes)?, false))
}

#[cfg(windows)]
fn verify_entry(bytes: &[u8], entry: &str, stage: Stage) -> Result<(), String> {
    let model = match stage {
        Stage::Vertex => 0,
        Stage::Fragment => 4,
        Stage::Compute => 5,
    };
    let mut found = false;
    let mut rest = bytes.get(20..).ok_or("short SPIR-V")?;
    while rest.len() >= 4 {
        let op = u16::from_le_bytes([rest[0], rest[1]]);
        let size = usize::from(u16::from_le_bytes([rest[2], rest[3]])) * 4;
        if size == 0 || size > rest.len() {
            return Err("invalid instruction size".into());
        }
        if op == 15 {
            if found
                || size < 16
                || rest[4..8] != [model, 0, 0, 0]
                || rest[12..size].split(|b| *b == 0).next() != Some(entry.as_bytes())
            {
                return Err("unexpected module entry".into());
            }
            found = true;
        }
        rest = &rest[size..];
    }
    if !found {
        return Err("missing module entry".into());
    }
    Ok(())
}

#[cfg(windows)]
fn linked(
    source: &str,
    entry: &str,
    stage: Stage,
    defines: &BTreeMap<String, String>,
    flags: &[&str],
    profile: &str,
    version: &str,
) -> Option<Result<Vec<u8>, String>> {
    use super::windows::{compile_input, Input};
    use std::{
        collections::VecDeque,
        fmt::Write,
        sync::{Arc, Mutex},
    };
    // Keep immutable bytes only. Never retain a request, device or session.
    type Slot = Arc<OnceLock<Result<Vec<u8>, String>>>;
    // A second use alone pays for both serialization and one link. Keep
    // those short-lived candidates out of the more expensive resident LRU.
    struct Cache {
        seen: VecDeque<([u8; 32], bool)>,
        resident: VecDeque<([u8; 32], Slot)>,
    }
    static CACHE: Mutex<Cache> = Mutex::new(Cache {
        seen: VecDeque::new(),
        resident: VecDeque::new(),
    });
    let mut fixed = defines.clone();
    let mut values = String::new();
    let mut body = String::with_capacity(source.len());
    let mut uses = BTreeMap::new();
    for line in source.lines() {
        let line = line.trim();
        let line = line
            .strip_prefix("#ifndef ")
            .or_else(|| line.strip_prefix("#define "))
            .map_or(line, |rest| {
                rest.split_once(char::is_whitespace)
                    .map_or("", |(_, rhs)| rhs)
            });
        for token in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
            if token.starts_with("DJK_") {
                *uses.entry(token).or_insert(0usize) += 1;
            }
        }
    }
    for line in source.split_inclusive('\n') {
        // Only lift direct scalar declarations. Preprocessor and structural
        // uses still receive their exact values and partition the module.
        if let Some((decl, key)) = line
            .trim()
            .strip_suffix(';')
            .and_then(|l| l.split_once(" = DJK_"))
        {
            let name = format!("DJK_{key}");
            if let (Some(value), Some((ty, variable))) = (
                defines.get(&name),
                decl.strip_prefix("static const ")
                    .and_then(|d| d.split_once(' ')),
            ) {
                if matches!(ty, "bool" | "uint" | "int" | "float")
                    && variable == key
                    && value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
                    && uses.get(name.as_str()) == Some(&1)
                {
                    fixed.remove(&name);
                    let _ = writeln!(body, "extern {decl};");
                    let _ = writeln!(values, "export {decl} = {value};");
                    continue;
                }
            }
        }
        body.push_str(line);
    }
    if values.is_empty() {
        return None;
    }
    // Slang automatically includes every attributed entry in a container.
    // Register just the requested entry through spAddEntryPoint instead.
    for attr in [
        "[shader(\"vertex\")]",
        "[shader(\"fragment\")]",
        "[shader(\"compute\")]",
    ] {
        if body.contains(attr) {
            body = body.replace(attr, "");
        }
    }
    if body.contains("[shader(") {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update([stage as u8]);
    for part in [version, profile, entry, body.as_str()]
        .into_iter()
        .chain(flags.iter().copied())
    {
        hash.update(part.as_bytes());
        hash.update([0]);
    }
    for (k, v) in &fixed {
        hash.update(k.as_bytes());
        hash.update([0]);
        hash.update(v.as_bytes());
        hash.update([0]);
    }
    let key: [u8; 32] = hash.finalize().into();
    let slot = {
        let mut state = CACHE.lock().unwrap_or_else(|p| p.into_inner());
        let Cache { seen, resident: cache } = &mut *state;
        let slot = if let Some(i) = cache.iter().position(|(id, _)| id == &key) {
            cache.remove(i)?.1
        } else {
            match seen.iter().position(|(id, _)| id == &key) {
                None => {
                    if seen.len() == 64 {
                        seen.pop_front();
                    }
                    seen.push_back((key, false));
                    return None;
                }
                Some(i) if !seen[i].1 => {
                    seen.remove(i);
                    seen.push_back((key, true));
                    return None;
                }
                Some(i) => { seen.remove(i); }
            }
            if cache.len() >= 16 {
                let i = cache.iter().position(|(_, s)| Arc::strong_count(s) == 1)?;
                cache.remove(i);
            }
            Arc::new(OnceLock::new())
        };
        cache.push_back((key, slot.clone()));
        slot
    };
    // Wait for peers before taking a scarce session lease.
    let mut wait = slot.get().is_none().then(|| super::ShaderProfile::new("slang.module_wait"));
    let ir = slot.get_or_init(|| {
        // Exclude the builder's own compile from follower wait time.
        if let Some(timer) = &mut wait {
            timer.start = None;
        }
        let _timer = super::ShaderProfile::new("slang.module_build");
        let ir = compile_input(
            &body,
            entry,
            stage,
            &fixed,
            flags,
            profile,
            version,
            Input::Serialize,
        )?;
        if ir.len() > 4 * 1024 * 1024 {
            return Err("module exceeds 4 MiB".into());
        }
        Ok(ir)
    });
    drop(wait);
    let ir = match ir {
        Ok(ir) => ir,
        Err(err) => return Some(Err(err.clone())),
    };
    let _timer = super::ShaderProfile::new("slang.module_link");
    Some(compile_input(
        &values,
        entry,
        stage,
        &BTreeMap::new(),
        flags,
        profile,
        version,
        Input::Link(ir),
    ))
}
