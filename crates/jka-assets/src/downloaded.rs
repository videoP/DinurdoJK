//! Player model packs fetched from the model repository.
//!
//! They are not mounted. The layer is consulted only after the ordinary search
//! path has no file of that name, so a pack can never replace installed or
//! retail content, and it is absent from `names()`, directory listings, pure
//! checksums and map shader libraries. Pack shaders reach only the player and
//! entity presenters (character effects), through [`merge_shaders`].

use crate::shader::Shader;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
};

const MAX_PACK_BYTES: u64 = 128 << 20;
const MAX_EXPANDED_BYTES: u64 = 384 << 20;
const MAX_ENTRIES: usize = 4096;
const MAX_SHADER_BYTES: u64 = 1 << 20;

/// Everything a published pack may contain; mirrors the repository whitelist.
const RUNTIME_TYPES: &[&str] = &["glm", "skin", "surf", "jpg", "jpeg", "png", "tga", "shader", "wav", "mp3", "ogg", "cfg", "txt", "json", "fxt", "md3",
    "mdl", "vvd", "vtx", "vmt", "vtf"];
/// Either one makes `models/players/<name>` a player model.
const PLAYER_FILES: &[&str] = &["model.glm", "source_model.json"];
const DOCUMENT_TYPES: &[&str] = &["txt", "md", "nfo", "pdf", "doc", "docx", "rtf"];
const BARE_DOCUMENTS: &[&str] = &["readme", "license", "licence", "credits", "copying"];

/// One validated pack, ready to be activated.
pub struct DownloadedPack {
    pub model: String,
    /// Unique per inspected pack, so caches keyed by path can tell a
    /// replacement from the copy it replaced.
    serial: u64,
    path: PathBuf,
    /// Runtime-visible qpath (lower case) -> name inside the zip. Entries are
    /// found by name because an update replaces the file under an active pack.
    entries: HashMap<String, String>,
    shaders: BTreeMap<String, Shader>,
}

#[derive(Default)]
struct Layer {
    packs: Vec<Arc<DownloadedPack>>,
    /// Qpath -> index into `packs`.
    files: HashMap<String, usize>,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);

fn layer() -> &'static RwLock<Arc<Layer>> {
    static LAYER: std::sync::OnceLock<RwLock<Arc<Layer>>> = std::sync::OnceLock::new();
    LAYER.get_or_init(Default::default)
}

fn current() -> Option<Arc<Layer>> {
    ACTIVE.load(Ordering::Acquire)
        .then(|| Arc::clone(&layer().read().unwrap_or_else(PoisonError::into_inner)))
}

pub fn valid_model_id(id: &str) -> bool {
    (1..=63).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-[]".contains(&b))
}

/// Whether the game may see this entry. `Err` rejects the whole archive.
fn classify(key: &str, model: &str) -> Result<bool, String> {
    let (directory, leaf) = key.rsplit_once('/').unwrap_or(("", key));
    let extension = leaf.rsplit_once('.').map_or("", |(_, extension)| extension);
    if extension.is_empty() {
        return if BARE_DOCUMENTS.iter().any(|name| leaf.starts_with(name)) { Ok(false) }
            else { Err(format!("file type not allowed: {key}")) };
    }
    if !RUNTIME_TYPES.contains(&extension) && !DOCUMENT_TYPES.contains(&extension) {
        return Err(format!("file type not allowed: {key}"));
    }
    let own = key.strip_prefix("models/players/").and_then(|rest| rest.split_once('/'))
        .is_some_and(|(folder, _)| folder == model);
    if PLAYER_FILES.contains(&leaf) && key.starts_with("models/players/") && !own {
        return Err(format!("pack contains a second player model: {key}"));
    }
    Ok(match extension {
        // Configuration, descriptors and particle tracks only count in the model's own folder.
        "cfg" | "json" | "fxt" => own,
        "txt" => own && leaf == "playerchoice.txt",
        "shader" => directory == "shaders",
        "jpg" | "jpeg" | "png" | "tga" | "glm" | "md3" | "skin" | "surf" | "wav" | "mp3" | "ogg" =>
            ["models/", "textures/", "gfx/", "sound/"].iter().any(|root| key.starts_with(root)),
        // Source engine player models (`source_model.json` with format `source1`).
        "mdl" | "vvd" | "vtx" => key.starts_with("models/"),
        "vmt" | "vtf" => key.starts_with("materials/"),
        _ => false,
    })
}

