//! JKA/Q3 material interpretation for the direct wgpu renderer.
//!
//! The common lightmapped path stays compact, while explicit shader scripts retain
//! their ordered stages so environment maps, alpha overlays, lightmap filters, and
//! texture-coordinate generation can be reproduced without shader-name hacks.
use crate::{map_jobs::MapJobPool, thread_activity::Task};
use image::ImageFormat;
use jka_assets::{
    bsp::{MATERIAL_GLASS, MATERIAL_MASK, SURF_FORCESIGHT, SURF_NODRAW, SURF_SKY},
    pk3::{Asset, AssetSearchPath},
    shader::{self, AlphaGen, RgbGen, Shader, TcGen, TcMod},
};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::Arc, time::Instant};

/// Largest texture file read from disk/pk3. Matches the 8192x8192 RGBA decode
/// cap in `decode_texture_data_profiled` plus header/footer slack (a 4096^2 TGA
/// sky is already 64 MiB + 44 bytes).
const MAX_TEXTURE_FILE_BYTES: usize = 8192 * 8192 * 4 + 1024;
const MAX_VIDEO_FILE_BYTES: usize = 256 * 1024 * 1024;

/// Exact qpath fallback sequence used by both synchronous texture decode and
/// map-worker preloading. Keep trace diagnostics on this same sequence.
pub fn texture_lookup_candidates(path: &str) -> Vec<String> {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let stem = path
        .rsplit_once('.')
        .filter(|(_, ext)| ["tga", "jpg", "jpeg", "png"].contains(ext))
        .map(|(stem, _)| stem)
        .unwrap_or(path.as_str());
    let mut candidates = vec![path.clone()];
    for ext in ["tga", "jpg", "png"] {
        let candidate = format!("{stem}.{ext}");
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlendFactor {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstColor,
    OneMinusDstColor,
    DstAlpha,
    OneMinusDstAlpha,
    SrcAlphaSaturate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlendFunc {
    pub src: BlendFactor,
    pub dst: BlendFactor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CullMode {
    None,
    Front,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageTexture {
    Image(usize),
    Lightmap,
    White,
}

#[derive(Debug, Clone)]
pub struct StageEnhancements {
    pub normal_texture: Option<usize>,
    pub roughness_texture: Option<usize>,
    pub height_texture: Option<usize>,
    pub metallic_texture: Option<usize>,
    pub specular_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    /// Rend2 normalHeightMap stores height in alpha instead of a standalone map.
    pub height_from_alpha: bool,
    /// Rend2 rmoMap packs roughness=R, metalness=G, occlusion=B.
    pub rmo_packed: bool,
    /// Rend2 rmosMap additionally stores per-pixel specular scale in alpha.
    pub rmo_specular_alpha: bool,
    /// Rend2 normalScale. Defaults to [1, 1].
    pub normal_scale: [f32; 2],
    /// Fixed stage roughness/gloss override. None means use the texture/default.
    pub roughness_override: Option<f32>,
    /// Fixed linear-space dielectric reflectance override.
    pub specular_reflectance: Option<[f32; 3]>,
    /// Authored Rend2 parallaxDepth. Zero means use the renderer default.
    pub parallax_depth: f32,
    /// The height map is here for parallax alone (r_pbr off, or a generated height):
    /// it moves texture coordinates and must not change how the stage is lit.
    pub relief_only: bool,
    /// The shader stage's explicit `normalMap` path, kept even when r_pbr is off
    /// and no normal texture is loaded. HMM reads it for r_hmmHeightFromNormal.
    pub authored_normal: Option<String>,
}

impl Default for StageEnhancements {
    fn default() -> Self {
        Self {
            normal_texture: None,
            roughness_texture: None,
            height_texture: None,
            metallic_texture: None,
            specular_texture: None,
            emissive_texture: None,
            height_from_alpha: false,
            rmo_packed: false,
            rmo_specular_alpha: false,
            normal_scale: [1.0, 1.0],
            roughness_override: None,
            specular_reflectance: None,
            parallax_depth: 0.0,
            relief_only: false,
            authored_normal: None,
        }
    }
}

/// GPU texture indices, resolved once at map load from an authored animMap.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialAnimation {
    pub fps: f32,
    pub frames: Vec<usize>,
    pub one_shot: bool,
}

impl MaterialAnimation {
    /// TaystJK R_BindAnimatedImage uses integer shader-time * fps, clamps
    /// negative remap offsets to frame zero, then loops or holds the last.
    pub fn frame_index(&self, shader_time: f32) -> usize {
        animation_frame_index(self.frames.len(), self.fps, self.one_shot, shader_time)
    }
}

/// Shared world/FX animMap clock. Callers apply remap offsets and clampTime first.
pub fn animation_frame_index(frame_count: usize, fps: f32, one_shot: bool, shader_time: f32) -> usize {
    if frame_count <= 1 || !shader_time.is_finite() || !fps.is_finite() || fps <= 0.0 {
        return 0;
    }
    let frame = (shader_time.max(0.0) as f64 * fps as f64).floor();
    if one_shot {
        frame.min((frame_count - 1) as f64) as usize
    } else {
        (frame % frame_count as f64) as usize
    }
}

#[derive(Debug, Clone)]
pub struct MaterialStage {
    pub texture: StageTexture,
    pub animation: Option<MaterialAnimation>,
    pub enhancements: StageEnhancements,
    pub blend: Option<BlendFunc>,
    pub alpha_cutoff: f32,
    pub opacity: f32,
    pub color: [f32; 3],
    pub rgb_gen: RgbGen,
    pub alpha_gen: AlphaGen,
    pub tc_gen: TcGen,
    pub tc_mods: Vec<TcMod>,
    pub depth_write: bool,
    pub depth_equal: bool,
    /// GL depthFunc disable (independent from depthWrite).
    pub depth_test_disabled: bool,
    /// Exact JKA shader-stage `glow` marker used by Dynamic Glow.
    pub glow: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SurfaceLight {
    /// q3map_surfacelight-style intensity used by the runtime area-light extractor.
    pub value: f32,
    /// Normalized emitter chromaticity, preferably from q3map_lightimage.
    pub color: [f32; 3],
    /// q3map_lightsubdivide, or q3map2's classic 120-unit default.
    pub subdivide: f32,
    /// Retained for material-debug/backward test compatibility. Runtime shader
    /// promotion is now represented separately so it can never duplicate an
    /// authored q3map_surfacelight emitter.
    pub inferred_from_emissive: bool,
}

/// Independent evidence bits for runtime light promotion from visible shader
/// semantics. q3map_surfacelight is deliberately not a promotion reason: it is
/// already represented by `SurfaceLight` and has its own renderer toggle.
pub const SHADER_LIGHT_GLOW: u32 = 1 << 0;
pub const SHADER_LIGHT_ADDITIVE: u32 = 1 << 1;
pub const SHADER_LIGHT_EMISSIVE_COMPANION: u32 = 1 << 2;
/// Internal metadata bit: the same material also has authored q3map_surfacelight.
/// This is not a user-selectable promotion reason; the renderer uses it to let
/// authored lighting win when enabled while still allowing promotion A/B tests
/// when authored area lights are disabled.
pub const SHADER_LIGHT_AUTHORED_OVERLAP: u32 = 1 << 31;
pub const SHADER_LIGHT_ALL: u32 =
    SHADER_LIGHT_GLOW | SHADER_LIGHT_ADDITIVE | SHADER_LIGHT_EMISSIVE_COMPANION;
/// Independent authored-area source in the unified added-map-light mask.
pub const ADDED_MAP_LIGHT_AUTHORED: u32 = 1 << 3;
pub const ADDED_MAP_LIGHT_ALL: u32 = SHADER_LIGHT_ALL | ADDED_MAP_LIGHT_AUTHORED;

// Matches TaystJK r_detailTextures (default enabled): discard stages explicitly
// marked `detail` at material preparation, before stage fusion/batching.
// Separate from DinurdoJK's optional r_autoDetailTextures.
static LEGACY_DETAIL_TEXTURES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn legacy_detail_textures_enabled() -> bool {
    LEGACY_DETAIL_TEXTURES.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_legacy_detail_textures_enabled(enabled: bool) {
    LEGACY_DETAIL_TEXTURES.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

static GLASS_PROMOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `r_glassPromotion`: promote `q3map_material Glass` shaders to transmissive
/// draws. Read while materials compile and models load, so a change applies
/// on the next map load.
pub fn glass_promotion_enabled() -> bool {
    GLASS_PROMOTION.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_glass_promotion_enabled(enabled: bool) {
    GLASS_PROMOTION.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy)]
pub struct ShaderLightPromotion {
    pub value: f32,
    pub color: [f32; 3],
    pub subdivide: f32,
    /// Bitwise OR of SHADER_LIGHT_* evidence. A surface with multiple reasons
    /// still produces one emitter; source toggles select it when any enabled
    /// evidence bit matches.
    pub reasons: u32,
    /// Emission evidence that is independent of time, camera and entity lighting.
    pub bake_reasons: u32,
    /// The same light split by evidence: every light stage counts ONCE, in
    /// the part for its exact tag set (glow, additive, glow+additive, emissive
    /// map). A part's value is the SUM of its stages, so the lamps of any mix
    /// of source toggles add up exactly; `value` above is their total.
    pub parts: [Option<ShaderLightPart>; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShaderLightPart {
    /// SHADER_LIGHT_* tag set; the part is on when any of its bits is enabled.
    pub reasons: u32,
    /// All stages (runtime pool).
    pub value: f32,
    pub color: [f32; 3],
    /// Time-independent stages only (static lamp bake); 0 = none.
    pub bake_value: f32,
    pub bake_color: [f32; 3],
}

#[derive(Debug, Clone, Copy)]
pub struct GrassMaterial {
    pub tuft: GrassTuftMaterial,
    /// Original JKA sprite-card width. Kept as an authored scale hint; the
    /// modern grass blade keeps GodotGrass' much slimmer blade aspect ratio.
    pub authored_width: f32,
    pub height: f32,
    /// JKA surfaceSprites density is a spacing-like authoring parameter.
    pub density: f32,
    pub fade_dist: f32,
    pub fade_max: f32,
    pub wind: f32,
    /// ssAnyAngle explicitly permits emitter triangles outside the normal
    /// ground-slope filter.
    pub any_angle: bool,
}

/// Tesseract-Sauerbraten default grass sprite (packages/textures/grass_aard.png).
const TESSERACT_GRASS_SPRITE: &str = "textures/japro/grass_aard.png";
/// grass.cpp `grassblendthreshold` default.
const TESSERACT_GRASS_BLEND_THRESHOLD: f32 = 0.7;

/// Source material identity kept on a grass patch, never in each GPU instance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GrassTuftMaterial {
    pub texture: Option<usize>,
    pub cutoff_bits: u32,
    pub width_ratio_bits: u32,
}

impl GrassTuftMaterial {
    /// Fluid Ninja clump tiles (`r_grassStyle 3`): their own root population, no sprite.
    pub const NINJA_CLUMP: Self = Self { texture: None, cutoff_bits: u32::MAX, width_ratio_bits: 0 };
    pub fn is_ninja_clump(self) -> bool { self == Self::NINJA_CLUMP }
}

/// Native JKA surfaceSprites stage, including vertical/flattened vegetation.
/// The source UVs are never stretched over the BSP as an ordinary stage.
#[derive(Debug, Clone, Copy)]
pub struct SurfaceSpriteEffectMaterial {
    pub texture: usize,
    pub clamp: bool,
    pub blend: Option<BlendFunc>,
    pub sprite: shader::SurfaceSprite,
    pub alpha_cutoff: f32,
    pub depth_write: bool,
    /// Render through Godot only while r_grass is enabled; otherwise native JKA.
    pub godot_candidate: bool,
}

/// Authored color emission independent of the normal JKA bloom toggle.
/// A `blendFunc` is not sufficient on its own: ordinary alpha translucency,
/// lightmap modulation and environment reflections do not create heat.
pub fn thermal_emission_stage(stage: &MaterialStage) -> u8 {
    use BlendFactor::{One, OneMinusSrcColor, SrcColor};
    if stage.glow { return 2; }
    if !matches!(stage.tc_gen, TcGen::Base)
        || matches!(stage.texture, StageTexture::Lightmap) { return 0; }
    let Some(blend) = stage.blend else { return 0; };
    match (blend.src, blend.dst) {
        (One, One) | (One, OneMinusSrcColor) | (One, SrcColor) => {
            if !stage.tc_mods.is_empty() || stage.animation.is_some() { 2 } else { 1 }
        }
        _ => 0,
    }
}

#[derive(Debug, Clone)]
pub struct SurfaceMaterial {
    /// Authored image resolution exemption, also implied by noMipMaps.
    pub no_picmip: bool,
    /// Positive shader animation limit, applied after a remap's time offset.
    pub clamp_time: Option<f32>,
    pub stages: Vec<MaterialStage>,
    pub surface_material: u8,
    /// Retail SURF_FORCESIGHT: draw this entire material only while seeing is active.
    pub force_sight_only: bool,
    /// Authored surfaceparm lava (also augmented with compiled BSP CONTENTS_LAVA).
    pub thermal_lava: bool,
    /// Authored surfaceparm slime or compiled CONTENTS_SLIME.
    pub acid_slime: bool,
    /// Set on the copy the world packs for a shader with ground on the ocean's bed (`scene::seabed`).
    pub seabed: bool,
    /// Its ground was raised to the depth its shader asks for (`scene::deep_snow`).
    pub deep_snow: bool,
    /// Set on the copy the world packs for ground split over two shaders (`scene::ground_layers`).
    pub ground_layer: crate::scene::ground_layers::GroundLayer,
    /// Thermal evidence, independent from ordinary JKA Dynamic Glow:
    /// 0 = none, 1 = additive/screen stage, 2 = strong authored glow stage,
    /// 3 = explicit q3map_surfacelight. Levels 1/2 are *stage-local* and
    /// must never increase the entire base surface's heat in the prepass.
    pub thermal_emission: u8,
    /// Explicit Glass shader promoted to a single transmissive surface.
    pub glass_promotion: bool,
    /// Normalized linear tint inferred from the authored stage image.
    pub glass_tint: [f32; 3],
    /// Normal-incidence reflection, inferred from the authored additive image.
    pub glass_reflectance: f32,
    pub cull: CullMode,
    pub offset: bool,
    /// Explicit shader sort rank, matching TaystJK's `shader.sort`.
    pub sort: Option<f32>,
    /// Authored id Tech 3 `portal` / `sort portal` surface. These surfaces are
    /// eligible for the renderer's exact planar-reflection path.
    pub planar_reflection: bool,
    /// Authored surfaceparm trans/nonopaque/water/lava/slime/lightfilter.
    /// Unlike an individual blended shader stage, this marks the *entire*
    /// material as translucent for pre-cloud ordering.
    pub authored_translucent: bool,
    /// True only for authored `surfaceparm water`.
    pub water: bool,
    /// Geometric shader deformation amplitude used by promoted water, in map units.
    pub water_amplitude: f32,
    pub water_deformed: bool,
    /// Named, alpha-tested foliage cards eligible for shared atmospheric wind.
    pub foliage_wind: bool,
    /// q3map2 `surfaceparm alphashadow`.
    pub alpha_shadow: bool,
    /// Compiler shadow image (q3map_lightimage, otherwise the base image).
    pub baked_shadow_texture: Option<usize>,
    /// q3map2 `surfaceparm lightfilter`.
    pub light_filter: bool,
    /// q3map_nofog or runtime noglfog exemption from local/global BSP fog.
    pub no_fog: bool,
    /// Authored CONTENTS_FOG permits a fog pass even after SS_SEE_THROUGH.
    pub fog_volume: bool,
    pub sky: bool,
    pub skybox: Option<[usize; 6]>,
    /// `skyParms` cloud height for a sky shader that authored one; zero otherwise.
    /// A sky's `stages` are its cloud layers: each is drawn over the outer box
    /// with its coordinates generated from the view direction (`TcGen::SkyCloud`).
    pub sky_cloud_height: f32,
    pub hidden: bool,
    /// Authored q3map area emitter metadata. This is compile-time material
    /// information and is deliberately independent from runtime shader-light
    /// promotion so the two systems can never double-count one surface.
    pub surface_light: Option<SurfaceLight>,
    /// Runtime-only light inferred from visible shader semantics (`glow`,
    /// additive emission, or an emissive companion map). This is classified
    /// independently from authored q3map_surfacelight so either interpretation
    /// can be A/B tested; the renderer prevents both from contributing at once.
    pub shader_light: Option<ShaderLightPromotion>,
    /// Procedural per-blade grass emitted by a JKA `surfaceSprites vertical` stage.
    pub grass: Option<GrassMaterial>,
    /// Grass-compatible vertical stages, retained independently instead of
    /// treating the first vertical sprite (possibly a billboard tree) as grass.
    pub grass_stages: Vec<GrassMaterial>,
    /// Raven QuickSprite stages (effects and native vegetation), kept off the
    /// ordinary BSP material path and distributed over triangles at runtime.
    pub surface_sprite_effects: Vec<SurfaceSpriteEffectMaterial>,
    /// Retail JKA's quick-sprite path finishes by re-enabling face culling even
    /// when the parent shader authored `cull twosided`. wgpu has no mutable GL
    /// cull state to leak between passes, so scene preparation uses this bit to
    /// reproduce the visible retail result deterministically for world geometry.
    pub surface_sprite_cull_quirk: bool,
    /// Fully view-facing independent BSP quads (TaystJK autoSprite).
    pub auto_sprite: bool,
    /// Camera-facing rectangular BSP quads about their long axis (TaystJK autoSprite2).
    pub auto_sprite2: bool,
    /// `deformVertexes` wave, bulge, normal and move steps, run by the world vertex shader.
    pub deforms: jka_assets::shader::VertexDeforms,
    /// False for the implicit "texture + map lighting" material synthesized when
    /// no shader script exists. This lets scene preparation keep that path in one
    /// draw call while explicit multi-pass scripts remain ordered passes.
    pub explicit: bool,
    /// At least one authored shader stage carries the classic id Tech 3
    /// `detail` marker. The enhanced fallback detail system must leave these
    /// materials alone rather than layering a second micro-detail treatment.
    pub authored_detail: bool,
}

impl SurfaceMaterial {
    /// One liquid per surface, priority slime > lava > water. Shaders such as
    /// textures/common/water2_water1_vjun1 declare both `surfaceparm slime` and
    /// `surfaceparm water`; only the winner may be promoted (acid, Ninja lava or
    /// ocean/river), so a sheet is never replaced or drawn twice. Collision and
    /// contents come from the BSP and are unaffected.
    pub fn resolve_exclusive_liquid(&mut self) {
        if self.acid_slime {
            self.thermal_lava = false;
        }
        if self.acid_slime || self.thermal_lava {
            self.water = false;
            self.water_deformed = false;
        }
    }
}

impl Default for SurfaceMaterial {
    fn default() -> Self {
        Self {
            no_picmip: false,
            clamp_time: None,
            stages: Vec::new(),
            surface_material: 0,
            force_sight_only: false,
            thermal_lava: false,
            acid_slime: false,
            seabed: false,
            deep_snow: false,
            ground_layer: Default::default(),
            thermal_emission: 0,
            glass_promotion: false,
            glass_tint: [1.0; 3],
            glass_reflectance: 0.04,
            cull: CullMode::Back,
            offset: false,
            sort: None,
            planar_reflection: false,
            authored_translucent: false,
            water: false,
            water_amplitude: crate::ocean::appearance::DEFAULT_PROMOTED_AMPLITUDE,
            water_deformed: false,
            foliage_wind: false,
            alpha_shadow: false,
            baked_shadow_texture: None,
            light_filter: false,
            no_fog: false,
            fog_volume: false,
            sky: false,
            skybox: None,
            sky_cloud_height: 0.0,
            hidden: false,
            surface_light: None,
            shader_light: None,
            grass: None,
            grass_stages: Vec::new(),
            surface_sprite_effects: Vec::new(),
            surface_sprite_cull_quirk: false,
            auto_sprite: false,
            auto_sprite2: false,
            deforms: Default::default(),
            explicit: false,
            authored_detail: false,
        }
    }
}

#[path = "materials/shared_pixels.rs"]
pub mod shared_pixels;
pub mod generated_height;
pub mod vision_normal;

use generated_height::generated_height_samples;
pub use shared_pixels::SharedPixels;

/// How `r_genNormalMaps` makes the normal map of a texture without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalRecipe {
    Rend2,
    /// Bump strength in hundredths, from what the surface is made of.
    Vision { strength: u8 },
}

impl NormalRecipe {
    /// Recipe of a shader in `r_genNormalMaps` mode 0 off, 1 Rend2, 2 VisionJK.
    fn for_shader(mode: u8, name: &str, definition: &Shader) -> Option<Self> {
        match mode {
            0 => None,
            1 => Some(Self::Rend2),
            // VisionJK gives lamps a glow and no bumps.
            _ if definition.surface_light > 0.0 => None,
            _ => vision_normal::strength(name).map(|strength| Self::Vision { strength }),
        }
    }

    /// Rend2 makes one for every stage image. VisionJK leaves out stages whose
    /// picture is no surface: glows, painted reflections and animations.
    fn suits(self, stage: &shader::Stage) -> bool {
        self == Self::Rend2
            || !(stage.glow || stage.animation.is_some() || matches!(stage.tc_gen, TcGen::Environment))
    }
}

#[derive(Debug, Clone)]
pub struct TextureData {
    pub label: String,
    /// Physical PK3/ZIP/loose file that supplied this image. Generated images
    /// use `None`; derived images inherit the source of their base texture.
    pub source: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    /// All mip levels, largest to smallest, tightly packed. For non-mipmapped
    /// images this contains only the base level.
    pub rgba: SharedPixels<u8>,
    /// Optional native FP16 texels, RGBA channel order. Used by HDR lightmaps.
    /// When present, upload ignores `rgba` for rendering but keeps it as an
    /// inspector/AO fallback copy.
    pub rgba16f: Option<SharedPixels<u16>>,
    pub mip_level_count: u32,
    pub clamp: bool,
    /// Color textures use sRGB sampling; data maps stay linear.
    pub srgb: bool,
}

impl TextureData {
    pub fn intern_pixels(&mut self) {
        self.rgba = self.rgba.interned();
        if let Some(pixels) = self.rgba16f.as_mut() { *pixels = pixels.interned(); }
    }
    /// Retained CPU pixel allocations, including all mips and the FP16 copy.
    pub fn pixel_storage_bytes(&self) -> usize {
        self.rgba.capacity()
            + self.rgba16f.as_ref().map_or(0, |pixels| pixels.capacity() * 2)
    }
}

/// Shared missing-material placeholder used by renderer paths that resolve a
/// real shader/image qpath. Missing assets must remain visibly broken instead
/// of silently turning into the white fallback used for intentional $whiteimage.
pub fn missing_texture_data() -> TextureData {
    const SIZE: usize = 16;
    let mut rgba = vec![0_u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let index = (y * SIZE + x) * 4;
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            let checker = ((x / 4) + (y / 4)) % 2 == 0;
            let color = if border {
                [0_u8, 0_u8, 0_u8, 255_u8]
            } else if checker {
                [255_u8, 0_u8, 255_u8, 255_u8]
            } else {
                [0_u8, 0_u8, 0_u8, 255_u8]
            };
            rgba[index..index + 4].copy_from_slice(&color);
        }
    }
    TextureData {
        label: "missing texture fallback".to_owned(),
        source: None,
        width: SIZE as u32,
        height: SIZE as u32,
        rgba: (rgba).into(),
        rgba16f: None,
        mip_level_count: 1,
        clamp: true,
        srgb: true,
    }
}

#[derive(Debug, Clone)]
pub struct ShaderDefinitionOrigin {
    pub file: String,
    /// Physical PK3/ZIP/loose file that supplied this definition. Kept so
    /// PBR base-color replacements can be scoped to the material package that
    /// authored them instead of becoming unconditional global overrides.
    pub source: PathBuf,
    pub mtr_override: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ShaderLibraryDiagnostics {
    pub shader_files: usize,
    pub mtr_files: usize,
    pub shader_definitions: usize,
    pub mtr_definitions: usize,
    pub origins: BTreeMap<String, ShaderDefinitionOrigin>,
    /// Time spent pulling shader text out of PK3/loose assets.
    pub read_ms: f64,
    /// Sum of CPU time spent parsing individual shader files. With workers this
    /// can exceed wall time because several files parse concurrently.
    pub parse_cpu_ms: f64,
    /// Wall time from the first parse submission until all parses completed.
    pub parse_wall_ms: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TextureLoadStats {
    pub preload_wall_ms: f64,
    pub read_ms: f64,
    pub decode_ms: f64,
    pub mip_ms: f64,
    pub decoded_images: usize,
    /// Preloaded images and decode time (summed over workers) by file type:
    /// tga, jpg, png.
    pub format_images: [u32; 3],
    pub format_decode_ms: [f64; 3],
    /// Serial time spent in `Textures::generated_normal` (filter + mip chain).
    pub generated_normal_ms: f64,
    pub generated_normals: usize,
}

/// Readers lent to texture preload jobs. A job takes an idle reader (or forks a
/// new one) so concurrent jobs never share an archive handle, then returns it.
struct TextureReaders {
    idle: std::sync::Mutex<Vec<AssetSearchPath>>,
    template: std::sync::Mutex<AssetSearchPath>,
    overrides_allowed: bool,
}

impl TextureReaders {
    /// First readable candidate, with the same stock-before-override order the
    /// loader thread used to apply: when overrides are disabled, retail
    /// providers are tried for every candidate before ordinary reads.
    fn read_first(
        &self,
        candidates: &[String],
    ) -> Result<Option<(String, PathBuf, Vec<u8>)>, String> {
        let lent = self
            .idle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop();
        let mut assets = lent.unwrap_or_else(|| {
            self.template
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .fork()
        });
        let result = (|| {
            if let Some((name, asset)) = read_pbr_override(&mut assets, candidates)? {
                return Ok(Some((name, asset.source, asset.bytes)));
            }
            if !self.overrides_allowed {
                for name in candidates {
                    let asset = assets
                        .read_stock(name, MAX_TEXTURE_FILE_BYTES)
                        .map_err(|error| format!("{name}: {error}"))?;
                    if let Some(asset) = asset {
                        return Ok(Some((name.clone(), asset.source, asset.bytes)));
                    }
                }
            }
            for name in candidates {
                let asset = assets
                    .read(name, MAX_TEXTURE_FILE_BYTES)
                    .map_err(|error| format!("{name}: {error}"))?;
                if let Some(asset) = asset {
                    return Ok(Some((name.clone(), asset.source, asset.bytes)));
                }
            }
            Ok(None)
        })();
        self.idle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(assets);
        result
    }
}

enum TexturePreloadOutcome {
    Missing,
    ReadError(String),
    Decoded(Result<(TextureData, f64, f64, u64), String>),
}

/// One finished `Textures::predecode` read and decode.
struct PredecodedTexture {
    source: PathBuf,
    read_ms: f64,
    decoded: Result<(TextureData, f64, f64, u64), String>,
}

struct TexturePreloadResult {
    key: (String, bool, bool),
    read_ms: f64,
    outcome: TexturePreloadOutcome,
}

/// A started `Textures::preload_start` batch awaiting `preload_finish`.
pub struct TexturePreload {
    pending: Vec<crate::map_jobs::JobHandle<TexturePreloadResult>>,
    started: Instant,
}

pub fn shader_library(
    assets: &mut AssetSearchPath,
    warnings: &mut Vec<String>,
    enable_mtr: bool,
) -> Result<(BTreeMap<String, Shader>, ShaderLibraryDiagnostics), String> {
    shader_library_internal(assets, warnings, None, enable_mtr)
}

pub fn shader_library_with_jobs(
    assets: &mut AssetSearchPath,
    warnings: &mut Vec<String>,
    jobs: &MapJobPool,
    enable_mtr: bool,
) -> Result<(BTreeMap<String, Shader>, ShaderLibraryDiagnostics), String> {
    shader_library_internal(assets, warnings, Some(jobs), enable_mtr)
}

/// Immutable definitions shared by the world and CGame on an identical VFS
/// snapshot. Loose shader files remain live-editable and bypass this cache.
/// Package replacement/refresh creates a new VFS index token. Remember at most
/// three library snapshots, not archive handles or per-map GPU resources.
/// Only the most recently used one is kept alive by this cache (a library is
/// about 30 MiB; the menu and a pure server use different indexes); the others
/// are found again only while a scene or presenter still holds them.
#[derive(Clone, PartialEq, Eq)]
struct SharedShaderKey {
    index: jka_assets::pk3::VfsIndexToken,
    overrides: bool,
    enable_mtr: bool,
}
struct SharedShaderEntry {
    key: SharedShaderKey,
    library: std::sync::Weak<BTreeMap<String, Shader>>,
    /// Set on the newest entry only.
    pinned: Option<Arc<BTreeMap<String, Shader>>>,
    diagnostics: ShaderLibraryDiagnostics,
    warnings: Vec<String>,
}

/// Make the last entry the only pinned one.
fn pin_newest_shader_library(entries: &mut [SharedShaderEntry], newest: &Arc<BTreeMap<String, Shader>>) {
    let last = entries.len().saturating_sub(1);
    for (index, entry) in entries.iter_mut().enumerate() {
        entry.pinned = (index == last).then(|| Arc::clone(newest));
    }
}
static SHARED_SHADER_LIBRARIES: std::sync::OnceLock<std::sync::Mutex<Vec<SharedShaderEntry>>> = std::sync::OnceLock::new();

pub fn shared_shader_library(
    assets: &mut AssetSearchPath,
    warnings: &mut Vec<String>,
    jobs: Option<&MapJobPool>,
    enable_mtr: bool,
) -> Result<(Arc<BTreeMap<String, Shader>>, ShaderLibraryDiagnostics), String> {
    let key = SharedShaderKey { index: assets.index_token(), overrides: assets.asset_overrides_allowed(), enable_mtr };
    let cache = SHARED_SHADER_LIBRARIES.get_or_init(Default::default);
    {
        let mut entries = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(pos) = entries.iter().position(|entry| entry.key == key) {
            let entry = entries.remove(pos);
            // Nothing holds an unpinned library any more: parse it again.
            if let Some(library) = entry.library.upgrade() {
                let mut diagnostics = entry.diagnostics.clone();
                diagnostics.read_ms = 0.0;
                diagnostics.parse_cpu_ms = 0.0;
                diagnostics.parse_wall_ms = 0.0;
                warnings.extend(entry.warnings.iter().cloned());
                entries.push(entry);
                pin_newest_shader_library(&mut entries, &library);
                drop(entries);
                if let Some(jobs) = jobs { jobs.mark_reused(Task::MapShaderParse); }
                rverbose!(1, "[SHADER LIBRARY] reused {} parsed definitions", library.len());
                return Ok((library, diagnostics));
            }
        }
    }
    // The index token intentionally does not change when the contents of an
    // existing loose file are edited. Do not publish such libraries into the
    // index-keyed cache (including .oshader and enabled .mtr overrides).
    let cacheable = !assets.names().any(|name| {
        name.starts_with("shaders/") && (name.ends_with(".shader") || name.ends_with(".oshader")
            || (enable_mtr && name.ends_with(".mtr"))) && assets.loose_file_path(name).is_some()
    });
    let mut parse_warnings = Vec::new();
    let (library, diagnostics) = shader_library_internal(assets, &mut parse_warnings, jobs, enable_mtr)?;
    let library = Arc::new(library);
    warnings.extend(parse_warnings.iter().cloned());
    if cacheable && !jobs.is_some_and(MapJobPool::is_superseded) {
        let mut entries = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Concurrent cold misses may parse independently; never block a map
        // worker waiting for another loader whose jobs need that worker pool.
        // Publish only complete immutable results.
        // A concurrent miss that published first wins, so both callers share
        // one copy.
        if let Some(published) = entries.iter().find(|entry| entry.key == key).and_then(|entry| entry.library.upgrade()) {
            return Ok((published, diagnostics));
        }
        entries.retain(|entry| entry.key != key);
        if entries.len() >= 3 { entries.remove(0); }
        entries.push(SharedShaderEntry {
            key, library: Arc::downgrade(&library), pinned: None,
            diagnostics: diagnostics.clone(), warnings: parse_warnings,
        });
        pin_newest_shader_library(&mut entries, &library);
    }
    Ok((library, diagnostics))
}

fn shader_library_internal(
    assets: &mut AssetSearchPath,
    warnings: &mut Vec<String>,
    jobs: Option<&MapJobPool>,
    enable_mtr: bool,
) -> Result<(BTreeMap<String, Shader>, ShaderLibraryDiagnostics), String> {
    // Load ordinary .shader definitions, Rend2's optional .mtr overrides,
    // then renderer-independent JaPro .oshader overrides. Within the override
    // group the first file wins, matching JaPro's prepended shader text.
    // File IO remains serialized through one AssetSearchPath (ZipArchive is
    // stateful); the CPU-heavy tokenization/parser work can run on map workers.
    let shader_files: Vec<_> = assets
        .names()
        .filter(|name| name.starts_with("shaders/") && name.ends_with(".shader"))
        .map(str::to_owned)
        .collect();
    let override_shader_files: Vec<_> = assets
        .names()
        .filter(|name| name.starts_with("shaders/") && name.ends_with(".oshader"))
        .map(str::to_owned)
        .collect::<Vec<_>>().into_iter().rev().collect();
    let available_material_files: Vec<_> = assets
        .names()
        .filter(|name| name.starts_with("shaders/") && name.ends_with(".mtr"))
        .map(str::to_owned)
        .collect();
    let material_files: Vec<_> = if enable_mtr {
        available_material_files.clone()
    } else {
        Vec::new()
    };

    let mut diagnostics = ShaderLibraryDiagnostics {
        shader_files: shader_files.len() + override_shader_files.len(),
        mtr_files: material_files.len(),
        ..Default::default()
    };

    struct ParsedFile {
        name: String,
        source: PathBuf,
        override_existing: bool,
        mtr_override: bool,
        parsed: Result<(BTreeMap<String, Shader>, Vec<String>), String>,
        parse_ms: f64,
    }

    let parse_wall_started = Instant::now();
    let file_groups = [
        (&shader_files, false, false),
        (&material_files, true, true),
        (&override_shader_files, true, false),
    ];
    let mut read_file = |name: &str| -> Result<Asset, String> {
        let read_started = Instant::now();
        let asset = assets
            .read(name, 8 * 1024 * 1024)
            .map_err(|e| e.to_string())?
            .ok_or("indexed material definition vanished")?;
        diagnostics.read_ms += read_started.elapsed().as_secs_f64() * 1000.0;
        Ok(asset)
    };
    let mut parsed_files = Vec::with_capacity(shader_files.len() + override_shader_files.len() + material_files.len());
    if let Some(jobs) = jobs {
        let mut handles = Vec::with_capacity(shader_files.len() + override_shader_files.len() + material_files.len());
        for (files, override_existing, mtr_override) in file_groups {
            for name in files {
                let asset = read_file(name)?;
                let name = name.clone();
                let source = asset.source;
                let bytes = asset.bytes;
                handles.push(jobs.submit(Task::MapShaderParse, move || {
                    let started = Instant::now();
                    let parsed = shader::parse_recovering(&String::from_utf8_lossy(&bytes));
                    ParsedFile {
                        name,
                        source,
                        override_existing,
                        mtr_override,
                        parsed,
                        parse_ms: started.elapsed().as_secs_f64() * 1000.0,
                    }
                })?);
            }
        }
        // Join in submission order so ordinary shader precedence remains byte-for-byte
        // compatible with the old sequential loader even though parsing ran in parallel.
        for handle in handles {
            parsed_files.push(handle.join()?);
        }
    } else {
        for (files, override_existing, mtr_override) in file_groups {
            for name in files {
                let asset = read_file(name)?;
                let started = Instant::now();
                let parsed = shader::parse_recovering(&String::from_utf8_lossy(&asset.bytes));
                parsed_files.push(ParsedFile {
                    name: name.clone(),
                    source: asset.source,
                    override_existing,
                    mtr_override,
                    parsed,
                    parse_ms: started.elapsed().as_secs_f64() * 1000.0,
                });
            }
        }
    }
    diagnostics.parse_wall_ms = parse_wall_started.elapsed().as_secs_f64() * 1000.0;

    let mut shaders = BTreeMap::new();
    for file in parsed_files {
        diagnostics.parse_cpu_ms += file.parse_ms;
        match file.parsed {
            Ok((parsed, parse_warnings)) => {
                for warning in parse_warnings {
                    warnings.push(format!("{}: {warning}", file.name));
                }
                if file.mtr_override {
                    diagnostics.mtr_definitions += parsed.len();
                } else {
                    diagnostics.shader_definitions += parsed.len();
                }
                for (shader_name, shader) in parsed {
                    if file.override_existing {
                        shaders.insert(shader_name.clone(), shader);
                        diagnostics.origins.insert(
                            shader_name,
                            ShaderDefinitionOrigin {
                                file: file.name.clone(),
                                source: file.source.clone(),
                                mtr_override: file.mtr_override,
                            },
                        );
                    } else if let std::collections::btree_map::Entry::Vacant(entry) =
                        shaders.entry(shader_name.clone())
                    {
                        entry.insert(shader);
                        diagnostics.origins.insert(
                            shader_name,
                            ShaderDefinitionOrigin {
                                file: file.name.clone(),
                                source: file.source.clone(),
                                mtr_override: false,
                            },
                        );
                    }
                }
            }
            Err(error) => warnings.push(format!("{}: {error}", file.name)),
        }
    }
    if !override_shader_files.is_empty() {
        warnings.push(format!(
            "Loaded {} .oshader override file(s)",
            override_shader_files.len()
        ));
    }
    if !material_files.is_empty() {
        warnings.push(format!(
            "Rend2: loaded {} .mtr file(s), {} material definition(s)",
            material_files.len(),
            diagnostics.mtr_definitions
        ));
    } else if !enable_mtr && !available_material_files.is_empty() {
        warnings.push(format!(
            "Rend2: r_pbr is off; ignored {} .mtr file(s) and kept normal JKA .shader/implicit materials",
            available_material_files.len()
        ));
    }
    Ok((shaders, diagnostics))
}

pub struct Textures {
    /// `predecode` results waiting for the load that asks for them.
    predecoded: BTreeMap<(String, bool, bool), PredecodedTexture>,
    shader_policy_cache: BTreeMap<(usize, bool, bool), usize>,
    pub images: Vec<TextureData>,
    cache: BTreeMap<(String, bool, bool), Option<usize>>,
    /// Actual errors that caused normal texture loads to return None.
    /// Only failed loads are recorded; consulted solely by map-load diagnostics.
    load_failures: BTreeMap<(String, bool, bool), String>,
    /// Source-affine cache for active `.mtr` dependencies. The same qpath may
    /// legitimately resolve to a different image when owned by a different
    /// material provider, so it must not alias the ordinary global VFS cache.
    source_cache: BTreeMap<(String, bool, bool, PathBuf), Option<usize>>,
    generated_normal_cache: BTreeMap<(usize, NormalRecipe), usize>,
    pub warnings: Vec<String>,
    pub load_stats: TextureLoadStats,
    /// Earlier decodes of this same map that identical requests may copy.
    seed: Option<TextureSeed>,
    /// Content hash of each image (0 = not a plain decode), aligned with `images`.
    hashes: Vec<u64>,
    /// Hash of the decode that produced the image about to be pushed.
    last_hash: u64,
    /// `videoMap` cinematics. Each owns a placeholder entry in `images` that the
    /// renderer overwrites with decoded frames.
    pub videos: Vec<VideoSource>,
    video_cache: BTreeMap<String, Option<usize>>,
    /// Resolve normal/RMO/roughness/metallic/height/specular companions.
    /// Map preparation clears it when r_pbr is off; emissive stays.
    pbr_companions: bool,
    /// Heights for parallax (`MapPrepareOptions::relief_heights`): 0 only what r_pbr
    /// loads, 1 authored height maps, 2 also heights made from the base images.
    relief_heights: u8,
    /// `describe` leaves `shader_light` to `resolve_shader_lights`.
    defer_shader_lights: bool,
}

/// A `videoMap` texture. MP4 sources keep the original RoQ as a fallback
/// so that a decoder failure never silently removes vanilla cinematics.
#[derive(Debug, Clone)]
pub enum VideoSourceData {
    Roq(Arc<[u8]>),
    Mp4 {
        bytes: Arc<[u8]>,
        info: crate::media_mp4::Mp4Info,
        fallback_roq: Option<Arc<[u8]>>,
    },
}

#[derive(Debug, Clone)]
pub struct VideoSource {
    pub texture: usize,
    pub name: String,
    pub data: VideoSourceData,
}

impl Textures {
    /// Adopt a worker-local registry. All worker indices are rebased; existing
    /// live keys and indices win. Pixel storage is already interned.
    pub fn merge_gameplay_media(&mut self, mut other: Self) -> usize {
        let base = self.images.len();
        self.hashes.resize(base, 0);
        other.hashes.resize(other.images.len(), 0);
        self.images.append(&mut other.images);
        self.hashes.append(&mut other.hashes);
        for (key, index) in other.cache { self.cache.entry(key).or_insert(index.map(|i| base + i)); }
        for (key, index) in other.source_cache { self.source_cache.entry(key).or_insert(index.map(|i| base + i)); }
        for ((index, a, b), value) in other.shader_policy_cache {
            self.shader_policy_cache.entry((base + index, a, b)).or_insert(base + value);
        }
        for ((index, recipe), value) in other.generated_normal_cache {
            self.generated_normal_cache.entry((base + index, recipe)).or_insert(base + value);
        }
        for (key, index) in other.video_cache { self.video_cache.entry(key).or_insert(index.map(|i| base + i)); }
        for mut video in other.videos { video.texture += base; self.videos.push(video); }
        base
    }

    pub fn set_seed(&mut self, seed: TextureSeed) {
        self.seed = Some(seed);
    }

    /// Read and decode uncached `requests` in parallel for the loads that
    /// follow. Unlike `preload` this installs nothing: `decode` takes each
    /// result when its own request comes up, so image indices, warnings and
    /// missing-image handling are those of the serial path. Call
    /// `finish_predecoded` once the loads are done.
    pub fn predecode(&mut self, assets: &AssetSearchPath, requests: &[(String, bool, bool)]) {
        use rayon::prelude::*;
        let readers = TextureReaders {
            idle: std::sync::Mutex::new(Vec::new()),
            template: std::sync::Mutex::new(assets.fork()),
            overrides_allowed: assets.asset_overrides_allowed(),
        };
        let seed = self.seed.as_ref();
        let cache = &self.cache;
        let decoded: Vec<_> = requests
            .par_iter()
            .filter_map(|(path, clamp, srgb)| {
                crate::thread_activity::label_rayon_worker();
                let path = path.replace('\\', "/").to_ascii_lowercase();
                let key = (path, *clamp, *srgb);
                if cache.contains_key(&key) {
                    return None;
                }
                let read_started = Instant::now();
                // Missing or unreadable: the serial load reports it.
                let (name, source, bytes) =
                    readers.read_first(&texture_lookup_candidates(&key.0)).ok()??;
                let read_ms = read_started.elapsed().as_secs_f64() * 1000.0;
                let decoded = decode_texture_seeded(seed, &name, &bytes, *clamp, *srgb);
                Some((key, PredecodedTexture { source, read_ms, decoded }))
            })
            .collect();
        self.predecoded.extend(decoded);
    }

    /// Release the seed and the `predecode` results no load asked for.
    pub fn finish_predecoded(&mut self) {
        self.predecoded = BTreeMap::new();
        self.seed = None;
    }

    /// Per-image content hashes for the next preparation's `TextureSeed`.
    pub fn content_hashes(&self) -> Vec<u64> {
        let mut hashes = self.hashes.clone();
        hashes.resize(self.images.len(), 0);
        hashes
    }

    fn push_image(&mut self, mut image: TextureData) {
        image.intern_pixels();
        self.hashes.resize(self.images.len(), 0);
        self.hashes.push(std::mem::take(&mut self.last_hash));
        self.images.push(image);
    }

    pub fn new() -> Self {
        Self {
            shader_policy_cache: BTreeMap::new(),
            seed: None,
            predecoded: BTreeMap::new(),
            hashes: Vec::new(),
            last_hash: 0,
            videos: Vec::new(),
            video_cache: BTreeMap::new(),
            images: Vec::new(),
            cache: BTreeMap::new(),
            load_failures: BTreeMap::new(),
            source_cache: BTreeMap::new(),
            generated_normal_cache: BTreeMap::new(),
            warnings: Vec::new(),
            load_stats: TextureLoadStats::default(),
            pbr_companions: true,
            relief_heights: 0,
            defer_shader_lights: false,
        }
    }

    /// Materials described from here on get their promoted light from
    /// `resolve_shader_lights`, which reads all their images in parallel.
    pub fn defer_shader_lights(&mut self) {
        self.defer_shader_lights = true;
    }

    pub fn set_pbr_companions(&mut self, enabled: bool) {
        self.pbr_companions = enabled;
    }

    pub fn set_relief_heights(&mut self, heights: u8) {
        self.relief_heights = heights;
    }

    /// Keep authored loading policies separate when shaders share an image qpath.
    fn shader_texture(&mut self, index: usize, no_mipmaps: bool, no_picmip: bool) -> usize {
        if !no_mipmaps && !no_picmip {
            return index;
        }
        // Cinematics must retain the texture index updated by the video player.
        if self.videos.iter().any(|video| video.texture == index) {
            return index;
        }
        let key = (index, no_mipmaps, no_picmip);
        if let Some(&cached) = self.shader_policy_cache.get(&key) {
            return cached;
        }
        let mut image = self.images[index].clone();
        if no_mipmaps {
            image.mip_level_count = 1;
            image.rgba.truncate(image.width as usize * image.height as usize * 4);
            if let Some(pixels) = image.rgba16f.as_mut() {
                pixels.truncate(image.width as usize * image.height as usize * 4);
            }
        }
        let variant = self.images.len();
        self.push_image(image);
        self.shader_policy_cache.insert(key, variant);
        variant
    }

    /// A legacy `videoMap` may name `foo` or `foo.roq`. Prefer `foo.mp4`
    /// (H.264 only) when Windows Media Foundation can play it; otherwise keep
    /// the original RoQ. The material's shader syntax never changes.
    pub fn load_video(&mut self, assets: &mut AssetSearchPath, path: &str) -> Option<usize> {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        if let Some(value) = self.video_cache.get(&path) {
            return *value;
        }
        let stem = path.strip_suffix(".roq")
            .or_else(|| path.strip_suffix(".mp4"))
            .unwrap_or(&path);
        let mp4_name = format!("{stem}.mp4");
        let roq_name = format!("{stem}.roq");

        // The backend opens on a worker; decoding failure falls back to RoQ.
        // On non-Windows targets RoQ remains the portable default.
        let mut promoted = None;
        if cfg!(windows) {
            match assets.read(&mp4_name, MAX_VIDEO_FILE_BYTES) {
                Ok(Some(asset)) => match crate::media_mp4::probe_h264_mp4(&asset.bytes) {
                    Ok(info) => {
                        // Read fallback now while the asset VFS is available;
                        // the GPU/render thread has no AssetSearchPath handle.
                        let fallback_roq = assets.read(&roq_name, MAX_VIDEO_FILE_BYTES)
                            .ok().flatten()
                            .and_then(|fallback| {
                                let bytes: Arc<[u8]> = fallback.bytes.into();
                                jka_assets::roq::RoqVideo::open(Arc::clone(&bytes))
                                    .ok().map(|_| bytes)
                            });
                        promoted = Some((
                            mp4_name.clone(), asset.source, info.width, info.height,
                            VideoSourceData::Mp4 {
                                bytes: asset.bytes.into(), info, fallback_roq,
                            },
                        ));
                    }
                    Err(error) => self.warnings.push(format!(
                        "{mp4_name}: MP4 promotion rejected ({error}); trying RoQ"
                    )),
                },
                Ok(None) => {}, // Optional promotion: normal for vanilla maps.
                Err(error) => self.warnings.push(format!(
                    "{mp4_name}: {error}; trying RoQ"
                )),
            }
        }

        let source = if let Some(source) = promoted {
            Some(source)
        } else {
            match assets.read(&roq_name, MAX_VIDEO_FILE_BYTES) {
                Ok(Some(asset)) => {
                    let bytes: Arc<[u8]> = asset.bytes.into();
                    match jka_assets::roq::RoqVideo::open(Arc::clone(&bytes)) {
                        Ok(video) => Some((
                            roq_name.clone(), asset.source, video.width(), video.height(),
                            VideoSourceData::Roq(bytes),
                        )),
                        Err(error) => {
                            self.warnings.push(format!("{roq_name}: {error}"));
                            None
                        }
                    }
                }
                Ok(None) => {
                    self.warnings.push(format!("{roq_name}: video not found"));
                    None
                }
                Err(error) => {
                    self.warnings.push(format!("{roq_name}: {error}"));
                    None
                }
            }
        };
        let value = source.map(|(name, physical_source, width, height, data)| {
            let mut rgba = vec![0u8; (width * height * 4) as usize];
            rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            let index = self.images.len();
            self.push_image(TextureData {
                label: format!("{name} [video]"),
                source: Some(physical_source),
                width,
                height,
                rgba: (rgba).into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: false,
                srgb: true,
            });
            self.videos.push(VideoSource { texture: index, name, data });
            index
        });
        self.video_cache.insert(path, value);
        value
    }

    pub fn load_failure(&self, path: &str, clamp: bool, srgb: bool) -> Option<&str> {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        self.load_failures
            .get(&(path, clamp, srgb))
            .map(String::as_str)
    }

    pub fn load(&mut self, assets: &mut AssetSearchPath, path: &str, clamp: bool) -> Option<usize> {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        if let Some(&value) = self.cache.get(&(path.clone(), clamp, true)) {
            if value.is_none() {
                self.load_failures
                    .entry((path.clone(), clamp, true))
                    .or_insert_with(|| "negative cached image lookup (prior optional request)".into());
            }
            return value;
        }
        let result = self.decode(assets, &path, clamp, true);
        let value = match result {
            Ok(image) => {
                let index = self.images.len();
                self.push_image(image);
                Some(index)
            }
            Err(error) => {
                self.load_failures.insert((path.clone(), clamp, true), error.clone());
                self.warnings.push(error);
                None
            }
        };
        self.cache.insert((path, clamp, true), value);
        value
    }

    /// Resolve an active material dependency from the same physical provider as
    /// the `.mtr` first, then fall back to ordinary JKA VFS lookup if that
    /// provider does not contain the requested image.
    pub fn load_from_source(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        source: &Path,
    ) -> Option<usize> {
        self.load_with_source(assets, path, clamp, true, source, true)
    }

    pub fn load_optional_linear_from_source(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        source: &Path,
    ) -> Option<usize> {
        self.load_with_source(assets, path, clamp, false, source, false)
    }

    pub fn load_optional_srgb_from_source(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        source: &Path,
    ) -> Option<usize> {
        self.load_with_source(assets, path, clamp, true, source, false)
    }

    fn load_with_source(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        srgb: bool,
        source: &Path,
        warn: bool,
    ) -> Option<usize> {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        let key = (path.clone(), clamp, srgb, source.to_path_buf());
        if let Some(value) = self.source_cache.get(&key) {
            return *value;
        }
        let result = self.decode_from_source(assets, &path, clamp, srgb, source);
        let value = match result {
            Ok(image) => {
                let index = self.images.len();
                self.push_image(image);
                Some(index)
            }
            Err(error) => {
                if warn {
                    self.warnings.push(error);
                }
                None
            }
        };
        self.source_cache.insert(key, value);
        value
    }

    /// Load an optional linear-data texture without emitting a missing-texture warning.
    pub fn load_optional_linear(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
    ) -> Option<usize> {
        self.load_optional(assets, path, clamp, false)
    }

    /// Load an optional sRGB companion texture without emitting a missing-texture warning.
    pub fn load_optional_srgb(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
    ) -> Option<usize> {
        self.load_optional(assets, path, clamp, true)
    }

    fn load_optional(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        srgb: bool,
    ) -> Option<usize> {
        let path = path.replace('\\', "/").to_ascii_lowercase();
        if let Some(value) = self.cache.get(&(path.clone(), clamp, srgb)) {
            return *value;
        }
        let value = self.decode(assets, &path, clamp, srgb).ok().map(|image| {
            let index = self.images.len();
            self.push_image(image);
            index
        });
        self.cache.insert((path, clamp, srgb), value);
        value
    }

    /// Read and decode `requests` on the map workers, and wait for them.
    #[allow(dead_code)]
    pub fn preload(
        &mut self,
        assets: &AssetSearchPath,
        requests: &[(String, bool, bool)],
        jobs: &MapJobPool,
    ) -> Result<(), String> {
        let pending = self.preload_start(assets, requests, jobs)?;
        self.preload_finish(pending)
    }

    /// Queue every uncached request on the map workers and return at once. Each
    /// job reads its own file (through a private reader over the shared VFS
    /// index) and decodes it, so the calling thread is free for other work until
    /// `preload_finish`; it must not touch `self` in between.
    pub fn preload_start(
        &mut self,
        assets: &AssetSearchPath,
        requests: &[(String, bool, bool)],
        jobs: &MapJobPool,
    ) -> Result<TexturePreload, String> {
        let started = Instant::now();
        let readers = Arc::new(TextureReaders {
            idle: std::sync::Mutex::new(Vec::new()),
            template: std::sync::Mutex::new(assets.fork()),
            overrides_allowed: assets.asset_overrides_allowed(),
        });
        let mut pending = Vec::new();
        for (path, clamp, srgb) in requests {
            let path = path.replace('\\', "/").to_ascii_lowercase();
            let key = (path.clone(), *clamp, *srgb);
            if self.cache.contains_key(&key) {
                continue;
            }
            let candidates = texture_lookup_candidates(&path);

            let clamp = *clamp;
            let srgb = *srgb;
            let seed = self.seed.clone();
            let readers = Arc::clone(&readers);
            let handle = jobs.submit(Task::MapTextureDecode, move || {
                let read_started = Instant::now();
                let found = readers.read_first(&candidates);
                let read_ms = read_started.elapsed().as_secs_f64() * 1000.0;
                let outcome = match found {
                    Err(error) => TexturePreloadOutcome::ReadError(error),
                    Ok(None) => TexturePreloadOutcome::Missing,
                    Ok(Some((name, source, bytes))) => TexturePreloadOutcome::Decoded(
                        decode_texture_seeded(seed.as_ref(), &name, &bytes, clamp, srgb).map(
                            |(mut image, decode_ms, mip_ms, hash)| {
                                image.source = Some(source);
                                (image, decode_ms, mip_ms, hash)
                            },
                        ),
                    ),
                };
                TexturePreloadResult { key, read_ms, outcome }
            })?;
            pending.push(handle);
        }
        Ok(TexturePreload { pending, started })
    }

    /// Wait for a `preload_start` batch and install its images.
    pub fn preload_finish(&mut self, preload: TexturePreload) -> Result<(), String> {
        // Resolve in request order so texture indices remain deterministic.
        for handle in preload.pending {
            let TexturePreloadResult { key, read_ms, outcome } = handle.join()?;
            self.load_stats.read_ms += read_ms;
            match outcome {
                // Not found anywhere: leave it uncached so a later load can warn.
                TexturePreloadOutcome::Missing => {}
                TexturePreloadOutcome::ReadError(error) => {
                    // Mirror normal texture loading: an unreadable image is
                    // unavailable, not a fatal error for the entire map. This
                    // includes malformed PK3 entries that fail ZIP CRC checks.
                    self.load_failures.insert(key.clone(), error.clone());
                    self.warnings.push(format!("Texture preload: {error}"));
                    self.cache.insert(key, None);
                },
                TexturePreloadOutcome::Decoded(Ok((image, decode_ms, mip_ms, hash))) => {
                    let format = match image.label.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
                        "tga" => Some(0),
                        "jpg" | "jpeg" => Some(1),
                        "png" => Some(2),
                        _ => None,
                    };
                    if let Some(format) = format {
                        self.load_stats.format_images[format] += 1;
                        self.load_stats.format_decode_ms[format] += decode_ms;
                    }
                    let index = self.images.len();
                    self.last_hash = hash;
                    self.push_image(image);
                    self.cache.insert(key, Some(index));
                    self.load_stats.decode_ms += decode_ms;
                    self.load_stats.mip_ms += mip_ms;
                    self.load_stats.decoded_images += 1;
                }
                TexturePreloadOutcome::Decoded(Err(error)) => {
                    self.load_failures.insert(key.clone(), error.clone());
                    self.warnings.push(error);
                    self.cache.insert(key, None);
                }
            }
        }
        self.load_stats.preload_wall_ms += preload.started.elapsed().as_secs_f64() * 1000.0;
        Ok(())
    }


    /// Normal map made from a base image, once per recipe. Not kept on disk:
    /// making one takes a few milliseconds.
    pub fn generated_normal(&mut self, base_index: usize, recipe: NormalRecipe) -> Option<usize> {
        if let Some(&index) = self.generated_normal_cache.get(&(base_index, recipe)) {
            return Some(index);
        }
        let started = Instant::now();
        let image = match recipe {
            NormalRecipe::Rend2 => self.rend2_normal(base_index)?,
            NormalRecipe::Vision { strength } => self.vision_normal(base_index, strength)?,
        };
        let index = self.images.len();
        self.load_stats.generated_normal_ms += started.elapsed().as_secs_f64() * 1000.0;
        self.load_stats.generated_normals += 1;
        self.push_image(image);
        self.generated_normal_cache.insert((base_index, recipe), index);
        Some(index)
    }

    fn vision_normal(&self, base_index: usize, strength: u8) -> Option<TextureData> {
        let base = self.images.get(base_index)?;
        let pixels = base.rgba.get(..base.width as usize * base.height as usize * 4)?;
        if pixels.is_empty() {
            return None;
        }
        let (normal, width, height) =
            vision_normal::generate(pixels, base.width, base.height, base.clamp, strength);
        let (rgba, mip_level_count) = build_normal_height_mip_chain(width, height, normal);
        Some(TextureData {
            label: format!("{} [VisionJK generated normal {strength}]", base.label),
            source: base.source.clone(),
            width,
            height,
            rgba: rgba.into(),
            rgba16f: None,
            mip_level_count,
            clamp: base.clamp,
            srgb: false,
        })
    }

    /// Rend2 compatibility path: port of rd-rend2 RGBAtoNormal().
    /// Converts diffuse RGB to a height field, levels it, then runs the same
    /// 3x3 Sobel filter used by OpenJK/Rend2. Alpha retains the generated
    /// height channel just like IMGTYPE_NORMALHEIGHT.
    fn rend2_normal(&self, base_index: usize) -> Option<TextureData> {
        use rayon::prelude::*;

        // Borrow the source rather than cloning it: its RGBA buffer carries the whole
        // mip chain, and this runs once per material base texture.
        let base = self.images.get(base_index)?;
        let width = base.width as usize;
        let height = base.height as usize;
        if width == 0 || height == 0 || base.rgba.len() < width * height * 4 {
            return None;
        }
        let (base_width, base_height) = (base.width, base.height);
        let base_clamp = base.clamp;
        let base_label = base.label.clone();
        let base_source = base.source.clone();

        let mut rgba = vec![0_u8; width * height * 4];
        for (dst, value) in rgba
            .chunks_exact_mut(4)
            .zip(generated_height_samples(&base.rgba[..width * height * 4]))
        {
            dst[3] = value;
        }

        let coord = |value: isize, limit: usize, clamp: bool| -> usize {
            if clamp {
                value.clamp(0, limit.saturating_sub(1) as isize) as usize
            } else {
                value.rem_euclid(limit.max(1) as isize) as usize
            }
        };
        let encode = |value: f32| -> u8 {
            // Equivalent to Rend2 FloatToOffsetByte for normalized [-1, 1].
            ((value * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8
        };

        // Run the reference 3x3 Sobel filter over the generated alpha heights. Rows
        // only read the immutable `heights` snapshot, so they filter in parallel with
        // bit-identical output.
        let heights = rgba.clone();
        rgba.par_chunks_mut(width * 4).enumerate().for_each(|(y, row)| {
            crate::thread_activity::label_rayon_worker();
            for x in 0..width {
                let mut s = [0_f32; 9];
                let mut n = 0;
                for oy in -1_isize..=1 {
                    let sy = coord(y as isize + oy, height, base_clamp);
                    for ox in -1_isize..=1 {
                        let sx = coord(x as isize + ox, width, base_clamp);
                        s[n] = f32::from(heights[(sy * width + sx) * 4 + 3]);
                        n += 1;
                    }
                }
                let nx = s[0] - s[2] + 2.0 * s[3] - 2.0 * s[5] + s[6] - s[8];
                let ny = s[0] + 2.0 * s[1] + s[2] - s[6] - 2.0 * s[7] - s[8];
                let nz = s[4] * 4.0;
                let len = (nx * nx + ny * ny + nz * nz).sqrt();
                let normal = if len > 1.0e-8 {
                    [nx / len, ny / len, nz / len]
                } else {
                    [0.0, 0.0, 1.0]
                };
                let i = x * 4;
                row[i] = encode(normal[0]);
                row[i + 1] = encode(normal[1]);
                row[i + 2] = encode(normal[2]);
                // row[i + 3] intentionally remains the generated height.
            }
        });

        let (rgba, mip_level_count) = build_normal_height_mip_chain(base_width, base_height, rgba);
        Some(TextureData {
            label: format!("{base_label} [Rend2 generated normal]"),
            source: base_source,
            width: base_width,
            height: base_height,
            rgba: (rgba).into(),
            rgba16f: None,
            mip_level_count,
            clamp: base_clamp,
            srgb: false,
        })
    }

    pub fn load_skybox(
        &mut self,
        assets: &mut AssetSearchPath,
        prefix: &str,
    ) -> Option<[usize; 6]> {
        // JKA/Q3 outerbox load order. tr_sky's sky_texorder swaps the middle
        // axes when generating geometry; keeping this file order lets the WGSL
        // face selection follow the same rt/bk/lf/ft/up/dn convention.
        let suffixes = ["rt", "bk", "lf", "ft", "up", "dn"];
        let mut result = [0usize; 6];
        for (i, suffix) in suffixes.into_iter().enumerate() {
            let path = format!("{prefix}_{suffix}");
            let Some(index) = self.load(assets, &path, true) else {
                self.warnings
                    .push(format!("Skybox {prefix}: missing face {path}"));
                return None;
            };
            result[i] = index;
        }
        Some(result)
    }

    pub fn load_skybox_from_source(
        &mut self,
        assets: &mut AssetSearchPath,
        prefix: &str,
        source: &Path,
    ) -> Option<[usize; 6]> {
        let suffixes = ["rt", "bk", "lf", "ft", "up", "dn"];
        let mut result = [0usize; 6];
        for (i, suffix) in suffixes.into_iter().enumerate() {
            let path = format!("{prefix}_{suffix}");
            let Some(index) = self.load_from_source(assets, &path, true, source) else {
                self.warnings
                    .push(format!("Skybox {prefix}: missing face {path}"));
                return None;
            };
            result[i] = index;
        }
        Some(result)
    }

    // The provider search determines precedence; successful reads all use the
    // same decode, source attribution, and accounting path.
    fn decode_asset(
        &mut self,
        name: &str,
        asset: Asset,
        clamp: bool,
        srgb: bool,
    ) -> Result<TextureData, String> {
        let (mut image, decode_ms, mip_ms, hash) = decode_texture_seeded(
            self.seed.as_ref(), name, &asset.bytes, clamp, srgb,
        )?;
        self.last_hash = hash;
        image.source = Some(asset.source);
        self.load_stats.decode_ms += decode_ms;
        self.load_stats.mip_ms += mip_ms;
        self.load_stats.decoded_images += 1;
        Ok(image)
    }

    fn decode_from_source(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        srgb: bool,
        source: &Path,
    ) -> Result<TextureData, String> {
        let candidates = texture_lookup_candidates(path);

        for name in &candidates {
            let read_started = Instant::now();
            let asset = assets
                .read_from_source(name, MAX_TEXTURE_FILE_BYTES, source)
                .map_err(|e| e.to_string())?;
            self.load_stats.read_ms += read_started.elapsed().as_secs_f64() * 1000.0;
            let Some(asset) = asset else {
                continue;
            };
            return self.decode_asset(name, asset, clamp, srgb);
        }

        // A material may intentionally reference a shared/global asset. Preserve
        // that legal Rend2/JKA behavior when its own provider does not carry it.
        self.decode(assets, path, clamp, srgb)
    }

    fn decode(
        &mut self,
        assets: &mut AssetSearchPath,
        path: &str,
        clamp: bool,
        srgb: bool,
    ) -> Result<TextureData, String> {
        if !self.predecoded.is_empty() {
            if let Some(ready) = self.predecoded.remove(&(path.to_owned(), clamp, srgb)) {
                self.load_stats.read_ms += ready.read_ms;
                let (mut image, decode_ms, mip_ms, hash) = ready.decoded?;
                self.last_hash = hash;
                image.source = Some(ready.source);
                self.load_stats.decode_ms += decode_ms;
                self.load_stats.mip_ms += mip_ms;
                self.load_stats.decoded_images += 1;
                return Ok(image);
            }
        }
        let candidates = texture_lookup_candidates(path);

        let read_started = Instant::now();
        let pbr_override = read_pbr_override(assets, &candidates)?;
        self.load_stats.read_ms += read_started.elapsed().as_secs_f64() * 1000.0;
        if let Some((name, asset)) = pbr_override {
            return self.decode_asset(&name, asset, clamp, srgb);
        }

        if !assets.asset_overrides_allowed() {
            for name in &candidates {
                let read_started = Instant::now();
                let asset = assets
                    .read_stock(name, MAX_TEXTURE_FILE_BYTES)
                    .map_err(|e| e.to_string())?;
                self.load_stats.read_ms += read_started.elapsed().as_secs_f64() * 1000.0;
                let Some(asset) = asset else {
                    continue;
                };
                return self.decode_asset(name, asset, clamp, srgb);
            }
        }

        for name in &candidates {
            let read_started = Instant::now();
            let asset = assets
                .read(name, MAX_TEXTURE_FILE_BYTES)
                .map_err(|e| e.to_string())?;
            self.load_stats.read_ms += read_started.elapsed().as_secs_f64() * 1000.0;
            let Some(asset) = asset else {
                continue;
            };
            return self.decode_asset(name, asset, clamp, srgb);
        }
        Err(format!("Missing texture: {path}"))
    }
}

impl Textures {
    /// Height bytes of an already decoded image channel (mip 0 only).
    pub fn image_channel(&self, index: usize, channel: usize) -> Option<(Vec<u8>, u32, u32)> {
        let image = self.images.get(index)?;
        let texels = image.width as usize * image.height as usize;
        let rgba = image.rgba.get(..texels.checked_mul(4)?)?;
        Some((rgba.chunks_exact(4).map(|pixel| pixel[channel]).collect(), image.width, image.height))
    }

    /// Generated height of a base image for HMM, without registering a texture.
    /// Always the Rend2 height, whichever recipe made the normal maps; reuses
    /// an existing Rend2 normal map's alpha when one was built.
    pub fn generated_height(&self, base_index: usize) -> Option<(Vec<u8>, u32, u32)> {
        if let Some(&index) = self.generated_normal_cache.get(&(base_index, NormalRecipe::Rend2)) {
            return self.image_channel(index, 3);
        }
        let base = self.images.get(base_index)?;
        let texels = base.width as usize * base.height as usize;
        let rgba = base.rgba.get(..texels.checked_mul(4)?)?;
        Some((generated_height_samples(rgba), base.width, base.height))
    }

    /// Raw bytes of a base image's height companion, independent of r_pbr and
    /// never registered or retained: `_nh` (height in alpha) before `_height`
    /// family (red), the same precedence as the PBR material path. Returns
    /// the resolved asset name, its bytes and whether height is in alpha.
    pub fn read_height_companion(
        &self,
        assets: &mut AssetSearchPath,
        base_index: usize,
    ) -> Option<(String, Vec<u8>, bool)> {
        let base = self.images.get(base_index)?;
        let stem = companion_stem(&base.label).to_owned();
        for (suffixes, alpha) in [(NORMAL_HEIGHT_SUFFIXES, true), (HEIGHT_SUFFIXES, false)] {
            for suffix in suffixes {
                let candidates = texture_lookup_candidates(&format!("{stem}{suffix}"));
                if let Some((name, bytes)) = read_unregistered_asset(assets, &candidates) {
                    return Some((name, bytes, alpha));
                }
            }
        }
        None
    }

    /// Raw bytes of a material's authored tangent-space normal map for HMM, never
    /// registered or retained and independent of r_pbr: the stage's explicit
    /// `normalMap` first, then the `_normal`/`_norm`/`_n` companion of the base
    /// image (the renderer's own order; `_nh` is an authored height and is read by
    /// `read_height_companion`). An explicit path that cannot be read falls through
    /// to the companion, as the renderer does. Rend2-generated normals are never
    /// returned. Returns the resolved asset name and its bytes.
    pub fn read_authored_normal(
        &self,
        assets: &mut AssetSearchPath,
        base_index: usize,
        explicit: Option<&str>,
    ) -> Option<(String, Vec<u8>)> {
        if let Some(found) = explicit.and_then(|path| read_unregistered_asset(assets, &texture_lookup_candidates(path))) {
            return Some(found);
        }
        let base = self.images.get(base_index)?;
        let stem = companion_stem(&base.label).to_owned();
        NORMAL_SUFFIXES.iter().find_map(|suffix| {
            read_unregistered_asset(assets, &texture_lookup_candidates(&format!("{stem}{suffix}")))
        })
    }
}

/// First readable candidate, with the same provider precedence as Textures::decode.
fn read_unregistered_asset(assets: &mut AssetSearchPath, candidates: &[String]) -> Option<(String, Vec<u8>)> {
    if !assets.asset_overrides_allowed() {
        for name in candidates {
            if let Ok(Some(asset)) = assets.read_stock(name, MAX_TEXTURE_FILE_BYTES) {
                return Some((name.clone(), asset.bytes));
            }
        }
    }
    for name in candidates {
        if let Ok(Some(asset)) = assets.read(name, MAX_TEXTURE_FILE_BYTES) {
            return Some((name.clone(), asset.bytes));
        }
    }
    None
}

pub fn decode_texture_data(
    name: &str,
    bytes: &[u8],
    clamp: bool,
    mipmaps: bool,
) -> Result<TextureData, String> {
    decode_texture_data_with_color_space(name, bytes, clamp, mipmaps, true)
}

pub fn decode_texture_data_with_color_space(
    name: &str,
    bytes: &[u8],
    clamp: bool,
    mipmaps: bool,
    srgb: bool,
) -> Result<TextureData, String> {
    decode_texture_data_profiled(name, bytes, clamp, mipmaps, srgb).map(|(image, _, _)| image)
}

pub fn decode_hdr_texture_data(
    name: &str,
    bytes: &[u8],
    clamp: bool,
    linear_scale: f32,
) -> Result<TextureData, String> {
    let image = image::load_from_memory_with_format(bytes, ImageFormat::Hdr)
        .map_err(|e| format!("{name}: {e}"))?
        .to_rgb32f();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(format!("{name}: texture dimensions outside 1..8192"));
    }
    let rgb = image.into_raw();
    let mut rgba16f = Vec::with_capacity(width as usize * height as usize * 4);
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for pixel in rgb.chunks_exact(3) {
        let linear = [
            pixel[0].max(0.0) * linear_scale,
            pixel[1].max(0.0) * linear_scale,
            pixel[2].max(0.0) * linear_scale,
        ];
        rgba16f.extend_from_slice(&[
            f32_to_f16_bits(linear[0]),
            f32_to_f16_bits(linear[1]),
            f32_to_f16_bits(linear[2]),
            f32_to_f16_bits(1.0),
        ]);
        // Keep a clipped sRGB inspection/AO copy. Rendering uses rgba16f.
        for channel in linear {
            let encoded = if channel <= 0.003_130_8 {
                channel * 12.92
            } else {
                1.055 * channel.powf(1.0 / 2.4) - 0.055
            };
            rgba.push((encoded.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        rgba.push(255);
    }
    Ok(TextureData {
        label: name.to_owned(),
        source: None,
        width,
        height,
        rgba: (rgba).into(),
        rgba16f: (Some(rgba16f)).map(Into::into),
        mip_level_count: 1,
        clamp,
        srgb: false,
    })
}

/// Rend2-compatible LDR -> FP16 lightmap promotion used when
/// r_floatLightmap is enabled but no .hdr companion exists. This mirrors the
/// rd-rend2 path: operate on lightmap bytes as linear intensity, grey very dark
/// texels to avoid coloured splotches, then normalize by 255.
pub fn promote_lightmap_to_float(image: &mut TextureData) {
    if image.rgba16f.is_some() {
        image.srgb = false;
        return;
    }
    let base_len = image.width as usize * image.height as usize * 4;
    if image.rgba.len() < base_len {
        return;
    }
    let mut rgba16f = Vec::with_capacity(base_len);
    for pixel in image.rgba[..base_len].chunks_exact(4) {
        let mut rgb = [f32::from(pixel[0]), f32::from(pixel[1]), f32::from(pixel[2])];
        if rgb[0] + rgb[1] + rgb[2] < 12.0 {
            let average = (rgb[0] + rgb[1] + rgb[2]) * (1.0 / 3.0);
            rgb = [average; 3];
        }
        rgba16f.extend_from_slice(&[
            f32_to_f16_bits(rgb[0] / 255.0),
            f32_to_f16_bits(rgb[1] / 255.0),
            f32_to_f16_bits(rgb[2] / 255.0),
            f32_to_f16_bits(1.0),
        ]);
    }
    image.rgba16f = Some(rgba16f.into());
    image.srgb = false;
    image.mip_level_count = 1;
}

/// Inverse of `f32_to_f16_bits` (IEEE half; infinities and NaN saturate to
/// the half maximum, which lightmap data never contains).
pub fn f16_bits_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        31 => sign * 65504.0,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

pub fn f32_to_f16_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x7f_ff_ff;
    if exponent == 0xff {
        return sign | if mantissa == 0 { 0x7c00 } else { 0x7e00 };
    }
    let half_exp = exponent - 127 + 15;
    if half_exp >= 31 {
        return sign | 0x7bff;
    }
    if half_exp <= 0 {
        if half_exp < -10 {
            return sign;
        }
        let mantissa = mantissa | 0x80_00_00;
        let shift = (14 - half_exp) as u32;
        let mut half = (mantissa >> shift) as u16;
        if ((mantissa >> (shift - 1)) & 1) != 0 {
            half = half.saturating_add(1);
        }
        return sign | half;
    }
    let mut half = sign | ((half_exp as u16) << 10) | ((mantissa >> 13) as u16);
    if (mantissa & 0x1000) != 0 {
        half = half.saturating_add(1);
    }
    half
}

/// Decoded images from an earlier preparation of the same map, lent by the
/// app's restart cache. A decode is a pure function of (qpath, file bytes,
/// clamp, sRGB), so an identical request copies the finished image out of the
/// previous map instead of decoding and mipping it again. Nothing is stored
/// beyond the map the app already keeps.
#[derive(Clone)]
pub struct TextureSeed {
    textures: std::sync::Arc<Vec<TextureData>>,
    by_hash: std::sync::Arc<std::collections::HashMap<u64, usize>>,
}

impl TextureSeed {
    pub fn new(map: &crate::scene::PreparedMap) -> Self {
        let by_hash = map
            .texture_hashes
            .iter()
            .enumerate()
            // The restart cache may have released an entry's CPU pixels.
            .filter(|&(index, &hash)| hash != 0
                && map.textures.get(index).is_some_and(|image| !image.rgba.is_empty()))
            .map(|(index, &hash)| (hash, index))
            .collect();
        Self { textures: std::sync::Arc::clone(&map.textures), by_hash: std::sync::Arc::new(by_hash) }
    }
}

/// Re-decode a plain material image whose CPU pixels the restart cache
/// released, from the provider recorded at load. The read bytes must
/// reproduce `expected_hash`, the same identity `TextureSeed` copies by,
/// so a pk3 changed on disk never substitutes a different image.
pub fn reload_released_texture(
    assets: &mut AssetSearchPath,
    stub: &TextureData,
    expected_hash: u64,
) -> Result<TextureData, String> {
    let source = stub.source.as_deref()
        .ok_or_else(|| format!("{}: no recorded provider", stub.label))?;
    let asset = assets.read_from_source(&stub.label, MAX_TEXTURE_FILE_BYTES, source)
        .map_err(|error| format!("{}: {error}", stub.label))?
        .ok_or_else(|| format!("{}: no longer in {}", stub.label, source.display()))?;
    if texture_content_hash(&stub.label, &asset.bytes, stub.clamp, stub.srgb) != expected_hash {
        return Err(format!("{}: changed on disk since the map was prepared", stub.label));
    }
    let (mut image, _, _) =
        decode_texture_data_profiled(&stub.label, &asset.bytes, stub.clamp, true, stub.srgb)?;
    if (image.width, image.height, image.mip_level_count)
        != (stub.width, stub.height, stub.mip_level_count)
    {
        return Err(format!("{}: decoded layout differs from the prepared image", stub.label));
    }
    image.source = Some(asset.source);
    image.intern_pixels();
    Ok(image)
}

fn texture_content_hash(name: &str, bytes: &[u8], clamp: bool, srgb: bool) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hasher.write(name.as_bytes());
    hasher.write_u8(u8::from(clamp) | (u8::from(srgb) << 1));
    hasher.write(bytes);
    // 0 means "unknown" in `Textures::hashes`, so never produce it.
    hasher.finish().max(1)
}

/// `decode_texture_data_profiled` with mipmaps, reusing the seed's identical
/// earlier decode when there is one. Also returns the content hash that
/// identifies this decode for the next preparation. A hit reports zero
/// decode/mip time: none was spent.
fn decode_texture_seeded(
    seed: Option<&TextureSeed>,
    name: &str,
    bytes: &[u8],
    clamp: bool,
    srgb: bool,
) -> Result<(TextureData, f64, f64, u64), String> {
    let hash = texture_content_hash(name, bytes, clamp, srgb);
    if let Some(image) = seed
        .and_then(|seed| seed.by_hash.get(&hash).and_then(|&index| seed.textures.get(index)))
    {
        return Ok((image.clone(), 0.0, 0.0, hash));
    }
    let (image, decode_ms, mip_ms) = decode_texture_data_profiled(name, bytes, clamp, true, srgb)?;
    Ok((image, decode_ms, mip_ms, hash))
}

fn decode_texture_data_profiled(
    name: &str,
    bytes: &[u8],
    clamp: bool,
    mipmaps: bool,
    srgb: bool,
) -> Result<(TextureData, f64, f64), String> {
    let format = match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "tga" => ImageFormat::Tga,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "png" => ImageFormat::Png,
        ext => return Err(format!("{name}: unsupported image extension {ext}")),
    };
    let decode_started = Instant::now();
    let (width, height, mut base) = decode_rgba8_for_mip_chain(bytes, format, mipmaps)
        .map_err(|e| format!("{name}: {e}"))?
        .ok_or_else(|| format!("{name}: texture dimensions outside 1..8192"))?;
    let decode_ms = decode_started.elapsed().as_secs_f64() * 1000.0;
    // Inferno's smoke1.tga stores white RGB under fully transparent texels,
    // while every visible texel is black. Linear FX sampling blends those
    // hidden white RGB values into the cloud edge before alpha blending,
    // producing the bright outline. Correct the base BEFORE generating mips,
    // without changing alpha, sampling state, or any other texture.
    repair_inferno_smoke_transparent_rgb(name, &mut base);
    let mip_started = Instant::now();
    let (rgba, mip_level_count) = if mipmaps {
        build_mip_chain(width, height, base)
    } else {
        (base, 1)
    };
    let mip_ms = mip_started.elapsed().as_secs_f64() * 1000.0;
    Ok((
        TextureData {
            label: name.to_owned(),
            source: None,
            width,
            height,
            rgba: (rgba).into(),
            rgba16f: None,
            mip_level_count,
            clamp,
            srgb,
        },
        decode_ms,
        mip_ms,
    ))
}

/// Decode straight into one RGBA8 buffer whose capacity already covers the
/// whole mip chain. `load_from_memory(..).to_rgba8()` copied RGBA images once
/// more and `build_mip_chain` then reallocated (copied) the base again; with
/// many workers decoding large maps those fresh allocations and page faults
/// dominated. Same decoder and `read_image` as `load_from_memory_with_format`,
/// so pixels are identical. `Ok(None)` = dimensions outside 1..8192.
fn decode_rgba8_for_mip_chain(
    bytes: &[u8],
    format: ImageFormat,
    mipmaps: bool,
) -> image::ImageResult<Option<(u32, u32, Vec<u8>)>> {
    use image::ImageDecoder;
    let decoder = image::ImageReader::with_format(std::io::Cursor::new(bytes), format)
        .into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Ok(None);
    }
    let pixels = width as usize * height as usize;
    let capacity = if mipmaps { mip_chain_byte_len(width, height) } else { pixels * 4 };
    let rgba = match decoder.color_type() {
        image::ColorType::Rgba8 => {
            let mut out = Vec::with_capacity(capacity);
            out.resize(pixels * 4, 0);
            decoder.read_image(&mut out)?;
            out
        }
        image::ColorType::Rgb8 => {
            let mut rgb = vec![0_u8; pixels * 3];
            decoder.read_image(&mut rgb)?;
            let mut out = Vec::with_capacity(capacity);
            out.resize(pixels * 4, 0);
            for (texel, source) in out.chunks_exact_mut(4).zip(rgb.chunks_exact(3)) {
                texel[..3].copy_from_slice(source);
                texel[3] = 255;
            }
            out
        }
        // Grey, 16-bit and other layouts: the library's own conversion.
        _ => image::DynamicImage::from_decoder(decoder)?.into_rgba8().into_raw(),
    };
    Ok(Some((width, height, rgba)))
}

/// Fix the invalid hidden RGB in the Inferno smoke sprite without changing
/// its authored alpha or other FX/materials. Other providers may override
/// this qpath with a colored smoke image, so only alter the original all-black
/// visible-RGB pattern. Called once per decode, never during rendering.
fn repair_inferno_smoke_transparent_rgb(name: &str, rgba: &mut [u8]) {
    if !name.eq_ignore_ascii_case("gfx/inferno/smoke1.tga") {
        return;
    }
    if !rgba.chunks_exact(4).all(|pixel| pixel[3] == 0 || pixel[..3] == [0, 0, 0]) {
        return;
    }
    for pixel in rgba.chunks_exact_mut(4) {
        if pixel[3] == 0 {
            pixel[..3].fill(0);
        }
    }
}

/// Exact packed storage, including thin/odd mip tails that exceed base / 3.
fn mip_chain_byte_len(mut width: u32, mut height: u32) -> usize {
    let mut bytes = 0;
    loop {
        bytes += width as usize * height as usize * 4;
        if width <= 1 && height <= 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}

fn build_normal_height_mip_chain(width: u32, height: u32, base: Vec<u8>) -> (Vec<u8>, u32) {
    let decode = |value: u8| f32::from(value) * (2.0 / 255.0) - 1.0;
    let encode = |value: f32| -> u8 {
        ((value * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    let mut all = Vec::with_capacity(mip_chain_byte_len(width, height));
    all.extend_from_slice(&base);
    let mut previous = base;
    let mut previous_width = width;
    let mut previous_height = height;
    let mut levels = 1_u32;

    while previous_width > 1 || previous_height > 1 {
        let width = (previous_width / 2).max(1);
        let height = (previous_height / 2).max(1);
        let mut next = vec![0_u8; width as usize * height as usize * 4];
        let fill_row = |y: u32, row: &mut [u8]| {
            for x in 0..width {
                let mut normal = [0.0_f32; 3];
                let mut max_height = 0_u8;
                for oy in 0..2 {
                    for ox in 0..2 {
                        let sx = (x * 2 + ox).min(previous_width - 1);
                        let sy = (y * 2 + oy).min(previous_height - 1);
                        let index = ((sy * previous_width + sx) * 4) as usize;
                        normal[0] += decode(previous[index]);
                        normal[1] += decode(previous[index + 1]);
                        normal[2] += decode(previous[index + 2]);
                        max_height = max_height.max(previous[index + 3]);
                    }
                }
                let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                if length > 1.0e-8 {
                    normal = normal.map(|component| component / length);
                } else {
                    normal = [0.0, 0.0, 1.0];
                }
                let index = (x * 4) as usize;
                row[index] = encode(normal[0]);
                row[index + 1] = encode(normal[1]);
                row[index + 2] = encode(normal[2]);
                // Rend2's R_MipMapNormalHeight preserves the strongest height
                // sample instead of averaging it away.
                row[index + 3] = max_height;
            }
        };
        let row_bytes = width as usize * 4;
        if u64::from(width) * u64::from(height) >= 16 * 1024 {
            use rayon::prelude::*;
            next.par_chunks_mut(row_bytes)
                .enumerate()
                .for_each(|(y, row)| { crate::thread_activity::label_rayon_worker(); fill_row(y as u32, row); });
        } else {
            for (y, row) in next.chunks_mut(row_bytes).enumerate() {
                fill_row(y as u32, row);
            }
        }
        all.extend_from_slice(&next);
        previous = next;
        previous_width = width;
        previous_height = height;
        levels += 1;
    }

    (all, levels)
}

/// Box-filtered mip chain (2x2 average, truncating, edge texels repeated for odd
/// sizes), stored base level first. Each level is written straight after the
/// previous one in a single buffer, so nothing is cloned.
pub fn build_mip_chain(width: u32, height: u32, base: Vec<u8>) -> (Vec<u8>, u32) {
    let mut all = base;
    // reserve() grows geometrically (often 2x the base), retaining roughly 50%
    // slack after a square mip chain. Shared restart images keep this allocation
    // alive, so reserve the actual chain size rather than a growth heuristic.
    all.reserve_exact(mip_chain_byte_len(width, height).saturating_sub(all.len()));
    let mut previous_offset = 0_usize;
    let mut previous_width = width as usize;
    let mut previous_height = height as usize;
    let mut levels = 1_u32;

    while previous_width > 1 || previous_height > 1 {
        let width = (previous_width / 2).max(1);
        let height = (previous_height / 2).max(1);
        let next_offset = all.len();
        all.resize(next_offset + width * height * 4, 0);
        let (done, next) = all.split_at_mut(next_offset);
        let previous = &done[previous_offset..];
        if previous_width >= 2 && previous_height >= 2 {
            // Both source texels of every pair exist (2 * width <= previous
            // width, likewise rows), so no edge clamping is needed. Same
            // truncating 2x2 average as the general path below, written over
            // whole row pairs so the compiler can vectorize it.
            let source_row = previous_width * 4;
            for (y, row) in next.chunks_exact_mut(width * 4).enumerate() {
                let top_start = y * 2 * source_row;
                let top = &previous[top_start..top_start + width * 8];
                let bottom = &previous[top_start + source_row..top_start + source_row + width * 8];
                for ((texel, top), bottom) in row
                    .chunks_exact_mut(4)
                    .zip(top.chunks_exact(8))
                    .zip(bottom.chunks_exact(8))
                {
                    for channel in 0..4 {
                        let sum = u16::from(top[channel])
                            + u16::from(top[channel + 4])
                            + u16::from(bottom[channel])
                            + u16::from(bottom[channel + 4]);
                        texel[channel] = (sum >> 2) as u8;
                    }
                }
            }
            previous_offset = next_offset;
            previous_width = width;
            previous_height = height;
            levels += 1;
            continue;
        }
        for (y, row) in next.chunks_exact_mut(width * 4).enumerate() {
            let top = &previous[(y * 2).min(previous_height - 1) * previous_width * 4..];
            let bottom = &previous[(y * 2 + 1).min(previous_height - 1) * previous_width * 4..];
            for (x, texel) in row.chunks_exact_mut(4).enumerate() {
                let left = (x * 2).min(previous_width - 1) * 4;
                let right = (x * 2 + 1).min(previous_width - 1) * 4;
                for channel in 0..4 {
                    let sum = u32::from(top[left + channel])
                        + u32::from(top[right + channel])
                        + u32::from(bottom[left + channel])
                        + u32::from(bottom[right + channel]);
                    texel[channel] = (sum / 4) as u8;
                }
            }
        }
        previous_offset = next_offset;
        previous_width = width;
        previous_height = height;
        levels += 1;
    }

    // Also trim any spare capacity supplied by an image decoder.
    all.shrink_to_fit();
    (all, levels)
}

/// The original per-sample implementation, kept to prove the fast one identical.
#[cfg(test)]
fn build_mip_chain_reference(width: u32, height: u32, base: Vec<u8>) -> (Vec<u8>, u32) {
    let mut all = base.clone();
    let mut previous = base;
    let mut previous_width = width;
    let mut previous_height = height;
    let mut levels = 1_u32;

    while previous_width > 1 || previous_height > 1 {
        let width = (previous_width / 2).max(1);
        let height = (previous_height / 2).max(1);
        let mut next = vec![0_u8; width as usize * height as usize * 4];
        for y in 0..height {
            for x in 0..width {
                for channel in 0..4_usize {
                    let mut sum = 0_u32;
                    let mut samples = 0_u32;
                    for oy in 0..2 {
                        for ox in 0..2 {
                            let sx = (x * 2 + ox).min(previous_width - 1);
                            let sy = (y * 2 + oy).min(previous_height - 1);
                            let index = ((sy * previous_width + sx) * 4) as usize + channel;
                            sum += u32::from(previous[index]);
                            samples += 1;
                        }
                    }
                    let index = ((y * width + x) * 4) as usize + channel;
                    next[index] = (sum / samples) as u8;
                }
            }
        }
        all.extend_from_slice(&next);
        previous = next;
        previous_width = width;
        previous_height = height;
        levels += 1;
    }

    (all, levels)
}

/// Every PBR companion family, for the "only for PBR" override policy.
const PBR_COMPANION_FAMILIES: [&[&str]; 8] = [
    NORMAL_HEIGHT_SUFFIXES, NORMAL_SUFFIXES, RMO_SUFFIXES, ROUGHNESS_SUFFIXES,
    METALLIC_SUFFIXES, HEIGHT_SUFFIXES, SPECULAR_SUFFIXES, EMISSIVE_SUFFIXES,
];

/// "Only for PBR" asset-override policy (`fs_allowAssetOverrides 1`, r_pbr on).
/// Ordinary overrides stay off, so retail textures are protected, except that a
/// replacement base texture is accepted when the package or loose tree that
/// supplies it also ships a PBR companion map (`_n`, `_rmo`, `_height`, ...) for
/// the same stem. A PBR pack's retextured diffuse then lines up with its maps,
/// while non-PBR addons keep being ignored. Returns that package for `name`.
fn pbr_override_source(assets: &AssetSearchPath, name: &str) -> Option<PathBuf> {
    if !assets.pbr_asset_overrides_allowed() {
        return None;
    }
    let (source, stock) = assets.unprotected_provider(name)?;
    if stock {
        return None;
    }
    let stem = companion_stem(name);
    let ships_pbr_maps = PBR_COMPANION_FAMILIES.iter().flat_map(|family| family.iter()).any(|suffix| {
        texture_lookup_candidates(&format!("{stem}{suffix}"))
            .iter()
            .any(|candidate| assets.unprotected_provider(candidate).is_some_and(|(path, _)| path == source))
    });
    ships_pbr_maps.then(|| source.to_path_buf())
}

/// First candidate that the "only for PBR" policy lets an addon supply.
fn read_pbr_override(
    assets: &mut AssetSearchPath,
    candidates: &[String],
) -> Result<Option<(String, Asset)>, String> {
    let Some((name, source)) = candidates
        .iter()
        .find_map(|name| pbr_override_source(assets, name).map(|source| (name, source)))
    else {
        return Ok(None);
    };
    assets
        .read_from_source(name, MAX_TEXTURE_FILE_BYTES, &source)
        .map(|asset| asset.map(|asset| (name.clone(), asset)))
        .map_err(|error| format!("{name}: {error}"))
}

fn companion_stem(label: &str) -> &str {
    label
        .rsplit_once('.')
        .filter(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "tga" | "jpg" | "jpeg" | "png"
            )
        })
        .map(|(stem, _)| stem)
        .unwrap_or(label)
}

const NORMAL_HEIGHT_SUFFIXES: &[&str] = &["_nh"];
const NORMAL_SUFFIXES: &[&str] = &["_normal", "_norm", "_n"];
const RMO_SUFFIXES: &[&str] = &["_rmo"];
const ROUGHNESS_SUFFIXES: &[&str] = &["_roughness", "_rough", "_r"];
const METALLIC_SUFFIXES: &[&str] = &["_metallic", "_metalness", "_metal"];
const HEIGHT_SUFFIXES: &[&str] = &["_height", "_disp", "_displacement", "_h"];
const SPECULAR_SUFFIXES: &[&str] = &["_specular", "_spec"];
const EMISSIVE_SUFFIXES: &[&str] = &["_emissive", "_emission", "_emit", "_glow"];

impl Textures {
    /// Primary images reveal the actual resolved stems for automatic companion
    /// maps. Queue only the first indexed candidate in each consumed family on
    /// the existing loader pool. describe remains authoritative: corrupt images
    /// and source-affine MTR materials retain its normal fallback path.
    pub fn preload_material_companions(
        &mut self,
        assets: &AssetSearchPath,
        materials: &[(String, u32)],
        library: &BTreeMap<String, Shader>,
        origins: &BTreeMap<String, ShaderDefinitionOrigin>,
        omit_environment_stages: bool,
        jobs: &MapJobPool,
    ) -> Result<(), String> {
        let mut requests = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let pbr_companions = self.pbr_companions;
        let relief_heights = self.relief_heights != 0;
        let cached = |path: &str, clamp, srgb| {
            self.cache.get(&(path.replace('\\', "/").to_ascii_lowercase(), clamp, srgb))
                .copied().flatten()
        };
        let mut plan_stage = |source: Option<&shader::Stage>, path: &str, clamp| {
            let Some(base) = cached(path, clamp, true).and_then(|index| self.images.get(index)) else { return; };
            let stem = companion_stem(&base.label);
            let explicit = |path: Option<&String>| path.and_then(|path| cached(path, false, false)).is_some();
            let mut plan = |suffixes: &[&str], srgb| {
                let selected = suffixes.iter().find_map(|suffix| {
                    let path = format!("{stem}{suffix}");
                    texture_lookup_candidates(&path).iter().any(|candidate| {
                        assets.indexed_provider_path(candidate, false).is_some()
                            || (!assets.asset_overrides_allowed()
                                && assets.indexed_provider_path(candidate, true).is_some())
                    }).then_some(path)
                });
                let Some(path) = selected else { return false; };
                let key = (path, base.clamp, srgb);
                if seen.insert(key.clone()) { requests.push(key); }
                true
            };
            // Same r_pbr gate as stage_enhancements: never decode unread maps.
            if pbr_companions {
                let normal_height = explicit(source.and_then(|s| s.normal_height_map.as_ref()))
                    || plan(NORMAL_HEIGHT_SUFFIXES, false);
                if !normal_height && !explicit(source.and_then(|s| s.normal_map.as_ref())) {
                    plan(NORMAL_SUFFIXES, false);
                }
                let rmo = explicit(source.and_then(|s| s.rmo_map.as_ref())) || plan(RMO_SUFFIXES, false);
                if !rmo {
                    plan(ROUGHNESS_SUFFIXES, false);
                    plan(METALLIC_SUFFIXES, false);
                }
                if !normal_height { plan(HEIGHT_SUFFIXES, false); }
                if !explicit(source.and_then(|s| s.specular_map.as_ref())) { plan(SPECULAR_SUFFIXES, false); }
            } else if relief_heights
                && !explicit(source.and_then(|s| s.normal_height_map.as_ref()))
                && !plan(NORMAL_HEIGHT_SUFFIXES, false)
            {
                plan(HEIGHT_SUFFIXES, false);
            }
            plan(EMISSIVE_SUFFIXES, true);
        };
        for (name, flags) in materials {
            // Source-affine resolution has a distinct cache and precedence.
            if origins.get(name).is_some_and(|origin| origin.mtr_override) { continue; }
            let definition = library.get(name);
            if flags & (SURF_SKY | SURF_NODRAW) != 0
                || definition.is_some_and(|s| s.sky || s.nodraw || (s.fog && s.stages.is_empty()))
            { continue; }
            if let Some(shader) = definition.filter(|s| !s.stages.is_empty()) {
                let keep_env = flags & MATERIAL_MASK == MATERIAL_GLASS || keeps_authored_environment_stages(shader);
                for stage in &shader.stages {
                    if stage.video || stage.surface_sprite.is_some() || stage.image.is_empty()
                        || stage.image.starts_with('$') || stage.image == "*white"
                        || (stage.detail && !legacy_detail_textures_enabled())
                        || (omit_environment_stages && !keep_env && matches!(stage.tc_gen, TcGen::Environment))
                    { continue; }
                    plan_stage(Some(stage), &stage.image, stage.clamp);
                }
            } else {
                plan_stage(None, name, false);
            }
        }
        let started = Instant::now();
        self.preload(assets, &requests, jobs)?;
        rverbose!(2, "[MAP COMPANIONS] {} selected request(s), {:.1} ms wall on loader workers",
            requests.len(), started.elapsed().as_secs_f64() * 1000.0);
        Ok(())
    }
}

fn optional_companion(
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    base_index: usize,
    suffixes: &[&str],
    preferred_source: Option<&Path>,
) -> Option<usize> {
    optional_companion_with_color_space(assets, textures, base_index, suffixes, preferred_source, false)
}

fn optional_companion_srgb(
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    base_index: usize,
    suffixes: &[&str],
    preferred_source: Option<&Path>,
) -> Option<usize> {
    optional_companion_with_color_space(assets, textures, base_index, suffixes, preferred_source, true)
}

fn optional_companion_with_color_space(
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    base_index: usize,
    suffixes: &[&str],
    preferred_source: Option<&Path>,
    srgb: bool,
) -> Option<usize> {
    let (base, clamp) = {
        let image = textures.images.get(base_index)?;
        (image.label.clone(), image.clamp)
    };
    let stem = companion_stem(&base);
    suffixes.iter().find_map(|suffix| {
        let path = format!("{stem}{suffix}");
        if srgb {
            preferred_source
                .and_then(|source| textures.load_optional_srgb_from_source(assets, &path, clamp, source))
                .or_else(|| textures.load_optional_srgb(assets, &path, clamp))
        } else {
            preferred_source
                .and_then(|source| textures.load_optional_linear_from_source(assets, &path, clamp, source))
                .or_else(|| textures.load_optional_linear(assets, &path, clamp))
        }
    })
}

fn blend_factor(value: &str, source: bool) -> Option<BlendFactor> {
    match value {
        "gl_zero" => Some(BlendFactor::Zero),
        "gl_one" => Some(BlendFactor::One),
        "gl_src_color" if !source => Some(BlendFactor::SrcColor),
        "gl_one_minus_src_color" if !source => Some(BlendFactor::OneMinusSrcColor),
        "gl_src_alpha" => Some(BlendFactor::SrcAlpha),
        "gl_one_minus_src_alpha" => Some(BlendFactor::OneMinusSrcAlpha),
        "gl_dst_color" if source => Some(BlendFactor::DstColor),
        "gl_one_minus_dst_color" if source => Some(BlendFactor::OneMinusDstColor),
        "gl_dst_alpha" => Some(BlendFactor::DstAlpha),
        "gl_one_minus_dst_alpha" => Some(BlendFactor::OneMinusDstAlpha),
        "gl_src_alpha_saturate" if source => Some(BlendFactor::SrcAlphaSaturate),
        _ => None,
    }
}

fn stage_blend(stage: &shader::Stage) -> Option<BlendFunc> {
    match stage.blend.as_str() {
        "" => None,
        "blend" => Some(BlendFunc {
            src: BlendFactor::SrcAlpha,
            dst: BlendFactor::OneMinusSrcAlpha,
        }),
        "add" => Some(BlendFunc {
            src: BlendFactor::One,
            dst: BlendFactor::One,
        }),
        "filter" => Some(BlendFunc {
            src: BlendFactor::DstColor,
            dst: BlendFactor::Zero,
        }),
        value => {
            let mut words = value.split_whitespace();
            let src = blend_factor(words.next()?, true)?;
            let dst = blend_factor(words.next()?, false)?;
            if words.next().is_some() {
                return None;
            }
            Some(BlendFunc { src, dst })
        }
    }
}

/// Shared authored-stage topology check for both parsed shaders and resolved
/// material stages. The Ultra planar-substitution guard uses this classification;
/// Off additionally considers whether an opaque environment base has a usable
/// diffuse replacement. No shader-name list or per-frame work is needed.
pub fn authored_environment_composite_stage<T>(
    stages: &[T],
    stage: &T,
    is_environment: impl Fn(&T) -> bool,
    blend: impl Fn(&T) -> Option<BlendFunc>,
    same_image: impl Fn(&T, &T) -> bool,
) -> bool {
    if stages.len() < 2 || !is_environment(stage) {
        return false;
    }
    let blended = |stage: &T| {
        blend(stage).is_some_and(|b| b != BlendFunc { src: BlendFactor::One, dst: BlendFactor::Zero })
    };
    // A multiplicative filter (the `$lightmap` pass, detail modulation) scales
    // whatever is beneath it the same way with or without the environment pass.
    let filter = |stage: &T| {
        blend(stage).is_some_and(|b| {
            matches!(
                (b.src, b.dst),
                (BlendFactor::DstColor, BlendFactor::Zero)
                    | (BlendFactor::Zero, BlendFactor::SrcColor)
                    | (BlendFactor::DstColor, BlendFactor::SrcColor)
            )
        })
    };
    if !blended(stage) {
        // An opaque environment base is integral when an authored blended
        // layer other than a filter is drawn over it.
        return stages
            .iter()
            .any(|other| !is_environment(other) && blended(other) && !filter(other));
    }
    // A blended environment pass is integral when it is stacked with another
    // environment layer, shares its image with another stage, or sits with a
    // translucent coverage layer (glass). Filters and additive layers
    // (specular, glow, caustics) do not depend on it, so polished floors and
    // chrome (opaque base + environment overlay + lightmap) stay optional
    // reflections.
    let coverage = |stage: &T| {
        blended(stage) && !filter(stage) && !blend(stage).is_some_and(|b| b.dst == BlendFactor::One)
    };
    stages
        .iter()
        .filter(|other| is_environment(other) && blended(other))
        .count()
        >= 2
        || stages.iter().any(|other| {
            !is_environment(other) && (same_image(stage, other) || coverage(other))
        })
}

/// An authored composite uses environment UVs as part of its framebuffer
/// blending. The Ultra planar-substitution guard retains these stages as-is;
/// the Off policy is allowed to remove an opaque environment *base* when a
/// diffuse stage can take over its coverage.
/// Explicit portals and water are separately handled by the renderer.
fn preserves_authored_environment_composite(shader: &Shader) -> bool {
    if shader.portal || shader.water {
        return false;
    }
    shader.stages.iter().any(|stage| {
        authored_environment_composite_stage(
            &shader.stages,
            stage,
            |stage| matches!(stage.tc_gen, TcGen::Environment),
            stage_blend,
            |a, b| !a.image.is_empty() && a.image.eq_ignore_ascii_case(&b.image),
        )
    })
}

/// In an opaque world shader, an unblended environment stage at the front
/// can be an authored reflection *under* an alpha-blended diffuse layer (e.g.
/// imperial/square). The two passes are a composite for Ultra's substitution
/// guard, but Off should remove the reflection and promote the diffuse stage
/// to the opaque/depth-writing base. A real opaque diffuse image must survive;
/// a lone environment stage or a $lightmap is not a replacement.
fn opaque_environment_base_has_diffuse_successor(shader: &Shader) -> bool {
    if shader.is_glass()
        || shader.translucent
        || shader.portal
        || shader.water
        || shader.sort.is_some_and(|sort| !sort.is_finite() || sort >= 5.0)
    {
        return false;
    }
    let mut ordinary = shader
        .stages
        .iter()
        .filter(|stage| !stage.image.is_empty() && stage.surface_sprite.is_none());
    let Some(base) = ordinary.next() else { return false; };
    let opaque_blend = BlendFunc { src: BlendFactor::One, dst: BlendFactor::Zero };
    if !matches!(base.tc_gen, TcGen::Environment)
        || !(stage_blend(base).is_none() || stage_blend(base) == Some(opaque_blend))
    {
        return false;
    }
    // Only the narrow env-base + alpha-diffuse + optional lightmap recipe is
    // safe to rewrite. An additive sprite, tint/filter, further environment
    // layer, or animated/depth-equal overlay is NOT a new opaque base.
    // The old broad `any(non-environment texture)` rule promoted all of these
    // and could turn an almost-invisible pass into a depth occluder.
    let alpha_blend = Some(BlendFunc {
        src: BlendFactor::SrcAlpha,
        dst: BlendFactor::OneMinusSrcAlpha,
    });
    let lightmap_filter = Some(BlendFunc {
        src: BlendFactor::DstColor,
        dst: BlendFactor::Zero,
    });
    let mut found_diffuse = false;
    for stage in ordinary {
        if stage.image == "$lightmap" && stage_blend(stage) == lightmap_filter {
            continue;
        }
        if found_diffuse
            || stage.image.starts_with('$')
            || !matches!(stage.tc_gen, TcGen::Base)
            || stage_blend(stage) != alpha_blend
            || stage.animation.is_some()
            || stage.video
            || stage.depth_equal
        {
            return false;
        }
        found_diffuse = true;
    }
    found_diffuse
}

/// A lone tcGen environment stage IS the material, not an optional reflection
/// overlay. Never discard it in Off: translucent effects (e.g. rift/env_crystal)
/// would vanish, and opaque env-only surfaces have no authored diffuse image
/// to use instead. Keep authored glass/composites for the same coverage reason.
/// Only multi-stage materials with a surviving diffuse can lose env stages.
fn keeps_authored_environment_stages(shader: &Shader) -> bool {
    (shader.stages.len() == 1
        && matches!(shader.stages[0].tc_gen, TcGen::Environment))
        || shader.is_glass()
        || (preserves_authored_environment_composite(shader)
            && !opaque_environment_base_has_diffuse_successor(shader))
}

fn alpha_cutoff(stage: &shader::Stage) -> f32 {
    match stage.alpha_test.as_str() {
        "ge128" => 0.5,
        // GLS_ATEST_GE_C0 (OpenJK `GE192`): alpha >= 0xC0 / 255.
        "ge192" => 0.75,
        "gt0" => 1.0 / 255.0,
        // JaPro GL_LESS uses 0.5, including filtered (non-byte) alpha values.
        // A negative cutoff denotes the reverse test.
        "lt128" => -0.5,
        _ => 0.0,
    }
}

/// If Off promotes a formerly alpha-blended diffuse layer into the first
/// depth-writing pass, preserve its alpha *coverage*. Otherwise a fully
/// transparent texel can write opaque depth and make an unrelated world mesh
/// behind it appear to vanish. Only the prepared Off material uses this mask.
fn promoted_off_alpha_cutoff(
    source: &shader::Stage,
    texture: StageTexture,
    textures: &Textures,
) -> f32 {
    let authored = alpha_cutoff(source);
    let alpha_blend = Some(BlendFunc {
        src: BlendFactor::SrcAlpha,
        dst: BlendFactor::OneMinusSrcAlpha,
    });
    if stage_blend(source) != alpha_blend {
        return authored;
    }
    let texture_has_alpha = match texture {
        StageTexture::Image(index) => textures.images.get(index).is_some_and(|image| {
            let bytes = (image.width as usize)
                .saturating_mul(image.height as usize)
                .saturating_mul(4);
            image.rgba.get(..bytes).is_some_and(|base| {
                base.iter().skip(3).step_by(4).any(|&a| a != 255)
            })
        }),
        StageTexture::White | StageTexture::Lightmap => false,
    };
    if texture_has_alpha
        || source.alpha.is_some_and(|alpha| alpha < 1.0)
        || !matches!(source.alpha_gen, AlphaGen::Identity)
    {
        // GE128-style coverage is preferable to writing invisible depth.
        authored.max(0.5)
    } else {
        authored
    }
}

fn cull_mode(value: &str) -> CullMode {
    // world_mesh uses OpenJK winding; scene preparation reverses triangles to CCW.
    match value {
        "none" | "twosided" | "disable" => CullMode::None,
        "back" | "backsided" => CullMode::Front,
        _ => CullMode::Back,
    }
}

/// Longest side of a model's normal and `_rmo` maps. The packs ship many at 2048, about 22 MB each with
/// mips, and models upload them uncompressed.
const MODEL_PBR_MAX_SIDE: u32 = 1024;

/// The PBR maps of an MD3 surface, as indices into `Textures::images`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelPbrMaps {
    pub normal: Option<usize>,
    /// R roughness, G metalness, B occlusion.
    pub rmo: Option<usize>,
}

/// The same maps, in the same order, as `stage_enhancements` finds for a world stage: authored first,
/// then the companions of the base image. `None` when the image has neither.
pub fn model_pbr_maps(
    source: Option<&shader::Stage>,
    base_index: usize,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
) -> Option<ModelPbrMaps> {
    let mut find = |path: Option<&String>, suffixes: &[&str]| {
        path.and_then(|path| textures.load_optional_linear(assets, path, false))
            .or_else(|| optional_companion(assets, textures, base_index, suffixes, None))
    };
    let normal = find(source.and_then(|stage| stage.normal_height_map.as_ref()), NORMAL_HEIGHT_SUFFIXES)
        .or_else(|| find(source.and_then(|stage| stage.normal_map.as_ref()), NORMAL_SUFFIXES));
    let rmo = find(source.and_then(|stage| stage.rmo_map.as_ref()), RMO_SUFFIXES);
    if normal.is_none() && rmo.is_none() { return None; }
    for index in normal.iter().chain(&rmo) {
        drop_top_mips(&mut textures.images[*index], MODEL_PBR_MAX_SIDE);
    }
    Some(ModelPbrMaps { normal, rmo })
}

/// Start `image` at its first mip level that is no larger than `max_side`.
fn drop_top_mips(image: &mut TextureData, max_side: u32) {
    if image.rgba16f.is_some() { return; }
    let (mut width, mut height, mut levels, mut skip) = (image.width, image.height, image.mip_level_count, 0usize);
    while width.max(height) > max_side && levels > 1 {
        skip += width as usize * height as usize * 4;
        (width, height, levels) = ((width / 2).max(1), (height / 2).max(1), levels - 1);
    }
    if skip == 0 || skip >= image.rgba.len() { return; }
    image.rgba = image.rgba[skip..].to_vec().into();
    (image.width, image.height, image.mip_level_count) = (width, height, levels);
}

fn stage_enhancements(
    source: Option<&shader::Stage>,
    base_index: Option<usize>,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    normal_recipe: Option<NormalRecipe>,
    preferred_source: Option<&Path>,
) -> StageEnhancements {
    let explicit_linear =
        |path: Option<&String>, assets: &mut AssetSearchPath, textures: &mut Textures| {
            path.and_then(|path| {
                preferred_source
                    .and_then(|source| {
                        textures.load_optional_linear_from_source(assets, path, false, source)
                    })
                    .or_else(|| textures.load_optional_linear(assets, path, false))
            })
        };

    // PBR companions are sampled only by PBR world variants. Without r_pbr
    // they are never read, so do not decode, upload or retain them: 2048^2
    // companion packs cost over 1 GB of RAM. Parallax reads the height maps
    // on its own, so those also load for it.
    // Changing r_pbr re-prepares the map (App::map_prepare_restart_required).
    let pbr = textures.pbr_companions;
    let pbr_source = source.filter(|_| pbr);
    let pbr_base = base_index.filter(|_| pbr);
    let heights = pbr || textures.relief_heights != 0;
    let height_base = base_index.filter(|_| heights);

    let explicit_normal_height = source
        .filter(|_| heights)
        .and_then(|stage| explicit_linear(stage.normal_height_map.as_ref(), assets, textures));
    let autoload_normal_height = if explicit_normal_height.is_none() {
        height_base.and_then(|index| optional_companion(assets, textures, index, NORMAL_HEIGHT_SUFFIXES, preferred_source))
    } else {
        None
    };
    let normal_height = explicit_normal_height.or(autoload_normal_height);

    let normal_texture = normal_height
        .filter(|_| pbr)
        .or_else(|| {
            pbr_source
                .and_then(|stage| explicit_linear(stage.normal_map.as_ref(), assets, textures))
                .or_else(|| {
                    pbr_base.and_then(|index| {
                        optional_companion(assets, textures, index, NORMAL_SUFFIXES, preferred_source)
                    })
                })
        })
        .or_else(|| {
            let recipe = normal_recipe.filter(|recipe| source.is_none_or(|stage| recipe.suits(stage)))?;
            textures.generated_normal(pbr_base?, recipe)
        });

    let explicit_rmo =
        pbr_source.and_then(|stage| explicit_linear(stage.rmo_map.as_ref(), assets, textures));
    let autoload_rmo = if explicit_rmo.is_none() {
        pbr_base.and_then(|index| optional_companion(assets, textures, index, RMO_SUFFIXES, preferred_source))
    } else {
        None
    };
    let rmo = explicit_rmo.or(autoload_rmo);

    let roughness_texture = rmo.or_else(|| {
        pbr_base.and_then(|index| {
            optional_companion(assets, textures, index, ROUGHNESS_SUFFIXES, preferred_source)
        })
    });
    let metallic_texture = rmo.or_else(|| {
        pbr_base.and_then(|index| {
            optional_companion(
                assets,
                textures,
                index,
                METALLIC_SUFFIXES,
                preferred_source,
            )
        })
    });
    let height_texture = normal_height.or_else(|| {
        height_base.and_then(|index| {
            optional_companion(
                assets,
                textures,
                index,
                HEIGHT_SUFFIXES,
                preferred_source,
            )
        })
    });
    let specular_texture = pbr_source
        .and_then(|stage| explicit_linear(stage.specular_map.as_ref(), assets, textures))
        .or_else(|| {
            pbr_base.and_then(|index| {
                optional_companion(assets, textures, index, SPECULAR_SUFFIXES, preferred_source)
            })
        });
    let emissive_texture = base_index.and_then(|index| {
        optional_companion_srgb(
            assets,
            textures,
            index,
            EMISSIVE_SUFFIXES,
            preferred_source,
        )
    });

    StageEnhancements {
        normal_texture,
        roughness_texture,
        height_texture,
        metallic_texture,
        specular_texture,
        emissive_texture,
        height_from_alpha: normal_height.is_some(),
        rmo_packed: rmo.is_some(),
        rmo_specular_alpha: source.is_some_and(|stage| stage.rmo_specular_alpha),
        normal_scale: source
            .and_then(|stage| stage.normal_scale)
            .unwrap_or([1.0, 1.0]),
        roughness_override: source.and_then(|stage| stage.roughness),
        specular_reflectance: source.and_then(|stage| stage.specular_reflectance),
        parallax_depth: source.and_then(|stage| stage.parallax_depth).unwrap_or(0.0),
        relief_only: !pbr && height_texture.is_some(),
        authored_normal: source.and_then(|stage| stage.normal_map.clone()),
    }
}

/// sRGB byte -> linear value, evaluated with the exact per-pixel formula so a
/// table lookup is bit-identical to computing `powf` for every pixel.
fn srgb_byte_to_linear() -> &'static [f64; 256] {
    static TABLE: std::sync::OnceLock<[f64; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|byte| {
            let srgb = byte as f64 / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        })
    })
}

/// Nanoseconds spent averaging light images, for the `[MAP MATERIALS]` line.
pub static LIGHT_IMAGE_AVERAGE_NS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn normalized_texture_average(texture: &TextureData) -> [f32; 3] {
    let started = Instant::now();
    let result = normalized_texture_average_inner(texture);
    LIGHT_IMAGE_AVERAGE_NS.fetch_add(
        started.elapsed().as_nanos() as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
    result
}

fn normalized_texture_average_inner(texture: &TextureData) -> [f32; 3] {
    let linear = srgb_byte_to_linear();
    let pixel_count = usize::try_from(texture.width)
        .ok()
        .and_then(|width| {
            usize::try_from(texture.height)
                .ok()
                .map(|height| width * height)
        })
        .unwrap_or(0);
    let base_bytes = pixel_count.saturating_mul(4).min(texture.rgba.len());
    if base_bytes < 4 {
        return [1.0; 3];
    }
    let mut sum = [0.0_f64; 3];
    let mut count = 0_u64;
    for pixel in texture.rgba[..base_bytes].chunks_exact(4) {
        // q3map_lightimage is used for color/chromaticity, so alpha is not
        // part of the average. Decode sRGB before averaging because the GPU
        // samples ordinary color textures in linear space as well.
        for channel in 0..3 {
            sum[channel] += linear[usize::from(pixel[channel])];
        }
        count += 1;
    }
    if count == 0 {
        return [1.0; 3];
    }
    let average = sum.map(|value| (value / count as f64) as f32);
    let length =
        (average[0] * average[0] + average[1] * average[1] + average[2] * average[2]).sqrt();
    if length <= 1e-6 {
        [1.0; 3]
    } else {
        average.map(|value| value / length)
    }
}

fn glass_reflectance_from_texture(texture: &TextureData) -> f32 {
    let pixel_count = (texture.width as usize).saturating_mul(texture.height as usize);
    let base_bytes = pixel_count.saturating_mul(4).min(texture.rgba.len());
    if base_bytes < 4 { return 0.04; }
    let linear = srgb_byte_to_linear();
    let mut luminance = 0.0_f64;
    for pixel in texture.rgba[..base_bytes].chunks_exact(4) {
        luminance += linear[pixel[0] as usize] * 0.2126
            + linear[pixel[1] as usize] * 0.7152
            + linear[pixel[2] as usize] * 0.0722;
    }
    let mean = (luminance / (base_bytes / 4) as f64) as f32;
    0.04 + 0.08 * mean.sqrt().clamp(0.0, 1.0)
}

fn emissive_surface_light_stats(texture: &TextureData) -> Option<([f32; 3], f32)> {
    let pixel_count = usize::try_from(texture.width)
        .ok()
        .and_then(|width| {
            usize::try_from(texture.height)
                .ok()
                .map(|height| width.saturating_mul(height))
        })
        .unwrap_or(0);
    let base_bytes = pixel_count.saturating_mul(4).min(texture.rgba.len());
    if base_bytes < 4 || pixel_count == 0 {
        return None;
    }

    let linear = srgb_byte_to_linear();
    let mut weighted_rgb = [0.0_f64; 3];
    let mut luminance_sum = 0.0_f64;
    let mut active = 0_u64;
    for pixel in texture.rgba[..base_bytes].chunks_exact(4) {
        let rgb = [pixel[0], pixel[1], pixel[2]].map(|channel| linear[usize::from(channel)]);
        let luminance = rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
        if luminance > 0.01 {
            active += 1;
        }
        luminance_sum += luminance;
        for channel in 0..3 {
            weighted_rgb[channel] += rgb[channel] * luminance.max(1e-6);
        }
    }

    let mean_luminance = luminance_sum / pixel_count as f64;
    let coverage = active as f64 / pixel_count as f64;
    if mean_luminance < 0.002 || coverage < 0.001 {
        return None;
    }

    let length = (weighted_rgb[0] * weighted_rgb[0]
        + weighted_rgb[1] * weighted_rgb[1]
        + weighted_rgb[2] * weighted_rgb[2])
        .sqrt();
    let color = if length > 1e-9 {
        weighted_rgb.map(|value| (value / length) as f32)
    } else {
        [1.0; 3]
    };

    // Keep inferred emitters intentionally below the strongest authored q3map
    // lights. Coverage damps tiny glow masks while sqrt(mean) preserves useful
    // output from soft emissive panels.
    let coverage_scale = coverage.sqrt().clamp(0.2, 1.0);
    let value =
        ((220.0 + 680.0 * mean_luminance.sqrt()) * coverage_scale).clamp(64.0, 800.0) as f32;
    Some((color, value))
}

type LightStats = Option<([f32; 3], f32)>;

/// `emissive_surface_light_stats` by image index, for the images already read.
type LightStatsByImage = std::collections::HashMap<usize, LightStats>;

fn image_light_stats(index: usize, textures: &Textures, known: &LightStatsByImage) -> Option<LightStats> {
    known.get(&index).copied()
        .or_else(|| textures.images.get(index).map(emissive_surface_light_stats))
}

fn stage_blends_additively(stage: &MaterialStage) -> bool {
    stage.alpha_gen != AlphaGen::LightingSpecular && matches!(
        stage.blend,
        Some(BlendFunc { src: BlendFactor::One, dst: BlendFactor::One })
            | Some(BlendFunc { src: BlendFactor::SrcAlpha, dst: BlendFactor::One })
    )
}

/// Finish the materials described since `Textures::defer_shader_lights`. The
/// per-image averages dominate, so each distinct image is read once, in parallel.
/// Loading policies applied since only drop mips; the averages use the base level.
pub fn resolve_shader_lights(materials: &mut [SurfaceMaterial], textures: &mut Textures) {
    use rayon::prelude::*;
    textures.defer_shader_lights = false;
    // `describe` skips sky, nodraw and stageless fog. The last has no stages.
    let promotes = |material: &SurfaceMaterial| !material.sky && !material.hidden;
    let images = materials.iter()
        .filter(|material| promotes(material))
        .flat_map(|material| &material.stages)
        .flat_map(|stage| {
            let own = match stage.texture {
                StageTexture::Image(index) if stage.glow || stage_blends_additively(stage) => Some(index),
                _ => None,
            };
            own.into_iter().chain(stage.enhancements.emissive_texture)
        })
        .collect::<std::collections::BTreeSet<_>>();
    let textures = &*textures;
    let known: LightStatsByImage = images.into_iter().collect::<Vec<_>>().into_par_iter()
        .filter_map(|index| {
            crate::thread_activity::label_rayon_worker();
            Some((index, emissive_surface_light_stats(textures.images.get(index)?)))
        })
        .collect();
    for material in materials.iter_mut().filter(|material| promotes(material)) {
        material.shader_light = shader_light_promotion(&material.stages, textures, &known);
    }
}

fn shader_stage_light_stats(stage: &MaterialStage, textures: &Textures, known: &LightStatsByImage) -> LightStats {
    let (mut color, mut value) = match stage.texture {
        StageTexture::Image(index) => match image_light_stats(index, textures, known) {
            // If the image is present and analysis says it is effectively dark,
            // that is useful negative evidence. Do not turn a black additive
            // stage into a white light merely because its blend mode is additive.
            Some(stats) => stats?,
            // Missing texture data can still be promoted from authored glow/
            // additive semantics; its colour simply cannot be inferred yet.
            None => ([1.0; 3], 260.0),
        },
        StageTexture::White => ([1.0; 3], 320.0),
        StageTexture::Lightmap => return None,
    };

    // Constant/identity stage colour is already resolved into MaterialStage::color.
    // Multiplying it here keeps white glow masks tinted by their authored shader
    // colour without trying to predict dynamic entity vertex colour on BSP.
    let modulation = stage.color.map(|channel| channel.max(0.0));
    if modulation.iter().copied().fold(0.0_f32, f32::max) <= 1.0e-5 {
        return None;
    }
    let opacity = stage.opacity.clamp(0.0, 1.0);
    if opacity <= 1.0e-4 {
        return None;
    }
    let tinted = [
        color[0] * modulation[0],
        color[1] * modulation[1],
        color[2] * modulation[2],
    ];
    let tint_len = (tinted[0] * tinted[0] + tinted[1] * tinted[1] + tinted[2] * tinted[2]).sqrt();
    if tint_len <= 1.0e-6 {
        return None;
    }
    color = tinted.map(|channel| channel / tint_len);
    let tint_luma = modulation[0] * 0.2126 + modulation[1] * 0.7152 + modulation[2] * 0.0722;
    value *= tint_luma.max(0.05);
    value *= opacity;
    Some((color, value.clamp(48.0, 1000.0)))
}

fn shader_light_promotion(
    stages: &[MaterialStage],
    textures: &Textures,
    known: &LightStatsByImage,
) -> Option<ShaderLightPromotion> {
    // Per part: [value, weighted rgb] for all stages and for fixed stages.
    #[derive(Default, Clone, Copy)]
    struct Sum { value: f32, rgb: [f32; 3], bake_value: f32, bake_rgb: [f32; 3] }
    const TAGS: [u32; 4] = [
        SHADER_LIGHT_GLOW,
        SHADER_LIGHT_ADDITIVE,
        SHADER_LIGHT_GLOW | SHADER_LIGHT_ADDITIVE,
        SHADER_LIGHT_EMISSIVE_COMPANION,
    ];
    let mut sums = [Sum::default(); 4];
    let mut add = |part: usize, color: [f32; 3], value: f32, fixed: bool| {
        if !value.is_finite() || value <= 0.0 || color.iter().any(|c| !c.is_finite()) {
            return;
        }
        let sum = &mut sums[part];
        sum.value += value;
        for channel in 0..3 { sum.rgb[channel] += color[channel].max(0.0) * value; }
        if fixed {
            sum.bake_value += value;
            for channel in 0..3 { sum.bake_rgb[channel] += color[channel].max(0.0) * value; }
        }
    };

    for stage in stages {
        let fixed = stage.animation.is_none()
            && matches!(stage.rgb_gen, RgbGen::Identity | RgbGen::IdentityLighting | RgbGen::Const)
            && matches!(stage.alpha_gen, AlphaGen::Identity | AlphaGen::Const)
            && matches!(stage.tc_gen, TcGen::Base | TcGen::Lightmap | TcGen::Vector(..))
            && stage.tc_mods.iter().all(|m|matches!(m,TcMod::Scale(..)|TcMod::Transform(..)));
        let additive = stage_blends_additively(stage);
        // One stage is one light: a glow stage that also blends additively is
        // counted once, in the glow+additive part (on with either toggle).
        if stage.glow || additive {
            if let Some((color, value)) = shader_stage_light_stats(stage, textures, known) {
                match (stage.glow, additive) {
                    (true, false) => add(0, color, value * 1.15, fixed),
                    (false, true) => add(1, color, value, fixed),
                    _ => add(2, color, value * 1.15, fixed),
                }
            }
        }

        if let Some(index) = stage.enhancements.emissive_texture {
            if let Some((color, value)) = image_light_stats(index, textures, known).flatten() {
                add(3, color, value, fixed);
            }
        }
    }

    let unit = |rgb: [f32; 3]| {
        let length = (rgb[0] * rgb[0] + rgb[1] * rgb[1] + rgb[2] * rgb[2]).sqrt();
        if length > 1.0e-6 { rgb.map(|channel| channel / length) } else { [1.0; 3] }
    };
    let mut parts = [None; 4];
    let (mut reasons, mut bake_reasons) = (0_u32, 0_u32);
    let (mut total, mut total_rgb) = (0.0_f32, [0.0_f32; 3]);
    for (part, (sum, tags)) in parts.iter_mut().zip(sums.iter().zip(TAGS)) {
        if sum.value <= 0.0 { continue; }
        reasons |= tags;
        if sum.bake_value > 0.0 { bake_reasons |= tags; }
        total += sum.value;
        for channel in 0..3 { total_rgb[channel] += sum.rgb[channel]; }
        *part = Some(ShaderLightPart {
            reasons: tags,
            value: sum.value.max(48.0),
            color: unit(sum.rgb),
            bake_value: if sum.bake_value > 0.0 { sum.bake_value.max(48.0) } else { 0.0 },
            bake_color: unit(sum.bake_rgb),
        });
    }
    if reasons == 0 || total <= 0.0 {
        return None;
    }
    Some(ShaderLightPromotion {
        value: total.max(48.0),
        color: unit(total_rgb),
        subdivide: 120.0,
        reasons,
        bake_reasons,
        parts,
    })
}

pub fn primary_texture_requests(
    used_shader_names: &[String],
    library: &BTreeMap<String, Shader>,
    omit_environment_stages: bool,
) -> Vec<(String, bool, bool)> {
    let mut requests = Vec::<(String, bool, bool)>::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut push = |path: &str, clamp: bool, srgb: bool| {
        if path.is_empty() || path.starts_with('$') {
            return;
        }
        let key = (path.replace('\\', "/").to_ascii_lowercase(), clamp, srgb);
        if seen.insert(key.clone()) {
            requests.push(key);
        }
    };

    for name in used_shader_names {
        match library.get(name) {
            Some(shader) if !shader.stages.is_empty() || shader.sky => {
                if let Some(path) = shader.light_image.as_deref() {
                    push(path, false, true);
                }
                if let Some(prefix) = shader.sky_box.as_deref() {
                    for suffix in ["rt", "bk", "lf", "ft", "up", "dn"] {
                        push(&format!("{prefix}_{suffix}"), true, true);
                    }
                }
                let keep_authored_env = keeps_authored_environment_stages(shader);
                for stage in &shader.stages {
                    if stage.detail && !legacy_detail_textures_enabled() {
                        continue;
                    }
                    if omit_environment_stages
                        && !keep_authored_env
                        && matches!(stage.tc_gen, TcGen::Environment)
                    {
                        continue;
                    }
                    if stage.surface_sprite.is_some() {
                        continue;
                    }
                    push(&stage.image, stage.clamp, true);
                    if let Some(animation) = &stage.animation {
                        for frame in &animation.frames {
                            push(frame, stage.clamp, true);
                        }
                    }
                    if let Some(path) = stage.normal_map.as_deref() {
                        push(path, false, false);
                    }
                    if let Some(path) = stage.normal_height_map.as_deref() {
                        push(path, false, false);
                    }
                    if let Some(path) = stage.rmo_map.as_deref() {
                        push(path, false, false);
                    }
                    if let Some(path) = stage.specular_map.as_deref() {
                        push(path, false, false);
                    }
                }
            }
            _ => push(name, false, true),
        }
    }
    requests
}

/// Load every authored frame through the same provider and sampler rules
/// as map; do not silently animate a partially missing texture sequence.
fn resolve_stage_animation(
    source: &shader::Stage,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    preferred_source: Option<&Path>,
) -> Option<MaterialAnimation> {
    let anim = source.animation.as_ref()?;
    let mut frames = Vec::with_capacity(anim.frames.len());
    for name in &anim.frames {
        let image = preferred_source
            .and_then(|provider| textures.load_from_source(assets, name, source.clamp, provider))
            .or_else(|| textures.load(assets, name, source.clamp))?;
        frames.push(image);
    }
    (frames.len() > 1).then_some(MaterialAnimation {
        fps: anim.fps,
        frames,
        one_shot: anim.one_shot,
    })
}

/// The stages of a sky shader that authored a `skyParms` cloud height. The
/// engine draws every one of them over the outer box as a cloud layer, so they
/// keep their own blend, rgbGen/alphaGen and tcMods. They carry no PBR companion
/// maps, lightmap or surface-sprite behaviour: none of that applies to a sky.
fn sky_cloud_stages(
    name: &str,
    definition: &Shader,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    preferred_source: Option<&std::path::Path>,
) -> Vec<MaterialStage> {
    let mut stages = Vec::new();
    for source in &definition.stages {
        if source.detail && !legacy_detail_textures_enabled() {
            continue;
        }
        if source.image.is_empty()
            || source.image == "$lightmap"
            || source.surface_sprite.is_some()
        {
            continue;
        }
        let texture = match source.image.as_str() {
            "$whiteimage" | "*white" => StageTexture::White,
            value if value.starts_with('$') => {
                textures.warnings.push(format!(
                    "{name}: unsupported generated image {value}; using white"
                ));
                StageTexture::White
            }
            value => preferred_source
                .and_then(|provider| textures.load_from_source(assets, value, source.clamp, provider))
                .or_else(|| textures.load(assets, value, source.clamp))
                .map(StageTexture::Image)
                .unwrap_or(StageTexture::White),
        };
        let blend = stage_blend(source);
        if !source.blend.is_empty() && blend.is_none() {
            textures.warnings.push(format!(
                "{name}: unsupported blendFunc {}; rendering stage opaque",
                source.blend
            ));
        }
        stages.push(MaterialStage {
            texture,
            animation: resolve_stage_animation(source, assets, textures, preferred_source),
            enhancements: StageEnhancements::default(),
            blend,
            alpha_cutoff: alpha_cutoff(source),
            opacity: source.alpha.unwrap_or(1.0),
            color: source.color.unwrap_or([1.0; 3]),
            rgb_gen: source.rgb_gen,
            alpha_gen: source.alpha_gen,
            tc_gen: source.tc_gen,
            tc_mods: source.tc_mods.clone(),
            depth_write: source.depth_write,
            depth_equal: source.depth_equal,
            depth_test_disabled: source.depth_test_disabled,
            glow: source.glow,
        });
    }
    stages
}

pub fn describe(
    name: &str,
    flags: u32,
    definition: Option<&Shader>,
    origin: Option<&ShaderDefinitionOrigin>,
    assets: &mut AssetSearchPath,
    textures: &mut Textures,
    gen_normal_maps: u8,
    omit_environment_stages: bool,
) -> SurfaceMaterial {
    let empty = Shader::default();
    let definition = definition.unwrap_or(&empty);
    let normal_recipe = NormalRecipe::for_shader(gen_normal_maps, name, definition);
    let explicit = !definition.stages.is_empty();
    // Keep mandatory translucent authored coverage (including BSPs that mark
    // Glass in the compiled surface flags without a shader material name),
    // but let Off replace an opaque environment base with its diffuse stage.
    let keep_authored_env = (flags & MATERIAL_MASK) == MATERIAL_GLASS
        || keeps_authored_environment_stages(definition);
    let stage_is_omitted = |stage: &shader::Stage| {
        (stage.detail && !legacy_detail_textures_enabled()) || (omit_environment_stages
            && !keep_authored_env
            && matches!(stage.tc_gen, TcGen::Environment))
    };
    let preferred_source = origin
        .filter(|origin| origin.mtr_override)
        .map(|origin| origin.source.as_path());
    // TaystJK selects the sky pass from skyParms. Painted surfaces marked
    // SURF_SKY still use their authored stages and world depth.
    let sky = definition.sky_parms;
    // TaystJK tr_shader.cpp:2348,3182-3186 keeps a stageless CONTENTS_FOG
    // face for RB_FogPass. Suppress the implicit diffuse stage, but preserve
    // the face so scene preparation can check its compiled fog assignment.
    let stageless_fog = definition.fog && definition.stages.is_empty() && !sky;
    let nodraw = definition.nodraw || flags & SURF_NODRAW != 0;
    let base_hidden = nodraw || stageless_fog;
    let surface_sprite_cull_quirk = definition
        .stages
        .iter()
        .filter(|stage| !stage_is_omitted(stage))
        .any(|stage| stage.surface_sprite.is_some());
    let surface_light = (definition.surface_light > 0.0).then(|| {
        // q3map uses q3map_lightimage for emitter color when present; without
        // one, its shader info falls back to the surface image's average color.
        // Retail paks omit some light images that only the map compiler read
        // (textures/taspir/lava00): use the visible image for those too, not white.
        let stage_image = definition
            .stages
            .iter()
            .filter(|stage| !stage_is_omitted(stage))
            .map(|stage| stage.image.as_str())
            .find(|image| !image.is_empty() && !image.starts_with('$'));
        let color_index = [definition.light_image.as_deref(), stage_image]
            .into_iter()
            .flatten()
            .find_map(|path| {
                preferred_source
                    .and_then(|source| textures.load_from_source(assets, path, false, source))
                    .or_else(|| textures.load(assets, path, false))
            });
        let color = color_index
            .and_then(|index| textures.images.get(index))
            .map(normalized_texture_average)
            .unwrap_or([1.0; 3]);
        SurfaceLight {
            value: definition.surface_light,
            color,
            // q3map2's defaultLightSubdivide is 120 map units; preserve an
            // explicit authored override when one exists.
            subdivide: definition
                .light_subdivide
                .unwrap_or(120.0)
                .clamp(16.0, 1024.0),
            inferred_from_emissive: false,
        }
    });
    let mut skybox = if sky {
        definition
            .sky_box
            .as_deref()
            .and_then(|prefix| {
                preferred_source
                    .and_then(|source| textures.load_skybox_from_source(assets, prefix, source))
                    .or_else(|| textures.load_skybox(assets, prefix))
            })
    } else {
        None
    };
    let mut stages = Vec::new();
    let mut grass = None;
    let mut grass_stages = Vec::new();
    let mut surface_sprite_effects = Vec::new();
    // Removing a stage must not accidentally remove the opaque/depth seed for
    // the whole material. Scene preparation intentionally gives only the first
    // ordinary unblended stage implicit depthWrite, so remember whether the
    // authored first ordinary stage was an environment pass that supplied that
    // coverage. The first surviving ordinary stage can then inherit the base
    // role on the cold material-specialization path.
    let mut saw_authored_ordinary_stage = false;
    let mut omitted_front_depth_base = false;

    if !sky && !base_hidden {
        if explicit {
            for source in &definition.stages {
                if source.detail && !legacy_detail_textures_enabled() {
                    continue;
                }
                let procedural_sprite_only = source.surface_sprite.is_some_and(|sprite| {
                    matches!(
                        sprite.kind,
                        shader::SurfaceSpriteType::Vertical
                            | shader::SurfaceSpriteType::Flattened
                            | shader::SurfaceSpriteType::Oriented
                            | shader::SurfaceSpriteType::Effect
                    )
                });
                let authored_ordinary_stage = !source.image.is_empty() && !procedural_sprite_only;
                if stage_is_omitted(source) {
                    if authored_ordinary_stage && !saw_authored_ordinary_stage {
                        omitted_front_depth_base =
                            source.depth_write || stage_blend(source).is_none();
                    }
                    saw_authored_ordinary_stage |= authored_ordinary_stage;
                    continue;
                }
                if let Some(sprite) = source.surface_sprite {
                    let vegetation = matches!(
                        sprite.kind,
                        shader::SurfaceSpriteType::Vertical | shader::SurfaceSpriteType::Flattened
                    );
                    let mut godot_candidate = false;
                    if vegetation {
                        // Native JKA surfaceSprites can describe grass, shrubs,
                        // and huge billboard trees in the *same* material.
                        // The Godot blade renderer is suitable for short cards,
                        // not tree-sized sprites (which need their own renderer).
                        // Classify per stage, not per parent material or by the
                        // first encountered `surfaceSprites vertical` declaration.
                        const MAX_GRASS_SPRITE_SIZE: f32 = 64.0;
                        let grass_sized = sprite.width.is_finite()
                            && sprite.height.is_finite()
                            && sprite.width > 0.0
                            && sprite.height > 0.0
                            && sprite.width <= MAX_GRASS_SPRITE_SIZE
                            && sprite.height <= MAX_GRASS_SPRITE_SIZE;
                        if grass_sized {
                            godot_candidate = true;
                            let candidate = GrassMaterial {
                                tuft: GrassTuftMaterial::default(),
                                authored_width: sprite.width,
                                height: sprite.height,
                                density: sprite.density,
                                fade_dist: sprite.fade_dist,
                                fade_max: sprite.fade_max.max(sprite.fade_dist + 1.0),
                                wind: sprite.wind,
                                any_angle: matches!(
                                    sprite.facing,
                                    shader::SurfaceSpriteFacing::AnyAngle
                                ),
                            };
                            grass.get_or_insert(candidate);
                            grass_stages.push(candidate);
                        } else {
                            textures.warnings.push(format!(
                                "{name}: surfaceSprites {:?} {} {:.1}x{:.1} uses native QuickSprites (too large for Godot grass)", sprite.kind,
                                source.image, sprite.width, sprite.height
                            ));
                        }
                    }
                    if matches!(
                        sprite.kind,
                        shader::SurfaceSpriteType::Vertical
                            | shader::SurfaceSpriteType::Flattened
                            | shader::SurfaceSpriteType::Oriented
                            | shader::SurfaceSpriteType::Effect
                    ) {
                        if source.image.is_empty() || source.image.starts_with('$') {
                            textures.warnings.push(format!(
                                "{name}: surfaceSprites {:?} has no ordinary image; skipping emitter", sprite.kind
                            ));
                            continue;
                        }
                        // Use the same material-provider precedence as ordinary stages.
                        let Some(texture) = preferred_source
                            .and_then(|provider| textures.load_from_source(assets, &source.image, source.clamp, provider))
                            .or_else(|| textures.load(assets, &source.image, source.clamp)) else {
                            textures.warnings.push(format!(
                                "{name}: surfaceSprites texture {} could not be loaded",
                                source.image
                            ));
                            devprintln!(1, "[JKA SPRITE MATERIAL] {name}: missing texture {}", source.image);
                            continue;
                        };
                        devprintln!(1, "[JKA SPRITE MATERIAL] {name}: image={} kind={:?} size={}x{} density={} fade={}..{} cutoff={}",
                            source.image, sprite.kind, sprite.width, sprite.height, sprite.density,
                            sprite.fade_dist, sprite.fade_max, alpha_cutoff(source));
                        let blend = stage_blend(source);
                        if !source.blend.is_empty() && blend.is_none() {
                            textures.warnings.push(format!(
                                "{name}: unsupported surfaceSprites blendFunc {}; using opaque blend",
                                source.blend
                            ));
                        }
                        if godot_candidate {
                            // Tesseract default_map_settings.cfg: autograss
                            // "<agrad:0,0.2>textures/grass_aard.png" (agrad baked
                            // into the pack copy). grass.cpp setDrawParams width =
                            // grassheight * xs / (grassscale * ys); the shader applies
                            // the 1/grassscale, so store the texture aspect. Alpha test
                            // is grassblendthreshold 0.7. Without the asset, keep the
                            // map's own sprite and its authored cutoff/aspect.
                            let tuft = match textures.load_optional_srgb(assets, TESSERACT_GRASS_SPRITE, true) {
                                Some(index) => {
                                    let image = &textures.images[index];
                                    GrassTuftMaterial {
                                        texture: Some(index),
                                        cutoff_bits: TESSERACT_GRASS_BLEND_THRESHOLD.to_bits(),
                                        width_ratio_bits: (image.width as f32 / image.height.max(1) as f32).to_bits(),
                                    }
                                }
                                None => GrassTuftMaterial {
                                    texture: Some(texture),
                                    cutoff_bits: alpha_cutoff(source).to_bits(),
                                    width_ratio_bits: (sprite.width / sprite.height).to_bits(),
                                },
                            };
                            if let Some(candidate) = grass_stages.last_mut() { candidate.tuft = tuft; }
                            if grass_stages.len() == 1 {
                                if let Some(candidate) = grass.as_mut() { candidate.tuft = tuft; }
                            }
                        }
                        surface_sprite_effects.push(SurfaceSpriteEffectMaterial {
                            texture,
                            clamp: source.clamp,
                            blend,
                            sprite,
                            alpha_cutoff: alpha_cutoff(source),
                            depth_write: source.depth_write
                                || blend.is_none()
                                || blend == Some(BlendFunc {
                                    src: BlendFactor::One,
                                    dst: BlendFactor::Zero,
                                }),
                            godot_candidate,
                        });
                        // A surfaceSprites stage is *always* a QuickSprite emitter.
                        // Never paint its image over the parent BSP polygon.
                        continue;
                    }
                }
                if source.image.is_empty() {
                    continue;
                }
                let texture = match source.image.as_str() {
                    value if source.video => textures
                        .load_video(assets, value)
                        .map(StageTexture::Image)
                        .unwrap_or(StageTexture::White),
                    "$lightmap" => StageTexture::Lightmap,
                    "$whiteimage" | "*white" => StageTexture::White,
                    value if value.starts_with('$') => {
                        textures.warnings.push(format!(
                            "{name}: unsupported generated image {value}; using white"
                        ));
                        StageTexture::White
                    }
                    value => preferred_source
                        .and_then(|provider| {
                            textures.load_from_source(assets, value, source.clamp, provider)
                        })
                        .or_else(|| textures.load(assets, value, source.clamp))
                        .map(StageTexture::Image)
                        .unwrap_or(StageTexture::White),
                };
                let tc_gen = if matches!(texture, StageTexture::Lightmap)
                    && matches!(source.tc_gen, TcGen::Base)
                {
                    TcGen::Lightmap
                } else {
                    source.tc_gen
                };
                let promote_to_base = omitted_front_depth_base && stages.is_empty();
                let mut blend = stage_blend(source);
                if !source.blend.is_empty() && blend.is_none() {
                    textures.warnings.push(format!(
                        "{name}: unsupported blendFunc {}; rendering stage opaque",
                        source.blend
                    ));
                }
                if promote_to_base {
                    // This stage was authored to composite over the removed
                    // environment base. Make it the new opaque base instead of
                    // blending it against whatever happened to be rendered
                    // behind the surface. This restores both color opacity and
                    // main-scene depth occlusion without a runtime shader branch.
                    blend = None;
                }
                let base_index = match texture {
                    // A video frame has no companion maps to look up or derive.
                    StageTexture::Image(_) if source.video => None,
                    StageTexture::Image(index) => Some(index),
                    StageTexture::Lightmap | StageTexture::White => None,
                };
                let enhancements = stage_enhancements(
                    Some(source),
                    base_index,
                    assets,
                    textures,
                    normal_recipe,
                    preferred_source,
                );
                stages.push(MaterialStage {
                    texture,
                    animation: resolve_stage_animation(source, assets, textures, preferred_source),
                    enhancements,
                    blend,
                    alpha_cutoff: if promote_to_base {
                        promoted_off_alpha_cutoff(source, texture, textures)
                    } else {
                        alpha_cutoff(source)
                    },
                    opacity: source.alpha.unwrap_or(1.0),
                    color: source.color.unwrap_or([1.0; 3]),
                    rgb_gen: source.rgb_gen,
                    alpha_gen: source.alpha_gen,
                    tc_gen,
                    tc_mods: source.tc_mods.clone(),
                    depth_write: source.depth_write || promote_to_base,
                    // A later pass commonly authors depthFunc equal because the
                    // removed base already populated depth. Once promoted to the
                    // base pass there is no earlier depth value to compare with.
                    depth_equal: source.depth_equal && !promote_to_base,
                    depth_test_disabled: source.depth_test_disabled,
                    glow: source.glow,
                });
                saw_authored_ordinary_stage |= authored_ordinary_stage;
            }

            // A non-translucent shader made entirely from tcGen environment
            // stages must still be solid when reflections are strictly Off.
            // Prefer its same-named diffuse image as a non-reflective fallback;
            // if the asset does not exist, white still preserves depth/occlusion
            // instead of turning a wall into a hole. This exists only in the
            // specialized Off material set.
            if omit_environment_stages
                && omitted_front_depth_base
                && stages.is_empty()
                && !definition.translucent
                && !definition.water
            {
                let texture = textures
                    .load(assets, name, false)
                    .map(StageTexture::Image)
                    .unwrap_or(StageTexture::White);
                stages.push(MaterialStage {
                    texture,
                    animation: None,
                    enhancements: StageEnhancements::default(),
                    blend: None,
                    alpha_cutoff: 0.0,
                    opacity: 1.0,
                    color: [1.0; 3],
                    rgb_gen: RgbGen::Identity,
                    alpha_gen: AlphaGen::Identity,
                    tc_gen: TcGen::Base,
                    tc_mods: Vec::new(),
                    depth_write: true,
                    depth_equal: false,
                                    depth_test_disabled: false,
                                    glow: false,
                });
            }

            // Off renders no portal view. id Tech 3 draws a `portal` shader
            // over the reflected image, so without one its stages composite
            // over the clear colour: a mirror floor whose window stage is
            // fully transparent and whose diffuse is a 2x modulate
            // (AMJH3TE graymarble_council) renders black. Stand in an opaque
            // 50% gray for the missing image; a 2x modulate over it leaves the
            // authored diffuse exactly as painted.
            if omit_environment_stages && definition.portal && !stages.is_empty() {
                // A fully transparent premultiplied window stage is a no-op over
                // an opaque base: replace it instead of drawing it.
                let transparent_window = stages[0].blend
                    == Some(BlendFunc { src: BlendFactor::One, dst: BlendFactor::OneMinusSrcAlpha })
                    && matches!(stages[0].rgb_gen, RgbGen::Identity | RgbGen::IdentityLighting)
                    && matches!(stages[0].alpha_gen, AlphaGen::Identity | AlphaGen::Portal(_))
                    && !stages[0].glow
                    && stages[0].animation.is_none()
                    && matches!(stages[0].texture, StageTexture::Image(index)
                        if textures.images.get(index).is_some_and(|image| image.rgba.iter().all(|&byte| byte == 0)));
                if transparent_window {
                    stages.remove(0);
                }
                stages.insert(0, MaterialStage {
                    texture: StageTexture::White,
                    animation: None,
                    enhancements: StageEnhancements::default(),
                    blend: None,
                    alpha_cutoff: 0.0,
                    opacity: 1.0,
                    color: [0.22; 3],
                    rgb_gen: RgbGen::Const,
                    alpha_gen: AlphaGen::Identity,
                    tc_gen: TcGen::Base,
                    tc_mods: Vec::new(),
                    depth_write: true,
                    depth_equal: false,
                    depth_test_disabled: false,
                    glow: false,
                });
            }
        } else {
            let texture = textures
                .load(assets, name, false)
                .map(StageTexture::Image)
                .unwrap_or(StageTexture::White);
            let base_index = match texture {
                StageTexture::Image(index) => Some(index),
                StageTexture::Lightmap | StageTexture::White => None,
            };
            let enhancements = stage_enhancements(
                None,
                base_index,
                assets,
                textures,
                normal_recipe,
                None,
            );
            stages.push(MaterialStage {
                texture,
                animation: None,
                enhancements,
                blend: None,
                alpha_cutoff: 0.0,
                opacity: 1.0,
                color: [1.0; 3],
                rgb_gen: RgbGen::Identity,
                alpha_gen: AlphaGen::Identity,
                tc_gen: TcGen::Base,
                tc_mods: Vec::new(),
                depth_write: false,
                depth_equal: false,
                            depth_test_disabled: false,
                            glow: false,
            });
        }
    }

    if sky && definition.sky_cloud_height > 0.0 && explicit {
        stages = sky_cloud_stages(name, definition, assets, textures, preferred_source);
    }

    // Shader-driven runtime promotion is intentionally classified independently
    // from q3map surface-light metadata. A material may therefore carry both an
    // authored emitter and a shader-promotion candidate. Scene extraction tags
    // that overlap so the renderer can give q3map_surfacelight priority when the
    // authored path is enabled, while still allowing Glow/Additive/Emissive A/B
    // testing when authored area lights are switched off.
    let shader_light = if !sky && !base_hidden && !textures.defer_shader_lights {
        shader_light_promotion(&stages, textures, &LightStatsByImage::new())
    } else {
        None
    };

    for unsupported in definition.unsupported.iter().chain(
        definition
            .stages
            .iter()
            .flat_map(|stage| &stage.unsupported),
    ) {
        textures
            .warnings
            .push(format!("{name}: approximated/unsupported {unsupported}"));
    }

    // Resolve policies after stage interpretation so animation frames share the
    // same policy as their base image, without mutating another shader's texture.
    if definition.no_mipmaps || definition.no_picmip {
        let mut apply = |index| textures.shader_texture(index, definition.no_mipmaps, definition.no_picmip);
        for stage in &mut stages {
            if let StageTexture::Image(index) = &mut stage.texture {
                *index = apply(*index);
            }
            if let Some(animation) = &mut stage.animation {
                for index in &mut animation.frames { *index = apply(*index); }
            }
        }
        for effect in &mut surface_sprite_effects { effect.texture = apply(effect.texture); }
        if let Some(faces) = &mut skybox {
            for index in faces { *index = apply(*index); }
        }
    }

    let glass_promotion = definition.is_glass() && glass_promotion_enabled();
    if glass_promotion && stages.is_empty() {
        // Reflection quality may omit the only authored environment stage.
        // The promoted pane still needs one draw in that case.
        stages.push(MaterialStage {
            texture: StageTexture::White,
            animation: None,
            enhancements: StageEnhancements::default(),
            blend: None,
            alpha_cutoff: 0.0,
            opacity: 1.0,
            color: [1.0; 3],
            rgb_gen: RgbGen::Identity,
            alpha_gen: AlphaGen::Identity,
            tc_gen: TcGen::Base,
            tc_mods: Vec::new(),
            depth_write: false,
            depth_equal: false,
            depth_test_disabled: false,
            glow: false,
        });
    }
    let glass_image = if glass_promotion {
        definition
            .primary()
            .and_then(|stage| {
                preferred_source
                    .and_then(|source| textures.load_from_source(assets, &stage.image, false, source))
                    .or_else(|| textures.load(assets, &stage.image, false))
            })
    } else {
        None
    };
    let glass_tint = glass_image
            .and_then(|index| textures.images.get(index))
            .map(normalized_texture_average)
            .unwrap_or([1.0; 3]);
    let glass_reflectance = glass_image
        .and_then(|index| textures.images.get(index))
        .map(glass_reflectance_from_texture)
        .unwrap_or(0.04);

    let baked_shadow_texture = if definition.alpha_shadow || definition.light_filter {
        definition.light_image.as_deref().or_else(|| definition.stages.iter()
            .map(|stage| stage.image.as_str())
            .find(|image| !image.is_empty() && !image.starts_with('$')))
            .and_then(|path| textures.load(assets, path, false))
    } else { None };
    let mut material = SurfaceMaterial {
        // Compiled BSP surface flags and authored shader surfaceparms must both
        // work, including uncompiled .map previews and shader remaps.
        force_sight_only: (flags | definition.collision_surface_flags_add) & SURF_FORCESIGHT != 0,
        // A model shader (and an uncompiled source-map preview) has no BSP
        // material bits. Prefer its explicit Glass declaration when present.
        thermal_lava: definition.lava,
        acid_slime: definition.slime,
        seabed: false,
        deep_snow: false,
        ground_layer: Default::default(),
        thermal_emission: if definition.surface_light > 0.0 {
            3 // explicit authored area emitter; unlike glow, affects the whole material
        } else {
            if definition.water || definition.is_glass() { 0 }
            else { stages.iter().map(thermal_emission_stage).max().unwrap_or(0) }
        },
        surface_material: if definition.is_glass() {
            MATERIAL_GLASS as u8
        } else {
            (flags & MATERIAL_MASK) as u8
        },
        glass_promotion,
        glass_tint,
        glass_reflectance,
        hidden: !sky
            && (nodraw
                || (explicit && stages.is_empty() && surface_sprite_effects.is_empty())),
        surface_light,
        shader_light,
        grass,
        grass_stages,
        surface_sprite_effects,
        surface_sprite_cull_quirk,
        foliage_wind: crate::foliage::promotes_shader(name, definition),
        auto_sprite: definition.auto_sprite,
        auto_sprite2: definition.auto_sprite2,
        // The billboard vertex entries rebuild the quad and apply nothing else.
        deforms: if definition.auto_sprite || definition.auto_sprite2 { Default::default() }
            else { definition.deforms },
        stages,
        cull: cull_mode(&definition.cull),
        offset: definition.polygon_offset,
        sort: if stageless_fog { Some(12.0) } else { definition.sort }, // SS_FOG
        planar_reflection: definition.portal,
        authored_translucent: definition.translucent,
        water: definition.water,
        water_amplitude: crate::ocean::appearance::amplitude_from_shader(definition),
        water_deformed: crate::ocean::appearance::deformation_amplitude(definition).is_some(),
        alpha_shadow: definition.alpha_shadow,
        baked_shadow_texture,
        light_filter: definition.light_filter,
        no_fog: definition.no_fog || definition.no_gl_fog,
        fog_volume: definition.fog,
        clamp_time: definition.clamp_time,
        no_picmip: definition.no_picmip,
        sky,
        skybox,
        sky_cloud_height: if sky { definition.sky_cloud_height } else { 0.0 },
        explicit,
        // JKA's `detail` keyword is only a stage-enable marker. For the
        // fallback AUTO detail-texture path, only that authored marker counts
        // as an existing detail stage. Do not infer authored detail from shader
        // or texture filenames; if a map omitted the marker, we still treat the
        // material as lacking authored detail and fall back to MATERIAL_* or
        // the generic AUTO texture choice.
        authored_detail: legacy_detail_textures_enabled()
            && definition.stages.iter().any(|stage| stage.detail),
    };
    if textures.relief_heights >= 2 && !name.starts_with("models/") {
        add_generated_relief(&mut material, textures);
    }
    material
}

impl SurfaceMaterial {
    /// No parallax: the surface has real depth of its own.
    pub(crate) fn drop_parallax(&mut self) {
        for stage in &mut self.stages {
            stage.enhancements.height_texture = None;
            stage.enhancements.height_from_alpha = false;
            stage.enhancements.relief_only = false;
        }
    }
}

/// Parallax height for a surface whose artist made none: the Rend2 height of its
/// base image, on the surfaces mesh relief accepts (opaque, still, authored UVs).
fn add_generated_relief(material: &mut SurfaceMaterial, textures: &mut Textures) {
    /// Height range (of 255) below which a texture is flat, as in mesh relief.
    const FLAT_RANGE: u8 = 10;
    let Ok(stage) = crate::scene::hmm::base_stage(material) else { return };
    let Some(index) = material.stages.iter().position(|other| std::ptr::eq(other, stage)) else { return };
    let StageTexture::Image(base) = stage.texture else { return };
    // Only the opaque base, or the texture that multiplies a `$lightmap` stage, is
    // shaded with parallax. Terrain blended by vertex alpha keeps its one-pass draw.
    if stage.enhancements.height_texture.is_some()
        || (stage.blend.is_some() && index != 1)
        || material.stages.iter().any(|other| other.blend.is_some() && other.alpha_gen == AlphaGen::Vertex)
        || textures.images.get(base).is_none_or(|image| image.clamp)
        || textures.videos.iter().any(|video| video.texture == base)
    {
        return;
    }
    let Some(height) = textures.generated_normal(base, NormalRecipe::Rend2) else { return };
    let Some((samples, _, _)) = textures.image_channel(height, 3) else { return };
    let (low, high) = samples.iter().fold((u8::MAX, 0), |(low, high), &v| (low.min(v), high.max(v)));
    if high.saturating_sub(low) <= FLAT_RANGE {
        return;
    }
    let enhancements = &mut material.stages[index].enhancements;
    enhancements.height_texture = Some(height);
    enhancements.height_from_alpha = true;
    enhancements.relief_only = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inferno_smoke_zero_alpha_rgb_repair_preserves_alpha_and_mips() {
        // The broken source uses transparent white next to visible black.
        let original = vec![
            0, 0, 0, 255, 255, 255, 255, 0,
            0, 0, 0, 128, 255, 255, 255, 0,
        ];
        let mut repaired = original.clone();
        repair_inferno_smoke_transparent_rgb("GFX/INFERNO/SMOKE1.TGA", &mut repaired);
        assert_eq!(repaired, vec![
            0, 0, 0, 255, 0, 0, 0, 0,
            0, 0, 0, 128, 0, 0, 0, 0,
        ]);
        let (mips, count) = build_mip_chain(2, 2, repaired);
        assert_eq!(count, 2);
        assert_eq!(&mips[16..], &[0, 0, 0, 95]);
        // Other images and colored overrides keep their authored pixels.
        let mut unrelated = original.clone();
        repair_inferno_smoke_transparent_rgb("gfx/other/smoke1.tga", &mut unrelated);
        assert_eq!(unrelated, original);
        let mut override_image = original.clone();
        override_image[0] = 30;
        repair_inferno_smoke_transparent_rgb("gfx/inferno/smoke1.tga", &mut override_image);
        assert_eq!(override_image[4..8], [255, 255, 255, 0]);
    }

    #[test]
    fn implicit_texture_probe_uses_exact_loader_candidate_order() {
        assert_eq!(
            texture_lookup_candidates("textures/chocobo_v3/chocobov3_grate2"),
            [
                "textures/chocobo_v3/chocobov3_grate2",
                "textures/chocobo_v3/chocobov3_grate2.tga",
                "textures/chocobo_v3/chocobov3_grate2.jpg",
                "textures/chocobo_v3/chocobov3_grate2.png",
            ].map(str::to_owned)
        );
        assert_eq!(
            texture_lookup_candidates("TEXTURES/EXAMPLE/GRID.JPG"),
            ["textures/example/grid.jpg", "textures/example/grid.tga", "textures/example/grid.png"].map(str::to_owned)
        );
    }

    #[test]
    fn authored_texture_policies_do_not_mutate_shared_images() {
        let mut textures = Textures::new();
        let mut image = missing_texture_data();
        let (pixels, mips) = build_mip_chain(image.width, image.height, image.rgba.into_vec());
        image.rgba = pixels.into();
        image.mip_level_count = mips;
        textures.push_image(image.clone());
        let single_mip = textures.shader_texture(0, true, true);
        let full_resolution = textures.shader_texture(0, false, true);
        assert_ne!(single_mip, 0);
        assert_ne!(full_resolution, single_mip);
        assert_eq!(textures.images[0].mip_level_count, image.mip_level_count);
        assert_eq!(textures.images[0].rgba, image.rgba);
        assert_eq!(textures.images[single_mip].mip_level_count, 1);
        assert_eq!(textures.images[single_mip].rgba.len(), (image.width * image.height * 4) as usize);
        assert_eq!(textures.images[full_resolution].mip_level_count, image.mip_level_count);
        assert_eq!(textures.shader_texture(0, true, true), single_mip);
        assert_eq!(textures.shader_texture(0, false, false), 0);
    }

    #[test]
    fn oshader_overrides_are_renderer_independent_and_first_file_wins() {
        let root = std::env::temp_dir().join(format!("jka-oshader-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(root.join("shaders")).unwrap();
        for (name, limit) in [("base.shader", 1), ("rend2.mtr", 2), ("a.oshader", 3), ("b.oshader", 4)] {
            std::fs::write(root.join("shaders").join(name),
                format!("test {{\nclampTime {limit}\n{{\nmap $whiteimage\n}}\n}}\n")).unwrap();
        }
        let mut assets = AssetSearchPath::open(&root).unwrap();
        for enable_mtr in [false, true] {
            let (library, diagnostics) = shader_library(&mut assets, &mut Vec::new(), enable_mtr).unwrap();
            assert_eq!(library["test"].clamp_time, Some(3.0));
            assert_eq!(diagnostics.origins["test"].file, "shaders/a.oshader");
            assert!(!diagnostics.origins["test"].mtr_override);
        }
        drop(assets);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn runtime_fog_exemption_is_distinct_from_compiler_metadata() {
        let shaders = shader::parse("test {\nnoglfog\n{\nmap $whiteimage\n}\n}\n").unwrap();
        assert!(shaders["test"].no_gl_fog);
        assert!(!shaders["test"].no_fog);
        assert!(material("test {\nnoglfog\n{\nmap $whiteimage\n}\n}\n").no_fog);
    }

    #[test]
    fn mip_chain_matches_the_reference_for_odd_and_thin_sizes() {
        let mut state = 0x2545_f491_u32;
        for (width, height) in [(1, 1), (2, 2), (4, 1), (1, 4), (3, 5), (7, 2), (64, 64), (33, 17), (256, 128), (5, 1)] {
            let base: Vec<u8> = (0..width * height * 4)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    (state >> 8) as u8
                })
                .collect();
            let actual = build_mip_chain(width, height, base.clone());
            assert_eq!(actual.0.capacity(), actual.0.len(), "retained {width}x{height} mip allocation");
            assert_eq!(
                actual,
                build_mip_chain_reference(width, height, base),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn alpha_func_cutoffs_match_the_stock_tests() {
        let cutoff = |func: &str| {
            alpha_cutoff(&shader::Stage { alpha_test: func.to_owned(), ..Default::default() })
        };
        assert_eq!(cutoff("ge128"), 0.5);
        assert_eq!(cutoff("ge192"), 0.75);
        assert_eq!(cutoff("gt0"), 1.0 / 255.0);
        // The sign encodes reverse alpha test while retaining a packed f32.
        assert_eq!(cutoff("lt128"), -0.5);
        assert_eq!(cutoff(""), 0.0);
    }

    fn material_with_environment_policy(
        text: &str,
        omit_environment_stages: bool,
    ) -> SurfaceMaterial {
        let shaders = shader::parse(text).unwrap();
        let root =
            std::env::temp_dir().join(format!("jka-material-fixture-{}", std::process::id()));
        let mut assets = AssetSearchPath::open(&root).unwrap();
        describe(
            "test",
            0,
            shaders.get("test"),
            None,
            &mut assets,
            &mut Textures::new(),
            0,
            omit_environment_stages,
        )
    }

    fn material(text: &str) -> SurfaceMaterial {
        material_with_environment_policy(text, false)
    }

    #[test]
    fn force_sight_material_is_gated_by_authored_surfaceparm() {
        let hidden = material("test {\nsurfaceparm forcesight\n{\nmap $whiteimage\n}\n}\n");
        let ordinary = material("test {\n{\nmap $whiteimage\n}\n}\n");
        assert!(hidden.force_sight_only);
        assert!(!ordinary.force_sight_only);
        // A BSP may already carry the compiler-authored bit even when the
        // corresponding .shader definition is absent from the asset search path.
        let root = std::env::temp_dir().join("jka-forcesight-surface-test");
        let mut assets = AssetSearchPath::open(&root).unwrap();
        let compiled = describe("test", SURF_FORCESIGHT, None, None,
            &mut assets, &mut Textures::new(), 0, false);
        assert!(compiled.force_sight_only);
    }

    #[test]
    fn thermal_sources_recognize_lava_glow_and_energized_blends() {
        let lava = material("test {\nsurfaceparm lava\n{\nmap $whiteimage\n}\n}\n");
        assert!(lava.thermal_lava);
        let bulb = material("test {\n{\nmap $whiteimage\n}\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE\nglow\n}\n}\n");
        assert_eq!(bulb.thermal_emission, 2);
        let field = material("test {\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE_MINUS_SRC_COLOR\ntcMod rotate 400\n}\n}\n");
        assert_eq!(field.thermal_emission, 2);
        let tube = material("test {\n{\nmap $whiteimage\nblendFunc GL_ONE GL_SRC_COLOR\ntcMod scroll 0 0.5\n}\n}\n");
        assert_eq!(tube.thermal_emission, 2);
        let filter = material("test {\n{\nmap $whiteimage\nblendFunc GL_DST_COLOR GL_ZERO\n}\n}\n");
        assert_eq!(filter.thermal_emission, 0);
        let transparent = material("test {\n{\nmap $whiteimage\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\n}\n}\n");
        assert_eq!(transparent.thermal_emission, 0);
        // The two reported false positives (landing_pad and control2) are
        // local additive overlays: the base stage has no thermal emission.
        let landing = material("test {\n{\nmap $whiteimage\n}\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE\n}\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE\ntcMod scroll 0.25 0\n}\n}\n");
        assert_eq!(landing.thermal_emission, 2);
        assert_eq!(thermal_emission_stage(&landing.stages[0]), 0);
        assert_eq!(thermal_emission_stage(&landing.stages[1]), 1);
        assert_eq!(thermal_emission_stage(&landing.stages[2]), 2);
        let authored = material("test {\nq3map_surfacelight 600\n{\nmap $whiteimage\n}\n}\n");
        assert_eq!(authored.thermal_emission, 3);
    }

    #[test]
    fn authored_clamptime_survives_material_preparation() {
        let m = material("test {\nclampTime 1.25\n{\nmap $whiteimage\n}\n}\n");
        assert_eq!(m.clamp_time, Some(1.25));
        let unlimited = material("test {\nclampTime 0\n{\nmap $whiteimage\n}\n}\n");
        assert_eq!(unlimited.clamp_time, None, "TaystJK disables clampTime at zero");
    }

    #[test]
    fn five_stage_additive_shader_retains_authored_alpha_and_independent_uvs() {
        let mut script = String::from("test {\nsort additive\n");
        for layer in 0..5 {
            script.push_str(&format!(
                "{{\nmap $whiteimage\nblendFunc GL_SRC_ALPHA GL_ONE\nalphaGen vertex\nrgbGen identity\ntcMod scroll {} 0\n}}\n",
                (layer + 1) as f32 * 0.125
            ));
        }
        script.push_str("}\n");
        let material = material(&script);
        assert_eq!(material.stages.len(), 5);
        for (index, stage) in material.stages.iter().enumerate() {
            assert_eq!(stage.blend, Some(BlendFunc {
                src: BlendFactor::SrcAlpha, dst: BlendFactor::One,
            }));
            assert_eq!(stage.alpha_gen, AlphaGen::Vertex);
            assert_eq!(stage.rgb_gen, RgbGen::Identity);
            assert_eq!(stage.tc_mods, [TcMod::Scroll((index + 1) as f32 * 0.125, 0.0)]);
        }
    }

    #[test]
    fn emissive_texture_stats_reject_black_and_extract_color() {
        let black = TextureData {
            label: "black".into(),
            source: None,
            width: 2,
            height: 2,
            rgba: ([0_u8, 0, 0, 255].repeat(4)).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: false,
            srgb: true,
        };
        assert!(emissive_surface_light_stats(&black).is_none());

        let red = TextureData {
            label: "red".into(),
            source: None,
            width: 2,
            height: 2,
            rgba: ([255_u8, 32, 16, 255].repeat(4)).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: false,
            srgb: true,
        };
        let (color, value) = emissive_surface_light_stats(&red).expect("emissive stats");
        assert!(color[0] > color[1] && color[1] > color[2]);
        assert!((64.0..=800.0).contains(&value));
    }

    #[test]
    fn sky_without_diffuse_remains_visible_to_depth_pass() {
        let sky = material(
            "test {\nsurfaceparm sky\nsurfaceparm nodraw\nskyparms skies/example 512 -\n}",
        );
        assert!(sky.sky);
    }

    #[test]
    fn ordered_shader_stages_are_preserved() {
        let material = material(
            "test {\n{\nmap textures/factory/enviro\ntcGen environment\n}\n{\nmap textures/imperial/square\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\n}\n{\nmap $lightmap\nblendFunc GL_DST_COLOR GL_ZERO\n}\n}",
        );
        assert!(material.explicit);
        assert_eq!(material.stages.len(), 3);
        assert!(matches!(material.stages[0].tc_gen, TcGen::Environment));
        assert_eq!(
            material.stages[1].blend,
            Some(BlendFunc {
                src: BlendFactor::SrcAlpha,
                dst: BlendFactor::OneMinusSrcAlpha,
            })
        );
        assert_eq!(
            material.stages[2].blend,
            Some(BlendFunc {
                src: BlendFactor::DstColor,
                dst: BlendFactor::Zero,
            })
        );
        assert_eq!(material.stages[2].texture, StageTexture::Lightmap);
    }
    #[test]
    fn trickarena_glass_keeps_authored_diffuse_and_optional_reflection() {
        let script = "test {\nq3map_nolightmap\ncull twosided\n{\nmap textures/trickarena/newglass\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\nrgbGen lightingDiffuse\n}\n{\nmap textures/trickarena/glass_reflect_cpm\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\ndetail\nalphaGen const 0.05\ntcGen environment\ntcMod scale 1.5 1.5\n}\n}";
        let legacy = material_with_environment_policy(script, false);
        assert_eq!(legacy.stages.len(), 2);
        assert_eq!(legacy.stages[0].rgb_gen, RgbGen::LightingDiffuse);
        assert_eq!(legacy.stages[0].alpha_gen, AlphaGen::Identity);
        assert_eq!(legacy.stages[1].tc_gen, TcGen::Environment);
        assert_eq!(legacy.stages[1].alpha_gen, AlphaGen::Const);
        assert!((legacy.stages[1].opacity - 0.05).abs() < 1.0e-5);
        // This is an authored translucent composite. Off disables enhanced
        // reflections but must not strip its custom environment overlay.
        let off = material_with_environment_policy(script, true);
        assert_eq!(off.stages.len(), 2);
        assert_eq!(off.stages[0].rgb_gen, RgbGen::LightingDiffuse);
        assert_eq!(off.stages[1].tc_gen, TcGen::Environment);
    }

    #[test]
    fn reflection_off_strips_opaque_environment_base_with_alpha_diffuse() {
        // Exact stage topology from japro-assets: imperial/square. The shader
        // is SolidMetal, not transparent glass, despite its blended diffuse.
        let script = "test {\nq3map_material SolidMetal\n{\nmap textures/factory/enviro\ntcGen environment\n}\n{\nmap textures/imperial/square\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\n}\n{\nmap $lightmap\nblendFunc GL_DST_COLOR GL_ZERO\n}\n}";
        let legacy = material_with_environment_policy(script, false);
        assert_eq!(legacy.stages.len(), 3);
        let off = material_with_environment_policy(script, true);
        assert!(off.explicit);
        assert_eq!(off.stages.len(), 2);
        assert!(matches!(off.stages[0].tc_gen, TcGen::Base));
        assert_eq!(off.stages[0].blend, None, "the diffuse must replace the removed base");
        assert!(off.stages[0].depth_write);
        assert!(!off.stages[0].depth_equal);
        assert!(matches!(off.stages[1].tc_gen, TcGen::Lightmap));
        assert_eq!(off.stages[1].blend, Some(BlendFunc {
            src: BlendFactor::DstColor, dst: BlendFactor::Zero,
        }));
        let shaders = shader::parse(script).unwrap();
        let requests = primary_texture_requests(&["test".into()], &shaders, true);
        assert!(!requests.iter().any(|(path, _, _)| path == "textures/factory/enviro"));
        assert!(requests.iter().any(|(path, _, _)| path == "textures/imperial/square"));
    }

    #[test]
    fn reflection_off_does_not_promote_additive_or_multiple_coverage_passes() {
        // Guard against a hidden-depth surface in front of an unrelated
        // implicit BSP material (such as rift/crystal_pilar_b).
        for extra in [
            "{\nmap textures/effect/glow\nblendFunc add\n}",
            "{\nmap textures/effect/glow\nblendFunc blend\n}\n{\nmap textures/effect/tint\nblendFunc blend\n}",
            "{\nmap textures/effect/tint\nblendFunc blend\n}\n{\nmap textures/effect/other\ntcGen environment\nblendFunc add\n}",
        ] {
            let script = format!(
                "test {{\n{{\nmap textures/factory/enviro\ntcGen environment\n}}\n{}\n}}",
                extra,
            );
            let off = material_with_environment_policy(&script, true);
            assert_eq!(off.stages[0].tc_gen, TcGen::Environment, "{extra}");
        }
    }

    #[test]
    fn promoted_diffuse_masks_zero_alpha_instead_of_occluding_world() {
        let library = shader::parse("test {\n{\nmap textures/factory/enviro\ntcGen environment\n}\n{\nmap textures/imperial/square\nblendFunc blend\n}\n}").unwrap();
        let diffuse = &library.get("test").unwrap().stages[1];
        let mut textures = Textures::new();
        let mut image = missing_texture_data();
        image.width = 2;
        image.height = 1;
        image.rgba = vec![100, 100, 100, 0, 200, 200, 200, 255].into();
        image.mip_level_count = 1;
        let index = textures.images.len();
        textures.push_image(image);
        assert_eq!(promoted_off_alpha_cutoff(diffuse, StageTexture::Image(index), &textures), 0.5);
    }

    #[test]
    fn reflection_off_keeps_implicit_material_identical_to_legacy() {
        // No parsed shader / no tcGen environment: OFF cannot hide the BSP
        // surface by stripping its lone opaque, vertex-lit base.
        let root = std::env::temp_dir().join(format!("jka-implicit-off-fixture-{}", std::process::id()));
        let mut assets = AssetSearchPath::open(&root).unwrap();
        let mut textures = Textures::new();
        let prepare = |off, assets: &mut AssetSearchPath, textures: &mut Textures| {
            describe("models/map_objects/rift/crystal_pilar_b", 0, None, None,
                assets, textures, 0, off)
        };
        let legacy = prepare(false, &mut assets, &mut textures);
        let off = prepare(true, &mut assets, &mut textures);
        assert!(!off.hidden);
        assert_eq!(legacy.stages.len(), 1);
        assert_eq!(off.stages.len(), 1);
        assert_eq!(legacy.stages[0].blend, off.stages[0].blend);
        assert_eq!(legacy.stages[0].alpha_cutoff, off.stages[0].alpha_cutoff);
        assert_eq!(legacy.stages[0].tc_gen, off.stages[0].tc_gen);
    }

    #[test]
    fn reflection_off_preserves_translucent_environment_base() {
        // This must remain an authored composite: the replacement is not an
        // opaque wall, and the environment stage contributes visible coverage.
        let script = "test {\nsurfaceparm trans\n{\nmap textures/glass/enviro\ntcGen environment\n}\n{\nmap textures/glass/tint\nblendFunc blend\n}\n}";
        let off = material_with_environment_policy(script, true);
        assert_eq!(off.stages.len(), 2);
        assert_eq!(off.stages[0].tc_gen, TcGen::Environment);
    }

    #[test]
    fn reflection_off_preserves_explicit_transparent_sort_with_environment_base() {
        let script = "test {\nsort additive\n{\nmap textures/effect/enviro\ntcGen environment\n}\n{\nmap textures/effect/tint\nblendFunc blend\n}\n}";
        let off = material_with_environment_policy(script, true);
        assert_eq!(off.stages.len(), 2);
        assert_eq!(off.stages[0].tc_gen, TcGen::Environment);
    }

    #[test]
    fn reflection_off_preserves_env_glass_for_promotion_fallback() {
        for declaration in ["q3map_material Glass", "material glass"] {
            // Stock common/env_glass has no diffuse base: removing this single
            // stage leaves a clear hole when glass promotion is disabled.
            let script = format!("test {{\nqer_editorimage textures/common/etest4\nqer_trans 0.6\nsurfaceparm nonopaque\nsurfaceparm forcefield\nsurfaceparm trans\n{declaration}\nq3map_nolightmap\n{{\nmap textures/common/etest4\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}}\n}}");
            let shaders = shader::parse(&script).unwrap();
            assert_eq!(primary_texture_requests(&["test".into()], &shaders, true),
                [("textures/common/etest4".into(), false, true)]);
            let legacy = material_with_environment_policy(&script, false);
            let off = material_with_environment_policy(&script, true);
            assert!(!off.hidden);
            assert_eq!(off.stages.len(), legacy.stages.len());
            assert_eq!(off.stages[0].tc_gen, TcGen::Environment);
            assert_eq!(off.stages[0].blend, Some(BlendFunc {
                src: BlendFactor::One, dst: BlendFactor::One,
            }));
            // Authored stages remain available even when promotion currently
            // uses a synthetic transmission stage during batch preparation.
            assert_eq!(off.stages[0].tc_gen, legacy.stages[0].tc_gen);
        }
    }

    #[test]
    fn reflection_off_promotes_survivor_after_opaque_environment_base() {
        // Only an ordinary opaque replacement follows the environment base;
        // this is not a coupled/authored environment composite.
        let material = material_with_environment_policy(
            "test {\n{\nmap textures/factory/enviro\ntcGen environment\n}\n{\nmap textures/imperial/square\nblendFunc GL_ONE GL_ZERO\ndepthFunc equal\n}\n}",
            true,
        );
        assert_eq!(material.stages.len(), 1);
        assert!(material.stages[0].blend.is_none());
        assert!(material.stages[0].depth_write);
        assert!(!material.stages[0].depth_equal);
        assert!(matches!(material.stages[0].tc_gen, TcGen::Base));
    }

    #[test]
    fn reflection_off_preserves_exact_glass_no_tess_blends() {
        let script = "test {\nsurfaceparm nonopaque\nsurfaceparm trans\n{\nmap textures/common/glass2\nblendFunc GL_ZERO GL_ONE_MINUS_SRC_COLOR\n}\n{\nmap textures/common/glass2\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}\n}";
        let legacy = material_with_environment_policy(script, false);
        let off = material_with_environment_policy(script, true);
        assert_eq!(legacy.stages.len(), 2);
        assert_eq!(off.stages.len(), 2, "Off must preserve the integral environment overlay");
        for (a, b) in legacy.stages.iter().zip(off.stages.iter()) {
            assert_eq!(a.tc_gen, b.tc_gen);
            assert_eq!(a.blend, b.blend);
        }
        assert_eq!(off.stages[0].blend, Some(BlendFunc {
            src: BlendFactor::Zero, dst: BlendFactor::OneMinusSrcColor,
        }));
        assert_eq!(off.stages[1].blend, Some(BlendFunc {
            src: BlendFactor::One, dst: BlendFactor::One,
        }));
    }

    #[test]
    fn reflection_off_strips_optional_environment_overlay_after_opaque_base() {
        let script = "test {\n{\nmap textures/floor/base\n}\n{\nmap textures/floor/env\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}\n}";
        let material = material_with_environment_policy(script, true);
        assert_eq!(material.stages.len(), 1);
        assert_eq!(material.stages[0].tc_gen, TcGen::Base);
    }

    #[test]
    fn reflection_off_texture_preload_preserves_integral_environment_image() {
        let shaders = shader::parse("test {\n{\nmap textures/glass/base\nblendFunc GL_ZERO GL_ONE_MINUS_SRC_COLOR\n}\n{\nmap textures/glass/reflection\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}\n}").unwrap();
        let requests = primary_texture_requests(&["test".into()], &shaders, true);
        assert!(requests.iter().any(|(path, _, _)| path == "textures/glass/reflection"));
        let plain = shader::parse("test {\n{\nmap textures/floor/base\n}\n{\nmap textures/floor/reflection\nblendFunc add\ntcGen environment\n}\n}").unwrap();
        let requests = primary_texture_requests(&["test".into()], &plain, true);
        assert!(!requests.iter().any(|(path, _, _)| path == "textures/floor/reflection"));
    }

    #[test]
    fn reflection_off_preserves_lone_opaque_environment_stage() {
        // No authored diffuse exists. Keep the only stage instead of replacing
        // it with a synthetic white/implicit base or hiding the surface.
        let script = "test {\n{\nmap textures/factory/enviro\ntcGen environment\n}\n}";
        let legacy = material_with_environment_policy(script, false);
        let off = material_with_environment_policy(script, true);
        assert_eq!(off.stages.len(), 1);
        assert_eq!(off.stages[0].tc_gen, legacy.stages[0].tc_gen);
        assert_eq!(off.stages[0].blend, legacy.stages[0].blend);
        assert_eq!(off.stages[0].depth_write, legacy.stages[0].depth_write);
        assert!(!off.hidden);
    }

    #[test]
    fn reflection_off_preserves_lone_additive_forcefield_environment_stage() {
        // mapJumpxtreme4 shaders/retreat.shader: removing this lone env stage
        // makes the crystal fully invisible. Not an optional reflection pass.
        let script = "test {\nsurfaceparm nonopaque\nsurfaceparm forcefield\nq3map_nolightmap\n{\nmap textures/rift/env_crystal_2\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}\n}";
        let legacy = material_with_environment_policy(script, false);
        let off = material_with_environment_policy(script, true);
        assert!(!off.hidden);
        assert_eq!(legacy.stages.len(), 1);
        assert_eq!(off.stages.len(), 1);
        assert_eq!(off.stages[0].tc_gen, TcGen::Environment);
        assert_eq!(off.stages[0].tc_gen, legacy.stages[0].tc_gen);
        assert_eq!(off.stages[0].blend, legacy.stages[0].blend);
        assert_eq!(off.stages[0].blend, Some(BlendFunc {
            src: BlendFactor::One,
            dst: BlendFactor::One,
        }));
        assert_eq!(off.stages[0].depth_write, legacy.stages[0].depth_write);
        let shaders = shader::parse(script).unwrap();
        let requests = primary_texture_requests(&["test".into()], &shaders, true);
        assert!(requests.iter().any(|(path, _, _)| path == "textures/rift/env_crystal_2"));
    }

    #[test]
    fn detail_named_stage_blocks_fallback_without_detail_keyword() {
        let material = material(
            "test {\n{\ndepthFunc equal\nmap textures/theisland4097/detail_l0.jpg\nrgbGen identity\ntcMod scale 8 8\n}\n}",
        );
        assert!(material.authored_detail);
        assert_eq!(material.stages.len(), 1);
        assert!(material.stages[0].depth_equal);
        assert!(matches!(
            material.stages[0].tc_mods.as_slice(),
            [TcMod::Scale(8.0, 8.0)]
        ));
    }

    #[test]
    fn detail_blend_keeps_destination_color() {
        let material = material(
            "test {\n{\nmap $lightmap\n}\n{\nmap textures/desert/stucco_grime_top_bottom\nblendFunc GL_DST_COLOR GL_ZERO\n}\n{\nmap textures/common/detail5\nblendFunc GL_DST_COLOR GL_ONE\nrgbGen identity\ntcMod scale 3 3\n}\n}",
        );
        assert_eq!(material.stages.len(), 3);
        assert_eq!(
            material.stages[2].blend,
            Some(BlendFunc {
                src: BlendFactor::DstColor,
                dst: BlendFactor::One,
            })
        );
        assert!(matches!(
            material.stages[2].tc_mods.as_slice(),
            [TcMod::Scale(3.0, 3.0)]
        ));
    }
    #[test]
    fn surface_sprite_stage_becomes_grass_metadata_not_a_material_pass() {
        let material = material(
            "test {\n{\nmap textures/test/ground\n}\n{\nmap gfx/sprites/y_grass_tall\nsurfaceSprites vertical 32 36 42 500\nssFadeMax 1500\nssVariance 1 2\nssWind 0.5\nalphaFunc GE192\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\nrgbGen vertex\n}\n}",
        );
        assert_eq!(material.stages.len(), 1);
        let grass = material.grass.expect("grass metadata");
        assert_eq!(grass.height, 36.0);
        assert_eq!(grass.density, 42.0);
        assert_eq!(grass.fade_max, 1500.0);
        assert_eq!(grass.wind, 0.5);
        assert!(material.surface_sprite_cull_quirk);
    }

    #[test]
    fn mixed_tree_and_grass_sprites_keep_all_short_emitters() {
        // Costa del Sol contains four huge Yavin billboard stages before its
        // three short grass stages. The billboard cannot become a Godot blade.
        let material = material(
            "test {\n{\nmap $whiteimage\nblendFunc GL_ZERO GL_ONE\n}\n{\nmap models/map_objects/yavin/tree2\nsurfaceSprites vertical 256 256 1024 32768\n}\n{\nmap models/map_objects/yavin/tree08b\nsurfaceSprites vertical 1024 512 1536 32768\n}\n{\nclampmap gfx/sprites/y_grass_tall\nsurfaceSprites vertical 12 3 8 512\n}\n{\nclampmap gfx/sprites/y_grass_tall\nsurfaceSprites vertical 12 5 16 1024\n}\n{\nclampmap gfx/sprites/y_grass_tall\nsurfaceSprites vertical 48 12 256 4096\n}\n}"
        );
        assert_eq!(material.stages.len(), 1);
        assert_eq!(material.grass_stages.len(), 3);
        assert_eq!(material.grass_stages.iter().map(|g| g.height).collect::<Vec<_>>(), vec![3.0, 5.0, 12.0]);
        assert_eq!(material.grass.unwrap().height, 3.0);
    }

    #[test]
    fn effect_surface_sprite_is_not_rendered_as_a_stretched_material_stage() {
        let material = material(
            "test {
{
map textures/test/road
}
{
clampmap textures/test/rain
surfaceSprites effect 1.5 1.5 64 512
ssFXDuration 135
ssFXGrow 6 6
ssFXAlphaRange 0.30 0
ssFadeMax 768
blendFunc GL_ONE GL_ONE
}
}",
        );
        assert_eq!(material.stages.len(), 1);
        assert_eq!(material.surface_sprite_effects.len(), 1);
        let effect = material.surface_sprite_effects[0];
        assert_eq!(effect.sprite.kind, shader::SurfaceSpriteType::Effect);
        assert_eq!(effect.sprite.fx_duration, 135.0);
        assert_eq!(effect.sprite.fx_grow, [6.0, 6.0]);
        assert_eq!(
            effect.blend,
            Some(BlendFunc {
                src: BlendFactor::One,
                dst: BlendFactor::One,
            })
        );
        assert!(effect.clamp);
    }

    #[test]
    fn promoted_water_amplitude_comes_from_geometry_not_texture_animation() {
        let cases = [
            ("", 4.0),
            ("deformVertexes wave 100 sin 0 12 0 0.5", 12.0),
            ("deformVertexes wave 100 sin 48 0 0 0", 4.0),
            ("deformVertexes wave 100 sin 0 -8 0 0.5", 8.0),
            ("deformVertexes bulge 32 6 1", 6.0),
            ("deformVertexes bulge 0 6 0", 4.0),
            ("deformVertexes wave 100 sin 0 0.25 0 0.5", 0.5),
        ];
        for (deform, amplitude) in cases {
            let script = format!("test {{\nsurfaceparm water\n{deform}\n{{\nmap $whiteimage\ntcMod scroll 1 1\ntcMod turb 0 64 0 1\nrgbGen wave sin 0 1 0 1\n}}\n}}\n");
            let water = material(&script);
            assert!(water.water);
            assert_eq!(water.water_amplitude, amplitude, "{deform}");
        }
    }

    #[test]
    fn taystjk_anim_map_frame_clock() {
        let looping = MaterialAnimation {
            fps: 10.0,
            frames: vec![1, 2, 3, 4],
            one_shot: false,
        };
        assert_eq!(looping.frame_index(0.0), 0);
        assert_eq!(looping.frame_index(0.099), 0);
        assert_eq!(looping.frame_index(0.100), 1);
        assert_eq!(looping.frame_index(0.399), 3);
        assert_eq!(looping.frame_index(0.400), 0);
        assert_eq!(looping.frame_index(-100.0), 0);
        let once = MaterialAnimation { one_shot: true, ..looping };
        assert_eq!(once.frame_index(0.400), 3);
        assert_eq!(once.frame_index(90.0), 3);
    }

    #[test]
    fn baked_local_promotion_rejects_time_dependent_emission() {
        let fixed=material("test {\n{\nmap $whiteimage\nglow\n}\n}");
        assert_ne!(fixed.shader_light.unwrap().bake_reasons & SHADER_LIGHT_GLOW,0);
        let animated=material("test {\n{\nmap $whiteimage\nglow\nrgbGen wave sin 0.5 0.5 0 2\n}\n}");
        let promoted=animated.shader_light.unwrap();
        assert_ne!(promoted.reasons & SHADER_LIGHT_GLOW,0);
        assert_eq!(promoted.bake_reasons,0,"flickering glow stays in the runtime pool");
    }

    #[test]
    fn shader_light_promotion_tracks_glow_and_additive_with_q3map_overlap_metadata() {
        let glow = material(
            "test {\n{\nmap $whiteimage\nglow\nrgbGen const ( 1 0.25 0.1 )\n}\n}",
        );
        let promoted = glow.shader_light.expect("glow stage should promote");
        assert_ne!(promoted.reasons & SHADER_LIGHT_GLOW, 0);
        assert_eq!(promoted.reasons & SHADER_LIGHT_ADDITIVE, 0);
        assert!(promoted.color[0] > promoted.color[1]);

        let additive = material(
            "test {\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE\n}\n}",
        );
        let promoted = additive.shader_light.expect("additive stage should promote");
        assert_ne!(promoted.reasons & SHADER_LIGHT_ADDITIVE, 0);

        let black_additive = material(
            "test {
{
map $whiteimage
blendFunc GL_ONE GL_ONE
rgbGen const ( 0 0 0 )
}
}",
        );
        assert!(
            black_additive.shader_light.is_none(),
            "an additive stage with zero visible output must not become a light"
        );

        let authored = material(
            "test {\nq3map_surfacelight 600\n{\nmap $whiteimage\nblendFunc GL_ONE GL_ONE\nglow\n}\n}",
        );
        assert!(authored.surface_light.is_some());
        let promoted = authored
            .shader_light
            .expect("authored q3map metadata must not erase independently visible glow/additive evidence");
        assert_ne!(promoted.reasons & SHADER_LIGHT_GLOW, 0);
        assert_ne!(promoted.reasons & SHADER_LIGHT_ADDITIVE, 0);
    }

    #[test]
    fn shader_light_promotion_can_be_driven_by_emissive_companion() {
        let mut textures = Textures::new();
        textures.images.push(TextureData {
            label: "emissive".into(),
            source: None,
            width: 2,
            height: 2,
            rgba: ([255_u8, 64, 16, 255].repeat(4)).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: false,
            srgb: true,
        });
        let stage = MaterialStage {
            texture: StageTexture::White,
            animation: None,
            enhancements: StageEnhancements {
                emissive_texture: Some(0),
                ..Default::default()
            },
            blend: None,
            alpha_cutoff: 0.0,
            opacity: 1.0,
            color: [1.0; 3],
            rgb_gen: RgbGen::Identity,
            alpha_gen: AlphaGen::Identity,
            tc_gen: TcGen::Base,
            tc_mods: Vec::new(),
            depth_write: false,
            depth_equal: false,
            depth_test_disabled: false,
            glow: false,
        };
        let promoted = shader_light_promotion(&[stage], &textures, &LightStatsByImage::new()).expect("emissive map should promote");
        assert_eq!(promoted.reasons, SHADER_LIGHT_EMISSIVE_COMPANION);
        assert!(promoted.color[0] > promoted.color[1]);
    }

}
