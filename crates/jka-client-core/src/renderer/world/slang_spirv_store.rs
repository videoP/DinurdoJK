//! Content-addressed, deflate-compressed storage for `world_spirv/slang`.
//!
//! A slot (`<slot>.spv`, one per shader variant) is a 72-byte reference:
//! `DJKSPVR1`, the SHA-256 of the unmapped SPIR-V, and a checksum binding that
//! reference to the compiler identity (the same identity check the legacy
//! inline format makes over the code). Identical outputs share one
//! `blobs/<sha256>.spvz`; `blobs/<sha256>.refs` lists the slots using it, so a
//! blob is deleted, and its Vulkan pipelines retired, only when its last slot
//! moves to different code.
//!
//! Legacy inline slots (SPIR-V + 32-byte checksum, packed by
//! shader_cache_files.rs) stay readable and are converted on their next hit. A legacy slot is in no reference list, so it
//! does not protect a blob it happens to duplicate until it is converted.
//! An interrupted update at worst leaks a blob or a reference line; it never
//! publishes a slot whose code is missing or unverified (a read verifies the
//! SHA-256 of the inflated code).
use super::super::{cache_checksum, shader_cache_files};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAGIC: &[u8; 8] = b"DJKSPVR1";
const REFERENCE_LEN: usize = 8 + 32 + 32;
const MAX_CODE: u64 = 64 << 20;
const SPIRV_MAGIC: [u8; 4] = 0x0723_0203u32.to_le_bytes();

/// Serializes blob and reference-list updates within the process.
static STORE: Mutex<()> = Mutex::new(());

fn blobs(root: &Path) -> PathBuf {
    root.join("blobs")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn slot_name(slot: &Path) -> Option<&str> {
    slot.file_stem().and_then(|stem| stem.to_str())
}

enum Slot {
    Reference { content: [u8; 32], body: Vec<u8>, checksum: [u8; 32] },
    Inline { code: Vec<u8>, checksum: [u8; 32] },
}

fn read_slot(path: &Path) -> Option<Slot> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() == REFERENCE_LEN && bytes.starts_with(MAGIC) {
        let (body, checksum) = bytes.split_at(REFERENCE_LEN - 32);
        return Some(Slot::Reference {
            content: body[8..].try_into().ok()?,
            body: body.to_vec(),
            checksum: checksum.try_into().ok()?,
        });
    }
    let (code, checksum) = shader_cache_files::unpack(bytes)?;
    (code.len() >= 20 && code.len() % 4 == 0 && code.starts_with(&SPIRV_MAGIC)).then_some(Slot::Inline { code, checksum })
}

fn read_blob(root: &Path, content: &[u8; 32]) -> Option<Vec<u8>> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.blob_inflate");
    let path = blobs(root).join(format!("{}.spvz", hex(content)));
    let file = std::fs::File::open(&path).ok()?;
    let mut code = Vec::new();
    flate2::read::DeflateDecoder::new(file).take(MAX_CODE + 1).read_to_end(&mut code).ok()?;
    if code.len() as u64 > MAX_CODE || Sha256::digest(&code).as_slice() != content { return None; }
    shader_cache_files::touch(&path);
    Some(code)
}

pub(super) fn write_atomic(path: &Path, bytes: &[u8]) -> bool {
    let thread = format!("{:?}", std::thread::current().id()).replace(['(', ')'], "");
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else { return false; };
    let temporary = path.with_file_name(format!("{name}.{}.{thread}.tmp", std::process::id()));
    let saved = std::fs::write(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, path)).is_ok();
    let _ = std::fs::remove_file(temporary);
    saved
}

fn read_refs(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).map_or_else(|_| Vec::new(),
        |text| text.lines().filter(|line| !line.is_empty()).map(str::to_owned).collect())
}

/// The verified code with this SHA-256.
pub(super) fn code(root: &Path, content: &[u8; 32]) -> Option<Vec<u8>> {
    read_blob(root, content)
}

