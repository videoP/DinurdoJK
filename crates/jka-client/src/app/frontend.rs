use jka_assets::pk3::AssetSearchPath;
use jka_protocol::{
    commands::{atoi, info_value, tokenize, BigConfigOutcome, BigConfigString},
    entity_event::{EntityEvent, EV_EVENT_BITS},
    demo::DemoReader,
    server::{Decoder as ServerMessageDecoder, Event as ServerMessageEvent},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Cursor,
    path::Path,
};

use crate::cgame::{bytes_to_lossless_ascii, CS_PLAYERS, CS_SCORES1, CS_SCORES2, ET_EVENTS};

const LEVELSHOT_LIMIT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrontendPage {
    Main,
    Play,
    ServerBrowser,
    SoloGame,
    PlayDemo,
    Profile,
    Controls,
    ChatLogs,
    DeveloperTools,
    AssetViewer,
    Screenshots,
    MapViewer,
    RenderStudio,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChatLogRangeFilter {
    All,
    Hours24,
    Days7,
    Days30,
    Custom,
}

impl Default for ChatLogRangeFilter {
    fn default() -> Self {
        Self::All
    }
}

impl ChatLogRangeFilter {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => "All time",
            Self::Hours24 => "Last 24 hours",
            Self::Days7 => "Last 7 days",
            Self::Days30 => "Last 30 days",
            Self::Custom => "Custom dates",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssetKind {
    Md3,
    Glm,
    Efx,
    Shader,
}

impl AssetKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Md3 => "MD3",
            Self::Glm => "GLM",
            Self::Efx => "EFX",
            Self::Shader => "SHADER",
        }
    }

    pub fn is_model(self) -> bool {
        matches!(self, Self::Md3 | Self::Glm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssetFilter {
    All,
    Models,
    Md3,
    Glm,
    Efx,
    Shader,
}

impl Default for AssetFilter {
    fn default() -> Self {
        Self::All
    }
}

impl AssetFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All assets",
            Self::Models => "Models",
            Self::Md3 => "MD3",
            Self::Glm => "GLM",
            Self::Efx => "EFX",
            Self::Shader => "Shaders",
        }
    }

    pub fn matches(self, kind: AssetKind) -> bool {
        match self {
            Self::All => true,
            Self::Models => kind.is_model(),
            Self::Md3 => kind == AssetKind::Md3,
            Self::Glm => kind == AssetKind::Glm,
            Self::Efx => kind == AssetKind::Efx,
            Self::Shader => kind == AssetKind::Shader,
        }
    }
}

/// Derived asset-browser indexes, retained across egui repaints. UI changes
/// invalidate by key; new catalog results explicitly clear the cache.
pub(super) struct AssetViewCache {
    pub filter: AssetFilter,
    pub search: String,
    pub folder: String,
    pub shader_file: String,
    pub shader_files: Vec<String>,
    pub folder_counts: std::collections::BTreeMap<String, usize>,
    pub filtered: Vec<usize>,
}

#[derive(Debug, Clone)]
pub(super) struct AssetEntry {
    /// Stable browser identity. For shader definitions this includes both the
    /// physical .shader qpath and the definition name; for other assets it is
    /// simply the qpath.
    pub id: String,
    /// Physical VFS asset that owns this entry.
    pub qpath: String,
    pub kind: AssetKind,
    pub folder: String,
    pub leaf: String,
    pub display_name: String,
    /// Individual material name when this row represents one definition
    /// inside a .shader file.
    pub shader_name: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct AssetDetail {
    pub qpath: String,
    pub kind: AssetKind,
    pub source: String,
    pub size_bytes: usize,
    pub stats: Vec<(String, String)>,
    pub items: Vec<String>,
    pub raw_text: Option<String>,
    /// Shader definitions contained by a selected .shader file. The viewer
    /// uses these as real material preview targets instead of showing only
    /// source text.
    pub shader_names: Vec<String>,
    /// Suggested repeat cycle for an EFX preview. This is derived from the
    /// longest authored spawn/lifetime and the file's repeatDelay.
    pub preview_cycle_ms: Option<i32>,
    /// Model-space center used by the live preview to frame arbitrary assets.
    pub model_center: Option<[f32; 3]>,
    /// Bounding radius around `model_center` for automatic preview framing.
    pub model_radius: Option<f32>,
}

#[derive(Debug, Clone)]
pub(super) struct ProfileModelEntry {
    /// `model` cvar value. Initial Profile work deliberately selects complete
    /// model/skin presets; per-surface and multipart customization can layer on
    /// top without changing the userinfo representation.
    pub value: String,
    pub model_name: String,
    pub skin_name: String,
    /// Listed from a `source_model.json` descriptor rather than from a
    /// `.skin`/`icon_*` pair, because Source 1 characters ship neither.
    pub source_model: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProfileSaberEntry {
    /// Saber block identifier written to saber1/saber2.
    pub name: String,
    pub display_name: String,
    pub saber_type: String,
    pub model: String,
    pub custom_skin: Option<String>,
    pub num_blades: usize,
    pub ready_anim: i32,
}

pub(super) fn scan_profile_catalog(
    assets: &mut AssetSearchPath,
) -> Result<(Vec<ProfileModelEntry>, Vec<ProfileSaberEntry>), String> {
    // Downloaded models are not part of the search path's names.
    let downloaded = jka_assets::downloaded::names();
    let models = profile_model_entries(assets.names().chain(downloaded.iter().map(String::as_str)));

    let saber_definitions = jka_assets::saber::load_saber_definitions(assets)?;
    let mut sabers = saber_definitions
        .iter()
        .map(|definition| ProfileSaberEntry {
            name: definition.name.clone(),
            display_name: definition.proper_name.clone(),
            saber_type: definition.saber_type.clone(),
            model: definition.model.clone(),
            custom_skin: definition.custom_skin.clone(),
            num_blades: definition.num_blades,
            ready_anim: definition.ready_anim,
        })
        .collect::<Vec<_>>();
    sabers.sort_by(|a, b| a.display_name.to_ascii_lowercase().cmp(&b.display_name.to_ascii_lowercase()).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())));

    Ok((models, sabers))
}

/// TaystJK `UI_SelectedTeamHead` RGB model category:
/// `model_rgb*.skin`, plus the vanilla `model_sp.skin` for Trandoshan/Weequay.
/// These are *skin names*, not a shader-stage introspection heuristic.
/// Keep this shared by the catalog and Studio filter so that RGB skins
/// without a matching icon (which TaystJK lists with a fallback icon) remain
/// discoverable in Studio as well.
pub(super) fn profile_is_rgb_skin(model: &str, skin: &str) -> bool {
    skin.get(..3).is_some_and(|prefix| prefix.eq_ignore_ascii_case("rgb"))
        || (skin.eq_ignore_ascii_case("sp")
            && (model.eq_ignore_ascii_case("trandoshan")
                || model.eq_ignore_ascii_case("weequay")))
}

/// The Studio's four independent checkbox categories are a direct adaptation
/// of TaystJK `UI_SelectedTeamHead`: only /red and /blue exactly match the
/// team categories, /rgb* and the two stock /sp exceptions count as RGB, and
/// every remaining supported skin belongs to Original.
/// Calculated from the scan result; there is no per-toggle disk or PK3 work.
pub(super) fn profile_skin_category(model: &str, skin: &str) -> usize {
    if profile_is_rgb_skin(model, skin) {
        3
    } else if skin.eq_ignore_ascii_case("red") {
        1
    } else if skin.eq_ignore_ascii_case("blue") {
        2
    } else {
        0
    }
}

/// Image extensions accepted for `icon_<skin>.*`, in OpenJK's `bIsImageFile`
/// probe order (jpg, png, tga) plus jpeg.
const PROFILE_ICON_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "tga"];

/// Port of TaystJK `UI_BuildQ3Model_List` / `bIsSkinFile` discovery.
///
/// Image-backed skins are always listed. Without a matching icon, TaystJK's
/// `ui_showAllSkins` path accepts an actual `model_<skin>.skin`, but excludes
/// non-player/model-menu folders, first-person-only skins, and folders that
/// carry `animation.cfg`. Studio intentionally displays all eligible installed
/// skins; its checkboxes filter the already-built catalog rather than touching
/// the VFS. Jaden multipart icons retain their existing special handling.
///
/// All names come from the cached VFS index, so there are no per-frame reads.
fn profile_model_entries<'a>(names: impl Iterator<Item = &'a str>) -> Vec<ProfileModelEntry> {
    let mut skins = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut icons = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut source_models = BTreeSet::<&str>::new();
    let mut model_skin_names = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut animated_directories = BTreeSet::<&str>::new();
    for name in names {
        let Some(rest) = name.strip_prefix("models/players/") else { continue };
        let Some((folder, leaf)) = rest.split_once('/') else { continue };
        // FS_GetFileList only examines direct children of model directories.
        if folder.is_empty() || leaf.contains('/') {
            continue;
        }
        if leaf == "source_model.json" {
            source_models.insert(folder);
        }
        if leaf == "animation.cfg" {
            animated_directories.insert(folder);
        }
        if let Some(stem) = leaf.strip_suffix(".skin") {
            // Jaden modular skins are `head_a1.skin` etc.; ordinary player
            // variants are `model_red.skin`, `model_rgb.skin`, and so on.
            let modular = ["head_", "torso_", "lower_"]
                .iter().any(|prefix| stem.starts_with(prefix));
            let skin = if modular { Some(stem) }
                else { stem.split_once('_').map(|(_, suffix)| suffix) };
            if let Some(skin) = skin.filter(|skin| !skin.is_empty()) {
                skins.entry(folder).or_default().insert(skin);
                if stem.starts_with("model_") {
                    model_skin_names.entry(folder).or_default().insert(skin);
                }
            }
        } else if let Some((stem, extension)) = leaf.rsplit_once('.') {
            if PROFILE_ICON_EXTENSIONS.contains(&extension) {
                if let Some(skin) = stem.strip_prefix("icon_").filter(|skin| !skin.is_empty()) {
                    icons.entry(folder).or_default().insert(skin);
                }
            }
        }
    }

    let mut models = Vec::new();
    for (model, model_skins) in skins {
        let model_icons = icons.get(model);
        for skin in model_skins {
            let has_icon = model_icons.is_some_and(|icons| icons.contains(skin));
            // TaystJK's bIsSkinFile is a *fallback* when the icon is absent.
            // Do not apply these exclusions to a legitimate icon-backed skin.
            // Modular skins require icons to preserve the original Jaden UI
            // representation (their file names are not model_<skin>.skin).
            let excluded_model = ["default", "mutant_rancor", "r5d2"].iter()
                .any(|prefix| model.starts_with(prefix));
            let excluded_skin = skin.starts_with("menu") || skin.starts_with("fpls");
            let multipart = ["head_", "torso_", "lower_"]
                .iter().any(|prefix| skin.starts_with(prefix));
            if !has_icon && (excluded_model || excluded_skin
                || animated_directories.contains(model) || multipart
                || !model_skin_names.get(model).is_some_and(|names| names.contains(skin))) {
                continue;
            }
            let value = if skin.eq_ignore_ascii_case("default") {
                model.to_owned()
            } else {
                format!("{model}/{skin}")
            };
            models.push(ProfileModelEntry {
                value,
                model_name: model.to_owned(),
                skin_name: (*skin).to_owned(),
                source_model: false,
            });
        }
    }
    // Source 1 characters are indexed from their descriptor, not a .skin/icon.
    for model in source_models {
        if !models.iter().any(|entry| entry.model_name == model) {
            models.push(ProfileModelEntry {
                value: model.to_owned(),
                model_name: model.to_owned(),
                skin_name: "default".to_owned(),
                source_model: true,
            });
        }
    }
    models.sort_by(|a, b| a.model_name.cmp(&b.model_name).then(a.skin_name.cmp(&b.skin_name)));
    models
}

