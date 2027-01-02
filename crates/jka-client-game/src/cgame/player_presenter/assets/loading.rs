//! Assets loading.
use jka_assets::{
    animation::parse_animation_cfg,
    animevents::parse_animation_events,
};

use crate::cgame::player_presenter::source_player::{
    self, build_source_player_model, source_descriptor_qpath,
};
use crate::cgame::player_presenter::{
    asset_jobs, build_lod_gpu_meshes, BodyBake, BodyFolds, materials, openjk_default_gla, parse_gla,
    static_model_key, AlphaGen, Arc, AssetPriority, AssetRegistry, AssetSearchPath,
    AssetSource, AssetState,BTreeMap, DynamicModelAlphaMode, GlaAnimation, HashMap, JiggleProfile, JiggleRemeshTuning,
    Mutex, OnceLock, PlayerModelAsset, PlayerPresenter, PlayerSurfaceAsset, Requested,
    ResolvedMaterial, ResolvedStage, RgbGen, SaberDefinition, SaberModelAsset, Shader,
    SurfaceOverlay, TcGen, TcMod, TextureData, Textures, Vec3, Wave, WaveFunc, ASSET_PENDING,
    MAX_GLA_BYTES, MAX_GLM_BYTES, MAX_SKIN_BYTES, OPENJK_DEFAULT_GLA_NAME,
};
use crate::ui::settings::video::RemoteBodyCustomization;

/// OpenJK Ghoul2 `RenderSurfaces` checks skin entries in file order and uses
/// the first matching shader. `collect::<HashMap<_, _>>()` instead kept the
/// last entry, changing the meaning of duplicate JKA-normalized names.
fn skin_first_match_map(skin: Vec<jka_assets::skin::SkinSurface>) -> HashMap<String, String> {
    let mut shaders = HashMap::with_capacity(skin.len());
    for surface in skin {
        shaders.entry(surface.name.to_ascii_lowercase()).or_insert(surface.shader);
    }
    shaders
}

#[cfg(test)]
#[test]
fn jk2_skin_first_match_matches_ghoul2_renderer_order() {
    let bytes = b"head,head01\nhead_off,head02\nhead_face_off,face02\nhead_face,face01\n";
    let jk2 = skin_first_match_map(jka_assets::skin::parse_skin_jk2(bytes).unwrap());
    assert_eq!(jk2.get("head").unwrap(), "head01");
    assert_eq!(jk2.get("head_off").unwrap(), "head02");
    assert_eq!(jk2.get("head_face").unwrap(), "face01");
    assert_eq!(jk2.get("head_face_off").unwrap(), "face02");
    let jka = skin_first_match_map(jka_assets::skin::parse_skin(bytes).unwrap());
    assert_eq!(jka.get("head").unwrap(), "head01");
    assert_eq!(jka.get("head_face").unwrap(), "face02");
    let duplicate = skin_first_match_map(jka_assets::skin::parse_skin_jk2(b"HEAD,*off\nhead,head02\n").unwrap());
    assert_eq!(duplicate.get("head").unwrap(), "*off");
}

#[cfg(test)]
#[test]
fn jk2_skin_worker_keeps_nonpure_game_context_across_session_changes() {
    use jka_assets::pk3::{configure_filesystem_roots, FilesystemRoots};
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("djk-jk2-skin-{}-{unique}", std::process::id()));
    let base = root.join("base");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("jedi.skin"), b"head,head01\nhead_off,head02\nhead_face_off,face02\nhead_face,face01\n").unwrap();
    for version in [None, Some(2), Some(4)] {
        configure_filesystem_roots(&base, FilesystemRoots {
            active_jk2: version, jk2cdpath: Some(root.clone()), ..Default::default()
        });
        let mut assets = AssetSearchPath::open_game(&base, None).unwrap();
        assert!(assets.jk2_pure_policy().is_none());
        assets.set_allow_asset_overrides(false);
        let source = AssetSource::from_search_path(&assets);
        // The worker may start after a disconnect changed the global policy.
        configure_filesystem_roots(&base, FilesystemRoots::default());
        let map = std::thread::spawn(move || {
            asset_jobs::with_worker_vfs(&source, |vfs| {
                assert_eq!(vfs.jk2_version(), version);
                assert!(!vfs.asset_overrides_allowed());
                let shared = ModelLoadShared::new(Arc::new(BTreeMap::new()), Default::default());
                let mut worker = WorkerModelSource { vfs, shared: &shared };
                skin_first_match_map(worker.load_skin("jedi.skin").unwrap())
            }).unwrap()
        }).join().unwrap();
        assert_eq!(map["head"], "head01");
        assert_eq!(map["head_face"], if version.is_some() { "face01" } else { "face02" });
        assert_eq!(map.get("head_off").map(String::as_str), version.map(|_| "head02"));
    }
    std::fs::remove_file(base.join("jedi.skin")).unwrap();
    std::fs::remove_dir(&base).unwrap();
    std::fs::remove_dir(&root).unwrap();
}

/// NPC topology is authored by the server-selected GLM, never by local
/// Profile sliders. Shared by both the synchronous and worker load paths.
fn npc_remesh_tuning() -> JiggleRemeshTuning {
    JiggleRemeshTuning::default()
}

#[cfg(test)]
#[test]
fn npc_remesh_tuning_is_neutral() {
    let user_tuning = JiggleRemeshTuning { breast_size: 2.0, glute_size: 3.0, ..Default::default() };
    assert_ne!(user_tuning, npc_remesh_tuning());
    assert_eq!(npc_remesh_tuning(), JiggleRemeshTuning::default());
}

pub(in crate::cgame::player_presenter) enum ModelLookup {
    Ready(Arc<PlayerModelAsset>),
    Pending,
    Failed(String),
    Missing,
}

pub(in crate::cgame::player_presenter) enum ModelResolution {
    /// The requested model (or its terminal OpenJK fallback) is available.
    Ready(Arc<PlayerModelAsset>),
    /// Requested model still loading; this resident fallback body stands in.
    Provisional(Arc<PlayerModelAsset>),
    /// Nothing usable yet; the request is in flight.
    Loading,
    Failed(String),
}

/// Everything a Ghoul2 model registration needs from the outside world. The
/// synchronous path and the asset workers implement this differently, but
/// share exactly the same OpenJK registration logic in `build_*`.
pub(in crate::cgame::player_presenter) trait ModelSource {
    fn is_jk2(&self) -> bool;
    fn read_model(&mut self, qpath: &str) -> Result<Vec<u8>, String>;
    fn read_optional(&mut self, qpath: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, String>;
    fn load_gla(&mut self, qpath: &str) -> Result<Arc<GlaAnimation>, String>;
    fn load_skin(&mut self, qpath: &str) -> Result<Vec<jka_assets::skin::SkinSurface>, String>;
    fn resolve_material(&mut self, shader_name: &str) -> ResolvedMaterial;
}

/// Original behavior: reads and decodes on the calling thread, sharing the
/// presenter's texture cache.
pub(in crate::cgame::player_presenter) struct SyncModelSource<'a> {
    pub(in crate::cgame::player_presenter) presenter: &'a mut PlayerPresenter,
}

impl ModelSource for SyncModelSource<'_> {
    fn is_jk2(&self) -> bool {
        self.presenter.assets.jk2_version().is_some()
    }

    fn read_model(&mut self, qpath: &str) -> Result<Vec<u8>, String> {
        Ok(self
            .presenter
            .assets
            .read(qpath, MAX_GLM_BYTES)
            .map_err(|error| format!("{qpath}: {error}"))?
            .ok_or_else(|| format!("missing {qpath}"))?
            .bytes)
    }

    fn read_optional(&mut self, qpath: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, String> {
        self.presenter
            .assets
            .read(qpath, max_bytes)
            .map_err(|error| format!("{qpath}: {error}"))
            .map(|asset| asset.map(|asset| asset.bytes))
    }

    fn load_gla(&mut self, qpath: &str) -> Result<Arc<GlaAnimation>, String> {
        self.presenter.load_glm_animation(qpath)
    }

    fn load_skin(&mut self, qpath: &str) -> Result<Vec<jka_assets::skin::SkinSurface>, String> {
        self.presenter.load_skin_qpath(qpath)
    }

    fn resolve_material(&mut self, shader_name: &str) -> ResolvedMaterial {
        self.presenter.resolve_surface_material(shader_name)
    }
}

/// Worker-side caches shared by every asset job of one presenter. Per-key
/// `OnceLock`s make concurrent jobs that need the same GLA or texture wait for
/// one decode instead of repeating it (all humanoid players share one GLA).
pub(in crate::cgame::player_presenter) struct ModelLoadShared {
    pub(in crate::cgame::player_presenter) shaders: Arc<BTreeMap<String, Shader>>,
    pub(in crate::cgame::player_presenter) shader_remaps: crate::scene::ShaderRemapState,
    pub(in crate::cgame::player_presenter) glas:
        Mutex<HashMap<String, Arc<OnceLock<Result<Arc<GlaAnimation>, String>>>>>,
    pub(in crate::cgame::player_presenter) textures:
        Mutex<HashMap<(String, bool), Arc<OnceLock<Option<Arc<TextureData>>>>>>,
}

impl ModelLoadShared {
    pub(in crate::cgame::player_presenter) fn new(
        shaders: Arc<BTreeMap<String, Shader>>,
        shader_remaps: crate::scene::ShaderRemapState,
    ) -> Self {
        Self {
            shaders,
            shader_remaps,
            glas: Mutex::new(HashMap::new()),
            textures: Mutex::new(HashMap::new()),
        }
    }
}

pub(in crate::cgame::player_presenter) struct WorkerModelSource<'a> {
    pub(in crate::cgame::player_presenter) vfs: &'a mut AssetSearchPath,
    pub(in crate::cgame::player_presenter) shared: &'a ModelLoadShared,
}

impl ModelSource for WorkerModelSource<'_> {
    fn is_jk2(&self) -> bool {
        self.vfs.jk2_version().is_some()
    }

    fn read_model(&mut self, qpath: &str) -> Result<Vec<u8>, String> {
        Ok(self
            .vfs
            .read(qpath, MAX_GLM_BYTES)
            .map_err(|error| format!("{qpath}: {error}"))?
            .ok_or_else(|| format!("missing {qpath}"))?
            .bytes)
    }

    fn read_optional(&mut self, qpath: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, String> {
        self.vfs
            .read(qpath, max_bytes)
            .map_err(|error| format!("{qpath}: {error}"))
            .map(|asset| asset.map(|asset| asset.bytes))
    }

    fn load_gla(&mut self, qpath: &str) -> Result<Arc<GlaAnimation>, String> {
        let cell = {
            let mut glas = self
                .shared
                .glas
                .lock()
                .map_err(|_| "GLA cache poisoned".to_owned())?;
            Arc::clone(glas.entry(qpath.to_ascii_lowercase()).or_default())
        };
        let vfs = &mut *self.vfs;
        cell.get_or_init(|| {
            if qpath.eq_ignore_ascii_case(OPENJK_DEFAULT_GLA_NAME) {
                return openjk_default_gla().map(Arc::new);
            }
            let bytes = vfs
                .read(qpath, MAX_GLA_BYTES)
                .map_err(|error| format!("{qpath}: {error}"))?
                .ok_or_else(|| format!("missing {qpath}"))?
                .bytes;
            parse_gla(&bytes).map(Arc::new)
        })
        .clone()
    }

    fn load_skin(&mut self, qpath: &str) -> Result<Vec<jka_assets::skin::SkinSurface>, String> {
        let vfs = &mut *self.vfs;
        let jk2 = vfs.jk2_version().is_some();
        jka_assets::skin::load_skin_with_mode(qpath, |name| {
            vfs.read(name, MAX_SKIN_BYTES)
                .map_err(|error| error.to_string())
                .map(|asset| asset.map(|asset| asset.bytes))
        }, jk2)
    }

    fn resolve_material(&mut self, shader_name: &str) -> ResolvedMaterial {
        let shared = self.shared;
        let effective = shared.shader_remaps.effective_name(shader_name);
        let layers = material_layers(&shared.shaders, effective.as_ref());
        let shader_time_offset = shared.shader_remaps.time_offset_for(effective.as_ref());
        let shader_clamp_time = jka_assets::shader::find_shader(&shared.shaders, effective.as_ref()).and_then(|shader| shader.clamp_time);
        let (mut texture, mut alpha_mode) = self.load_stage(&layers.base);
        let animation = resolve_stage_animation(layers.base.animation, |image| {
            self.load_stage(&StageMaterial { image, animation: None, ..layers.base }).0
        });
        let overlay = layers.overlay.as_ref().map(|stage| {
            let (texture, alpha_mode) = self.load_stage(stage);
            let animation = resolve_stage_animation(stage.animation, |image| {
                self.load_stage(&StageMaterial { image, animation: None, ..*stage }).0
            });
            SurfaceOverlay {
                texture,
                animation,
                alpha_mode,
                authored_glow: stage.authored_glow,
            }
        });
        let stages = layers
            .stages
            .iter()
            .map(|&(stage, mode)| resolve_model_stage(stage, mode, |material| self.load_stage(material)))
            .collect::<Vec<_>>();
        if let Some(first) = stages.first() {
            texture = first.texture.clone();
            alpha_mode = first.alpha_mode;
        }
        ResolvedMaterial {
            texture,
            animation,
            alpha_mode,
            entity_tint: layers.entity_tint,
            overlay,
            stages,
            two_sided: layers.two_sided,
            no_passes: layers.no_passes,
            authored_glow: layers.base.authored_glow,
            shader_time_offset,
            shader_clamp_time,
        }
    }
}