/// The unmapped SPIR-V in `path`, if it was stored under `id` (or `linked`).
/// The flag reports a `linked` match. With `convert`, a valid legacy slot is
/// converted to a reference.
pub(super) fn read(root: &Path, path: &Path, id: &[u8; 32], linked: Option<&[u8; 32]>,
    convert: bool) -> Option<(Vec<u32>, bool)> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.read_checksum");
    let slot = read_slot(path)?;
    let (checked, checksum) = match &slot {
        Slot::Reference { body, checksum, .. } => (body.as_slice(), checksum),
        Slot::Inline { code, checksum } => (code.as_slice(), checksum),
    };
    let is_linked = cache_checksum(id, checked) != *checksum;
    if is_linked && cache_checksum(linked?, checked) != *checksum {
        return None;
    }
    let code = match slot {
        Slot::Reference { content, .. } => read_blob(root, &content)?,
        Slot::Inline { code, .. } => {
            if convert {
                let identity = if is_linked { linked? } else { id };
                // Conversion never needs to retire anything: the code is unchanged.
                let _ = write(root, path, identity, &code);
            }
            code
        }
    };
    if code.len() < 20 || code.len() % 4 != 0 || !code.starts_with(&SPIRV_MAGIC) {
        return None;
    }
    let words = code.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    Some((words, is_linked))
}

/// The outcome of [`write`].
pub(super) struct Written {
    pub saved: bool,
    /// Code this slot held before that no converted slot references any more.
    /// Pipelines built from it are dead unless an unconverted duplicate
    /// still uses it.
    pub orphaned: Option<Vec<u8>>,
}

/// Point the slot at `code` under compiler identity `id`.
pub(super) fn write(root: &Path, path: &Path, id: &[u8; 32], code: &[u8]) -> Written {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.persist");
    let failed = Written { saved: false, orphaned: None };
    let Some(slot) = slot_name(path) else { return failed; };
    let dir = blobs(root);
    if std::fs::create_dir_all(&dir).is_err() {
        return failed;
    }
    let content: [u8; 32] = Sha256::digest(code).into();
    let content_hex = hex(&content);
    let _lock = STORE.lock().unwrap_or_else(|p| p.into_inner());
    // Publish the code, then the reference to it, then drop the old reference.
    if read_blob(root, &content).is_none_or(|stored| stored != code) {
        let mut deflate = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        let compressed = deflate.write_all(code).and_then(|()| deflate.finish());
        if !compressed.is_ok_and(|bytes| write_atomic(&dir.join(format!("{content_hex}.spvz")), &bytes)) {
            return failed;
        }
    }
    let refs = dir.join(format!("{content_hex}.refs"));
    let mut users = read_refs(&refs);
    if !users.iter().any(|user| user == slot) {
        users.push(slot.to_owned());
        if !write_atomic(&refs, users.join("\n").as_bytes()) {
            return failed;
        }
    }
    let previous = read_slot(path);
    let mut body = Vec::with_capacity(REFERENCE_LEN);
    body.extend_from_slice(MAGIC);
    body.extend_from_slice(&content);
    let checksum = cache_checksum(id, &body);
    body.extend_from_slice(&checksum);
    if !write_atomic(path, &body) {
        return failed;
    }
    let orphaned = match previous {
        Some(Slot::Reference { content: old, .. }) if old != content => {
            let old_hex = hex(&old);
            let old_refs = dir.join(format!("{old_hex}.refs"));
            let mut users = read_refs(&old_refs);
            users.retain(|user| user != slot);
            if users.is_empty() {
                let code = read_blob(root, &old);
                let _ = std::fs::remove_file(dir.join(format!("{old_hex}.spvz")));
                let _ = std::fs::remove_file(old_refs);
                code
            } else {
                let _ = write_atomic(&old_refs, users.join("\n").as_bytes());
                None
            }
        }
        // A converted duplicate still holds the old code: keep its pipelines.
        Some(Slot::Inline { code: old, .. }) if old != code => {
            let old_refs = dir.join(format!("{}.refs", hex(&Sha256::digest(&old))));
            read_refs(&old_refs).is_empty().then_some(old)
        }
        _ => None,
    };
    Written { saved: true, orphaned }
}