/// JKA portrait lookup with TaystJK's `UI_BuildQ3Model_List` fallback
/// icons. The worker tries the selected skin icon before the relevant stock
/// category placeholder (`icons/icon_*_unknown`). If the installation does
/// not contain those TaystJK asset images, the egui stage draws a colored
/// stand-in instead; an absent icon never prevents skin selection.
pub(super) fn read_profile_icon(
    assets: &mut AssetSearchPath,
    model: &str,
    skin: &str,
) -> Option<LevelshotAsset> {
    let fallback = if profile_is_rgb_skin(model, skin) || skin.eq_ignore_ascii_case("sp") {
        "icons/icon_rgb_unknown"
    } else if skin.eq_ignore_ascii_case("red") {
        "icons/icon_red_unknown"
    } else if skin.eq_ignore_ascii_case("blue") {
        "icons/icon_blue_unknown"
    } else {
        "icons/icon_default_unknown"
    };
    for base in [format!("models/players/{model}/icon_{skin}"), fallback.to_owned()] {
        for extension in PROFILE_ICON_EXTENSIONS {
            let format = match extension {
                "jpg" | "jpeg" => image::ImageFormat::Jpeg,
                "png" => image::ImageFormat::Png,
                _ => image::ImageFormat::Tga,
            };
            let candidate = format!("{base}.{extension}");
            match assets.read(&candidate, LEVELSHOT_LIMIT_BYTES) {
                Ok(Some(asset)) => return Some(LevelshotAsset { bytes: asset.bytes, format }),
                Ok(None) => {}
                Err(error) => eprintln!("Profile icon {candidate}: {error}"),
            }
        }
    }
    None
}

/// One `gfx/2d/crosshair*` image (1 = `a` .. 10 = `j`) for the settings picker.
/// Tries the engine's TGA-first order; the VFS picks the winning package.
pub(super) fn read_crosshair_image(assets: &mut AssetSearchPath, index: u8) -> Option<LevelshotAsset> {
    read_ui_image(assets, crate::ui::CROSSHAIR_IMAGE_NAMES.get(usize::from(index).checked_sub(1)?)?)
}

/// The stock HUD icon of a Force power, by `FP_*` number.
pub(super) fn read_force_icon(assets: &mut AssetSearchPath, power: u8) -> Option<LevelshotAsset> {
    read_ui_image(assets, crate::ui::FORCE_ICON_NAMES.get(usize::from(power))?)
}

fn read_ui_image(assets: &mut AssetSearchPath, name: &str) -> Option<LevelshotAsset> {
    for (extension, format) in [
        ("tga", image::ImageFormat::Tga),
        ("png", image::ImageFormat::Png),
        ("jpg", image::ImageFormat::Jpeg),
    ] {
        let candidate = format!("{name}.{extension}");
        match assets.read(&candidate, LEVELSHOT_LIMIT_BYTES) {
            Ok(Some(asset)) => return Some(LevelshotAsset { bytes: asset.bytes, format }),
            Ok(None) => {}
            Err(error) => eprintln!("UI image {candidate}: {error}"),
        }
    }
    None
}

#[derive(Debug, Clone)]
pub(super) struct SoloMapEntry {
    /// Package-relative map name without `maps/` or `.bsp`, e.g. `mp/ffa3`.
    pub map_name: String,
}

#[derive(Debug, Clone)]
pub(super) struct DemoEntry {
    /// Package-relative demo name without `demos/` or `.dm_26`.
    pub demo_name: String,
}

#[derive(Debug, Clone)]
pub(super) struct LevelshotAsset {
    pub bytes: Vec<u8>,
    pub format: image::ImageFormat,
}

fn scan_map_names(assets: &AssetSearchPath, extension: &str) -> Vec<SoloMapEntry> {
    let mut maps = assets
        .names()
        .filter_map(|name| {
            let lower = name.to_ascii_lowercase();
            lower
                .strip_prefix("maps/")
                .and_then(|name| name.strip_suffix(extension))
                .filter(|name| !name.is_empty())
                .map(|map_name| SoloMapEntry { map_name: map_name.to_owned() })
        })
        .collect::<Vec<_>>();
    maps.sort_by(|a, b| a.map_name.cmp(&b.map_name));
    maps
}

pub(super) fn scan_solo_maps(assets: &AssetSearchPath) -> Vec<SoloMapEntry> {
    scan_map_names(assets, ".bsp")
}

pub(super) fn scan_source_maps(assets: &AssetSearchPath) -> Vec<SoloMapEntry> {
    scan_map_names(assets, ".map")
}

/// Compressed levelshot for one map, read on demand for the selected entry.
pub(super) fn read_levelshot(assets: &mut AssetSearchPath, map_name: &str) -> Option<LevelshotAsset> {
    let leaf = map_name.rsplit('/').next().unwrap_or(map_name);
    // JKA levelshots usually mirror the map qpath after maps/, e.g.
    // maps/mp/ffa3.bsp -> levelshots/mp/ffa3.jpg. Keep a leaf-name
    // fallback for custom packs that flatten their levelshots directory.
    for stem in [map_name, leaf] {
        for (extension, format) in [
            ("jpg", image::ImageFormat::Jpeg),
            ("jpeg", image::ImageFormat::Jpeg),
            ("png", image::ImageFormat::Png),
            ("tga", image::ImageFormat::Tga),
        ] {
            let candidate = format!("levelshots/{stem}.{extension}");
            match assets.read(&candidate, LEVELSHOT_LIMIT_BYTES) {
                Ok(Some(asset)) => return Some(LevelshotAsset { bytes: asset.bytes, format }),
                Ok(None) => {}
                Err(error) => eprintln!("Levelshot {candidate}: {error}"),
            }
        }
    }
    None
}

pub(super) fn scan_asset_viewer_assets(
    assets: &mut AssetSearchPath,
) -> Result<Vec<AssetEntry>, String> {
    const SHADER_CATALOG_READ_LIMIT_BYTES: usize = 16 * 1024 * 1024;

    // Snapshot names before reading shader files because reads require mutable
    // VFS access. Shader files expand into one browser entry per definition;
    // the .shader container itself is only a filter/source label.
    let names = assets.names().map(str::to_owned).collect::<Vec<_>>();
    let mut entries = Vec::new();
    let mut imported_names=std::collections::HashMap::<String,String>::new();
    if let Ok(Some(asset))=assets.read("models/fnemote/index.json",SHADER_CATALOG_READ_LIMIT_BYTES){
        if let Ok(index)=serde_json::from_slice::<serde_json::Value>(&asset.bytes){
            for model in index["models"].as_array().into_iter().flatten(){if let (Some(path),Some(label))=(model["model"].as_str(),model["display_name"].as_str()){imported_names.insert(path.to_ascii_lowercase(),format!("Fortnite · {label}"));}}
            for material in index["materials"].as_array().into_iter().flatten(){if let (Some(id),Some(label))=(material["id"].as_str(),material["display_name"].as_str()){let status=if material["status"]=="unsupported_graph"{" · needs graph port"}else{""};imported_names.insert(format!("models/fnemote/m_{id}"),format!("Fortnite · {label}{status}"));}}
        }
    }

    for name in names {
        let lower = name.to_ascii_lowercase();
        let (folder, leaf) = name
            .rsplit_once('/')
            .map_or(("", name.as_str()), |(folder, leaf)| (folder, leaf));

        if lower.ends_with(".shader") {
            let asset = match assets.read(&name, SHADER_CATALOG_READ_LIMIT_BYTES) {
                Ok(Some(asset)) => asset,
                Ok(None) => continue,
                Err(error) => {
                    // One malformed/unreadable package entry should not make the
                    // entire developer browser unusable. Keep the rest of the
                    // shader catalog and report this source in the console.
                    eprintln!("ASSET VIEWER shader catalog read {name}: {error}");
                    continue;
                }
            };
            let text = String::from_utf8_lossy(&asset.bytes);
            match jka_assets::shader::parse(&text) {
                Ok(parsed) => {
                    for shader_name in parsed.keys() {
                        let display_name = imported_names.get(&shader_name.to_ascii_lowercase()).cloned().unwrap_or_else(||shader_name
                            .rsplit('/')
                            .next()
                            .filter(|part| !part.is_empty())
                            .unwrap_or(shader_name)
                            .to_owned());
                        entries.push(AssetEntry {
                            id: format!("{name}::{shader_name}"),
                            qpath: name.clone(),
                            kind: AssetKind::Shader,
                            folder: folder.to_owned(),
                            leaf: leaf.to_owned(),
                            display_name,
                            shader_name: Some(shader_name.clone()),
                        });
                    }
                }
                Err(error) => {
                    eprintln!("ASSET VIEWER shader catalog parse {name}: {error}");
                }
            }
            continue;
        }

        let kind = if lower.ends_with(".md3") {
            AssetKind::Md3
        } else if lower.ends_with(".glm") {
            AssetKind::Glm
        } else if lower.ends_with(".efx") {
            AssetKind::Efx
        } else {
            continue;
        };
        let stem = leaf.rsplit_once('.').map_or(leaf, |(stem, _)| stem);
        let display_name = if let Some(label)=imported_names.get(&lower){label.clone()}else if kind.is_model() && stem.eq_ignore_ascii_case("model") {
            folder
                .rsplit('/')
                .next()
                .filter(|name| !name.is_empty())
                .unwrap_or(stem)
                .to_owned()
        } else {
            stem.to_owned()
        };
        let folder = folder.to_owned();
        let leaf = leaf.to_owned();
        entries.push(AssetEntry {
            id: name.clone(),
            qpath: name,
            kind,
            folder,
            leaf,
            display_name,
            shader_name: None,
        });
    }

    // Sort by the compact browser label. Generic JKA model.glm/model.md3
    // files use their parent folder as the model name, so the visible list
    // remains stable and human-readable across mixed asset kinds.
    entries.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
            .then_with(|| {
                a.shader_name
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.shader_name.as_deref().unwrap_or(""))
            })
            .then_with(|| a.qpath.cmp(&b.qpath))
    });
    Ok(entries)
}

const ASSET_VIEWER_READ_LIMIT_BYTES: usize = 128 * 1024 * 1024;