impl WorkerModelSource<'_> {
    pub(in crate::cgame::player_presenter) fn load_stage(
        &mut self,
        stage: &StageMaterial<'_>,
    ) -> (Option<Arc<TextureData>>, DynamicModelAlphaMode) {
        let (image_name, clamp, alpha_mode) = (stage.image, stage.clamp, stage.alpha_mode);
        if image_name.eq_ignore_ascii_case("$whiteimage") {
            return (None, alpha_mode);
        }
        let path = image_name.replace('\\', "/").to_ascii_lowercase();
        let cell = {
            let Ok(mut textures) = self.shared.textures.lock() else {
                return (None, alpha_mode);
            };
            Arc::clone(textures.entry((path.clone(), clamp)).or_default())
        };
        let vfs = &mut *self.vfs;
        let texture = cell
            .get_or_init(|| {
                // A scratch `Textures` reuses the exact decode/extension/
                // stock-override logic of the synchronous loader.
                let mut textures = Textures::new();
                let texture = textures
                    .load(vfs, &path, clamp)
                    .map(|index| Arc::new(textures.images.swap_remove(index)));
                if texture.is_none() {
                    if let Some(warning) = textures.warnings.last() {
                        rverbose!(1, "PLAYER TEXTURE WARNING: {warning}");
                    }
                }
                texture
            })
            .clone();
        (texture, alpha_mode)
    }
}

/// Resolve authored base and animation frames in their original order; the
/// loader retains its own cache, missing-image policy and ownership.
fn resolve_model_stage(
    stage: &jka_assets::shader::Stage,
    mode: DynamicModelAlphaMode,
    mut load: impl FnMut(&StageMaterial<'_>) -> (Option<Arc<TextureData>>, DynamicModelAlphaMode),
) -> ResolvedStage {
    let (texture, _) = load(&StageMaterial {
        image: stage.image.as_str(),
        animation: stage.animation.as_ref(),
        clamp: stage.clamp,
        alpha_mode: mode,
        authored_glow: stage.glow,
    });
    let mut resolved = resolved_stage(stage, mode, texture);
    resolved.animation = resolve_stage_animation(stage.animation.as_ref(), |image| {
        load(&StageMaterial { image, animation: None,
            clamp: stage.clamp, alpha_mode: mode, authored_glow: stage.glow }).0
    });
    resolved
}

/// Load every frame on the model-load path, never from the render thread.
/// Missing frames use the normal missing-image fallback without blocking FX.
fn resolve_stage_animation(
    animation: Option<&jka_assets::shader::ImageAnimation>,
    mut load: impl FnMut(&str) -> Option<Arc<TextureData>>,
) -> Option<super::types::ResolvedAnimation> {
    let animation = animation?;
    Some(super::types::ResolvedAnimation {
        fps: animation.fps,
        textures: animation.frames.iter().map(|image| load(image)).collect(),
        one_shot: animation.one_shot,
    })
}

/// id Tech 3's periodic `base + func(phase + time*frequency) * amplitude`
/// (`RB_CalcWaveColorSingle`/`RB_CalcWaveAlphaSingle`), with the same tables
/// as FX and world stages (TaystJK `R_Init`; `Noise` is approximated).
pub(in crate::cgame::player_presenter) fn wave_value(wave: Wave, time: f32) -> f32 {
    use crate::fx::draw::{fx_wave, fx_wave_phase};
    wave.base + fx_wave(wave.func, fx_wave_phase(wave, time)) * wave.amplitude
}

#[cfg(test)]
mod wave_table_tests {
    use super::{wave_value, Wave, WaveFunc};

    #[test]
    fn stage_waves_use_the_engine_tables() {
        let at = |func, phase| wave_value(Wave { func, base: 0.0, amplitude: 1.0, phase, frequency: 1.0 }, 0.0);
        assert_eq!([0.0, 0.25, 0.5, 0.75].map(|t| at(WaveFunc::Triangle, t)), [0.0, 1.0, 0.0, -1.0]);
        assert_eq!([0.0, 0.25, 0.75].map(|t| at(WaveFunc::Sawtooth, t)), [0.0, 0.25, 0.75]);
        assert_eq!([0.0, 0.25, 0.75].map(|t| at(WaveFunc::InverseSawtooth, t)), [1.0, 0.75, 0.25]);
        assert!((0..20).any(|i| at(WaveFunc::Noise, i as f32 * 0.3).abs() > 0.1));
    }
}

/// One shader stage as a player/Ghoul2 surface draws it.
#[derive(Clone, Copy)]
pub(in crate::cgame::player_presenter) struct StageMaterial<'a> {
    pub(in crate::cgame::player_presenter) image: &'a str,
    pub(in crate::cgame::player_presenter) animation: Option<&'a jka_assets::shader::ImageAnimation>,
    pub(in crate::cgame::player_presenter) clamp: bool,
    pub(in crate::cgame::player_presenter) alpha_mode: DynamicModelAlphaMode,
    pub(in crate::cgame::player_presenter) authored_glow: bool,
}

pub(in crate::cgame::player_presenter) struct MaterialLayers<'a> {
    pub(in crate::cgame::player_presenter) base: StageMaterial<'a>,
    pub(in crate::cgame::player_presenter) entity_tint: bool,
    pub(in crate::cgame::player_presenter) overlay: Option<StageMaterial<'a>>,
    /// Every drawable stage of a blended multi-stage shader, in order.
    pub(in crate::cgame::player_presenter) stages:
        Vec<(&'a jka_assets::shader::Stage, DynamicModelAlphaMode)>,
    pub(in crate::cgame::player_presenter) two_sided: bool,
    /// The shader exists but has no stages, so it draws nothing.
    pub(in crate::cgame::player_presenter) no_passes: bool,
}

/// Preserve an authored depth mask on alpha-blended Ghoul2 shader stages.
/// TaystJK's `ParseStage` sets GLS_DEPTHMASK_TRUE independently of blendFunc;
/// FinishShader then schedules a blended depth writer in SS_SEE_THROUGH.
/// Stage lighting is independent of the blend equation: `lightingDiffuse`
/// must use the light-grid path, not the unlit FX blend path.
fn blended_alpha_mode(stage: &jka_assets::shader::Stage) -> DynamicModelAlphaMode {
    let lit = matches!(stage.rgb_gen, RgbGen::LightingDiffuse | RgbGen::LightingDiffuseEntity);
    match (stage.depth_write, lit) {
        (true, true) => DynamicModelAlphaMode::BlendDepthWrite,
        (true, false) => DynamicModelAlphaMode::BlendUnlitDepthWrite,
        (false, true) => DynamicModelAlphaMode::Blend,
        (false, false) => DynamicModelAlphaMode::BlendUnlit,
    }
}

/// The pass mode of one stage of a blended player shader, or `None` when this
/// path cannot draw it.  Preserve TaystJK's framebuffer-dependent blend stages
/// (filter/modulate/darken) in their authored order; silently dropping these
/// changes the appearance of the remaining passes.  `tcGen environment` is
/// drawn. Masked blending uses the GE128 threshold with source alpha.
pub(in crate::cgame::player_presenter) fn blended_stage_mode(
    stage: &jka_assets::shader::Stage,
    allow_opaque: bool,
) -> Option<DynamicModelAlphaMode> {
    use crate::fx::draw::FxBlend;
    if stage.image.is_empty()
        || (stage.image.starts_with('$') && !stage.image.eq_ignore_ascii_case("$whiteimage"))
        || stage.entity_rgb
        || !matches!(stage.tc_gen, TcGen::Base | TcGen::Environment)
    {
        return None;
    }
    let alpha_test = stage.alpha_test.trim();
    let blend = FxBlend::from_blend_func(&stage.blend);
    if !alpha_test.is_empty() && blend != FxBlend::Alpha {
        return None;
    }
    match blend {
        FxBlend::Opaque => allow_opaque.then_some(DynamicModelAlphaMode::Opaque),
        FxBlend::Add => Some(DynamicModelAlphaMode::AdditiveOne),
        FxBlend::AddAlpha => Some(DynamicModelAlphaMode::Additive),
        FxBlend::Modulate => Some(DynamicModelAlphaMode::Modulate),
        FxBlend::DstColorAdd => Some(DynamicModelAlphaMode::DstColorAdd),
        FxBlend::Modulate2x => Some(DynamicModelAlphaMode::Modulate2x),
        FxBlend::Darken => Some(DynamicModelAlphaMode::Darken),
        // Model-stage path does not yet have an exact screen pipeline; do not
        // misrepresent the authored operation as regular alpha blending.
        FxBlend::Screen => None,
        FxBlend::Alpha => {
            let blend = stage
                .blend
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            if blend != "gl_src_alpha gl_one_minus_src_alpha" && blend != "blend" {
                return None;
            }
            if alpha_test.is_empty() {
                return Some(blended_alpha_mode(stage));
            }
            (alpha_test.eq_ignore_ascii_case("ge128")
                && !stage.depth_write
                && !stage.depth_equal
                && blended_alpha_mode(stage) == DynamicModelAlphaMode::Blend)
                .then_some(DynamicModelAlphaMode::StageMaskBlend)
        }
    }
}

/// Stage list for the glow/sparkle shaders of custom player models: a shader
/// whose primary stage is blended and has subsequent compositing stages, or
/// whose primary stage is a plain opaque one (ShadowTink's
/// dark `rgbGen const` body, an eye with a `glow` map) with further drawable
/// stages on top. Alpha-tested primaries keep the single-stage path.
pub(in crate::cgame::player_presenter) fn blended_stages<'a>(
    shader: &'a Shader,
    primary: &jka_assets::shader::Stage,
) -> Vec<(&'a jka_assets::shader::Stage, DynamicModelAlphaMode)> {
    use crate::fx::draw::FxBlend;
    if primary.entity_rgb || !primary.alpha_test.trim().is_empty() {
        return Vec::new();
    }
    let opaque_primary = FxBlend::from_blend_func(&primary.blend) == FxBlend::Opaque;
    let mut stages = Vec::new();
    // Keep GE128 overlays in the same compositing pass as the additive stages
    // underneath. The depth-writing primary is submitted before that pass.
    let mut masked_blend_supported = opaque_primary;
    for stage in &shader.stages {
        let is_primary = std::ptr::eq(stage, primary);
        let mode = blended_stage_mode(stage, opaque_primary && is_primary);
        if let Some(mode) = mode {
            if mode != DynamicModelAlphaMode::StageMaskBlend || masked_blend_supported {
                stages.push((stage, mode));
            }
        }
        masked_blend_supported &= matches!(mode,
            Some(DynamicModelAlphaMode::AdditiveOne | DynamicModelAlphaMode::DstColorAdd
                | DynamicModelAlphaMode::StageMaskBlend))
            || (is_primary && mode == Some(DynamicModelAlphaMode::Opaque));
    }
    keep_additive_stages_in_order(&mut stages);
    if opaque_primary {
        // The opaque base must itself be drawable, else the overlays would
        // replace it. A lone base without tcMods keeps the compact path.
        let base_drawn = stages
            .first()
            .is_some_and(|&(stage, _)| std::ptr::eq(stage, primary));
        return if base_drawn && (stages.len() > 1 || !primary.tc_mods.is_empty()) {
            stages
        } else {
            Vec::new()
        };
    }
    let additive = stages.iter().any(|(_, mode)| {
        matches!(
            mode,
            DynamicModelAlphaMode::AdditiveOne | DynamicModelAlphaMode::Additive
        )
    });
    // Do not silently discard single-stage alpha/wave semantics just because
    // there is no later additive pass. This is also how standalone
    // depth-writing translucent materials retain their explicit first pass.
    if (stages.len() > 1)
        || additive
        || primary.depth_write
        || matches!(primary.rgb_gen, RgbGen::Wave(_))
        || matches!(primary.alpha_gen, AlphaGen::Wave(_))
        || !primary.tc_mods.is_empty()
    {
        stages
    } else {
        Vec::new()
    }
}

/// TaystJK draws every stage of a shader in authored order. Our renderer
/// moves legacy-encoded modes (`renderer::models::legacy_blend::eligible`:
/// AdditiveOne, DstColorAdd, StageMaskBlend) into a separate encoded pass that
/// runs after the ordinary blended phase. A GL_ONE GL_ONE stage followed by a
/// linear-pass blended stage would then land on top instead of underneath
/// (e.g. [SJO]loda `torso_blue`: env add, then an opaque-alpha `blend` repaint
/// and a `filter` tint; the add must be painted over). Submit such an add
/// as the in-order `Additive` (SRC_ALPHA ONE) mode: identical for an image
/// without alpha, approximate for an alpha-channel image.
fn keep_additive_stages_in_order(stages: &mut [(&jka_assets::shader::Stage, DynamicModelAlphaMode)]) {
    use DynamicModelAlphaMode as Mode;
    let linear_blended = |mode: Mode| !matches!(mode,
        Mode::Opaque | Mode::Mask | Mode::BlendDepthWrite | Mode::BlendUnlitDepthWrite
            | Mode::AdditiveOne | Mode::DstColorAdd | Mode::StageMaskBlend | Mode::SightShellNoDepth);
    let Some(last_linear) = stages.iter().rposition(|&(_, mode)| linear_blended(mode)) else {
        return;
    };
    for (_, mode) in &mut stages[..last_linear] {
        if *mode == Mode::AdditiveOne {
            *mode = Mode::Additive;
        }
    }
}

pub(in crate::cgame::player_presenter) fn resolved_stage(
    stage: &jka_assets::shader::Stage,
    alpha_mode: DynamicModelAlphaMode,
    texture: Option<Arc<TextureData>>,
) -> ResolvedStage {
    let const_rgb = stage.rgb_gen == RgbGen::Const;
    ResolvedStage {
        texture,
        animation: None,
        alpha_mode,
        rgb: if const_rgb {
            stage.color.unwrap_or([1.0; 3])
        } else {
            [1.0; 3]
        },
        alpha: if stage.alpha_gen == AlphaGen::Const {
            stage.alpha.unwrap_or(1.0)
        } else {
            1.0
        },
        unlit: !matches!(stage.rgb_gen, RgbGen::LightingDiffuse | RgbGen::LightingDiffuseEntity),
        rgb_wave: match stage.rgb_gen {
            RgbGen::Wave(wave) => Some(wave),
            _ => None,
        },
        alpha_wave: match stage.alpha_gen {
            AlphaGen::Wave(wave) => Some(wave),
            _ => None,
        },
        specular_alpha: stage.alpha_gen == AlphaGen::LightingSpecular,
        tc_mods: stage.tc_mods.clone(),
        env_map: stage.tc_gen == TcGen::Environment,
        authored_glow: stage.glow,
    }
}