/// Validate an archive for `model`. Nothing is extracted to disk.
pub fn inspect(path: &Path, model: &str) -> Result<DownloadedPack, String> {
    if !valid_model_id(model) {
        return Err("invalid model id".into());
    }
    let file = File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_PACK_BYTES {
        return Err("pack is too large".into());
    }
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    if archive.len() > MAX_ENTRIES {
        return Err("pack has too many entries".into());
    }
    let mut entries = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    let mut expanded = 0u64;
    let mut shader_files = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(|e| e.to_string())?;
        let name = entry.name();
        let trimmed = name.strip_suffix('/').unwrap_or(name);
        if trimmed.is_empty() || trimmed.len() > 256
            || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f || b == b'\\' || b == b':')
            || trimmed.split('/').any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(format!("unsafe path in pack: {name:?}"));
        }
        let key = trimmed.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            return Err(format!("duplicate path in pack: {key}"));
        }
        if entry.is_dir() {
            continue;
        }
        if entry.encrypted() || entry.is_symlink() {
            return Err(format!("unsupported entry in pack: {key}"));
        }
        expanded = expanded.saturating_add(entry.size());
        if expanded > MAX_EXPANDED_BYTES {
            return Err("pack expands too far".into());
        }
        if classify(&key, model)? {
            if key.ends_with(".shader") {
                if entry.size() > MAX_SHADER_BYTES {
                    return Err(format!("shader file is too large: {key}"));
                }
                shader_files.push(index);
            }
            entries.insert(key, name.to_owned());
        }
    }
    if !PLAYER_FILES.iter().any(|file| entries.contains_key(&format!("models/players/{model}/{file}"))) {
        return Err(format!("pack has no player model for {model}"));
    }
    let mut shaders = BTreeMap::new();
    for index in shader_files {
        let mut text = Vec::new();
        archive.by_index(index).map_err(|e| e.to_string())?
            .take(MAX_SHADER_BYTES).read_to_end(&mut text).map_err(|e| e.to_string())?;
        let (parsed, _warnings) = crate::shader::parse_recovering(&String::from_utf8_lossy(&text))?;
        for (name, shader) in parsed {
            shaders.entry(name).or_insert(shader);
        }
    }
    static NEXT_SERIAL: AtomicU64 = AtomicU64::new(1);
    let serial = NEXT_SERIAL.fetch_add(1, Ordering::Relaxed);
    Ok(DownloadedPack { model: model.to_owned(), serial, path: path.to_owned(), entries, shaders })
}

/// Serial of the active pack that provides `key`, a normalized qpath.
pub fn serial(key: &str) -> Option<u64> {
    let layer = current()?;
    layer.files.get(key).map(|&pack| layer.packs[pack].serial)
}

/// Replace the whole layer. Earlier packs win where two provide the same file.
pub fn set_active(packs: Vec<Arc<DownloadedPack>>) {
    let mut files = HashMap::new();
    for (pack_index, pack) in packs.iter().enumerate() {
        for key in pack.entries.keys() {
            files.entry(key.clone()).or_insert(pack_index);
        }
    }
    let active = !packs.is_empty();
    *layer().write().unwrap_or_else(PoisonError::into_inner) = Arc::new(Layer { packs, files });
    ACTIVE.store(active, Ordering::Release);
}

/// Every qpath the layer can supply, for listings that should include
/// downloaded models. It never takes part in the search path's own `names()`.
pub fn names() -> Vec<String> {
    current().map_or_else(Vec::new, |layer| layer.files.keys().cloned().collect())
}

type Icons = Arc<HashMap<String, Arc<[u8]>>>;

fn icon_store() -> &'static RwLock<Icons> {
    static ICONS: std::sync::OnceLock<RwLock<Icons>> = std::sync::OnceLock::new();
    ICONS.get_or_init(Default::default)
}