pub(super) fn inspect_asset(
    base: &Path,
    game: Option<&Path>,
    entry: &AssetEntry,
) -> Result<AssetDetail, String> {
    let mut assets = AssetSearchPath::open_game(base, game).map_err(|error| error.to_string())?;
    let asset = assets
        .read(&entry.qpath, ASSET_VIEWER_READ_LIMIT_BYTES)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{} disappeared from the active asset path", entry.qpath))?;
    let source = asset.source.display().to_string();
    let size_bytes = asset.bytes.len();

    match entry.kind {
        AssetKind::Md3 => {
            let model = jka_assets::md3::parse(&asset.bytes)?;
            let frame = model.frames.first();
            let (center, radius) = frame.map_or(([0.0; 3], 1.0), |frame| {
                let center = std::array::from_fn(|i| (frame.mins[i] + frame.maxs[i]) * 0.5);
                let radius = frame.radius.max(1.0);
                (center, radius)
            });
            let triangles = model.surfaces.iter().map(|surface| surface.indices.len() / 3).sum::<usize>();
            let vertices_per_frame = model
                .surfaces
                .iter()
                .map(|surface| surface.frames.first().map_or(surface.vertices.len(), Vec::len))
                .sum::<usize>();
            let shader_refs = model
                .surfaces
                .iter()
                .map(|surface| surface.shader.clone())
                .filter(|shader| !shader.is_empty())
                .collect::<BTreeSet<_>>();
            let mut items = model
                .surfaces
                .iter()
                .map(|surface| format!("{} · {} tris, {} verts · {}", surface.name, surface.indices.len() / 3, surface.vertices.len(), if surface.shader.is_empty() { "<no shader>" } else { &surface.shader }))
                .collect::<Vec<_>>();
            if items.is_empty() {
                items.push("No renderable surfaces".to_owned());
            }
            Ok(AssetDetail {
                qpath: entry.qpath.clone(),
                kind: entry.kind,
                source,
                size_bytes,
                stats: vec![
                    ("Frames".into(), model.frames.len().to_string()),
                    ("Tags / frame".into(), model.tags.first().map_or(0, Vec::len).to_string()),
                    ("Surfaces".into(), model.surfaces.len().to_string()),
                    ("Triangles".into(), triangles.to_string()),
                    ("Vertices / frame".into(), vertices_per_frame.to_string()),
                    ("Shader refs".into(), shader_refs.len().to_string()),
                    ("Radius".into(), format!("{radius:.2}")),
                ],
                items,
                raw_text: None,
                shader_names: Vec::new(),
                preview_cycle_ms: None,
                model_center: Some(center),
                model_radius: Some(radius),
            })
        }
        AssetKind::Glm => {
            let model = jka_assets::ghoul2::parse_glm(&asset.bytes)?;
            let first_lod = model.lods.first();
            let triangles = first_lod
                .map(|lod| lod.surfaces.iter().map(|surface| surface.triangles.len()).sum::<usize>())
                .unwrap_or(0);
            let vertices = first_lod
                .map(|lod| lod.surfaces.iter().map(|surface| surface.vertices.len()).sum::<usize>())
                .unwrap_or(0);
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            if let Some(lod) = first_lod {
                for surface in &lod.surfaces {
                    for vertex in &surface.vertices {
                        for axis in 0..3 {
                            min[axis] = min[axis].min(vertex.position[axis]);
                            max[axis] = max[axis].max(vertex.position[axis]);
                        }
                    }
                }
            }
            let valid_bounds = min.iter().all(|v| v.is_finite()) && max.iter().all(|v| v.is_finite());
            let center = if valid_bounds {
                std::array::from_fn(|i| (min[i] + max[i]) * 0.5)
            } else {
                [0.0; 3]
            };
            let radius = if valid_bounds {
                first_lod
                    .into_iter()
                    .flat_map(|lod| lod.surfaces.iter())
                    .flat_map(|surface| surface.vertices.iter())
                    .map(|vertex| {
                        let d = std::array::from_fn::<_, 3, _>(|i| vertex.position[i] - center[i]);
                        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
                    })
                    .fold(1.0_f32, f32::max)
            } else {
                1.0
            };
            let shader_refs = model
                .hierarchy
                .iter()
                .map(|surface| surface.shader.clone())
                .filter(|shader| !shader.is_empty())
                .collect::<BTreeSet<_>>();
            // Player/NPC model.glm files commonly carry no embedded shader
            // names at all. OpenJK resolves those surfaces through the sibling
            // model_default.skin instead, so expose that separately rather than
            // making "Shader refs 0" look like a broken model.
            let default_skin_qpath = entry
                .leaf
                .eq_ignore_ascii_case("model.glm")
                .then(|| format!("{}/model_default.skin", entry.folder.trim_end_matches('/')))
                .filter(|qpath| !qpath.starts_with('/'));
            let (default_skin_status, skin_shader_refs) = if let Some(skin_qpath) = default_skin_qpath.as_deref() {
                match assets.read(skin_qpath, 4 * 1024 * 1024) {
                    Ok(Some(skin_asset)) => match jka_assets::skin::parse_skin(&skin_asset.bytes) {
                        Ok(skin) => {
                            let refs = skin
                                .iter()
                                .map(|surface| surface.shader.as_str())
                                .filter(|shader| !shader.is_empty() && !shader.eq_ignore_ascii_case("*off"))
                                .collect::<BTreeSet<_>>()
                                .len();
                            (skin_qpath.to_owned(), refs)
                        }
                        Err(error) => (format!("{skin_qpath} (parse error: {error})"), 0),
                    },
                    Ok(None) => ("not found".to_owned(), 0),
                    Err(error) => (format!("{skin_qpath} (read error: {error})"), 0),
                }
            } else {
                ("n/a".to_owned(), 0)
            };
            let items = model
                .hierarchy
                .iter()
                .enumerate()
                .map(|(index, surface)| {
                    let geometry = first_lod
                        .and_then(|lod| lod.surfaces.iter().find(|candidate| candidate.surface_index == index));
                    format!(
                        "{} · {} tris, {} verts · {}",
                        surface.name,
                        geometry.map_or(0, |surface| surface.triangles.len()),
                        geometry.map_or(0, |surface| surface.vertices.len()),
                        if surface.shader.is_empty() { "<no shader>" } else { &surface.shader },
                    )
                })
                .collect();
            Ok(AssetDetail {
                qpath: entry.qpath.clone(),
                kind: entry.kind,
                source,
                size_bytes,
                stats: vec![
                    ("LODs".into(), model.lods.len().to_string()),
                    ("Surfaces".into(), model.hierarchy.len().to_string()),
                    ("Bones".into(), model.num_bones.to_string()),
                    ("LOD0 triangles".into(), triangles.to_string()),
                    ("LOD0 vertices".into(), vertices.to_string()),
                    ("Embedded shader refs".into(), shader_refs.len().to_string()),
                    ("Default skin".into(), default_skin_status),
                    ("Skin shader refs".into(), skin_shader_refs.to_string()),
                    ("Animation".into(), model.anim_name.clone()),
                    ("Radius".into(), format!("{radius:.2}")),
                ],
                items,
                raw_text: None,
                shader_names: Vec::new(),
                preview_cycle_ms: None,
                model_center: Some(center),
                model_radius: Some(radius),
            })
        }
        AssetKind::Efx => {
            let root = crate::fx::gp2::parse(&asset.bytes);
            let effect = crate::fx::template::parse_effect(&entry.qpath, &root);
            let mut counts = BTreeMap::<String, usize>::new();
            for primitive in &effect.primitives {
                *counts.entry(format!("{:?}", primitive.kind)).or_default() += 1;
            }
            let mut stats = vec![
                ("Primitives".into(), effect.primitives.len().to_string()),
                ("Repeat delay".into(), format!("{} ms", effect.repeat_delay)),
                ("Root groups".into(), root.groups.len().to_string()),
            ];
            stats.extend(counts.into_iter().map(|(kind, count)| (kind, count.to_string())));
            let items = effect
                .primitives
                .iter()
                .enumerate()
                .map(|(index, primitive)| {
                    format!(
                        "#{:02} {:?} · media {} · life {:.0}..{:.0} ms · count {:.1}..{:.1}",
                        index + 1,
                        primitive.kind,
                        primitive.media.len(),
                        primitive.life.min,
                        primitive.life.max,
                        primitive.spawn_count.min,
                        primitive.spawn_count.max,
                    )
                })
                .collect();
            let longest_primitive_ms = effect
                .primitives
                .iter()
                .map(|primitive| (primitive.spawn_delay.max + primitive.life.max).ceil() as i32)
                .max()
                .unwrap_or(500);
            let preview_cycle_ms = effect
                .repeat_delay
                .max(longest_primitive_ms.saturating_add(250))
                .clamp(250, 15_000);
            Ok(AssetDetail {
                qpath: entry.qpath.clone(),
                kind: entry.kind,
                source,
                size_bytes,
                stats,
                items,
                raw_text: Some(String::from_utf8_lossy(&asset.bytes).into_owned()),
                shader_names: Vec::new(),
                preview_cycle_ms: Some(preview_cycle_ms),
                model_center: None,
                model_radius: None,
            })
        }
        AssetKind::Shader => {
            let text = String::from_utf8_lossy(&asset.bytes).into_owned();
            let parsed = jka_assets::shader::parse(&text)?;
            let shader_name = entry
                .shader_name
                .as_deref()
                .ok_or_else(|| format!("{} has no selected shader definition", entry.qpath))?;
            let shader = parsed
                .get(shader_name)
                .ok_or_else(|| format!("{shader_name} disappeared from {}", entry.qpath))?;
            let mut flags = Vec::new();
            if shader.sky { flags.push("sky"); }
            if shader.portal { flags.push("portal"); }
            if shader.water { flags.push("water"); }
            if shader.translucent { flags.push("translucent"); }
            if shader.nodraw { flags.push("nodraw"); }
            let mut items = shader
                .stages
                .iter()
                .enumerate()
                .map(|(index, stage)| {
                    format!(
                        "Stage {} · image {} · blend {}{}",
                        index + 1,
                        if stage.image.is_empty() { "<none>" } else { stage.image.as_str() },
                        if stage.blend.is_empty() { "opaque" } else { stage.blend.as_str() },
                        if stage.alpha_test.trim().is_empty() {
                            String::new()
                        } else {
                            format!(" · alpha {}", stage.alpha_test)
                        },
                    )
                })
                .collect::<Vec<_>>();
            if items.is_empty() {
                items.push("No render stages".to_owned());
            }
            Ok(AssetDetail {
                qpath: entry.qpath.clone(),
                kind: entry.kind,
                source,
                size_bytes,
                stats: vec![
                    ("Shader".into(), shader_name.to_owned()),
                    ("Shader file".into(), entry.qpath.clone()),
                    ("Definitions in file".into(), parsed.len().to_string()),
                    ("Stages".into(), shader.stages.len().to_string()),
                    ("Flags".into(), if flags.is_empty() { "none".into() } else { flags.join(", ") }),
                    ("Unsupported directives".into(), shader.unsupported.len().to_string()),
                ],
                items,
                raw_text: Some(text),
                shader_names: vec![shader_name.to_owned()],
                preview_cycle_ms: None,
                model_center: None,
                model_radius: None,
            })
        }
    }
}

/// Game-directory choices for the demo browser. Only expose physical game/mod
/// directories that actually contain at least one loose `demos/*.dm_26` file.
/// Demo contents are still enumerated through `AssetSearchPath` once a source is
/// selected, so the browser keeps the normal JKA asset semantics.
pub(super) fn scan_demo_game_directories(base: &Path) -> Result<Vec<String>, String> {
    fn has_loose_dm26(game_dir: &Path) -> bool {
        let demos_dir = game_dir.join("demos");
        if !demos_dir.is_dir() {
            return false;
        }
        let Ok(entries) = fs::read_dir(demos_dir) else {
            return false;
        };
        entries.flatten().any(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_file())
                && entry
                    .path()
                    .extension()
                    .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("dm_26"))
        })
    }

    let roots = jka_assets::pk3::configured_filesystem_roots(base);
    let mut games = Vec::new();
    let mut roots_to_scan = Vec::new();
    if let Some(home) = roots.homepath { roots_to_scan.push(home); }
    let local_root = base.parent().unwrap_or(base).to_path_buf();
    if !roots_to_scan.contains(&local_root) { roots_to_scan.push(local_root); }
    for root in roots_to_scan {
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("could not scan {}: {e}", root.display())),
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) { continue; }
            let path = entry.path();
            if has_loose_dm26(&path) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.is_empty() { games.push(name); }
            }
        }
    }
    games.sort_by_key(|game| (!game.eq_ignore_ascii_case("base"), game.to_ascii_lowercase()));
    games.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Ok(games)
}