/// Entity frame and viewer for the per-draw terms of a stage.
pub(in crate::cgame::player_presenter) struct StageFrame {
    pub(in crate::cgame::player_presenter) axis: [[f32; 3]; 3],
    pub(in crate::cgame::player_presenter) origin: [f32; 3],
    pub(in crate::cgame::player_presenter) viewer: Option<[f32; 3]>,
}

impl StageFrame {
    /// q3's `RB_CalcSpecularAlpha` light: a fixed point in the entity's own
    /// frame, here in JKA world space, with the viewer.
    pub(in crate::cgame::player_presenter) fn specular_points(
        &self,
    ) -> Option<([f32; 3], [f32; 3])> {
        const LIGHT_LOCAL: [f32; 3] = [-960.0, 1980.0, 96.0];
        let viewer = self.viewer?;
        let light = std::array::from_fn(|i| {
            self.origin[i]
                + self.axis[0][i] * LIGHT_LOCAL[0]
                + self.axis[1][i] * LIGHT_LOCAL[1]
                + self.axis[2][i] * LIGHT_LOCAL[2]
        });
        Some((light, viewer))
    }
}

/// `RB_CalcSpecularAlpha` for one CPU-skinned vertex given in render space.
pub(in crate::cgame::player_presenter) fn specular_alpha(
    position: [f32; 3],
    normal: [f32; 3],
    light: [f32; 3],
    viewer: [f32; 3],
) -> f32 {
    // Render space is [x, z, -y] of JKA space.
    let to_jka = |v: [f32; 3]| Vec3::new(v[0], -v[2], v[1]);
    let position = to_jka(position);
    let normal = to_jka(normal).normalize_or_zero();
    let light_dir = (Vec3::from_array(light) - position).normalize_or_zero();
    let reflected = normal * (2.0 * normal.dot(light_dir)) - light_dir;
    let to_viewer = (Vec3::from_array(viewer) - position).normalize_or_zero();
    let l = reflected.dot(to_viewer);
    if l < 0.0 {
        0.0
    } else {
        (l * l * l * l).min(1.0)
    }
}

/// q3 `RB_CalcEnvironmentTexCoords` for one CPU-skinned vertex in render
/// space, with the viewer in JKA space (the GPU path's ghoul2_skin.wgsl twin).
pub(in crate::cgame::player_presenter) fn environment_uv(
    position: [f32; 3],
    normal: [f32; 3],
    viewer: [f32; 3],
) -> [f32; 2] {
    // Render space is [x, z, -y] of JKA space.
    let to_jka = |v: [f32; 3]| Vec3::new(v[0], -v[2], v[1]);
    let normal = to_jka(normal).normalize_or_zero();
    let to_viewer = (Vec3::from_array(viewer) - to_jka(position)).normalize_or_zero();
    let reflected = normal * (2.0 * normal.dot(to_viewer)) - to_viewer;
    [0.5 + reflected.y * 0.5, 0.5 - reflected.z * 0.5]
}

/// Compose id Tech 3 affine tcMods in authored order.  The 2x3 matrix
/// [m00,m01,m10,m11,tx,ty] maps [s,t] -> [m00*s+m10*t+tx,
/// m01*s+m11*t+ty]. Turbulence is position-dependent, not affine, and is
/// intentionally left for the per-vertex deformation implementation.
pub(in crate::cgame) fn stage_uv_affine(mods: &[TcMod], seconds: f32) -> [f32; 6] {
    let mut result = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    for tc_mod in mods {
        let op = match *tc_mod {
            TcMod::Scale(x, y) => [x, 0.0, 0.0, y, 0.0, 0.0],
            TcMod::Scroll(x, y) => {
                let (sx, sy) = (x * seconds, y * seconds);
                [1.0, 0.0, 0.0, 1.0, sx - sx.floor(), sy - sy.floor()]
            }
            TcMod::Transform(transform) => transform,
            TcMod::Rotate(degrees) => {
                // Same negative rotation sign and pivot (0.5,0.5) as
                // TaystJK RB_CalcRotateTexCoords.
                let (s, c) = (-degrees * seconds).to_radians().sin_cos();
                [c, s, -s, c, 0.5 - 0.5*c + 0.5*s, 0.5 - 0.5*s - 0.5*c]
            }
            TcMod::Stretch(wave) => {
                let phase = if matches!(wave.func, WaveFunc::Noise) {
                    (seconds + wave.phase) * wave.frequency
                } else { wave.phase + seconds * wave.frequency };
                let x = phase.rem_euclid(1.0);
                let signal = match wave.func {
                    WaveFunc::Sin => (x * std::f32::consts::TAU).sin(),
                    WaveFunc::Triangle => if x < 0.25 { 4.0*x } else if x < 0.75 { 2.0 - 4.0*x } else { 4.0*x - 4.0 },
                    WaveFunc::Square => if x < 0.5 { 1.0 } else { -1.0 },
                    WaveFunc::Sawtooth => x,
                    WaveFunc::InverseSawtooth => 1.0 - x,
                    WaveFunc::Noise => {
                        let n = phase.floor();
                        let t = x*x*(3.0 - 2.0*x);
                        let hash = |i: f32| ((i * 127.1).sin() * 43758.547).fract().rem_euclid(1.0)*2.0 - 1.0;
                        hash(n)*(1.0-t) + hash(n+1.0)*t
                    }
                };
                let value = wave.base + wave.amplitude * signal;
                let factor = if value.abs() <= 1.0e-6 { 1.0 } else { 1.0/value };
                [factor, 0.0, 0.0, factor, 0.5-0.5*factor, 0.5-0.5*factor]
            }
            TcMod::Turb { .. } => continue,
        };
        let prev = result;
        result = [
            op[0]*prev[0] + op[2]*prev[1],
            op[1]*prev[0] + op[3]*prev[1],
            op[0]*prev[2] + op[2]*prev[3],
            op[1]*prev[2] + op[3]*prev[3],
            op[0]*prev[4] + op[2]*prev[5] + op[4],
            op[1]*prev[4] + op[3]*prev[5] + op[5],
        ];
    }
    result
}

/// Regression-test the original four-float scale/scroll API. Runtime shader
/// stages now carry the full affine matrix, including cross-axis coefficients.
#[cfg(test)]
pub(in crate::cgame::player_presenter) fn stage_uv_xform(mods: &[TcMod], seconds: f32) -> [f32; 4] {
    let matrix = stage_uv_affine(mods, seconds);
    [matrix[0], matrix[3], matrix[4], matrix[5]]
}

pub(in crate::cgame::player_presenter) fn stage_material(
    stage: &jka_assets::shader::Stage,
) -> StageMaterial<'_> {
    let alpha_mode = if !stage.alpha_test.trim().is_empty() {
        DynamicModelAlphaMode::Mask
    } else {
        let mode = crate::fx::draw::FxBlend::from_blend_func(&stage.blend)
            .custom_shader_alpha_mode();
        if matches!(mode, DynamicModelAlphaMode::Blend | DynamicModelAlphaMode::BlendUnlit) {
            blended_alpha_mode(stage)
        } else {
            mode
        }
    };
    StageMaterial {
        image: stage.image.as_str(),
        animation: stage.animation.as_ref(),
        clamp: stage.clamp,
        alpha_mode,
        authored_glow: stage.glow,
    }
}

/// The primary stage of a JKA shader decides the image, clamping and alpha
/// mode of a player/Ghoul2 surface. A shader whose primary stage is
/// `rgbGen lightingDiffuseEntity` (the `char_color_*` tint) also carries the
/// alpha-blended stage that redraws the untinted texture over it.
pub(in crate::cgame::player_presenter) fn material_layers<'a>(
    shaders: &'a BTreeMap<String, Shader>,
    shader_name: &'a str,
) -> MaterialLayers<'a> {
    let unresolved = || MaterialLayers {
        base: StageMaterial {
            image: shader_name,
            animation: None,
            clamp: false,
            alpha_mode: DynamicModelAlphaMode::Opaque,
            authored_glow: false,
        },
        entity_tint: false,
        overlay: None,
        stages: Vec::new(),
        two_sided: false,
        no_passes: false,
    };
    let Some(shader) = jka_assets::shader::find_shader(shaders, shader_name) else {
        return unresolved();
    };
    // TaystJK FinishShader: zero stages without skyParms means zero passes. The
    // shader name is not an implicit image; that is only for a missing shader.
    if shader.stages.is_empty() && !shader.sky_parms {
        let mut layers = unresolved();
        layers.base.image = "$whiteimage";
        layers.no_passes = true;
        return layers;
    }
    let Some(primary) = shader.primary() else {
        return unresolved();
    };
    if shader.is_glass() && crate::materials::glass_promotion_enabled() {
        return MaterialLayers {
            base: StageMaterial {
                image: primary.image.as_str(),
                animation: primary.animation.as_ref(),
                clamp: primary.clamp,
                alpha_mode: DynamicModelAlphaMode::Glass,
                authored_glow: false,
            },
            entity_tint: false,
            overlay: None,
            stages: Vec::new(),
            two_sided: matches!(
                shader.cull.trim().to_ascii_lowercase().as_str(),
                "none" | "twosided" | "two-sided" | "disable"
            ),
            no_passes: false,
        };
    }
    let overlay = primary
        .entity_rgb
        .then(|| {
            shader
                .stages
                .iter()
                .skip_while(|stage| !std::ptr::eq(*stage, primary))
                .skip(1)
                .find(|stage| {
                    !stage.image.is_empty()
                        && !stage.image.starts_with('$')
                        && !stage.entity_rgb
                        && stage.alpha_test.trim().is_empty()
                        && crate::fx::draw::FxBlend::from_blend_func(&stage.blend)
                            == crate::fx::draw::FxBlend::Alpha
                })
                .map(|stage| StageMaterial {
                    image: stage.image.as_str(),
                    animation: stage.animation.as_ref(),
                    clamp: stage.clamp,
                    // rgbGen lightingDiffuse: a lit, alpha-blended layer.
                    alpha_mode: DynamicModelAlphaMode::Blend,
                    authored_glow: stage.glow,
                })
        })
        .flatten();
    let stages = blended_stages(shader, primary);
    let base = stage_material(primary);
    // TaystJK's `cull twosided` (also `none` / `disable`) disables face
    // culling regardless of stage alphaFunc or blend mode. The Ghoul2
    // pipelines in DinurdoJK always cull back faces, so represent the same
    // rendering semantics by appending reversed-winding triangles to *every*
    // authored two-sided surface, including opaque and alpha-tested capes.
    let two_sided = matches!(
        shader.cull.to_ascii_lowercase().as_str(),
        "none" | "twosided" | "disable"
    );
    MaterialLayers {
        base,
        entity_tint: primary.entity_rgb,
        overlay,
        stages,
        two_sided,
        no_passes: false,
    }
}

const MAX_MODEL_SOUND_CONFIG_BYTES: usize = 4096;

/// TaystJK/OpenJK `CG_LoadCISounds` model-gender source. The player configstring
/// can carry a gender hint, but the loaded character's authored gender is taken
/// from the selected `sounds*.cfg`: default skins try `sounds.cfg` then
/// `sounds_default.cfg`; named skins try `sounds_<skin>.cfg` then `sounds.cfg`.
/// The final line carries the legacy `f` marker for female models.
fn authored_model_is_female(
    source: &mut dyn ModelSource,
    info: &crate::cgame::ClientInfo,
) -> bool {
    let model = info.model_name.as_str();
    let candidates = if info.skin_name.is_empty() || info.skin_name.eq_ignore_ascii_case("default") {
        [
            format!("models/players/{model}/sounds.cfg"),
            format!("models/players/{model}/sounds_default.cfg"),
        ]
    } else {
        [
            format!("models/players/{model}/sounds_{}.cfg", info.skin_name),
            format!("models/players/{model}/sounds.cfg"),
        ]
    };

    for qpath in candidates {
        let Ok(Some(bytes)) = source.read_optional(&qpath, MAX_MODEL_SOUND_CONFIG_BYTES) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        // Match TaystJK CG_LoadCISounds: only the final line is the gender
        // marker, and the stock convention is a lowercase `f`.
        return text.lines().last().is_some_and(|line| line.contains('f'));
    }
    false
}

/// OpenJK `CG_RegisterClientModelname`: GLM + GLA + skin -> drawable surfaces.
const MAX_CHARACTER_ANIMATION_CFG_BYTES: usize = 60_000 - 1;
const MAX_CHARACTER_ANIMEVENTS_CFG_BYTES: usize = 80_000 - 1;

fn gla_sibling_qpath(gla_qpath: &str, filename: &str) -> Option<String> {
    let normalized = gla_qpath.replace('\\', "/");
    let (directory, _) = normalized.rsplit_once('/')?;
    Some(format!("{directory}/{filename}"))
}

enum CowAnimationSet<'a> {
    Borrowed(&'a jka_assets::animation::AnimationSet),
    Owned(jka_assets::animation::AnimationSet),
}

impl CowAnimationSet<'_> {
    fn as_ref(&self) -> &jka_assets::animation::AnimationSet {
        match self {
            Self::Borrowed(value) => value,
            Self::Owned(value) => value,
        }
    }
}