/// Small repository pictures by model id, for the download menu.
pub fn set_repository_icons(icons: HashMap<String, Arc<[u8]>>) {
    *icon_store().write().unwrap_or_else(PoisonError::into_inner) = Arc::new(icons);
}

pub fn repository_icon(model: &str) -> Option<Arc<[u8]>> {
    icon_store().read().unwrap_or_else(PoisonError::into_inner).get(model).cloned()
}

pub fn contains(key: &str) -> bool {
    current().is_some_and(|layer| layer.files.contains_key(key))
}

/// Read a normalized qpath from the layer.
pub(crate) fn read(key: &str, limit: usize) -> Result<Option<(Vec<u8>, PathBuf)>, String> {
    let Some(layer) = current() else { return Ok(None) };
    let Some(&pack) = layer.files.get(key) else { return Ok(None) };
    let pack = &layer.packs[pack];
    let Some(name) = pack.entries.get(key) else { return Ok(None) };
    let file = File::open(&pack.path).map_err(|e| format!("{}: {e}", pack.path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let entry = archive.by_name(name).map_err(|e| format!("{key}: {e}"))?;
    if entry.size() > limit as u64 {
        return Err(format!("{key} exceeds the {limit} byte read limit"));
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err(format!("{key} exceeds the {limit} byte read limit"));
    }
    Ok(Some((bytes, pack.path.clone())))
}

/// Add pack shaders to a player shader library. Installed definitions, and
/// installed images of the same name, always win. Returns the same `Arc` when
/// there is nothing to add.
pub fn merge_shaders(
    assets: &crate::pk3::AssetSearchPath,
    library: &Arc<BTreeMap<String, Shader>>,
) -> Arc<BTreeMap<String, Shader>> {
    let Some(layer) = current() else { return Arc::clone(library) };
    // The player and entity presenters merge the same library against the
    // same layer; share one merged copy (about 17 MiB) instead of one each.
    // Weak references: the memo never keeps a library, layer or index alive.
    struct Memo {
        library: std::sync::Weak<BTreeMap<String, Shader>>,
        layer: std::sync::Weak<Layer>,
        index: crate::pk3::VfsIndexToken,
        overrides: bool,
        merged: std::sync::Weak<BTreeMap<String, Shader>>,
    }
    static MEMO: std::sync::Mutex<Option<Memo>> = std::sync::Mutex::new(None);
    let index = assets.index_token();
    let overrides = assets.asset_overrides_allowed();
    let mut memo = MEMO.lock().unwrap_or_else(PoisonError::into_inner);
    let hit = memo.as_ref().filter(|entry| {
        entry.library.as_ptr() == Arc::as_ptr(library)
            && entry.layer.as_ptr() == Arc::as_ptr(&layer)
            && entry.index == index
            && entry.overrides == overrides
    });
    if let Some(merged) = hit.and_then(|entry| entry.merged.upgrade()) {
        return merged;
    }
    let merged = merge_into(assets, library, &layer);
    *memo = Some(Memo {
        library: Arc::downgrade(library),
        layer: Arc::downgrade(&layer),
        index,
        overrides,
        merged: Arc::downgrade(&merged),
    });
    merged
}

fn merge_into(
    assets: &crate::pk3::AssetSearchPath,
    library: &Arc<BTreeMap<String, Shader>>,
    layer: &Layer,
) -> Arc<BTreeMap<String, Shader>> {
    let additions: Vec<(&String, &Shader)> = layer.packs.iter()
        .flat_map(|pack| pack.shaders.iter())
        .filter(|(name, _)| {
            !library.contains_key(*name)
                && !["tga", "jpg", "jpeg", "png"].iter()
                    .any(|extension| assets.contains_installed(&format!("{name}.{extension}")))
        })
        .collect();
    if additions.is_empty() {
        return Arc::clone(library);
    }
    let mut merged = BTreeMap::clone(library);
    for (name, shader) in additions {
        merged.entry(name.clone()).or_insert_with(|| shader.clone());
    }
    Arc::new(merged)
}