/// A single VFS index pass for file-backed console argument providers. Kept
/// separate from the demo browser because that browser can select another mod.
#[derive(Debug, Clone, Default)]
pub(super) struct ConsoleFileCatalog {
    pub demos: Vec<String>,
    pub configs: Vec<String>,
    pub trails: Vec<String>,
}

pub(super) fn scan_console_files(assets: &AssetSearchPath) -> ConsoleFileCatalog {
    let mut catalog = ConsoleFileCatalog::default();
    for name in assets.names() {
        let lower = name.to_ascii_lowercase();
        if let Some(name) = lower.strip_prefix("demos/").and_then(|s| s.strip_suffix(".dm_26")) {
            if !name.is_empty() { catalog.demos.push(name.to_owned()); }
        }
        if let Some(name) = lower.strip_suffix(".cfg") {
            if !name.is_empty() {
                // exec expects the actual VFS path, except for its .cfg suffix.
                catalog.configs.push(name.to_owned());
                if let Some(trail) = name.strip_prefix("strafetrails/") {
                    if !trail.is_empty() { catalog.trails.push(trail.to_owned()); }
                }
            }
        }
    }
    for names in [&mut catalog.demos, &mut catalog.configs, &mut catalog.trails] {
        names.sort_unstable();
        names.dedup();
    }
    catalog
}