pub(in crate::cgame::player_presenter) fn mesh_skeleton_binding(
    glm: &jka_assets::ghoul2::GlmModel, animation: &Arc<GlaAnimation>,
) -> Result<(Arc<GlaAnimation>, Option<Arc<jka_assets::skeleton::PoseRetargeter>>), String> {
    use jka_assets::skeleton::{cached_retargeter, humanoid_reference, HumanoidRig};
    let humanoid = glm.anim_name.replace('\\', "/").to_ascii_lowercase().contains("players/_humanoid/");
    let reference = match (humanoid, glm.num_bones, animation.num_bones()) {
        (true, 72, 53) => Some(HumanoidRig::Jk2_72),
        (true, 53, 72) => Some(HumanoidRig::Jka53),
        _ => None,
    };
    if let Some(rig) = reference {
        let mesh = humanoid_reference(rig);
        let plan = cached_retargeter(&animation.skeleton, &mesh.skeleton)?;
        Ok((mesh, Some(plan)))
    } else {
        Ok((Arc::clone(animation), None))
    }
}

/// TaystJK R_LoadMDXM lowercases hierarchy names and strips a trailing
/// `_off` without changing the surface flags. Skin registration performs the
/// same name rewrite. Keep original JK2 names: e.g. head and head_off are
/// distinct surfaces in that game. Normalize once on character registration
/// so both the skin lookup and runtime G2 surface overrides use the same names.
fn normalize_character_surface_names(glm: &mut jka_assets::ghoul2::GlmModel, jk2: bool) {
    if jk2 {
        return;
    }
    for surface in &mut glm.hierarchy {
        surface.name.make_ascii_lowercase();
        if surface.name.ends_with("_off") {
            surface.name.truncate(surface.name.len() - 4);
        }
    }
}

const G2SURFACEFLAG_OFF: u32 = 0x0000_0002;
const G2SURFACEFLAG_NODESCENDANTS: u32 = 0x0000_0100;
/// TaystJK CG_ParseSurfsFile reads into `char text[20000]` and rejects
/// `len >= sizeof(text) - 1`.
const MAX_SURF_FILE_BYTES: usize = 20_000 - 2;
/// TaystJK cg_players.c MAX_SURF_LIST_SIZE (buffer size incl. terminator).
const MAX_SURF_LIST_SIZE: usize = 1024;

/// One `G2API_SetSurfaceOnOff` call from a player's `.surf` file, in order.
type SurfOverride = (String, u32);

/// Minimal TaystJK `COM_ParseExt`: whitespace/comment skipping, quoted
/// strings, and words ending at the first byte <= ' '. `None` = data_p NULL.
fn com_parse_ext(data: &[u8], cursor: &mut Option<usize>, allow_line_breaks: bool) -> Vec<u8> {
    let Some(mut pos) = *cursor else { return Vec::new() };
    let mut has_new_lines = false;
    loop {
        while pos < data.len() && data[pos] <= b' ' {
            has_new_lines |= data[pos] == b'\n';
            pos += 1;
        }
        if pos >= data.len() {
            *cursor = None;
            return Vec::new();
        }
        if has_new_lines && !allow_line_breaks {
            *cursor = Some(pos);
            return Vec::new();
        }
        if data[pos] == b'/' && data.get(pos + 1) == Some(&b'/') {
            pos += 2;
            while pos < data.len() && data[pos] != b'\n' {
                pos += 1;
            }
        } else if data[pos] == b'/' && data.get(pos + 1) == Some(&b'*') {
            pos += 2;
            while pos < data.len() && !(data[pos] == b'*' && data.get(pos + 1) == Some(&b'/')) {
                pos += 1;
            }
            pos = (pos + 2).min(data.len());
        } else {
            break;
        }
    }
    let mut token = Vec::new();
    if data[pos] == b'"' {
        pos += 1;
        while pos < data.len() && data[pos] != b'"' {
            if token.len() < 1023 {
                token.push(data[pos]);
            }
            pos += 1;
        }
        *cursor = Some((pos + 1).min(data.len()));
        return token;
    }
    while pos < data.len() && data[pos] > b' ' {
        if token.len() < 1023 {
            token.push(data[pos]);
        }
        pos += 1;
    }
    *cursor = Some(pos);
    token
}

/// TaystJK CG_ParseSurfsFile + the surfOff/surfOn application in
/// CG_RegisterClientModelname. Values are joined with ',' and the joined
/// list is re-tokenized on whitespace only, exactly as upstream (so a
/// comma-joined pair is one token that matches no surface). Off is applied
/// before On.
fn parse_player_surf_file(bytes: &[u8]) -> Vec<SurfOverride> {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    let data = &bytes[..end];
    let (mut surf_off, mut surf_on) = (Vec::<u8>::new(), Vec::<u8>::new());
    let mut cursor = Some(0);
    loop {
        let token = com_parse_ext(data, &mut cursor, true);
        if token.is_empty() {
            break;
        }
        let list = if token.eq_ignore_ascii_case(b"surfOff") {
            &mut surf_off
        } else if token.eq_ignore_ascii_case(b"surfOn") {
            &mut surf_on
        } else {
            continue;
        };
        // COM_ParseString never reports failure (it tests the pointer, not
        // the token), so an empty value still takes the copy/append path.
        let value = com_parse_ext(data, &mut cursor, false);
        if !list.is_empty() {
            list.push(b',');
        }
        list.extend_from_slice(&value);
        list.truncate(MAX_SURF_LIST_SIZE - 1);
    }
    let mut overrides = Vec::new();
    for (list, flags) in [(surf_off, G2SURFACEFLAG_OFF), (surf_on, 0)] {
        let mut cursor = Some(0);
        loop {
            let token = com_parse_ext(&list, &mut cursor, true);
            if token.is_empty() {
                break;
            }
            overrides.push((String::from_utf8_lossy(&token).to_ascii_lowercase(), flags));
        }
    }
    overrides
}

/// `models/players/<model>/model_<skin>.surf`; multi-part skins never use one.
fn player_surf_overrides(source: &mut dyn ModelSource, info: &crate::cgame::ClientInfo) -> Vec<SurfOverride> {
    if info.skin_name.contains('|') {
        return Vec::new();
    }
    let qpath = format!("models/players/{}/model_{}.surf", info.model_name, info.skin_name);
    match source.read_optional(&qpath, MAX_SURF_FILE_BYTES) {
        Ok(Some(bytes)) => parse_player_surf_file(&bytes),
        Ok(None) => Vec::new(),
        Err(error) => {
            rverbose!(1, "PLAYER SURF FILE IGNORED: {qpath}: {error}");
            Vec::new()
        }
    }
}

/// G2_SetSurfaceOnOff: only the OFF/NODESCENDANTS bits of the GLM flags are
/// replaced, so bolt surfaces stay undrawn; the last call for a name wins.
fn surface_flags_with_overrides(name: &str, flags: u32, overrides: &[SurfOverride]) -> u32 {
    overrides
        .iter()
        .rev()
        .find(|(surface, _)| surface.eq_ignore_ascii_case(name))
        .map_or(flags, |&(_, off)| (flags & !(G2SURFACEFLAG_OFF | G2SURFACEFLAG_NODESCENDANTS)) | off)
}

/// Every whole-body slider, before anything is fitted to the model. Returns the
/// moved joints when a slider moves any. A failure keeps the authored body.
#[allow(clippy::too_many_arguments)]
pub(in crate::cgame::player_presenter) fn shape_body(
    glm: &mut jka_assets::ghoul2::GlmModel,
    gla: &GlaAnimation,
    female: bool,
    tuning: JiggleRemeshTuning,
    native_pivots: Option<&[[f32; 3]]>,
    face: jka_assets::body_shape::procedural::FaceSource,
    visible: &dyn Fn(usize) -> bool,
    added: &mut [jka_assets::source1_rig::SourceJiggleBinding],
    label: &str,
) -> Option<Vec<[f32; 3]>> {
    if tuning.body_shape.is_neutral() {
        return None;
    }
    jka_assets::body_shape::procedural::apply(glm, gla, female, tuning.body_shape, native_pivots, face, visible, added)
        .unwrap_or_else(|error| {
            println!("PLAYER BODY SHAPE WARNING: {label}: {error}");
            None
        })
}

/// Breast and glute shapes, after the jiggle regions were fitted. Returns the size
/// shape and the model without it, which the denser jiggle mesh starts from.
#[allow(clippy::too_many_arguments)]
pub(in crate::cgame::player_presenter) fn size_body(
    glm: &mut Arc<jka_assets::ghoul2::GlmModel>,
    gla: &GlaAnimation,
    jiggle: Option<&JiggleProfile>,
    female: bool,
    tuning: JiggleRemeshTuning,
    native_pivots: Option<&[[f32; 3]]>,
    visible: &dyn Fn(usize) -> bool,
    label: &str,
) -> Option<(jka_assets::body_shape::shapes::SizeField, Arc<jka_assets::ghoul2::GlmModel>)> {
    use jka_assets::body_shape::shapes::{apply_size, SizeField};
    let tuning = tuning.clamped();
    if tuning.breast_size == 0.0 && tuning.glute_size == 0.0 && tuning.glute_crease == 0.0 && tuning.breast_shape == 0.5 {
        return None;
    }
    let jiggle = jiggle?;
    let landmarks = jiggle.size_landmarks(glm, gla, native_pivots, visible);
    let mut sized = glm.as_ref().clone();
    let field = SizeField::new(
        female, landmarks, tuning.breast_size, tuning.breast_shape, tuning.glute_size, tuning.glute_crease,
    ).and_then(|field| {
        let Some(field) = field else { return Ok(None) };
        apply_size(&mut sized, &field, |surface, vertex| jiggle.glm_size_shares(surface, vertex))?;
        Ok(Some(field))
    });
    match field {
        Ok(field) => field.map(|field| (field, std::mem::replace(glm, Arc::new(sized)))),
        Err(error) => {
            println!("PLAYER BODY SIZE WARNING: {label}: {error}");
            None
        }
    }
}

