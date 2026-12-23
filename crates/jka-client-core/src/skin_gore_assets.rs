//! SkinGore texture set shared by the renderer (reads) and cgame (loads).
use std::sync::Arc;

/// Original Unity SkinGoreBase material, loaded once from the JKA virtual
/// filesystem (including PK3 archives) when Enhanced is first used. The
/// three wound maps come from the SkinGore PK3. The original detail map is
/// bundled to work with older packages that shipped the alternate noise map.
#[derive(Clone)]
pub struct SkinGoreAssets {
    pub albedo: Arc<crate::materials::TextureData>,
    pub normal: Arc<crate::materials::TextureData>,
    pub metallic: Arc<crate::materials::TextureData>,
    pub detail: Arc<crate::materials::TextureData>,
}
const ASSET_ROOT: &str = "textures/japro";
static ASSETS: std::sync::OnceLock<Option<SkinGoreAssets>> = std::sync::OnceLock::new();

fn decode(assets: &mut jka_assets::pk3::AssetSearchPath, name: &str, srgb: bool)
    -> Option<Arc<crate::materials::TextureData>>
{
    let qpath = format!("{ASSET_ROOT}/{name}");
    let file = match assets.read(&qpath, 16 * 1024 * 1024) {
        Ok(Some(file)) => file,
        Ok(None) => {
            eprintln!("[SKINGORE] missing {qpath}; install the SkinGore PK3 in GameData/base");
            return None;
        }
        Err(error) => {
            eprintln!("[SKINGORE] could not read {qpath}: {error}");
            return None;
        }
    };
    decode_texture(qpath, &file.bytes, srgb)
}

/// Like `decode`, but a missing file is silent (caller has a fallback).
fn decode_quiet(assets: &mut jka_assets::pk3::AssetSearchPath, name: &str, srgb: bool)
    -> Option<Arc<crate::materials::TextureData>>
{
    let qpath = format!("{ASSET_ROOT}/{name}");
    let file = assets.read(&qpath, 16 * 1024 * 1024).ok()??;
    decode_texture(qpath, &file.bytes, srgb)
}

fn decode_texture(label: String, bytes: &[u8], srgb: bool)
    -> Option<Arc<crate::materials::TextureData>>
{
    let image = match image::load_from_memory(bytes) {
        Ok(image) => image.to_rgba8(),
        Err(error) => {
            eprintln!("[SKINGORE] could not decode {label}: {error}");
            return None;
        }
    };
    let (width, height) = image.dimensions();
    let (rgba, mip_level_count) = crate::materials::build_mip_chain(width, height, image.into_raw());
    Some(Arc::new(crate::materials::TextureData {
        label,
        source: None, width, height, rgba: rgba.into(),
        rgba16f: None, mip_level_count, clamp: false, srgb,
    }))
}
/// Called on the cgame thread; PK3 lookup is lazy and cached. A failed lookup
/// is also cached for this process, so missing archives do not trigger VFS
/// reads on every rendered frame.
pub fn ensure_assets(search: &mut jka_assets::pk3::AssetSearchPath)
    -> Option<&'static SkinGoreAssets>
{
    ASSETS.get_or_init(|| Some(SkinGoreAssets {
        albedo: decode(search, "GoreTileAlbedo.png", true)?,
        normal: decode(search, "GoreTileNormal.png", false)?,
        // Match the Unity importer: the metallic red channel is sRGB, and
        // the smoothness alpha channel is read linearly from the same image.
        metallic: decode(search, "GoreTileSmoothness.png", true)?,
        // Prefer the PK3's detail map; fall back to the bundled original.
        detail: decode_quiet(search, "GoreDetailNoise.png", true)
            .or_else(|| decode_texture(
                format!("{ASSET_ROOT}/GoreDetailNoise.png"),
                include_bytes!("cgame/skin_gore/detailNoise.jpg"),
                true,
            ))?,
    })).as_ref()
}
/// Renderer thread only accesses images already loaded on the cgame thread.
pub fn assets() -> Option<&'static SkinGoreAssets> {
    ASSETS.get().and_then(Option::as_ref)
}