/// Scan demos physically owned by one selected game directory. A mod selection
/// must not inherit base/demos into its browser list, even though normal JKA
/// gameplay mounts `fs_game` over base after the demo has been opened.
pub(super) fn scan_demos(
    base: &Path,
    game: Option<&Path>,
) -> Result<Vec<DemoEntry>, String> {
    let roots = jka_assets::pk3::configured_filesystem_roots(base);
    let assets = AssetSearchPath::open_search_dirs(
        jka_assets::pk3::filesystem_game_layer_dirs(base, game, &roots)
    ).map_err(|error| error.to_string())?;
    let mut demos: Vec<DemoEntry> = assets
        .names()
        .filter_map(|name| {
            let lower = name.to_ascii_lowercase();
            lower
                .strip_prefix("demos/")
                .and_then(|name| name.strip_suffix(".dm_26"))
                .filter(|name| !name.is_empty())
                .map(|demo_name| DemoEntry {
                    demo_name: demo_name.to_owned(),
                })
        })
        .collect();

    demos.sort_by(|a, b| a.demo_name.cmp(&b.demo_name));
    Ok(demos)
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DemoConsoleKind {
    Print,
    Chat,
    TeamChat,
    CenterPrint,
    Event,
}

impl DemoConsoleKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Print => "PRINT",
            Self::Chat => "CHAT",
            Self::TeamChat => "TEAM CHAT",
            Self::CenterPrint => "CENTER",
            Self::Event => "EVENT",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct DemoConsoleEntry {
    pub elapsed_ms: i32,
    pub kind: DemoConsoleKind,
    pub text: String,
}

#[derive(Debug, Clone)]
pub(super) struct DemoMapUsage {
    pub map_name: String,
    pub duration_ms: i32,
}

#[derive(Debug, Clone)]
pub(super) struct DemoPlayerUsage {
    pub name: String,
    pub model: String,
    pub duration_ms: i32,
    pub first_seen_ms: i32,
    pub last_seen_ms: i32,
    pub teams: Vec<i32>,
}

#[derive(Debug, Clone)]
pub(super) struct DemoRoundStats {
    pub index: usize,
    pub map_name: String,
    pub start_ms: i32,
    pub duration_ms: i32,
    pub kills: usize,
    pub players: usize,
    pub player_names: Vec<String>,
    pub team_scores: Option<[i32; 2]>,
    pub scores: Vec<(String, i32)>,
    pub leader: Option<(String, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DemoDuelKind {
    GameRound,
    PrivatePov,
}

impl DemoDuelKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::GameRound => "DUEL ROUND",
            Self::PrivatePov => "PRIVATE (POV)",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct DemoDuelStats {
    pub index: usize,
    pub kind: DemoDuelKind,
    pub start_ms: i32,
    pub duration_ms: i32,
    pub players: Vec<String>,
    pub winner: Option<String>,
    pub scores: Vec<(String, i32)>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct DemoKillMarker {
    pub server_time: i32,
    pub target: i32,
    pub attacker: i32,
    pub means_of_death: i32,
    pub attacker_team: i32,
}

/// One scoreboard row captured from a reliable `scores` server command in a
/// demo.  Keep the client slot as the stable identity: CS_PLAYERS can change
/// names/teams later and the live presentation layer can refresh those fields
/// without guessing which historical row belonged to whom.
#[derive(Debug, Clone)]
pub(super) struct DemoScoreEntry {
    pub client: i32,
    pub name: String,
    pub score: i32,
    pub powerups: i32,
    pub captures: i32,
    pub assists: i32,
    pub defends: i32,
    pub accuracy: i32,
    pub excellent: i32,
    pub gauntlet: i32,
    pub perfect: i32,
    pub deaths: Option<i32>,
    pub ping: i32,
    pub time: i32,
    pub team: i32,
    pub siege_class: String,
}

/// Timeline-addressable scoreboard payload extracted while the demo index is
/// built.  This is the native equivalent of the old web viewer's
/// `extractScoreEvents`: demo playback can show the most recently recorded
/// scoreboard without trying to send a `score` command to a server that no
/// longer exists.
#[derive(Debug, Clone)]
pub(super) struct DemoScoreboardSample {
    pub elapsed_ms: i32,
    pub team_scores: [i32; 2],
    pub entries: Vec<DemoScoreEntry>,
}

/// Presentation-only angle precomputed during demo indexing. No demo/gameplay
/// state is changed; Studio can seek and export at any frame without depending
/// on which frame was previewed previously.
#[derive(Debug, Clone)]
pub(super) struct DemoWallrunYawSample {
    time_ms: i32,
    client: i32,
    anim: i32,
    yaws: [f32; 3],
}

#[derive(Debug, Clone, Default)]
pub(super) struct DemoIndex {
    pub first_active_server_time: Option<i32>,
    pub last_server_time: Option<i32>,
    pub kill_markers: Vec<DemoKillMarker>,
    /// Timeline-addressable transient notices used to rebuild HUD state after seeks.
    pub transient_notices: Vec<DemoConsoleEntry>,
    /// All real console-bearing demo server commands, already in playback order.
    pub console: Vec<DemoConsoleEntry>,
    /// Reliable `scores` payloads recorded in the demo, indexed by demo time.
    pub scoreboards: Vec<DemoScoreboardSample>,
    pub wallrun_camera_yaws: Vec<DemoWallrunYawSample>,
}

impl DemoIndex {
    /// Returns None outside active wallruns, where original camera yaw remains
    /// byte-for-byte identical to the decoded playerState presentation.
    pub fn wallrun_camera_yaw(&self, time: f64, anim: i32, client: i32, mode: u8) -> Option<f32> {
        if !(1..=3).contains(&mode) || !super::wallrun_camera::is_wall_running(anim) || !time.is_finite() {
            return None;
        }
        let upper = self.wallrun_camera_yaws.partition_point(|s| f64::from(s.time_ms) <= time);
        let prev = self.wallrun_camera_yaws.get(upper.checked_sub(1)?)?;
        if prev.client != client || !super::wallrun_camera::is_wall_running(prev.anim) { return None; }
        let next = self.wallrun_camera_yaws.get(upper);
        let Some(next) = next.filter(|next| next.client == client
            && super::wallrun_camera::is_wall_running(prev.anim)
            && super::wallrun_camera::is_wall_running(next.anim)
            && next.time_ms - prev.time_ms <= 150) else { return Some(prev.yaws[(mode - 1) as usize]); };
        let t = ((time - f64::from(prev.time_ms)) / f64::from(next.time_ms - prev.time_ms).max(1.0))
            .clamp(0.0, 1.0) as f32;
        let prev_yaw = prev.yaws[(mode - 1) as usize];
        let next_yaw = next.yaws[(mode - 1) as usize];
        let delta = (next_yaw - prev_yaw + 180.0).rem_euclid(360.0) - 180.0;
        Some(prev_yaw + delta * t)
    }

    pub fn duration_ms(&self) -> i32 {
        match (self.first_active_server_time, self.last_server_time) {
            (Some(first), Some(last)) => last.saturating_sub(first).max(0),
            _ => 0,
        }
    }

    /// Most recent authoritative scoreboard at or before this playback time.
    /// Never borrow a future score frame: a demo seek must not leak scores that
    /// had not happened yet.
    pub fn scoreboard_at(&self, elapsed_ms: i32) -> Option<&DemoScoreboardSample> {
        let upper = self
            .scoreboards
            .partition_point(|sample| sample.elapsed_ms <= elapsed_ms);
        upper.checked_sub(1).and_then(|index| self.scoreboards.get(index))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum DemoAssetKind { Map, PlayerModel, WorldModel, Npc, Saber }

impl DemoAssetKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Map => "MAPS",
            Self::PlayerModel => "PLAYER MODELS",
            Self::WorldModel => "WORLD MODELS",
            Self::Npc => "NPC MODELS",
            Self::Saber => "SABERS",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct DemoAssetReference {
    pub kind: DemoAssetKind,
    pub name: String,
    /// Resolved against the SAME layered VFS (active mod + base + PK3s) as demo playback.
    pub found_locally: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum DemoInspectorTab {
    #[default]
    Overview,
    Players,
    Rounds,
    Console,
    Assets,
}

impl DemoInspectorTab {
    pub const ALL: [Self; 5] = [Self::Overview, Self::Players, Self::Rounds, Self::Console, Self::Assets];
    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "OVERVIEW",
            Self::Players => "PLAYERS",
            Self::Rounds => "ROUNDS & DUELS",
            Self::Console => "CONSOLE",
            Self::Assets => "REFERENCED ASSETS",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct DemoMetadata {
    pub size_bytes: usize,
    pub source: String,
    pub protocol: i32,
    pub fs_game: String,
    pub gametype: i32,
    pub server_name: Option<String>,
    pub duration_ms: i32,
    pub snapshot_count: usize,
    pub average_snapshot_rate: f32,
    pub recorded_client_num: Option<i32>,
    pub recorded_player_name: Option<String>,
    pub maps: Vec<DemoMapUsage>,
    pub players: Vec<DemoPlayerUsage>,
    pub rounds: Vec<DemoRoundStats>,
    pub duels: Vec<DemoDuelStats>,
    pub console: Vec<DemoConsoleEntry>,
    pub kill_count: usize,
    pub referenced_assets: Vec<DemoAssetReference>,
}

#[derive(Debug, Clone)]
struct PlayerIdentity {
    name: String,
    model: String,
    team: i32,
}

#[derive(Debug, Clone)]
struct ActivePlayer {
    identity: PlayerIdentity,
    started_at: i32,
}

#[derive(Debug, Clone)]
struct PlayerAccum {
    identity: PlayerIdentity,
    duration_ms: i32,
    first_seen: i32,
    last_seen: i32,
    teams: BTreeSet<i32>,
}

#[derive(Debug, Clone)]
struct RoundAccum {
    map_name: String,
    start_at: i32,
    kills: usize,
    players: BTreeSet<String>,
    player_names: BTreeSet<String>,
    team_scores: Option<[i32; 2]>,
    scores: Vec<(String, i32)>,
    leader: Option<(String, i32)>,
}

#[derive(Debug, Clone)]
struct ActivePrivateDuel {
    pair: [i32; 2],
    players: Vec<String>,
    start_at: i32,
    winner: Option<String>,
}

#[derive(Debug, Clone)]
struct RawPrivateDuel {
    start_at: i32,
    end_at: i32,
    players: Vec<String>,
    winner: Option<String>,
}

fn clean_quake_text(bytes: &[u8]) -> String {
    let mut out = String::new();
    let text = String::from_utf8_lossy(bytes);
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '^' {
            if let Some(next) = chars.peek().copied() {
                if next.is_ascii_digit() {
                    chars.next();
                    continue;
                }
                if next == '^' {
                    chars.next();
                    out.push('^');
                    continue;
                }
            }
        }
        if ch != '\u{19}' && ch != '\0' {
            out.push(ch);
        }
    }
    out.trim().to_owned()
}

fn player_identity(configstring: &[u8], fallback: usize) -> Option<PlayerIdentity> {
    if configstring.is_empty() {
        return None;
    }
    let name = info_value(configstring, b"n")
        .map(clean_quake_text)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("CLIENT {fallback}"));
    let model = info_value(configstring, b"model")
        .map(clean_quake_text)
        .unwrap_or_default();
    let team = info_value(configstring, b"t").map_or(0, atoi);
    Some(PlayerIdentity { name, model, team })
}

fn player_key(identity: &PlayerIdentity) -> String {
    format!("{}\\0{}", identity.name.to_ascii_lowercase(), identity.model.to_ascii_lowercase())
}

fn close_active_player(
    slot: usize,
    at: i32,
    active: &mut [Option<ActivePlayer>],
    players: &mut BTreeMap<String, PlayerAccum>,
) {
    let Some(current) = active.get_mut(slot).and_then(Option::take) else { return; };
    let key = player_key(&current.identity);
    let elapsed = at.saturating_sub(current.started_at).max(0);
    let entry = players.entry(key).or_insert_with(|| PlayerAccum {
        identity: current.identity.clone(),
        duration_ms: 0,
        first_seen: current.started_at,
        last_seen: at,
        teams: BTreeSet::new(),
    });
    entry.duration_ms = entry.duration_ms.saturating_add(elapsed);
    entry.first_seen = entry.first_seen.min(current.started_at);
    entry.last_seen = entry.last_seen.max(at);
    entry.teams.insert(current.identity.team);
}

fn update_player_slot(
    slot: usize,
    configstring: &[u8],
    at: i32,
    active: &mut [Option<ActivePlayer>],
    players: &mut BTreeMap<String, PlayerAccum>,
) {
    let next = player_identity(configstring, slot);
    let unchanged = match (active.get(slot).and_then(Option::as_ref), next.as_ref()) {
        (Some(old), Some(new)) => player_key(&old.identity) == player_key(new) && old.identity.team == new.team,
        (None, None) => true,
        _ => false,
    };
    if unchanged {
        return;
    }
    close_active_player(slot, at, active, players);
    if let Some(identity) = next {
        active[slot] = Some(ActivePlayer { identity, started_at: at });
    }
}

fn client_team(configstrings: &BTreeMap<u16, Vec<u8>>, client_num: i32) -> i32 {
    let Ok(client) = u16::try_from(client_num) else { return 0; };
    let Some(index) = CS_PLAYERS.checked_add(client) else { return 0; };
    configstrings
        .get(&index)
        .and_then(|info| info_value(info, b"t"))
        .map_or(0, atoi)
}

fn client_name(configstrings: &BTreeMap<u16, Vec<u8>>, client: i32) -> String {
    u16::try_from(client)
        .ok()
        .and_then(|client| CS_PLAYERS.checked_add(client))
        .and_then(|index| configstrings.get(&index))
        .and_then(|info| info_value(info, b"n"))
        .map(clean_quake_text)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("CLIENT {client}"))
}

fn scoreboard_client_name(configstrings: &BTreeMap<u16, Vec<u8>>, client: i32) -> String {
    u16::try_from(client)
        .ok()
        .and_then(|client| CS_PLAYERS.checked_add(client))
        .and_then(|index| configstrings.get(&index))
        .and_then(|info| info_value(info, b"n"))
        .map(bytes_to_lossless_ascii)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("CLIENT {client}"))
}

fn demo_score_stride(
    count: usize,
    body_fields: usize,
    configstrings: &BTreeMap<u16, Vec<u8>>,
) -> usize {
    const STOCK: usize = 14;
    const JAPRO: usize = 15;

    // Most score commands are unambiguous from their wire length. This also
    // handles the server's MAX_CLIENT_SCORE_SEND cap: argv(1) can name more
    // connected clients than the command actually has room to serialize.
    let stock_rows = (body_fields % STOCK == 0).then_some(body_fields / STOCK);
    let japro_rows = (body_fields % JAPRO == 0).then_some(body_fields / JAPRO);
    let stock_fits = stock_rows.is_some_and(|rows| rows <= count);
    let japro_fits = japro_rows.is_some_and(|rows| rows <= count);
    match (stock_fits, japro_fits) {
        (true, false) => return STOCK,
        (false, true) => return JAPRO,
        _ => {}
    }

    // If both layouts happen to divide evenly, mirror TaystJK's server-mod
    // preference. jaPRO appends a deaths integer to every score row.
    let japro_server = configstrings
        .get(&0)
        .and_then(|info| info_value(info, b"gamename"))
        .map(clean_quake_text)
        .is_some_and(|name| name.to_ascii_lowercase().starts_with("japro"));
    if japro_server { JAPRO } else { STOCK }
}

fn parse_scoreboard(
    args: &[Vec<u8>],
    configstrings: &BTreeMap<u16, Vec<u8>>,
) -> Option<([i32; 2], Vec<DemoScoreEntry>)> {
    if args.len() < 4 {
        return None;
    }
    let count = atoi(&args[1]).clamp(0, 32) as usize;
    let team_scores = [atoi(&args[2]), atoi(&args[3])];
    let body_fields = args.len().saturating_sub(4);
    let stride = demo_score_stride(count, body_fields, configstrings);
    let mut entries = Vec::with_capacity(count.min(body_fields / stride.max(1)));
    for row in 0..count {
        let base = 4 + row * stride;
        // The stock fields are always present; JA+/jaPRO append deaths as the
        // 15th field for clients advertising the compatible score extension.
        if args.len() < base + 14 {
            break;
        }
        let client = atoi(&args[base]).clamp(0, 31);
        entries.push(DemoScoreEntry {
            client,
            name: scoreboard_client_name(configstrings, client),
            score: atoi(&args[base + 1]),
            powerups: atoi(&args[base + 5]),
            captures: atoi(&args[base + 13]),
            assists: atoi(&args[base + 11]),
            defends: atoi(&args[base + 10]),
            accuracy: atoi(&args[base + 6]),
            excellent: atoi(&args[base + 8]),
            gauntlet: atoi(&args[base + 9]),
            perfect: atoi(&args[base + 12]),
            deaths: (stride == 15).then(|| atoi(&args[base + 14])),
            ping: atoi(&args[base + 2]),
            time: atoi(&args[base + 3]),
            team: client_team(configstrings, client),
            siege_class: configstrings
                .get(&(CS_PLAYERS + client as u16))
                .and_then(|info| info_value(info, b"siegeclass"))
                .map(|value| String::from_utf8_lossy(value).into_owned())
                .unwrap_or_default(),
        });
    }
    Some((team_scores, entries))
}

fn console_text(args: &[Vec<u8>], start: usize) -> String {
    clean_quake_text(&args.get(start..).unwrap_or_default().join(&b' '))
}

/// Parse metadata only for the explicitly selected demo. This deliberately does
/// not pre-index neighboring demos; the menu calls it on demand and caches the result.
pub(super) fn index_demo_metadata(
    base: &Path,
    game: Option<&Path>,
    demo_name: &str,
) -> Result<DemoMetadata, String> {
    const MAX_DEMO_FILE_BYTES: usize = 512 * 1024 * 1024;
    let qpath = format!("demos/{demo_name}.dm_26");
    let roots = jka_assets::pk3::configured_filesystem_roots(base);
    let mut assets = AssetSearchPath::open_search_dirs(
        jka_assets::pk3::filesystem_game_layer_dirs(base, game, &roots)
    ).map_err(|error| error.to_string())?;
    let asset = assets
        .read(&qpath, MAX_DEMO_FILE_BYTES)
        .map_err(|error| format!("{qpath}: {error}"))?
        .ok_or_else(|| format!("{qpath}: not found"))?;
    let size_bytes = asset.bytes.len();
    let source = asset.source.display().to_string();
    let (_, mut metadata) = scan_demo_bytes(&asset.bytes, size_bytes, source)?;
    // The demo file may reside in an unrelated recording folder (e.g. taystjk)
    // while its embedded fs_game is japlus. Playback switches to the *recorded*
    // game before loading the map, so inventory checks must use that game + base,
    // NOT the folder from which the .dm_26 was read.
    let recorded_mod = metadata.fs_game.trim();
    let safe_mod = !recorded_mod.is_empty()
        && !recorded_mod.eq_ignore_ascii_case("base")
        && !recorded_mod.contains('/') && !recorded_mod.contains('\\')
        && Path::new(recorded_mod).components().count() == 1
        && matches!(Path::new(recorded_mod).components().next(), Some(std::path::Component::Normal(_)));
    let recorded_game = safe_mod.then(|| base.parent().unwrap_or(base).join(recorded_mod));
    let mut playback_assets = AssetSearchPath::open_game(base, recorded_game.as_deref())
        .map_err(|error| format!("demo referenced asset search: {error}"))?;
    // Only VFS index membership is checked; BSP and model payloads are not read.
    resolve_demo_asset_availability(&mut metadata, &mut playback_assets);
    Ok(metadata)
}

fn record_player_asset_refs(info: &[u8], models: &mut BTreeSet<String>, sabers: &mut BTreeSet<String>) {
    if let Some(model) = info_value(info, b"model").map(clean_quake_text) {
        if !model.trim().is_empty() { models.insert(model); }
    }
    // OpenJK CG_NewClientInfo uses st and st2, not userinfo's saber1/saber2 cvars.
    for key in [b"st".as_slice(), b"st2".as_slice()] {
        if let Some(saber) = info_value(info, key).map(clean_quake_text) {
            if !saber.trim().is_empty() && !saber.eq_ignore_ascii_case("none") {
                sabers.insert(saber);
            }
        }
    }
}

fn record_model_asset_ref(value: &[u8], models: &mut BTreeSet<String>, sabers: &mut BTreeSet<String>) {
    let path = clean_quake_text(value);
    if let Some(saber) = path.strip_prefix('@') {
        if !saber.is_empty() { sabers.insert(saber.to_owned()); }
    } else if path.starts_with("models/") {
        models.insert(path);
    }
}

fn resolve_demo_asset_availability(metadata: &mut DemoMetadata, assets: &mut AssetSearchPath) {
    let saber_definitions = if metadata.referenced_assets.iter().any(|asset| asset.kind == DemoAssetKind::Saber) {
        jka_assets::saber::load_saber_definitions(assets).ok()
    } else { None };
    for reference in &mut metadata.referenced_assets {
        reference.found_locally = match reference.kind {
            DemoAssetKind::Map => assets.contains_qpath(&format!("maps/{}.bsp", reference.name.trim_end_matches(".bsp"))),
            DemoAssetKind::WorldModel | DemoAssetKind::Npc => {
                let model = reference.name.split('*').next().unwrap_or("");
                assets.contains_qpath(model)
            }
            DemoAssetKind::PlayerModel => {
                // Player configstrings are model[/skin], not paths; JKA player
                // models may be Ghoul2 or the legacy MD3 multipart format.
                let name = reference.name.split('/').next().unwrap_or("").trim();
                !name.is_empty() && [
                    format!("models/players/{name}/model.glm"),
                    format!("models/players/{name}/lower.md3"),
                    format!("models/players/{name}/model.md3"),
                    format!("models/players/{name}/source_model.json"),
                ].iter().any(|path| assets.contains_qpath(path))
            }
            DemoAssetKind::Saber => saber_definitions.as_ref()
                .is_some_and(|definitions| definitions.get(&reference.name).is_some()),
        };
    }
}

pub(super) fn build_demo_index(bytes: &[u8]) -> Result<DemoIndex, String> {
    scan_demo_bytes(bytes, bytes.len(), String::new()).map(|(index, _)| index)
}

fn scan_demo_bytes(
    bytes: &[u8],
    size_bytes: usize,
    source: String,
) -> Result<(DemoIndex, DemoMetadata), String> {
    const SNAPFLAG_NOT_ACTIVE: u8 = 1 << 1;
    const MAX_GENTITIES: usize = 1024;

    let mut reader = DemoReader::new(Cursor::new(bytes));
    let mut decoder = ServerMessageDecoder::new();
    let mut configstrings = BTreeMap::<u16, Vec<u8>>::new();
    let mut big_config = BigConfigString::default();
    let mut pending_commands = Vec::<Vec<u8>>::new();
    let mut pending_roster_refresh = false;
    let mut pending_map = None::<String>;
    let mut setgame = Vec::<u8>::new();
    let mut first_active = None::<i32>;
    let mut last_time = None::<i32>;
    let mut snapshot_count = 0usize;
    let mut wallrun_camera_yaws = Vec::new();
    let mut wallrun_filters: [super::wallrun_camera::WallrunCameraYaw; 3] = Default::default();
    let mut recorded_client_num = None::<i32>;
    let mut recorded_player_name = None::<String>;
    let mut active_players = vec![None::<ActivePlayer>; 32];
    let mut player_accum = BTreeMap::<String, PlayerAccum>::new();
    let mut maps = Vec::<(String, i32, i32)>::new();
    let mut current_map = None::<(String, i32)>;
    let mut rounds = Vec::<DemoRoundStats>::new();
    let mut round = None::<RoundAccum>;
    let mut private_duel = None::<ActivePrivateDuel>;
    let mut private_duels = Vec::<RawPrivateDuel>::new();
    let mut console = Vec::<(i32, DemoConsoleKind, String)>::new();
    let mut console_raw = Vec::<(i32, DemoConsoleKind, String)>::new();
    let mut transient_notices = Vec::<(i32, DemoConsoleKind, String)>::new();
    let mut scoreboards = Vec::<(i32, [i32; 2], Vec<DemoScoreEntry>)>::new();
    let mut kill_count = 0usize;
    let mut player_model_refs = BTreeSet::<String>::new();
    let mut model_qpath_refs = BTreeSet::<String>::new();
    let mut saber_refs = BTreeSet::<String>::new();
    let mut npc_qpath_refs = BTreeSet::<String>::new();
    let mut kill_markers = Vec::<DemoKillMarker>::new();
    let mut previous_event = [0i32; MAX_GENTITIES];
    let mut previous_present = [false; MAX_GENTITIES];

    let close_round = |at: i32, round: &mut Option<RoundAccum>, rounds: &mut Vec<DemoRoundStats>| {
        let Some(done) = round.take() else { return; };
        let duration_ms = at.saturating_sub(done.start_at).max(0);
        if duration_ms == 0 && done.kills == 0 && done.team_scores.is_none() && done.leader.is_none() {
            return;
        }
        rounds.push(DemoRoundStats {
            index: rounds.len() + 1,
            map_name: done.map_name,
            start_ms: done.start_at,
            duration_ms,
            kills: done.kills,
            players: done.players.len(),
            player_names: done.player_names.into_iter().collect(),
            team_scores: done.team_scores,
            scores: done.scores,
            leader: done.leader,
        });
    };

    while let Some(record) = reader.next_record().map_err(|error| format!("demo metadata framing error: {error}"))? {
        let packet = decoder
            .parse_packet(record.sequence, &record.payload)
            .map_err(|error| format!("demo metadata protocol error at sequence {}: {error}", record.sequence))?;
        for event in packet.events {
            match event {
                ServerMessageEvent::Gamestate { client_number, .. } => {
                    configstrings = decoder.configstrings.clone();
                    for (&index, value) in &configstrings {
                        if (CS_PLAYERS..CS_PLAYERS + 32).contains(&index) {
                            record_player_asset_refs(value, &mut player_model_refs, &mut saber_refs);
                        } else if (crate::cgame::CS_MODELS..crate::cgame::CS_SOUNDS).contains(&index) {
                            record_model_asset_ref(value, &mut model_qpath_refs, &mut saber_refs);
                        }
                    }
                    recorded_client_num.get_or_insert(client_number);
                    pending_roster_refresh = true;
                    pending_map = decoder.map_name();
                }
                ServerMessageEvent::ServerCommand(command) => pending_commands.push(command.text),
                ServerMessageEvent::SetGame(game) => setgame = game,
                ServerMessageEvent::MapChange => {
                    // The following gamestate/snapshot provides the authoritative map name/time.
                }
                ServerMessageEvent::Snapshot { .. } => {
                    let Some(snapshot) = decoder.latest_snapshot().cloned() else { continue; };
                    if snapshot.snap_flags & SNAPFLAG_NOT_ACTIVE != 0 {
                        continue;
                    }
                    let server_time = snapshot.server_time;
                    if first_active.is_none() {
                        first_active = Some(server_time);
                    }
                    last_time = Some(server_time);
                    snapshot_count += 1;
                    let state = &snapshot.player_state;
                    if let Some(yaw) = state.field_f32("viewangles[1]").filter(|v| v.is_finite()) {
                        let client = state.field_i32("clientNum").unwrap_or(0);
                        let anim = state.field_i32("legsAnim").unwrap_or(0);
                        let yaws = std::array::from_fn(|mode| wallrun_filters[mode].apply(
                            yaw, anim, client, f64::from(server_time), false, (mode + 1) as u8,
                        ));
                        wallrun_camera_yaws.push(DemoWallrunYawSample { time_ms: server_time, client, anim, yaws });
                    }

                    if pending_roster_refresh {
                        for slot in 0..active_players.len() {
                            let index = CS_PLAYERS + slot as u16;
                            let value = configstrings.get(&index).cloned().unwrap_or_default();
                            update_player_slot(slot, &value, server_time, &mut active_players, &mut player_accum);
                        }
                        pending_roster_refresh = false;
                    }

                    let map_name = pending_map.take().or_else(|| {
                        configstrings.get(&0).and_then(|info| info_value(info, b"mapname"))
                            .map(clean_quake_text)
                    }).unwrap_or_else(|| "unknown".to_owned());
                    if let Some((old, started)) = current_map.clone() {
                        if old != map_name {
                            maps.push((old, started, server_time));
                            close_round(server_time, &mut round, &mut rounds);
                            current_map = Some((map_name.clone(), server_time));
                        }
                    } else {
                        current_map = Some((map_name.clone(), server_time));
                    }
                    if round.is_none() {
                        round = Some(RoundAccum {
                            map_name: map_name.clone(),
                            start_at: server_time,
                            kills: 0,
                            players: BTreeSet::new(),
                            player_names: BTreeSet::new(),
                            team_scores: None,
                            scores: Vec::new(),
                            leader: None,
                        });
                    }

                    let commands = std::mem::take(&mut pending_commands);
                    for raw in commands {
                        let command = match big_config.feed(&raw) {
                            BigConfigOutcome::PassThrough => raw,
                            BigConfigOutcome::Pending => continue,
                            BigConfigOutcome::Complete(command) => command,
                            BigConfigOutcome::Overflow => continue,
                        };
                        let args = tokenize(&command);
                        let Some(name) = args.first().map(Vec::as_slice) else { continue; };
                        if name.eq_ignore_ascii_case(b"cs") && args.len() >= 3 {
                            let index = atoi(&args[1]);
                            if let Ok(index) = u16::try_from(index) {
                                let value = args[2..].join(&b' ');
                                configstrings.insert(index, value.clone());
                                if (CS_PLAYERS..CS_PLAYERS + 32).contains(&index) {
                                    record_player_asset_refs(&value, &mut player_model_refs, &mut saber_refs);
                                } else if (crate::cgame::CS_MODELS..crate::cgame::CS_SOUNDS).contains(&index) {
                                    record_model_asset_ref(&value, &mut model_qpath_refs, &mut saber_refs);
                                }
                                if index >= CS_PLAYERS && index < CS_PLAYERS + 32 {
                                    let slot = usize::from(index - CS_PLAYERS);
                                    update_player_slot(slot, &value, server_time, &mut active_players, &mut player_accum);
                                }
                            }
                            continue;
                        }
                        if name.eq_ignore_ascii_case(b"map_restart") {
                            console.push((server_time, DemoConsoleKind::Event, "map_restart".to_owned()));
                            console_raw.push((server_time, DemoConsoleKind::Event, "map_restart".to_owned()));
                            // Do not let a pre-restart full scoreboard leak into
                            // the new round while we wait for the next recorded
                            // `scores` payload. CS_SCORES1/2 are reset by gamecode
                            // and remain the authoritative header in the meantime.
                            let score_cs = |index| configstrings.get(&index).map_or(0, |value| atoi(value));
                            scoreboards.push((
                                server_time,
                                [score_cs(CS_SCORES1), score_cs(CS_SCORES2)],
                                Vec::new(),
                            ));
                            close_round(server_time, &mut round, &mut rounds);
                            round = Some(RoundAccum {
                                map_name: current_map.as_ref().map(|v| v.0.clone()).unwrap_or_else(|| map_name.clone()),
                                start_at: server_time,
                                kills: 0,
                                players: BTreeSet::new(),
                                player_names: BTreeSet::new(),
                                team_scores: None,
                                scores: Vec::new(),
                                leader: None,
                            });
                            continue;
                        }
                        if name.eq_ignore_ascii_case(b"scores") {
                            if let Some((team_scores, entries)) = parse_scoreboard(&args, &configstrings) {
                                let scores = entries
                                    .iter()
                                    .map(|entry| (entry.name.clone(), entry.score))
                                    .collect::<Vec<_>>();
                                scoreboards.push((server_time, team_scores, entries));
                                if let Some(active_round) = &mut round {
                                    active_round.team_scores = Some(team_scores);
                                    active_round.leader = scores.iter().max_by_key(|(_, score)| *score).cloned();
                                    active_round.scores = scores;
                                }
                            }
                            continue;
                        }
                        let (kind, start) = if name.eq_ignore_ascii_case(b"print") {
                            (Some(DemoConsoleKind::Print), 1)
                        } else if name.eq_ignore_ascii_case(b"chat") || name.eq_ignore_ascii_case(b"lchat") {
                            (Some(DemoConsoleKind::Chat), 1)
                        } else if name.eq_ignore_ascii_case(b"tchat") || name.eq_ignore_ascii_case(b"ltchat") {
                            (Some(DemoConsoleKind::TeamChat), 1)
                        } else if name.eq_ignore_ascii_case(b"cp") {
                            (Some(DemoConsoleKind::CenterPrint), 1)
                        } else {
                            (None, 0)
                        };
                        if let Some(kind) = kind {
                            let raw_text = String::from_utf8_lossy(&args.get(start..).unwrap_or_default().join(&b' '))
                                .trim_matches(|ch| ch == '\0' || ch == '\r' || ch == '\n')
                                .to_owned();
                            if matches!(kind, DemoConsoleKind::Chat | DemoConsoleKind::TeamChat | DemoConsoleKind::CenterPrint)
                                && !raw_text.is_empty()
                            {
                                transient_notices.push((server_time, kind, raw_text));
                            }
                            // `cp` belongs in the transient demo timeline so seeks
                            // can reconstruct the HUD centerprint, but it is not
                            // console output in JKA/Tayst. Only real console-bearing
                            // commands are indexed into the demo's CONSOLE pane.
                            if kind != DemoConsoleKind::CenterPrint {
                                let text = console_text(&args, start);
                                if !text.is_empty() {
                                    console.push((server_time, kind, text));
                                    let raw = crate::cgame::bytes_to_lossless_ascii(
                                        &args.get(start..).unwrap_or_default().join(&b' '),
                                    );
                                    console_raw.push((server_time, kind, raw.trim_matches(|ch| matches!(ch, '\0' | '\r' | '\n')).to_owned()));
                                }
                            }
                        }
                    }

                    if let Some(active_round) = &mut round {
                        for player in active_players.iter().flatten().filter(|player| player.identity.team != 3) {
                            active_round.players.insert(player_key(&player.identity));
                            active_round.player_names.insert(player.identity.name.clone());
                        }
                    }
                    if recorded_player_name.is_none() {
                        if let Some(client) = recorded_client_num.and_then(|v| usize::try_from(v).ok()) {
                            recorded_player_name = active_players
                                .get(client)
                                .and_then(Option::as_ref)
                                .map(|player| player.identity.name.clone());
                        }
                    }

                    // The authoritative playerstate exposes private-duel state only for the
                    // recorded POV. Track those duels honestly as PRIVATE (POV); unseen
                    // third-party private duels cannot be reconstructed from a client demo.
                    let pov_client = snapshot.player_state.field_i32("clientNum").unwrap_or(-1);
                    let duel_in_progress = snapshot.player_state.field_i32("duelInProgress").unwrap_or(0) != 0;
                    let duel_opponent = snapshot.player_state.field_i32("duelIndex").unwrap_or(-1);
                    let requested_pair = duel_in_progress
                        .then_some([pov_client, duel_opponent])
                        .filter(|pair| pair[0] >= 0 && pair[1] >= 0 && pair[0] != pair[1]);
                    if private_duel.as_ref().map(|duel| duel.pair) != requested_pair {
                        if let Some(done) = private_duel.take() {
                            private_duels.push(RawPrivateDuel {
                                start_at: done.start_at,
                                end_at: server_time,
                                players: done.players,
                                winner: done.winner,
                            });
                        }
                        if let Some(pair) = requested_pair {
                            private_duel = Some(ActivePrivateDuel {
                                pair,
                                players: vec![client_name(&configstrings, pair[0]), client_name(&configstrings, pair[1])],
                                start_at: server_time,
                                winner: None,
                            });
                        }
                    }

                    let mut seen = [false; MAX_GENTITIES];
                    for state in &snapshot.entities {
                        let entity = usize::from(state.number);
                        if entity >= MAX_GENTITIES { continue; }
                        seen[entity] = true;
                        let entity_type = state.field_i32("eType").unwrap_or(0);
                        if entity_type == crate::cgame::ET_NPC {
                            if let Some(index) = state.field_i32("modelindex")
                                .and_then(|value| u16::try_from(value).ok()) {
                                if let Some(key) = crate::cgame::CS_MODELS.checked_add(index)
                                    .filter(|&key| key < crate::cgame::CS_SOUNDS)
                                {
                                    if let Some(path) = configstrings.get(&key) {
                                        let path = clean_quake_text(path);
                                        if path.starts_with("models/") { npc_qpath_refs.insert(path); }
                                    }
                                }
                            }
                        }
                        let event_only = entity_type > ET_EVENTS;
                        let raw_event = if event_only {
                            entity_type - ET_EVENTS
                        } else {
                            state.field_i32("event").unwrap_or(0)
                        };
                        let changed = if event_only { !previous_present[entity] } else { raw_event != previous_event[entity] };
                        previous_event[entity] = raw_event;
                        previous_present[entity] = true;
                        if changed && (raw_event & !EV_EVENT_BITS) == EntityEvent::EV_OBITUARY.as_i32() {
                            let target = state.field_i32("otherEntityNum").unwrap_or(-1);
                            let attacker = state.field_i32("otherEntityNum2").unwrap_or(-1);
                            let means_of_death = state.field_i32("eventParm").unwrap_or(0);
                            let duplicate = kill_markers.iter().rev().take(16).any(|marker| {
                                marker.target == target
                                    && marker.attacker == attacker
                                    && marker.means_of_death == means_of_death
                                    && server_time.saturating_sub(marker.server_time).abs() <= 1000
                            });
                            if !duplicate {
                                kill_markers.push(DemoKillMarker {
                                    server_time,
                                    target,
                                    attacker,
                                    means_of_death,
                                    attacker_team: client_team(&configstrings, attacker),
                                });
                                kill_count += 1;
                                if let Some(active_round) = &mut round {
                                    active_round.kills += 1;
                                }
                                if let Some(duel) = &mut private_duel {
                                    let pair_match = (duel.pair[0] == target && duel.pair[1] == attacker)
                                        || (duel.pair[1] == target && duel.pair[0] == attacker);
                                    if pair_match && attacker >= 0 && attacker != target {
                                        duel.winner = Some(client_name(&configstrings, attacker));
                                    }
                                }
                            }
                        }
                    }
                    for entity in 0..MAX_GENTITIES {
                        if !seen[entity] {
                            previous_event[entity] = 0;
                            previous_present[entity] = false;
                        }
                    }
                }
                ServerMessageEvent::Nop | ServerMessageEvent::Download(_) => {}
            }
        }
    }

    let first = first_active.ok_or_else(|| "demo metadata found no active snapshots".to_owned())?;
    let last = last_time.unwrap_or(first);
    for slot in 0..active_players.len() {
        close_active_player(slot, last, &mut active_players, &mut player_accum);
    }
    if let Some((map_name, started)) = current_map.take() {
        maps.push((map_name, started, last));
    }
    close_round(last, &mut round, &mut rounds);
    if let Some(done) = private_duel.take() {
        private_duels.push(RawPrivateDuel {
            start_at: done.start_at,
            end_at: last,
            players: done.players,
            winner: done.winner,
        });
    }

    let serverinfo = configstrings.get(&0);
    let gametype = serverinfo
        .and_then(|info| info_value(info, b"g_gametype"))
        .map_or(0, atoi);
    let server_name = serverinfo
        .and_then(|info| info_value(info, b"sv_hostname"))
        .map(clean_quake_text)
        .filter(|name| !name.is_empty());
    let fs_game = configstrings
        .get(&jka_protocol::session::CS_SYSTEMINFO)
        .and_then(|info| info_value(info, b"fs_game"))
        .filter(|value| !value.is_empty())
        .map(clean_quake_text)
        .or_else(|| (!setgame.is_empty()).then(|| clean_quake_text(&setgame)))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "base".to_owned());
    let duration_ms = last.saturating_sub(first).max(0);
    let average_snapshot_rate = if duration_ms > 0 {
        snapshot_count.saturating_sub(1) as f32 * 1000.0 / duration_ms as f32
    } else {
        0.0
    };

    let mut players: Vec<DemoPlayerUsage> = player_accum.into_values().map(|player| DemoPlayerUsage {
        name: player.identity.name,
        model: player.identity.model,
        duration_ms: player.duration_ms,
        first_seen_ms: player.first_seen.saturating_sub(first).max(0),
        last_seen_ms: player.last_seen.saturating_sub(first).max(0),
        teams: player.teams.into_iter().collect(),
    }).collect();
    players.sort_by(|a, b| b.duration_ms.cmp(&a.duration_ms).then_with(|| a.name.cmp(&b.name)));

    let mut map_usage = Vec::<DemoMapUsage>::new();
    for (map_name, start, end) in maps {
        let duration_ms = end.saturating_sub(start).max(0);
        if let Some(existing) = map_usage.iter_mut().find(|usage| usage.map_name == map_name) {
            existing.duration_ms = existing.duration_ms.saturating_add(duration_ms);
        } else {
            map_usage.push(DemoMapUsage { map_name, duration_ms });
        }
    }
    let maps = map_usage;
    // Preserve references seen earlier in the demo, not just the final gamestate.
    // A QPath can appear in CS_MODELS for an NPC and a generic object; group
    // actual ET_NPC references under NPCs instead of duplicating them.
    let mut referenced_assets = Vec::<DemoAssetReference>::new();
    let mut add_refs = |kind: DemoAssetKind, names: BTreeSet<String>| {
        for name in names {
            referenced_assets.push(DemoAssetReference { kind, name, found_locally: false });
        }
    };
    add_refs(DemoAssetKind::Map, maps.iter().map(|map| map.map_name.clone()).collect());
    add_refs(DemoAssetKind::PlayerModel, player_model_refs);
    for npc in &npc_qpath_refs { model_qpath_refs.remove(npc); }
    add_refs(DemoAssetKind::WorldModel, model_qpath_refs);
    add_refs(DemoAssetKind::Npc, npc_qpath_refs);
    add_refs(DemoAssetKind::Saber, saber_refs);
    for round in &mut rounds {
        round.start_ms = round.start_ms.saturating_sub(first).max(0);
    }
    let console: Vec<DemoConsoleEntry> = console.into_iter().map(|(at, kind, text)| DemoConsoleEntry {
        elapsed_ms: at.saturating_sub(first).max(0),
        kind,
        text,
    }).collect();

    let mut duels = Vec::<DemoDuelStats>::new();
    // GT_DUEL=3 / GT_POWERDUEL=4: map_restart-delimited game rounds are actual duel rounds.
    if matches!(gametype, 3 | 4) {
        for round in &rounds {
            if round.player_names.len() < 2 {
                continue;
            }
            let winner = round.scores.iter().max_by_key(|(_, score)| *score).and_then(|best| {
                let tied = round.scores.iter().filter(|(_, score)| score == &best.1).count() > 1;
                (!tied).then(|| best.0.clone())
            });
            let score_players: Vec<String> = round.scores.iter().map(|(name, _)| name.clone()).collect();
            let players = if score_players.len() >= 2 { score_players } else { round.player_names.clone() };
            duels.push(DemoDuelStats {
                index: duels.len() + 1,
                kind: DemoDuelKind::GameRound,
                start_ms: round.start_ms,
                duration_ms: round.duration_ms,
                players,
                winner,
                scores: round.scores.clone(),
            });
        }
    }
    for duel in private_duels.into_iter().filter(|_| !matches!(gametype, 3 | 4)) {
        let duration_ms = duel.end_at.saturating_sub(duel.start_at).max(0);
        if duration_ms <= 0 {
            continue;
        }
        duels.push(DemoDuelStats {
            index: duels.len() + 1,
            kind: DemoDuelKind::PrivatePov,
            start_ms: duel.start_at.saturating_sub(first).max(0),
            duration_ms,
            players: duel.players,
            winner: duel.winner,
            scores: Vec::new(),
        });
    }
    duels.sort_by_key(|duel| duel.start_ms);
    for (index, duel) in duels.iter_mut().enumerate() { duel.index = index + 1; }

    let transient_notices = transient_notices.into_iter().map(|(at, kind, text)| DemoConsoleEntry {
        elapsed_ms: at.saturating_sub(first).max(0),
        kind,
        text,
    }).collect();
    let mut raw_console: Vec<DemoConsoleEntry> = console_raw.into_iter()
        .map(|(at, kind, text)| DemoConsoleEntry {
            elapsed_ms: at.saturating_sub(first).max(0), kind, text,
        }).collect();
    // Some recordings contain an out-of-order serverTime around map_restart.
    // A stable sort makes time-based binary search safe while retaining order
    // for commands that share one snapshot timestamp.
    raw_console.sort_by_key(|entry| entry.elapsed_ms);
    let scoreboards = scoreboards
        .into_iter()
        .map(|(at, team_scores, entries)| DemoScoreboardSample {
            elapsed_ms: at.saturating_sub(first).max(0),
            team_scores,
            entries,
        })
        .collect();
    let index = DemoIndex {
        first_active_server_time: Some(first),
        last_server_time: Some(last),
        kill_markers,
        transient_notices,
        console: raw_console,
        scoreboards,
        wallrun_camera_yaws,
    };

    Ok((index, DemoMetadata {
        size_bytes,
        source,
        protocol: 26,
        fs_game,
        gametype,
        server_name,
        duration_ms,
        snapshot_count,
        average_snapshot_rate,
        recorded_client_num,
        recorded_player_name,
        maps,
        players,
        rounds,
        duels,
        console,
        kill_count,
        referenced_assets,
    }))
}

#[cfg(test)]
mod wallrun_camera_index_tests {
    use super::*;

    #[test]
    fn indexed_wallrun_angles_are_seek_order_independent() {
        let anim = jka_assets::animation::animation_index("BOTH_FORCEWALLRUNFLIP_START").unwrap() as i32;
        let index = DemoIndex {
            wallrun_camera_yaws: vec![
                DemoWallrunYawSample { time_ms: 100, client: 3, anim, yaws: [359.0, 359.0, 359.0] },
                DemoWallrunYawSample { time_ms: 150, client: 3, anim, yaws: [359.0, 363.0, 359.0] },
            ],
            ..Default::default()
        };
        assert!((index.wallrun_camera_yaw(125.0, anim, 3, 2).unwrap() - 361.0).abs() < 0.01);
        assert_eq!(index.wallrun_camera_yaw(150.0, anim, 3, 2), Some(363.0));
        assert_eq!(index.wallrun_camera_yaw(125.0, anim, 4, 2), None);
        assert_eq!(index.wallrun_camera_yaw(125.0, 0, 3, 2), None);
        assert_eq!(index.wallrun_camera_yaw(125.0, anim, 3, 0), None);
        assert_eq!(index.wallrun_camera_yaw(125.0, anim, 3, 1), Some(359.0));
        // A later query must not affect another editor seek to the same time.
        assert_eq!(index.wallrun_camera_yaw(125.0, anim, 3, 2), Some(361.0));
    }
}

#[cfg(test)]
mod profile_catalog_tests {
    use super::*;

    fn values(names: &[&str]) -> Vec<String> {
        profile_model_entries(names.iter().copied())
            .into_iter()
            .map(|entry| entry.value)
            .collect()
    }

    #[test]
    fn default_skin_with_icon_lists_bare_model() {
        let entries = profile_model_entries(
            ["models/players/foo/model.glm", "models/players/foo/model_default.skin", "models/players/foo/icon_default.jpg"]
                .into_iter(),
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].value, "foo");
        assert_eq!(entries[0].model_name, "foo");
        assert_eq!(entries[0].skin_name, "default");
    }

    #[test]
    fn modular_jka_skins_preserve_part_names() {
        let skins = values(&[
            "models/players/jedi_hm/head_a1.skin", "models/players/jedi_hm/icon_head_a1.jpg",
            "models/players/jedi_hm/torso_d1.skin", "models/players/jedi_hm/icon_torso_d1.jpg",
            "models/players/jedi_hm/lower_a1.skin", "models/players/jedi_hm/icon_lower_a1.jpg",
        ]);
        assert_eq!(skins, ["jedi_hm/head_a1", "jedi_hm/lower_a1", "jedi_hm/torso_d1"]);
    }

    #[test]
    fn source_descriptor_shows_unavailable_entry() {
        let entries = profile_model_entries(["models/players/hev_mk2/source_model.json"].into_iter());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].model_name, "hev_mk2");
        assert!(entries[0].source_model);
    }

    #[test]
    fn custom_skin_with_icon_lists_model_slash_skin() {
        assert_eq!(
            values(&["models/players/foo/model_black.skin", "models/players/foo/icon_black.jpg"]),
            ["foo/black"]
        );
    }

    #[test]
    fn skin_without_icon_uses_taystjk_fallback() {
        // UI_BuildQ3Model_List permits true model_*.skin files when the
        // optional portrait is absent and bIsSkinFile accepts the directory.
        assert_eq!(values(&[
            "models/players/foo/model.glm", "models/players/foo/model_secret.skin",
        ]), ["foo/secret"]);
        assert_eq!(values(&[
            "models/players/foo/model_secret.skin", "models/players/foo/icon_default.jpg",
        ]), ["foo/secret"]);
    }

    #[test]
    fn red_and_blue_icons_with_skins_stay_available_for_team_tabs() {
        assert_eq!(
            values(&[
                "models/players/foo/model_red.skin",
                "models/players/foo/icon_red.jpg",
                "models/players/foo/model_blue.skin",
                "models/players/foo/icon_blue.tga",
            ]),
            ["foo/blue", "foo/red"]
        );
    }

    #[test]
    fn no_glm_or_humanoid_requirement() {
        assert_eq!(
            values(&["models/players/foo/model_default.skin", "models/players/foo/icon_default.png"]),
            ["foo"]
        );
    }

    #[test]
    fn duplicate_icon_formats_and_split_skins_are_one_entry() {
        assert_eq!(
            values(&[
                "models/players/foo/model_default.skin",
                "models/players/foo/head_default.skin",
                "models/players/foo/icon_default.jpg",
                "models/players/foo/icon_default.png",
            ]),
            ["foo"]
        );
    }

    #[test]
    fn skin_name_is_everything_after_first_underscore() {
        assert_eq!(
            values(&["models/players/foo/npc_dark_hood.skin", "models/players/foo/icon_dark_hood.jpg"]),
            ["foo/dark_hood"]
        );
    }

    #[test]
    fn ignores_nested_folders_and_unsupported_icon_formats() {
        // Unsupported icon types do not block a valid skin fallback.
        assert_eq!(values(&[
            "models/players/custom/foo/model_default.skin",
            "models/players/custom/foo/icon_default.jpg",
            "models/players/bar/model_default.skin",
            "models/players/bar/icon_default.bmp",
        ]), ["bar"]);
    }

    #[test]
    fn taystjk_skin_fallback_guard_matches_b_is_skin_file() {
        assert_eq!(values(&[
            "models/players/foo/model_default.skin",
            "models/players/foo/model_rgb2.skin",
            "models/players/foo/model_red.skin",
            "models/players/foo/model_blue.skin",
            "models/players/foo/model_menu_test.skin",
            "models/players/foo/model_fpls_gloves.skin",
            "models/players/mutant_rancor/model_rgb.skin",
            "models/players/default_test/model_rgb.skin",
            "models/players/r5d2_pro/model_default.skin",
            "models/players/animated/animation.cfg",
            "models/players/animated/model_rgb.skin",
            "models/players/animated/icon_rgb.jpg",
            "models/players/other/npc_red.skin",
        ]), ["animated/rgb", "foo/blue", "foo", "foo/red", "foo/rgb2"]);
    }

    #[test]
    fn catalog_is_not_capped_at_openjk_array_size() {
        let names = (0..3000)
            .flat_map(|i| {
                [
                    format!("models/players/m{i}/model_default.skin"),
                    format!("models/players/m{i}/icon_default.jpg"),
                ]
            })
            .collect::<Vec<_>>();
        assert_eq!(profile_model_entries(names.iter().map(String::as_str)).len(), 3000);
    }
}