fn build_character_model(
    source: &mut dyn ModelSource,
    model_qpath: String,
    requested_skin_qpath: Option<String>,
    fallback_skin_qpath: Option<String>,
    surf_overrides: Vec<SurfOverride>,
    female: bool,
    npc_model: bool,
    key: String,
    jiggle_remesh: JiggleRemeshTuning,
) -> Result<PlayerModelAsset, String> {
    let model_bytes = source.read_model(&model_qpath)?;
    let mut glm = jka_assets::ghoul2::parse_glm_native(&model_bytes)?;
    normalize_character_surface_names(&mut glm, source.is_jk2());
    let glm = Arc::new(glm);

    let gla_qpath = if glm.anim_name.to_ascii_lowercase().ends_with(".gla") {
        glm.anim_name.clone()
    } else {
        format!("{}.gla", glm.anim_name)
    };
    let animation_gla = source.load_gla(&gla_qpath)?;
    let (gla, retargeter) = mesh_skeleton_binding(&glm, &animation_gla)?;
    let skin_map = if let Some(skin_qpath) = requested_skin_qpath.as_deref() {
        let skin = match source.load_skin(skin_qpath) {
            Ok(skin) => Some(skin),
            Err(primary_error) => {
                if let Some(fallback) = fallback_skin_qpath.as_deref() {
                    rverbose!(
                        1,
                        "PLAYER SKIN FALLBACK: {skin_qpath}: {primary_error}; trying {fallback}"
                    );
                    Some(source.load_skin(fallback)?)
                } else {
                    // Ghoul2 skin handle 0: an NPC model remains valid when an
                    // appended skin fails to register; embedded GLM shaders win.
                    rverbose!(
                        1,
                        "NPC APPENDED SKIN WARNING: {skin_qpath}: {primary_error}; using model shaders"
                    );
                    None
                }
            }
        };
        skin.map_or_else(HashMap::new, skin_first_match_map)
    } else {
        HashMap::new()
    };

    // Hidden alternates (skin `*off`, `.surf`, bolts, limb caps) follow the body
    // but must not push the worn clothing around.
    let visible: Vec<bool> = glm.hierarchy.iter().map(|surface| {
        let name = surface.name.to_ascii_lowercase();
        !name.starts_with('*') && !name.contains("_cap_")
            && surface_flags_with_overrides(&surface.name, surface.flags, &surf_overrides) == 0
            && !skin_map.get(&name).is_some_and(|shader| shader.eq_ignore_ascii_case("*off"))
    }).collect();
    let visible = |surface: usize| visible.get(surface).copied().unwrap_or(false);
    let mut glm = glm;
    let body_shape_available = jka_assets::body_shape::procedural::supports(&glm, &gla, None);
    // Belly refinement appends vertices. Preserve the authored sample density
    // for the chest and hip fit, while still using the shaped positions.
    let mut authored_counts = Vec::new();
    // The same mesh before the whole-body sliders, for the shade of new folds.
    let mut authored_body = None;
    let body_shape_pivots = if body_shape_available {
        if jiggle_remesh.body_shape.clamped().belly > 0.0 {
            authored_counts = glm.lods[0].surfaces.iter().map(|s| s.vertices.len()).collect();
            jka_assets::body_shape::procedural::refine_belly(Arc::make_mut(&mut glm), &gla, None, jiggle_remesh.body_shape);
        }
        authored_body = (!jiggle_remesh.body_shape.is_neutral()).then(|| Arc::clone(&glm));
        shape_body(
            Arc::make_mut(&mut glm), &gla, female, jiggle_remesh, None,
            jka_assets::body_shape::procedural::FaceSource::Skeleton, &visible, &mut [], &model_qpath,
        ).map(Arc::new)
    } else { None };
    let body_shape_binding = body_shape_pivots.as_deref().map(|p| {
        jka_assets::body_shape::BodyShapeBinding::new(&gla, None, p, jiggle_remesh.body_shape.head_scale()).map(Arc::new)
    }).transpose()?;
    if glm.num_bones > gla.skeleton.len() {
        return Err(format!(
            "GLM references {} bones but GLA only provides {}",
            glm.num_bones,
            gla.skeleton.len()
        ));
    }

    let normalized_gla = gla_qpath.replace('\\', "/").to_ascii_lowercase();
    let humanoid = normalized_gla.contains("players/_humanoid/");
    if !humanoid && !npc_model {
        // TaystJK CG_RegisterClientModelname retries the stock player model when
        // a multiplayer client GLM does not use players/_humanoid/. Creature
        // skeletons are accepted only through CG_G2AnimEntModelLoad (ET_NPC).
        return Err(format!(
            "unsupported multiplayer model GLA {gla_qpath:?}: expected players/_humanoid/"
        ));
    }

    // TaystJK CG_G2AnimEntModelLoad / CG_CacheG2AnimInfo:
    // - a non-humanoid's animation.cfg is selected from the loaded GLA directory;
    // - every NPC's animevents.cfg is selected from the original GLM directory.
    // Real players keep the presenter's already-loaded shared humanoid tables.
    let animation_qpath = gla_sibling_qpath(&gla_qpath, "animation.cfg")
        .ok_or_else(|| format!("{gla_qpath}: cannot derive animation.cfg path"))?;
    let animations = if humanoid {
        None
    } else {
        let animation_bytes = source
            .read_optional(&animation_qpath, MAX_CHARACTER_ANIMATION_CFG_BYTES)?
            .ok_or_else(|| format!("missing {animation_qpath}"))?;
        Some(Arc::new(parse_animation_cfg(&animation_bytes)?))
    };
    let anim_events = if npc_model {
        let event_animations = if let Some(animations) = animations.as_deref() {
            CowAnimationSet::Borrowed(animations)
        } else {
            // Humanoid NPCs still get events from their model directory in
            // TaystJK, indexed against localAnimIndex 0 (the humanoid table).
            let animation_bytes = source
                .read_optional(&animation_qpath, MAX_CHARACTER_ANIMATION_CFG_BYTES)?
                .ok_or_else(|| format!("missing {animation_qpath}"))?;
            CowAnimationSet::Owned(parse_animation_cfg(&animation_bytes)?)
        };
        let events_qpath = gla_sibling_qpath(&model_qpath, "animevents.cfg");
        if let Some(events_qpath) = events_qpath {
            match source.read_optional(&events_qpath, MAX_CHARACTER_ANIMEVENTS_CFG_BYTES)? {
                Some(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    Some(Arc::new(parse_animation_events(&text, event_animations.as_ref())))
                }
                None => None,
            }
        } else {
            None
        }
    } else {
        None
    };

    // Model-load-only promotion: ordinary GLM hair* surfaces get virtual
    // secondary-motion palette bones. Existing animation skeletons stay intact.
    let mut hair_jiggles = Vec::new();
    let mut scalp_hair_surfaces = std::collections::HashSet::new();
    let promoted_hair = jka_assets::source1_jiggle::promote_named_hair_surfaces(
        Arc::make_mut(&mut glm), &gla, &mut hair_jiggles, &mut scalp_hair_surfaces,
    );
    if promoted_hair > 0 {
        devprintln!(2, "PLAYER HAIR PHYSICS: {model_qpath} auto surfaces={promoted_hair} scalp={}", scalp_hair_surfaces.len());
    }

    let jiggle = if humanoid && !jiggle_remesh.body_shape.is_young() {
        match JiggleProfile::auto_refined_humanoid(
            &glm, &gla, body_shape_pivots.as_deref().map(Vec::as_slice), jiggle_remesh.body_shape.stomach_softness(),
            &authored_counts,
        ) {
            Ok(Some(profile)) => {
                devprintln!(
                    2,
                    "PLAYER JIGGLE: {model_qpath} auto regions={}",
                    profile.region_count(),
                );
                Some(Arc::new(profile.with_body(female, jiggle_remesh)))
            }
            Ok(None) => None,
            Err(error) => {
                rverbose!(1, "PLAYER JIGGLE AUTO WARNING: {model_qpath}: {error}");
                None
            }
        }
    } else {
        None
    };

    let size = size_body(
        &mut glm, &gla, jiggle.as_deref(), female, jiggle_remesh,
        body_shape_pivots.as_deref().map(Vec::as_slice), &visible, &model_qpath,
    );
    let folds = BodyFolds::new(authored_body.as_deref(), size.as_ref().map(|(_, before)| before.as_ref()), &glm, &visible);
    let body = BodyBake {
        key: jiggle_remesh.fingerprint(),
        size: size.as_ref().map(|(field, before)| (field, before.as_ref())),
        folds: folds.as_ref(),
    };
    let lod = glm
        .lods
        .first()
        .ok_or_else(|| format!("{model_qpath} has no GLM LODs"))?;
    let mut surfaces = Vec::with_capacity(lod.surfaces.len());
    for surface in &lod.surfaces {
        let hierarchy = glm.hierarchy.get(surface.surface_index).ok_or_else(|| {
            format!(
                "{model_qpath}: missing hierarchy for surface {}",
                surface.surface_index
            )
        })?;
        let skin_shader = skin_map
            .get(&hierarchy.name.to_ascii_lowercase())
            .map(String::as_str);
        let skin_off = skin_shader.is_some_and(|shader| shader.eq_ignore_ascii_case("*off"));
        // TaystJK RenderSurfaces: only zero-flag surfaces are rendered.
        // ISBOLT (0x1) is attachment geometry; OFF (0x2) is hidden geometry.
        // A player `.surf` file may toggle OFF before the first render.
        let flags = surface_flags_with_overrides(&hierarchy.name, hierarchy.flags, &surf_overrides);
        let default_visible = !skin_off && flags == 0;
        let shader_name = if skin_off {
            hierarchy.shader.as_str()
        } else {
            skin_shader.unwrap_or(hierarchy.shader.as_str())
        };
        if shader_name.is_empty() || shader_name.eq_ignore_ascii_case("*off") {
            continue;
        }
        let material = source.resolve_material(shader_name);
        let two_sided = material.two_sided;
        surfaces.push(PlayerSurfaceAsset {
            surface_index: surface.surface_index,
            scalp_hair: scalp_hair_surfaces.contains(&surface.surface_index),
            default_visible,
            no_passes: material.no_passes,
            surface_name: hierarchy.name.clone(),
            texture: material.texture,
            animation: material.animation,
            alpha_mode: material.alpha_mode,
            authored_glow: material.authored_glow,
            shader_time_offset: material.shader_time_offset,
            shader_clamp_time: material.shader_clamp_time,
            entity_tint: material.entity_tint,
            overlay: material.overlay,
            stages: material.stages,
            fallback_gray: false,
            // GLM surfaces are described by a JKA shader, never a VMT.
            source_material: None,
            gpu_meshes: build_lod_gpu_meshes(
                &model_qpath,
                &glm,
                surface.surface_index,
                two_sided,
                jiggle.as_deref(),
                body,
                scalp_hair_surfaces.contains(&surface.surface_index),
            )?,
        });
    }

    devprintln!(
        2,
        "GHOUL2 CHARACTER MODEL: {} skin={} surfaces={} gla={} bones={} humanoid={}",
        model_qpath,
        requested_skin_qpath.as_deref().unwrap_or("<none>"),
        surfaces.len(),
        gla_qpath,
        gla.skeleton.len(),
        humanoid,
    );

    Ok(PlayerModelAsset {
        body_shape_available,
        body_shape_binding,
        idle_effects: Vec::new(),
        key,
        glm,
        gla,
        animation_gla,
        retargeter,
        source_native_pivots: body_shape_pivots,
        source_imported: false,
        source_jiggles: (!hair_jiggles.is_empty()).then(|| Arc::new(hair_jiggles)),
        source_jiggles_enabled: promoted_hair > 0,
        emote_contacts: Default::default(),
        blob_bind_radius: Default::default(),
        humanoid,
        animations,
        anim_events,
        surfaces,
        jiggle,
        female,
    })
}

/// OpenJK/TaystJK multiplayer player registration remains humanoid/fallback
/// based.  Only ET_NPC takes the exact model-index path below.
pub(in crate::cgame::player_presenter) fn build_player_model(
    source: &mut dyn ModelSource,
    info: &crate::cgame::ClientInfo,
    key: String,
    jiggle_remesh: JiggleRemeshTuning,
) -> Result<PlayerModelAsset, String> {
    // A Source 1 / Garry's Mod character is declared by source_model.json and has
    // no model.glm at all. It is rebound onto `_humanoid.gla` here, so from this
    // point on it is an ordinary Ghoul2 player to every other consumer.
    let descriptor_qpath = source_descriptor_qpath(&info.model_name);
    if let Some(descriptor) =
        source.read_optional(&descriptor_qpath, source_player::MAX_DESCRIPTOR_BYTES)?
    {
        return build_source_player_model(
            source,
            &info.model_name,
            key,
            &descriptor_qpath,
            &descriptor,
            jiggle_remesh,
        );
    }
    let female = authored_model_is_female(source, info);
    let surf_overrides = player_surf_overrides(source, info);
    build_character_model(
        source,
        info.model_qpath(),
        Some(info.skin_qpath()),
        Some(info.default_skin_qpath()),
        surf_overrides,
        female,
        false,
        key,
        jiggle_remesh,
    )
}

pub(in crate::cgame::player_presenter) fn build_npc_model(
    source: &mut dyn ModelSource,
    request: &crate::cgame::NpcModelRequest,
    key: String,
    jiggle_remesh: JiggleRemeshTuning,
) -> Result<PlayerModelAsset, String> {
    build_character_model(
        source,
        request.model_qpath.clone(),
        request.skin_qpath.clone(),
        None,
        Vec::new(),
        false,
        true,
        key,
        jiggle_remesh,
    )
}

pub(in crate::cgame::player_presenter) fn npc_model_key(
    request: &crate::cgame::NpcModelRequest,
) -> String {
    format!(
        "npc:{}|{}",
        request.model_qpath,
        request.skin_qpath.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase()
}

pub(in crate::cgame::player_presenter) fn build_static_glm(
    source: &mut dyn ModelSource,
    model_qpath: &str,
    custom_skin: Option<&str>,
    label: &str,
    preview_fallback: bool,
) -> Result<SaberModelAsset, String> {
    let model_bytes = source.read_model(model_qpath)?;
    let glm = Arc::new(jka_assets::ghoul2::parse_glm_native(&model_bytes)?);
    let gla_qpath = if glm.anim_name.to_ascii_lowercase().ends_with(".gla") {
        glm.anim_name.clone()
    } else {
        format!("{}.gla", glm.anim_name)
    };
    let animation_gla = source.load_gla(&gla_qpath)?;
    let (gla, retargeter) = mesh_skeleton_binding(&glm, &animation_gla)?;
    // Vehicle registration in CG_G2AnimEntModelLoad uses the animation table
    // beside the GLA. The static weapon/hilt path must not load these tables.
    let animations = if label.starts_with('$') {
        // TaystJK CG_G2AnimEntModelLoad initializes Ghoul2 BEFORE trying
        // BG_ParseAnimationFile. An absent/bad vehicle animation.cfg gives
        // localAnimIndex=-1; it must not unregister the ship model itself.
        let cfg = gla_sibling_qpath(&gla_qpath, "animation.cfg");
        match cfg.as_deref() {
            Some(cfg) => match source.read_optional(cfg, MAX_CHARACTER_ANIMATION_CFG_BYTES) {
                Ok(Some(bytes)) => match parse_animation_cfg(&bytes) {
                    Ok(animations) => Some(Arc::new(animations)),
                    Err(error) => {
                        log::warn!("VEHICLE ANIMATION OPTIONAL: model={} cfg={} parse error={} (rendering static pose)", model_qpath, cfg, error);
                        None
                    }
                },
                Ok(None) => None,
                Err(error) => {
                    log::warn!("VEHICLE ANIMATION OPTIONAL: model={} cfg={} read error={} (rendering static pose)", model_qpath, cfg, error);
                    None
                }
            },
            None => None,
        }
    } else {
        None
    };
    // Match OpenJK's MDXM registration rule: the mesh may use fewer
    // bones than the referenced GLA, it just may not reference beyond it.
    if glm.num_bones > gla.skeleton.len() {
        return Err(format!(
            "GLM references {} bones but GLA only provides {}",
            glm.num_bones,
            gla.skeleton.len()
        ));
    }

    let skin_map = if let Some(skin_qpath) = custom_skin {
        match source.load_skin(skin_qpath) {
            Ok(skin) => skin_first_match_map(skin),
            Err(error) => {
                // TaystJK R_RegisterSkin can return skinID=0 without failing
                // G2API_InitGhoul2Model. An optional skin registration failure
                // must not make the entire vehicle/NPC/weapon disappear.
                // With no skin, Ghoul2 uses the GLM's embedded shaders.
                log::warn!(
                    "GHOUL2 OPTIONAL SKIN: model={} skin={} error={}; using embedded shader names",
                    model_qpath, skin_qpath, error,
                );
                HashMap::new()
            },
        }
    } else {
        HashMap::new()
    };
    let lod = glm
        .lods
        .first()
        .ok_or_else(|| format!("{model_qpath} has no GLM LODs"))?;
    let mut surfaces = Vec::with_capacity(lod.surfaces.len());
    let mut missing_images = std::collections::HashSet::new();
    for surface in &lod.surfaces {
        let hierarchy = glm.hierarchy.get(surface.surface_index).ok_or_else(|| {
            format!(
                "{model_qpath}: missing hierarchy for surface {}",
                surface.surface_index
            )
        })?;
        // Match TaystJK's RenderSurfaces: nonzero hierarchy flags don't draw.
        // This excludes bolt triangles and authored OFF surfaces without relying
        // on naming conventions; the original GLM still retains attachment data.
        if hierarchy.flags != 0 {
            continue;
        }
        let shader_name = skin_map
            .get(&hierarchy.name.to_ascii_lowercase())
            .map(String::as_str)
            .unwrap_or(hierarchy.shader.as_str());
        if shader_name.eq_ignore_ascii_case("*off") {
            continue;
        }
        let missing_shader = shader_name.is_empty();
        let shader_name = if missing_shader {
            // In OpenJK, even when R_RegisterSkin returns zero, RenderSurfaces
            // submits the mesh with the renderer's default shader. Do not
            // erase a ship simply because both its embedded name and optional
            // skin mapping are unavailable. $whiteimage is our neutral default
            // material, while the asset log above retains the missing path.
            "$whiteimage"
        } else {
            shader_name
        };
        let material = source.resolve_material(shader_name);
        // Report the exact unresolved GLM shader on the asset-loading worker.
        // A missing image can otherwise look like a solid bright material;
        // never paper over it with a model-specific shader or color override.
        if material.texture.is_none()
            && !material.no_passes
            && !shader_name.eq_ignore_ascii_case("$whiteimage")
            && missing_images.insert(shader_name.to_ascii_lowercase())
        {
            log::warn!(
                "GLM MATERIAL MISSING: model={} surface={} shader={} (check its image in the active PK3/VFS)",
                model_qpath, hierarchy.name, shader_name);
        }
        let fallback_gray = preview_fallback
            && (missing_shader
                || (!shader_name.eq_ignore_ascii_case("$whiteimage")
                    && material.texture.is_none()));
        surfaces.push(PlayerSurfaceAsset {
            surface_index: surface.surface_index,
            scalp_hair: false,
            default_visible: true,
            no_passes: material.no_passes,
            surface_name: hierarchy.name.clone(),
            texture: material.texture,
            animation: material.animation,
            alpha_mode: material.alpha_mode,
            authored_glow: material.authored_glow,
            shader_time_offset: material.shader_time_offset,
            shader_clamp_time: material.shader_clamp_time,
            entity_tint: material.entity_tint,
            overlay: material.overlay,
            stages: material.stages,
            fallback_gray,
            source_material: None,
            gpu_meshes: build_lod_gpu_meshes(
                &model_qpath,
                &glm,
                surface.surface_index,
                material.two_sided,
                None,
                BodyBake::default(),
                false,
            )?,
        });
    }
    devprintln!(
        2,
        "GHOUL2 STATIC MODEL REGISTERED: name={} model={} skin={} surfaces={} glmBones={} glaBones={} gla={}",
        label,
        model_qpath,
        custom_skin.unwrap_or("<default>"),
        surfaces.len(),
        glm.num_bones,
        gla.skeleton.len(),
        gla_qpath,
    );
    Ok(SaberModelAsset { blob_bind_radius: Default::default(), glm, gla, animation_gla, retargeter, animations, surfaces })
}

pub struct PlayerMediaSource {
    assets: AssetSearchPath,
    shared: Arc<ModelLoadShared>,
    models: HashMap<String, Arc<SaberModelAsset>>,
}

pub struct PlayerMediaPrepared {
    source: PlayerMediaSource,
    textures: Textures,
    arcs: HashMap<usize, Arc<TextureData>>,
    pub uploads: Vec<Arc<TextureData>>,
    pub modes: Vec<DynamicModelAlphaMode>,
    pub spurt: Option<Result<crate::ninja_blood_air::spurt::Clip, String>>,
}

impl PlayerMediaSource {
    pub fn prepare(mut self, models: &std::collections::BTreeSet<String>, sabers: &[SaberDefinition],
        shaders: &std::collections::BTreeSet<String>, blood: bool, cancel: &std::sync::atomic::AtomicBool,
        progress: impl Fn(usize, usize, usize)) -> Result<PlayerMediaPrepared, String> {
        let mut uploads = Vec::new();
        let mut modes = Vec::new();
        let paths = models.iter().filter(|path| path.to_ascii_lowercase().ends_with(".glm"))
            .map(|path| (path.as_str(), None, path.as_str()))
            .chain(sabers.iter().map(|s| (s.model.as_str(), s.custom_skin.as_deref(), s.name.as_str())));
        let total = paths.clone().count();
        for (i, (path, skin, label)) in paths.enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) { return Err("cancelled".into()); }
            let key = static_model_key(path, skin, false);
            if !self.models.contains_key(&key) {
                if let Ok(model) = build_static_glm(&mut WorkerModelSource { vfs: &mut self.assets, shared: &self.shared }, path, skin, label, false) {
                    self.models.insert(key.clone(), Arc::new(model));
                }
            }
            if let Some(asset) = self.models.get(&key) { collect_gameplay_glm_media(&asset.surfaces, &mut uploads, &mut modes); }
            progress(0, i + 1, total);
        }
        progress(0, 1, 1);
        let mut textures = Textures::new();
        let mut arcs = HashMap::new();
        let mut load = |assets: &mut AssetSearchPath, image: &str, clamp: bool| {
            if image.is_empty() || image.starts_with('$') { return; }
            if let Some(index) = textures.load(assets, image, clamp) {
                let texture = arcs.entry(index).or_insert_with(|| Arc::new(textures.images[index].clone()));
                uploads.push(texture.clone());
            }
        };
        for (i, shader) in shaders.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) { return Err("cancelled".into()); }
            if shader.starts_with("powerups/") || shader.starts_with("gfx/misc/") || shader.starts_with("gfx/damage/") {
                let effective = self.shared.shader_remaps.effective_name(shader);
                if let Some(authored) = jka_assets::shader::find_shader(&self.shared.shaders, &effective) {
                    for stage in &authored.stages { load(&mut self.assets, &stage.image, stage.clamp); }
                } else { load(&mut self.assets, &effective, false); }
            }
            progress(1, i + 1, shaders.len() + usize::from(blood));
        }
        drop(load);
        if blood && !cancel.load(std::sync::atomic::Ordering::Relaxed) {
            if let Some(assets) = crate::cgame::skin_gore::ensure_assets(&mut self.assets) {
                uploads.extend([assets.albedo.clone(), assets.normal.clone(), assets.metallic.clone(), assets.detail.clone()]);
            }
        }
        let spurt = if blood && crate::ninja_blood::enabled() && !cancel.load(std::sync::atomic::Ordering::Relaxed) {
            Some(crate::ninja_blood_air::spurt::Clip::load_from_assets(&mut self.assets))
        } else { None };
        progress(1, 1, 1);
        Ok(PlayerMediaPrepared { source: self, textures, arcs, uploads, modes, spurt })
    }
}

/// A character, NPC or vehicle model the gamestate names, loading on the asset
/// workers under the exact key presentation will ask for.
pub enum GameplayModelRequest {
    Player(Box<crate::cgame::ClientInfo>),
    Npc(Box<crate::cgame::NpcModelRequest>),
    Vehicle { glm: String, skin: Option<String>, label: String },
}

/// Textures and Ghoul2 pipeline modes a loaded model draws with.
fn collect_gameplay_glm_media(surfaces: &[PlayerSurfaceAsset], textures: &mut Vec<Arc<TextureData>>,
    modes: &mut Vec<DynamicModelAlphaMode>) {
    for surface in surfaces {
        let stages = surface.stages.iter().map(|stage| stage.alpha_mode);
        let overlay = surface.overlay.iter().map(|overlay| overlay.alpha_mode);
        for mode in std::iter::once(surface.alpha_mode).chain(stages).chain(overlay) {
            if !modes.contains(&mode) { modes.push(mode); }
        }
        textures.extend(surface.texture.iter().cloned());
        if let Some(animation) = &surface.animation { textures.extend(animation.textures.iter().flatten().cloned()); }
        for stage in &surface.stages {
            textures.extend(stage.texture.iter().cloned());
            if let Some(animation) = &stage.animation { textures.extend(animation.textures.iter().flatten().cloned()); }
        }
        if let Some(overlay) = &surface.overlay {
            textures.extend(overlay.texture.iter().cloned());
            if let Some(animation) = &overlay.animation { textures.extend(animation.textures.iter().flatten().cloned()); }
        }
    }
}

impl PlayerPresenter {
    pub fn set_remote_body_customization(&mut self, mode: RemoteBodyCustomization) {
        self.remote_body_customization = mode;
    }

    fn player_body_tuning(&self, info: &crate::cgame::ClientInfo) -> JiggleRemeshTuning {
        if info.local_body {
            return self.jiggle_remesh;
        }
        let Some(wire) = info.body_wire else { return JiggleRemeshTuning::default() };
        match self.remote_body_customization {
            RemoteBodyCustomization::Off => JiggleRemeshTuning::default(),
            RemoteBodyCustomization::AllExceptHeight => {
                let mut tuning = wire.to_tuning();
                tuning.body_shape.height = jka_assets::body_shape::BodyShapeParams::default().height;
                tuning
            }
            RemoteBodyCustomization::All => wire.to_tuning(),
        }
    }

    /// Include the effective body in the cache key so async completions are
    /// only reused for the same geometry after a viewer setting changes.
    pub(in crate::cgame::player_presenter) fn player_model_key(
        &self,
        info: &crate::cgame::ClientInfo,
    ) -> String {
        let base = format!("{}|{}", info.model_qpath(), info.skin_qpath()).to_ascii_lowercase();
        if info.local_body {
            format!("{base}|body_local")
        } else if let Some(body) = self.player_body_tuning(info).fingerprint() {
            format!("{base}|body_v2_{body:016x}")
        } else {
            format!("{base}|body_default")
        }
    }

    pub(in crate::cgame::player_presenter) fn load_model(
        &mut self,
        info: &crate::cgame::ClientInfo,
    ) -> Result<Arc<PlayerModelAsset>, String> {
        match self.try_load_model(info) {
            Ok(model) => Ok(model),
            Err(primary_error) => {
                let fallback = info.missing_model_fallback();
                self.try_load_model(&fallback).map_err(|fallback_error| {
                    format!(
                        "{primary_error}; fallback {}/{} failed: {fallback_error}",
                        fallback.model_name, fallback.skin_name,
                    )
                })
            }
        }
    }

    /// NPC counterpart to `load_model`: exact CS_MODELS model, no Kyle/Jan
    /// fallback.  This matches TaystJK's per-centity Ghoul2 ownership.
    pub(in crate::cgame::player_presenter) fn load_npc_model(
        &mut self,
        request: &crate::cgame::NpcModelRequest,
    ) -> Result<Arc<PlayerModelAsset>, String> {
        self.try_load_npc_model(request)
    }

    pub(in crate::cgame::player_presenter) fn try_load_npc_model(
        &mut self,
        request: &crate::cgame::NpcModelRequest,
    ) -> Result<Arc<PlayerModelAsset>, String> {
        let key = npc_model_key(request);
        match self.lookup_model(&key) {
            ModelLookup::Ready(model) => return Ok(model),
            ModelLookup::Failed(error) => return Err(error),
            ModelLookup::Pending | ModelLookup::Missing => {}
        }

        // NPC models must retain their authored geometry. The presenter's
        // remesh settings belong exclusively to the connection-owned player.
        let jiggle_remesh = npc_remesh_tuning();
        let result = build_npc_model(
            &mut SyncModelSource { presenter: self },
            request,
            key.clone(),
            jiggle_remesh,
        );
        match result {
            Ok(model) => {
                let model = Arc::new(model);
                self.models.insert(key, Arc::clone(&model));
                Ok(model)
            }
            Err(error) => {
                println!("NPC MODEL REGISTRATION FAILED: {key}: {error}");
                self.failed_models.insert(key, error.clone());
                Err(error)
            }
        }
    }

    pub(in crate::cgame::player_presenter) fn report_player_status(
        &mut self,
        entity_num: u16,
        status: String,
    ) {
        if self.player_diagnostics.get(&entity_num) != Some(&status) {
            // In a protocol-26 demo, a missing CS_MODELS entry is not a
            // missing PK3: the server never supplied the vehicle identity.
            // Make that actionable at normal console verbosity instead of
            // silently reporting an invisible vehicle only at developer 2.
            if status.contains("has no CS_MODELS entry") {
                println!("VEHICLE MODEL UNRESOLVED: entity={entity_num} {status}; missing server/demo registration, not a guessed model name");
            } else if status.starts_with("vehicle submitted=0 reason=") {
                // A missing GLM, GLA or .veh definition can otherwise look
                // exactly like a valid EF_NODRAW vehicle; report the complete
                // registration chain once when the status changes.
                println!("VEHICLE PRESENTATION FAILED: entity={entity_num} {status}");
            } else {
                devprintln!(2, "PLAYER PRESENTATION: entity={entity_num} {status}");
            }
            self.player_diagnostics.insert(entity_num, status);
        }
    }

    pub(in crate::cgame::player_presenter) fn try_load_model(
        &mut self,
        info: &crate::cgame::ClientInfo,
    ) -> Result<Arc<PlayerModelAsset>, String> {
        let key = self.player_model_key(info);
        match self.lookup_model(&key) {
            ModelLookup::Ready(model) => return Ok(model),
            ModelLookup::Failed(error) => return Err(error),
            // Synchronous callers (previews, `cg_asyncAssets 0`) need the
            // answer now; an in-flight async copy just becomes redundant.
            ModelLookup::Pending | ModelLookup::Missing => {}
        }

        let jiggle_remesh = self.player_body_tuning(info);
        let result = build_player_model(
            &mut SyncModelSource { presenter: self },
            info,
            key.clone(),
            jiggle_remesh,
        );
        match result {
            Ok(model) => {
                let model = Arc::new(model);
                self.models.insert(key, Arc::clone(&model));
                Ok(model)
            }
            Err(error) => {
                println!("PLAYER MODEL REGISTRATION FAILED: {key}: {error}");
                self.failed_models.insert(key, error.clone());
                Err(error)
            }
        }
    }

    pub(in crate::cgame::player_presenter) fn lookup_model(&self, key: &str) -> ModelLookup {
        if let Some(model) = self.models.get(key) {
            return ModelLookup::Ready(Arc::clone(model));
        }
        if let Some(error) = self.failed_models.get(key) {
            return ModelLookup::Failed(error.clone());
        }
        match self.async_models.state(key) {
            Some(AssetState::Ready(model)) => ModelLookup::Ready(Arc::clone(model)),
            Some(AssetState::Failed(error)) => ModelLookup::Failed(error.clone()),
            Some(AssetState::Pending) => ModelLookup::Pending,
            None => ModelLookup::Missing,
        }
    }