#[cfg(test)]
mod profile_rgb_catalog_tests {
    use super::{profile_is_rgb_skin, profile_model_entries, profile_skin_category};

    #[test]
    fn taystjk_rgb_model_category() {
        assert!(profile_is_rgb_skin("any", "rgb"));
        assert!(profile_is_rgb_skin("any", "rgb2"));
        assert!(profile_is_rgb_skin("any", "RGB_green"));
        assert!(profile_is_rgb_skin("trandoshan", "sp"));
        assert!(profile_is_rgb_skin("Weequay", "SP"));
        for (model, skin) in [
            ("any", "sp"), ("luke", "default"), ("any", "red"),
            ("any", "blue"), ("any", "head_a1"),
        ] {
            assert!(!profile_is_rgb_skin(model, skin), "{model}/{skin}");
        }
    }

    #[test]
    fn studio_skin_categories_match_taystjk_selected_team_head() {
        for (model, skin, expected) in [
            ("luke", "default", 0), ("luke", "custom", 0),
            ("luke", "sp", 0), ("luke", "red_alt", 0),
            ("luke", "red", 1), ("luke", "BLUE", 2),
            ("luke", "rgb", 3), ("luke", "RGB_green", 3),
            ("trandoshan", "sp", 3), ("weequay", "sp", 3),
        ] {
            assert_eq!(profile_skin_category(model, skin), expected, "{model}/{skin}");
        }
    }