    /// Queue `info`'s model on the asset workers unless it is already known.
    /// Returns immediately; cache hits and pending requests cost one lookup.
    pub(in crate::cgame::player_presenter) fn request_player_model(
        &mut self,
        info: &crate::cgame::ClientInfo,
        key: &str,
    ) -> ModelLookup {
        let lookup = self.lookup_model(key);
        if !matches!(lookup, ModelLookup::Missing) {
            if matches!(lookup, ModelLookup::Pending) {
                self.async_models.note_duplicate();
            }
            return lookup;
        }
        let source = Arc::clone(&self.asset_source);
        let shared = Arc::clone(&self.load_shared);
        let job_info = info.clone();
        let job_key = key.to_owned();
        let jiggle_remesh = self.player_body_tuning(info);
        let requested = self
            .async_models
            .request(key, AssetPriority::High, move || {
                asset_jobs::with_worker_vfs(&source, |vfs| {
                    build_player_model(
                        &mut WorkerModelSource {
                            vfs,
                            shared: &shared,
                        },
                        &job_info,
                        job_key,
                        jiggle_remesh,
                    )
                })?
            });
        match requested {
            Requested::Ready(model) => ModelLookup::Ready(model),
            Requested::Pending => ModelLookup::Pending,
            Requested::Failed(error) => ModelLookup::Failed(error),
            Requested::Rejected => ModelLookup::Missing,
        }
    }

    pub(in crate::cgame::player_presenter) fn request_npc_model(
        &mut self,
        request: &crate::cgame::NpcModelRequest,
        key: &str,
    ) -> ModelLookup {
        let lookup = self.lookup_model(key);
        if !matches!(lookup, ModelLookup::Missing) {
            if matches!(lookup, ModelLookup::Pending) {
                self.async_models.note_duplicate();
            }
            return lookup;
        }
        let source = Arc::clone(&self.asset_source);
        let shared = Arc::clone(&self.load_shared);
        let job_request = request.clone();
        let job_key = key.to_owned();
        // Match the synchronous NPC path: no local-only body remesh on NPCs.
        let jiggle_remesh = npc_remesh_tuning();
        let requested = self.async_models.request(key, AssetPriority::High, move || {
            asset_jobs::with_worker_vfs(&source, |vfs| {
                build_npc_model(
                    &mut WorkerModelSource { vfs, shared: &shared },
                    &job_request,
                    job_key,
                    jiggle_remesh,
                )
            })?
        });
        match requested {
            Requested::Ready(model) => ModelLookup::Ready(model),
            Requested::Pending => ModelLookup::Pending,
            Requested::Failed(error) => ModelLookup::Failed(error),
            Requested::Rejected => ModelLookup::Missing,
        }
    }

    /// Exact async NPC resolution.  Deliberately has no provisional/default
    /// player body: TaystJK never turns a failed Wampa registration into Kyle.
    pub(in crate::cgame::player_presenter) fn resolve_npc_model_async(
        &mut self,
        request: &crate::cgame::NpcModelRequest,
    ) -> ModelResolution {
        let key = npc_model_key(request);
        match self.request_npc_model(request, &key) {
            ModelLookup::Ready(model) => ModelResolution::Ready(model),
            ModelLookup::Failed(error) => ModelResolution::Failed(error),
            ModelLookup::Pending | ModelLookup::Missing => ModelResolution::Loading,
        }
    }

    pub(in crate::cgame::player_presenter) fn async_loading_enabled(&self) -> bool {
        self.async_loading && asset_jobs::async_available()
    }

    #[allow(dead_code)]
    pub fn set_async_loading(&mut self, enabled: bool) {
        self.async_loading = enabled;
    }

    /// Per-frame bounded drain of finished asset jobs. A no-op (one integer
    /// compare) whenever nothing is in flight.
    pub(in crate::cgame::player_presenter) fn poll_asset_completions(&mut self) {
        if self.async_models.pending_count() > 0 {
            self.async_models.drain(16);
        }
        if self.async_static_models.pending_count() > 0 {
            self.async_static_models.drain(16);
        }
    }

    /// Warm the fallback bodies OpenJK falls back to on registration failure so
    /// a brand-new remote player has something to show while their real model
    /// loads. Runs on the workers; nothing blocks.
    pub(in crate::cgame::player_presenter) fn prime_default_player_models(&mut self) {
        if !self.async_loading_enabled() {
            return;
        }
        for name in ["kyle", "jan"] {
            let info = crate::cgame::ClientInfo::solo_model(name);
            let key = self.player_model_key(&info);
            self.request_player_model(&info, &key);
        }
    }

    /// Model to present for `info` without ever blocking on IO.
    ///
    /// The desired key and the cache are distinct: a completion only fills its
    /// own key, so a stale finish can never overwrite a newer selection, and a
    /// model finished for one player is reused by every other player.
    pub(in crate::cgame::player_presenter) fn resolve_player_model_async(
        &mut self,
        info: &crate::cgame::ClientInfo,
    ) -> ModelResolution {
        let key = self.player_model_key(info);
        let fallback = info.missing_model_fallback();
        match self.request_player_model(info, &key) {
            ModelLookup::Ready(model) => return ModelResolution::Ready(model),
            ModelLookup::Failed(primary_error) => {
                // CG_LoadClientInfo failure policy: same as the synchronous path.
                let fallback_key = self.player_model_key(&fallback);
                return match self.request_player_model(&fallback, &fallback_key) {
                    ModelLookup::Ready(model) => ModelResolution::Ready(model),
                    ModelLookup::Failed(fallback_error) => ModelResolution::Failed(format!(
                        "{primary_error}; fallback {}/{} failed: {fallback_error}",
                        fallback.model_name, fallback.skin_name,
                    )),
                    ModelLookup::Pending | ModelLookup::Missing => ModelResolution::Loading,
                };
            }
            ModelLookup::Pending | ModelLookup::Missing => {}
        }
        // Not ready yet: show the OpenJK fallback body if it is already
        // resident (the plain default bodies are primed at creation). Only peek;
        // never queue extra loads on behalf of a model that is merely pending.
        let plain = crate::cgame::ClientInfo::solo_model(if info.female { "jan" } else { "kyle" });
        for candidate in [&fallback, &plain] {
            let candidate_key = self.player_model_key(candidate);
            if candidate_key == key {
                continue;
            }
            if let ModelLookup::Ready(model) = self.lookup_model(&candidate_key) {
                return ModelResolution::Provisional(model);
            }
        }
        ModelResolution::Loading
    }

    /// Re-scan the active VFS namespace and discard remembered registration
    /// failures. Successful model caches remain hot; this is the targeted
    /// `fs_restart` boundary for content that appeared on disk after CGame was
    /// created, not a destructive CGame restart.
    pub fn retry_failed_assets(&mut self) -> Result<usize, String> {
        self.assets
            .refresh()
            .map_err(|error| format!("PLAYER ASSET REFRESH ERROR: {error}"))?;

        // A newly mounted package may contribute shader definitions needed by
        // the model that previously failed. Rebuild the lightweight definition
        // table while preserving already-decoded model/texture caches.
        let mut shader_warnings = Vec::new();
        let (shaders, diagnostics) =
            materials::shared_shader_library(&mut self.assets, &mut shader_warnings, None, self.pbr)?;
        self.shaders = jka_assets::downloaded::merge_shaders(&self.assets, &shaders);
        for warning in shader_warnings {
            rverbose!(1, "PLAYER MATERIAL REFRESH WARNING: {warning}");
        }
        println!(
            "PLAYER ASSET REFRESH: shaderDefs={} mtrDefs={}",
            diagnostics.shader_definitions, diagnostics.mtr_definitions
        );

        let retried = self.async_models.retry_failed() + self.async_static_models.retry_failed();
        self.failed_models.clear();
        self.failed_saber_models.clear();
        self.reported_saber_warnings.clear();
        self.reported_saber_diagnostics.clear();
        self.reported_vehicle_fallbacks.clear();
        self.asset_source = AssetSource::from_search_path(&self.assets);
        // Worker-side GLA/texture caches remember failures too. A new load-shared
        // object makes future jobs resolve against the refreshed shader table.
        self.load_shared = Arc::new(ModelLoadShared::new(
            Arc::clone(&self.shaders),
            self.shader_remaps.clone(),
        ));
        self.blob_shadow_texture_resolved = false;
        self.blob_shadow_asset_warned = false;
        if retried > 0 {
            devprintln!(
                1,
                "[ASSET] retrying {retried} previously failed player asset(s)"
            );
        }
        Ok(retried)
    }

    /// Force the ordinary gameplay model cache to be populated before the
    /// first draw (rather than enqueueing the async model job on first use).
    pub fn gameplay_media_source(&self) -> PlayerMediaSource {
        PlayerMediaSource { assets: self.assets.fork(), shared: self.load_shared.clone(), models: self.saber_models.clone() }
    }

    pub fn install_gameplay_media(&mut self, prepared: PlayerMediaPrepared) -> bool {
        if !Arc::ptr_eq(&self.load_shared, &prepared.source.shared)
            || self.assets.index_token() != prepared.source.assets.index_token()
            || self.assets.asset_overrides_allowed() != prepared.source.assets.asset_overrides_allowed()
            || self.assets.pbr_asset_overrides_allowed() != prepared.source.assets.pbr_asset_overrides_allowed() { return false; }
        let base = self.textures.merge_gameplay_media(prepared.textures);
        self.texture_arcs.extend(prepared.arcs.into_iter().map(|(i, arc)| (base + i, arc)));
        for (key, model) in prepared.source.models { self.saber_models.entry(key).or_insert(model); }
        true
    }

    /// Hilts of `clients`, plus NPC hilts the server registered by `@name`.
    pub fn preload_equipped_sabers(&self, game: &crate::cgame::ClientGameState,
        siege: &[jka_assets::siege::SiegeClassVisual], clients: impl IntoIterator<Item = usize>,
        npc_sabers: &[String]) -> Vec<SaberDefinition> {
        let mut definitions = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for name in npc_sabers {
            let definition = self.saber_definitions.definition_or_default(name);
            if seen.insert(definition.name.clone()) { definitions.push(definition); }
        }
        for client in clients {
            let Some(info) = game.client_info(client, siege) else { continue; };
            for definition in self.equipped_sabers(&info).into_iter().flatten() {
                if !seen.insert(definition.name.clone()) { continue; }
                definitions.push(definition);
            }
        }
        definitions
    }

    /// Queue the models of `clients` and of server-registered `characters`
    /// (`glm*skin`) and `vehicles` (`$name`). TaystJK does this in
    /// CG_RegisterClients and CG_RegisterGraphics. Empty with
    /// `cg_asyncAssets 0`, where models load on first use as before.
    pub fn request_gameplay_models(&mut self, game: &crate::cgame::ClientGameState,
        siege: &[jka_assets::siege::SiegeClassVisual], forced: Option<&crate::cgame::ForcedPlayerModels>,
        clients: impl IntoIterator<Item = usize>, characters: &[String], vehicles: &[String],
        local_body_owner: Option<usize>) -> Vec<GameplayModelRequest> {
        if !self.async_loading_enabled() { return Vec::new(); }
        // Presentation sets the same owner every frame, but only once play starts.
        self.set_local_body_owner(local_body_owner);
        let viewer = forced.and_then(|_| usize::try_from(self.viewer_client).ok().or(local_body_owner))
            .and_then(|client| game.client_info(client, siege));
        let mut requests = Vec::new();
        for client in clients {
            let Some(mut info) = crate::cgame::player_presenter::presentation::presented_client_info(
                game, client, siege, forced, viewer.as_ref()) else { continue; };
            self.normalize_team_skin(&mut info);
            info.local_body = local_body_owner == Some(client);
            self.request_player_model(&info, &self.player_model_key(&info));
            requests.push(GameplayModelRequest::Player(Box::new(info)));
        }
        for configured in characters {
            let Ok(request) = game.character_model_request(configured, None) else { continue; };
            self.request_npc_model(&request, &npc_model_key(&request));
            requests.push(GameplayModelRequest::Npc(Box::new(request)));
        }
        for requested in vehicles {
            let Ok((glm, skin, label)) = crate::cgame::player_presenter::resolve_vehicle_model_request(
                &self.vehicle_definitions, requested) else { continue; };
            let _ = self.load_static_glm_in_game(&glm, skin.as_deref(), &label);
            requests.push(GameplayModelRequest::Vehicle { glm, skin, label });
        }
        requests
    }

    /// Drop finished requests, collecting what the renderer needs for them. A
    /// failed player model is replaced by the fallback presentation would use.
    pub fn poll_gameplay_models(&mut self, requests: &mut Vec<GameplayModelRequest>,
        textures: &mut Vec<Arc<TextureData>>, modes: &mut Vec<DynamicModelAlphaMode>) {
        if requests.is_empty() { return; }
        self.poll_asset_completions();
        let mut fallbacks = Vec::new();
        requests.retain(|request| match request {
            GameplayModelRequest::Player(info) => match self.lookup_model(&self.player_model_key(info)) {
                ModelLookup::Ready(model) => { collect_gameplay_glm_media(&model.surfaces, textures, modes); false }
                ModelLookup::Failed(_) => {
                    let fallback = info.missing_model_fallback();
                    if self.player_model_key(&fallback) != self.player_model_key(info) { fallbacks.push(fallback); }
                    false
                }
                ModelLookup::Pending => true,
                ModelLookup::Missing => false,
            },
            GameplayModelRequest::Npc(npc) => match self.lookup_model(&npc_model_key(npc)) {
                ModelLookup::Ready(model) => { collect_gameplay_glm_media(&model.surfaces, textures, modes); false }
                ModelLookup::Pending => true,
                ModelLookup::Failed(_) | ModelLookup::Missing => false,
            },
            GameplayModelRequest::Vehicle { glm, skin, label } => {
                match self.load_static_glm_in_game(glm, skin.as_deref(), label) {
                    Ok(model) => { collect_gameplay_glm_media(&model.surfaces, textures, modes); false }
                    Err(error) => crate::cgame::player_presenter::is_asset_pending(&error),
                }
            }
        });
        for info in fallbacks {
            self.request_player_model(&info, &self.player_model_key(&info));
            requests.push(GameplayModelRequest::Player(Box::new(info)));
        }
    }

    pub(in crate::cgame::player_presenter) fn register_client_saber_assets(
        &mut self,
        info: &crate::cgame::ClientInfo,
        entity_num: u16,
    ) {
        // OpenJK WP_SetSaber removes saber slot 1 for "none"/"remove" (and for
        // two-handed combinations) and leaves an empty model. Those slots are
        // skipped rather than fed through the missing-definition fallback,
        // which would incorrectly create the stock Reborn hilt.
        let equipped = self.equipped_sabers(info);
        for (saber_name, definition) in [info.saber_name.as_str(), info.saber2_name.as_str()]
            .into_iter()
            .zip(equipped)
        {
            let Some(definition) = definition else {
                continue;
            };
            if saber_name.is_empty() {
                continue;
            }
            if let Err(error) = self.load_saber_model_in_game(&definition) {
                self.report_saber_warning_once(entity_num, &error);
            }
        }
    }

    pub(in crate::cgame::player_presenter) fn vehicle_fallback(
        &mut self,
        entity_num: u16,
        requested: &str,
        resolved_glm: Option<&str>,
        resolved_skin: Option<&str>,
        primary_error: &str,
    ) -> Result<Arc<SaberModelAsset>, String> {
        const SWOOP: &str = "models/players/swoop/model.glm";
        const SWOOP_SKIN: &str = "models/players/swoop/model_default.skin";
        let resolved = resolved_glm.unwrap_or("<unresolved vehicle definition>");
        let warning_key = format!("{}|{}|{}", requested, resolved, resolved_skin.unwrap_or(""))
            .to_ascii_lowercase();
        if self.reported_vehicle_fallbacks.insert(warning_key) {
            println!(
                "VEHICLE MODEL FALLBACK: entity={} requested={} resolved={} skin={} reason={}; using {}",
                entity_num,
                requested,
                resolved,
                resolved_skin.unwrap_or("<default>"),
                primary_error,
                SWOOP,
            );
        }
        self.load_static_glm_in_game(SWOOP, Some(SWOOP_SKIN), SWOOP)
            .map_err(|fallback_error| {
                format!(
                    "vehicle {requested} ({resolved}) failed ({primary_error}); fallback {SWOOP} failed: {fallback_error}"
                )
            })
    }

    pub(in crate::cgame::player_presenter) fn load_saber_model(
        &mut self,
        definition: &SaberDefinition,
    ) -> Result<Arc<SaberModelAsset>, String> {
        self.load_static_glm(
            &definition.model,
            definition.custom_skin.as_deref(),
            &definition.name,
        )
    }

    pub(in crate::cgame::player_presenter) fn load_saber_model_in_game(
        &mut self,
        definition: &SaberDefinition,
    ) -> Result<Arc<SaberModelAsset>, String> {
        self.load_static_glm_in_game(
            &definition.model,
            definition.custom_skin.as_deref(),
            &definition.name,
        )
    }

    /// Gameplay/presentation registration of a Ghoul2 hilt, weapon or vehicle
    /// model. Cache hits are one lookup. A miss queues the load on the asset
    /// workers and returns an `ASSET_PENDING` error, which callers treat as
    /// "nothing to draw yet"; explicit/preview paths keep `load_static_glm`.
    pub(in crate::cgame::player_presenter) fn load_static_glm_in_game(
        &mut self,
        model_qpath: &str,
        custom_skin: Option<&str>,
        label: &str,
    ) -> Result<Arc<SaberModelAsset>, String> {
        if !self.async_loading_enabled() {
            return self.load_static_glm(model_qpath, custom_skin, label);
        }
        let mut key = static_model_key(model_qpath, custom_skin, false);
        // The same GLM may be registered as a weapon/hilt and as a vehicle;
        // only the latter loads the model-local animation table. A shared key
        // would silently return a static model when the weapon loaded first.
        if label.starts_with('$') {
            key.push_str("|vehicle_animations=1");
        }
        if let Some(model) = self.saber_models.get(&key) {
            return Ok(Arc::clone(model));
        }
        if self.failed_saber_models.contains(&key) {
            return Err(format!(
                "Ghoul2 model {model_qpath} failed registration earlier"
            ));
        }
        match self.async_static_models.state(&key) {
            Some(AssetState::Ready(model)) => return Ok(Arc::clone(model)),
            Some(AssetState::Failed(error)) => return Err(error.clone()),
            Some(AssetState::Pending) => {
                self.async_static_models.note_duplicate();
                return Err(format!("Ghoul2 model {model_qpath}: {ASSET_PENDING}"));
            }
            None => {}
        }
        let source = Arc::clone(&self.asset_source);
        let shared = Arc::clone(&self.load_shared);
        let job_qpath = model_qpath.to_owned();
        let job_skin = custom_skin.map(str::to_owned);
        let job_label = label.to_owned();
        match self
            .async_static_models
            .request(&key, AssetPriority::High, move || {
                asset_jobs::with_worker_vfs(&source, |vfs| {
                    build_static_glm(
                        &mut WorkerModelSource {
                            vfs,
                            shared: &shared,
                        },
                        &job_qpath,
                        job_skin.as_deref(),
                        &job_label,
                        false,
                    )
                })?
            }) {
            Requested::Ready(model) => Ok(model),
            Requested::Failed(error) => Err(error),
            Requested::Pending | Requested::Rejected => {
                Err(format!("Ghoul2 model {model_qpath}: {ASSET_PENDING}"))
            }
        }
    }

    /// A Ghoul2 model drawn in its own default pose (saber hilts, weapon
    /// item world models): G2API_InitGhoul2Model with an optional skin.
    pub(in crate::cgame::player_presenter) fn load_static_glm(
        &mut self,
        model_qpath: &str,
        custom_skin: Option<&str>,
        label: &str,
    ) -> Result<Arc<SaberModelAsset>, String> {
        self.load_static_glm_with_options(model_qpath, custom_skin, label, false)
    }

    pub(in crate::cgame::player_presenter) fn load_static_glm_with_options(
        &mut self,
        model_qpath: &str,
        custom_skin: Option<&str>,
        label: &str,
        preview_fallback: bool,
    ) -> Result<Arc<SaberModelAsset>, String> {
        let mut key = static_model_key(model_qpath, custom_skin, preview_fallback);
        if label.starts_with('$') {
            key.push_str("|vehicle_animations=1");
        }
        if let Some(model) = self.saber_models.get(&key) {
            return Ok(Arc::clone(model));
        }
        if self.failed_saber_models.contains(&key) {
            return Err(format!(
                "Ghoul2 model {model_qpath} failed registration earlier"
            ));
        }
        let result =
            self.load_static_glm_uncached(model_qpath, custom_skin, label, preview_fallback);
        match result {
            Ok(model) => {
                let model = Arc::new(model);
                self.saber_models.insert(key, Arc::clone(&model));
                Ok(model)
            }
            Err(error) => {
                self.failed_saber_models.insert(key);
                Err(error)
            }
        }
    }

    pub(in crate::cgame::player_presenter) fn load_static_glm_uncached(
        &mut self,
        model_qpath: &str,
        custom_skin: Option<&str>,
        label: &str,
        preview_fallback: bool,
    ) -> Result<SaberModelAsset, String> {
        build_static_glm(
            &mut SyncModelSource { presenter: self },
            model_qpath,
            custom_skin,
            label,
            preview_fallback,
        )
    }

    /// OpenJK's `RE_RegisterModels_GetDiskFile` treats `*default.gla` as a
    /// renderer-internal synthetic GLA rather than a VFS path.  Saber/weapon
    /// GLMs commonly reference it, so do the same before touching the PK3 VFS.
    pub(in crate::cgame::player_presenter) fn load_glm_animation(
        &mut self,
        gla_qpath: &str,
    ) -> Result<Arc<GlaAnimation>, String> {
        if gla_qpath.eq_ignore_ascii_case(OPENJK_DEFAULT_GLA_NAME) {
            return Ok(Arc::new(openjk_default_gla()?));
        }
        let gla_bytes = self
            .assets
            .read(gla_qpath, MAX_GLA_BYTES)
            .map_err(|error| format!("{gla_qpath}: {error}"))?
            .ok_or_else(|| format!("missing {gla_qpath}"))?
            .bytes;
        Ok(Arc::new(parse_gla(&gla_bytes)?))
    }

    pub(in crate::cgame::player_presenter) fn load_skin_qpath(
        &mut self,
        qpath: &str,
    ) -> Result<Vec<jka_assets::skin::SkinSurface>, String> {
        let jk2 = self.assets.jk2_version().is_some();
        jka_assets::skin::load_skin_with_mode(qpath, |name| {
            self.assets
                .read(name, MAX_SKIN_BYTES)
                .map_err(|error| error.to_string())
                .map(|asset| asset.map(|asset| asset.bytes))
        }, jk2)
    }

    /// Whether the player already has `model` without the download layer. JK2
    /// sessions never use downloads, so every model counts as present there.
    pub fn model_installed(&self, model: &str) -> bool {
        self.assets.jk2_version().is_some()
            || ["model.glm", "source_model.json"].iter()
                .any(|file| self.assets.contains_installed(&format!("models/players/{model}/{file}")))
    }

    /// New packs entered the download layer: add their shaders and retry the
    /// registrations that failed without them. Loaded models stay resident
    /// unless a pack `replaced` an older copy.
    pub fn adopt_downloaded_models(&mut self, replaced: bool) -> Result<(), String> {
        if replaced {
            return self.rebuild_player_models();
        }
        let shaders = jka_assets::downloaded::merge_shaders(&self.assets, &self.shaders);
        if !Arc::ptr_eq(&shaders, &self.shaders) {
            self.shaders = shaders;
            self.load_shared = Arc::new(ModelLoadShared::new(
                Arc::clone(&self.shaders),
                self.shader_remaps.clone(),
            ));
        }
        self.async_models.retry_failed();
        self.async_static_models.retry_failed();
        self.failed_models.clear();
        Ok(())
    }

    /// Same live rebuild as a jiggle remesh, plus a fresh shader table and
    /// texture cache. Entities keep drawing their old body until the new one
    /// is ready.
    fn rebuild_player_models(&mut self) -> Result<(), String> {
        self.retry_failed_assets()?;
        self.jiggle.clear();
        self.models.clear();
        self.async_models = AssetRegistry::new("player model");
        self.last_gpu.clear();
        for runtime in self.entities.values_mut() {
            runtime.model_settled = false;
        }
        self.prime_default_player_models();
        Ok(())
    }

    pub(in crate::cgame::player_presenter) fn resolve_surface_material(
        &mut self,
        shader_name: &str,
    ) -> ResolvedMaterial {
        let shaders = Arc::clone(&self.shaders);
        // Own the resolved shader name before taking mutable borrows of the
        // presenter to load textures. A borrowed Cow here would keep an
        // immutable borrow of self.shader_remaps alive through MaterialLayers.
        let effective = self.shader_remaps.effective_name(shader_name).into_owned();
        let shader_time_offset = self.shader_remaps.time_offset_for(&effective);
        let shader_clamp_time = jka_assets::shader::find_shader(&shaders, &effective).and_then(|shader| shader.clamp_time);
        let layers = material_layers(&shaders, &effective);
        let (mut texture, mut alpha_mode) = self.load_stage_texture(&layers.base);
        let animation = resolve_stage_animation(layers.base.animation, |image| {
            self.load_stage_texture(&StageMaterial { image, animation: None, ..layers.base }).0
        });
        let overlay = layers.overlay.as_ref().map(|stage| {
            let (texture, alpha_mode) = self.load_stage_texture(stage);
            let animation = resolve_stage_animation(stage.animation, |image| {
                self.load_stage_texture(&StageMaterial { image, animation: None, ..*stage }).0
            });
            SurfaceOverlay {
                texture,
                animation,
                alpha_mode,
                authored_glow: stage.authored_glow,
            }
        });
        let stages = layers
            .stages
            .iter()
            .map(|&(stage, mode)| resolve_model_stage(stage, mode, |material| self.load_stage_texture(material)))
            .collect::<Vec<_>>();
        if let Some(first) = stages.first() {
            texture = first.texture.clone();
            alpha_mode = first.alpha_mode;
        }
        ResolvedMaterial {
            texture,
            animation,
            alpha_mode,
            entity_tint: layers.entity_tint,
            overlay,
            stages,
            two_sided: layers.two_sided,
            no_passes: layers.no_passes,
            authored_glow: layers.base.authored_glow,
            shader_time_offset,
            shader_clamp_time,
        }
    }

    pub(in crate::cgame::player_presenter) fn load_stage_texture(
        &mut self,
        stage: &StageMaterial<'_>,
    ) -> (Option<Arc<TextureData>>, DynamicModelAlphaMode) {
        if stage.image.eq_ignore_ascii_case("$whiteimage") {
            return (None, stage.alpha_mode);
        }
        let texture = self
            .textures
            .load(&mut self.assets, stage.image, stage.clamp)
            .map(|index| {
                if !self.texture_arcs.contains_key(&index) {
                    let image = Arc::new(self.textures.images[index].clone());
                    self.texture_arcs.insert(index, image);
                }
                Arc::clone(&self.texture_arcs[&index])
            });
        if texture.is_none() {
            if let Some(warning) = self.textures.warnings.last() {
                rverbose!(1, "PLAYER TEXTURE WARNING: {warning}");
            }
        }
        (texture, stage.alpha_mode)
    }
}