    #[test]
    fn rgb_skins_without_portraits_follow_taystjk_all_skins_fallback() {
        let names = [
            "models/players/test/model_default.skin",
            "models/players/test/icon_default.png",
            "models/players/test/model_rgb.skin",
            "models/players/test/model_rgbalt.skin",
            "models/players/test/model_hidden.skin",
            "models/players/weequay/model_sp.skin",
        ];
        let catalog = profile_model_entries(names.into_iter());
        let skins: Vec<&str> = catalog.iter().map(|entry| entry.value.as_str()).collect();
        assert!(skins.contains(&"test"));
        assert!(skins.contains(&"test/rgb"));
        assert!(skins.contains(&"test/rgbalt"));
        assert!(skins.contains(&"weequay/sp"));
        assert!(skins.contains(&"test/hidden"));
    }
}

#[cfg(test)]
mod demo_referenced_asset_tests {
    use super::*;

    #[test]
    fn player_references_use_wire_model_and_saber_keys() {
        let mut models = BTreeSet::new();
        let mut sabers = BTreeSet::new();
        record_player_asset_refs(br"\n\Tester\model\jedi/blue\st\single_1\st2\single_2", &mut models, &mut sabers);
        assert!(models.contains("jedi/blue"));
        assert!(sabers.contains("single_1"));
        assert!(sabers.contains("single_2"));
        // Empty and unset st slots must not masquerade as required files.
        record_player_asset_refs(br"\n\Tester\model\kyle/default\st\none", &mut models, &mut sabers);
        assert!(!sabers.contains("none"));
    }

    #[test]
    fn model_configstrings_separate_named_sabers_from_qpaths() {
        let mut models = BTreeSet::new();
        let mut sabers = BTreeSet::new();
        record_model_asset_ref(b"models/players/wampa/model.glm*default", &mut models, &mut sabers);
        record_model_asset_ref(b"@desann", &mut models, &mut sabers);
        record_model_asset_ref(b"*1", &mut models, &mut sabers);
        assert!(models.contains("models/players/wampa/model.glm*default"));
        assert!(!models.contains("*1"));
        assert!(sabers.contains("desann"));
    }
}
