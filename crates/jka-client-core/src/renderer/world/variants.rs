//! World variants.
use crate::material_flags::*;
use crate::renderer::Hash;
use super::programs::{StageProgram, VertexRecipe};

/// Cold-path key for a compiled BSP shader/pipeline family.  Unlike the runtime
/// settings uniforms, these flags are supplied as WGSL `override` constants at
/// pipeline creation time.  A setting change selects an existing cached variant
/// or creates it once; steady-state frames never compile pipelines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) struct WorldShaderVariantKey {
    /// JK2MV encoded-space legacy LDR lightmap modulation (JKA remains linear).
    pub(in crate::renderer) jk2_legacy_color: bool,
    pub(in crate::renderer) pbr: bool,
    pub(in crate::renderer) pom: bool,
    pub(in crate::renderer) pbr_shared_material_eval: bool,
    pub(in crate::renderer) pbr_shared_tangent_frame: bool,
    pub(in crate::renderer) pom_mip_aware: bool,
    pub(in crate::renderer) pom_adaptive_steps: bool,
    pub(in crate::renderer) pbr_companion_sampler: bool,
    pub(in crate::renderer) pbr_vertex_lightgrid: bool,
    pub(in crate::renderer) point_lights: bool,
    /// Forward+ without PBR, RT or a source map: the compact programs may
    /// light their stages. Kept stable across material reductions.
    pub(in crate::renderer) lean_point_lights: bool,
    pub(in crate::renderer) map_light_simulation: bool,
    pub(in crate::renderer) source_map_world: bool,
    pub(in crate::renderer) legacy_dlights: bool,
    pub(in crate::renderer) vertex_dlights: bool,
    pub(in crate::renderer) area_lights: bool,
    pub(in crate::renderer) irradiance_volume: bool,
    /// Realtime RC receiver.
    pub(in crate::renderer) live_gi: bool,
    pub(in crate::renderer) cached_world_gi: bool,
    pub(in crate::renderer) local_shadows: bool,
    pub(in crate::renderer) cascaded_shadows: bool,
    pub(in crate::renderer) ray_traced_shadows: bool,

    /// Shader source/interface identity, frozen for the lifetime of the process.
    pub(in crate::renderer) rt_receiver_glass: bool,
    pub(in crate::renderer) planar_reflections: bool,
    pub(in crate::renderer) legacy_fog: bool,
    pub(in crate::renderer) jump_shade: bool,
    /// Wetness/puddle shading compiled in. Off for dry scenes (see `weather_surface_needed`).
    pub(in crate::renderer) weather_surface: bool,
    /// Skip unused reflection, debug and bead branches on ordinary wet receivers.
    pub(in crate::renderer) compact_rain: bool,
    /// A puddle debug view is selected. It recolors every stage, wet or not, so
    /// per-stage removal of wetness is off. No shader constant.
    pub(in crate::renderer) weather_debug: bool,
    /// r_fullbright / r_vertexLight / r_lightmap active.
    pub(in crate::renderer) classic_render_flags: bool,
    /// Cached BSP ambient occlusion applied to baked light.
    pub(in crate::renderer) static_bsp_ao: bool,
    /// Static AO read from the world-density atlas (bindings 18/19); implies
    /// `static_bsp_ao`.
    pub(in crate::renderer) static_bsp_ao_atlas: bool,
    /// Compile BSP baked-sun separation only when actually selected.
    pub(in crate::renderer) baked_sun_relight: bool,
    /// The runtime celestial key light can be on (`runtime_sun_radiance.w`).
    /// When false, its relight branches (adaptive refine, static CSM sun,
    /// direct sun term, overlay sun) are compiled out instead of skipped.
    pub(in crate::renderer) runtime_celestial: bool,
    /// Blue Water cloud shadows sampled in the world pass (bindings 18..=20 of
    /// group 3) instead of the screen-space scene-light pass and its prepass.
    /// Reflected water light added to the world's light (bindings 32..=35 of
    /// group 3, water_caustics.slang).
    pub(in crate::renderer) water_caustics: bool,
    pub(in crate::renderer) tidewater_lighting: bool,
    /// r_seabed on a map with an ocean: sand, seagrass and rubble on its bed (bindings 42..=44 of group 3,
    /// seabed.slang).
    pub(in crate::renderer) seabed: bool,
    /// A map with raised snow: its tracks (bindings 45..=49 of group 3, deep_snow.slang).
    pub(in crate::renderer) deep_snow: bool,
    /// `r_deepSnowMaterial`: it wears MI_Snow_Composite, made ahead, not the map's texture.
    pub(in crate::renderer) deep_snow_material: bool,
    /// So does the ground while it snows (`r_snowGround 2`).
    pub(in crate::renderer) ground_crust: bool,
    /// An r_planarDebug view is selected.
    pub(in crate::renderer) planar_debug: bool,
    /// Directional baked lighting (deluxemap / lightgrid) on PBR surfaces; implies `pbr`.
    pub(in crate::renderer) deluxe: bool,
    /// Deluxe GGX specular lobe; implies `deluxe` and a non-zero r_deluxeSpecular.
    pub(in crate::renderer) deluxe_specular: bool,
    pub(in crate::renderer) detail_textures_enabled: bool,
    /// Snow shells / Snowflow / stock footprint stamps compiled in: footprints are
    /// not Off and the loaded map has snow surfaces.
    pub(in crate::renderer) surface_deformation: bool,
    /// JKA snow weather ground (`r_snowGround`): surface deformation also stays
    /// compiled into opaque non-snow receivers, which the shader paints with
    /// MI_Snow_Composite by sky exposure. Picks materials, and with `sand_ground`
    /// the shaders' WEATHER_GROUND_LEVEL.
    pub(in crate::renderer) snow_ground: bool,
    /// That ground is sand (MI_Sand_Composite). Implies `snow_ground`.
    pub(in crate::renderer) sand_ground: bool,
    /// Rain weather light is applied per pixel (`rain_weather_light_in_shader`). Only keeps
    /// stages off the minimal entries, which have no weather light.
    pub(in crate::renderer) rain_weather_light: bool,
    /// r_dynamicLightDebug receiver view.
    pub(in crate::renderer) dynamic_light_debug: bool,
    /// 0 uses the authored material, 1 shows the normal map, 2 shows height.
    pub(in crate::renderer) material_map_debug: u8,
    /// Sky cost probe or the experimental fractal sky override is active.
    pub(in crate::renderer) sky_debug: bool,
    /// r_fragmentShaderMode 5: base-pass PSOs are compiled per MaterialFragmentKey
    /// (see `programs::program_key`). Only selects which programs a variant holds;
    /// no shader constant of its own.
    pub(in crate::renderer) material_specialization: bool,
    /// The one program that holds every feature and reads the settings of this key from
    /// `CameraUniform::world_features` while drawing (`slang_ubershader.rs`).
    pub(in crate::renderer) ubershader: bool,
    /// The authored glow and thermal replays run, which draw their display-space
    /// stages once more in the base format. They only select which PSOs a variant
    /// holds; `WorldPassPipelineIdentity::new` drops them.
    pub(in crate::renderer) glow_replay: bool,
    pub(in crate::renderer) thermal_replay: bool,
}

/// The settings the ubershader reads while drawing. A setting's position is its bit in
/// `CameraUniform::world_features`.
pub(in crate::renderer) const WORLD_FEATURES: [&str; 41] = [
    "ENABLE_PBR", "ENABLE_POM", "PBR_SHARED_MATERIAL_EVAL", "PBR_SHARED_TANGENT_FRAME", "POM_MIP_AWARE",
    "POM_ADAPTIVE_STEPS", "PBR_COMPANION_SAMPLER", "PBR_VERTEX_LIGHTGRID", "ENABLE_POINT_LIGHTS",
    "ENABLE_MAP_LIGHT_SIMULATION", "ENABLE_SOURCE_MAP_WORLD", "ENABLE_VERTEX_DLIGHTS", "ENABLE_AREA_LIGHTS",
    "ENABLE_IRRADIANCE_VOLUME", "ENABLE_VOXEL_GI", "ENABLE_CACHED_WORLD_GI", "ENABLE_LOCAL_SHADOWS",
    "ENABLE_CASCADED_SHADOWS", "ENABLE_PLANAR_REFLECTIONS", "ENABLE_DETAIL_TEXTURES", "ENABLE_LEGACY_FOG",
    "ENABLE_JUMP_SHADE", "ENABLE_WEATHER_SURFACE", "ENABLE_CLASSIC_RENDER_FLAGS", "ENABLE_BAKED_SUN_RELIGHT",
    "ENABLE_STATIC_BSP_AO", "ENABLE_PLANAR_DEBUG", "ENABLE_DELUXE", "ENABLE_DELUXE_SPECULAR",
    "ENABLE_SURFACE_DEFORMATION", "ENABLE_DYNAMIC_LIGHT_DEBUG", "ENABLE_SKY_DEBUG", "JK2_LEGACY_COLOR",
    "ENABLE_STATIC_BSP_AO_ATLAS", "ENABLE_RUNTIME_CELESTIAL",
    "ENABLE_WATER_CAUSTICS", "ENABLE_TIDEWATER_LIGHTING", "ENABLE_RAY_TRACED_SHADOWS", "ENABLE_CSM_COVERAGE",
    "ENABLE_COMPACT_RAIN", "ENABLE_SEABED",
];
/// The settings the ubershader keeps compiled in. They pick what a pipeline is, not what
/// the player has on: the display-space output, the additive dlight redraw and the
/// alpha test, which every ubershader pipeline has.
pub(in crate::renderer) const UBERSHADER_CONSTANTS: [&str; 3] =
    ["LEGACY_WORLD_ENCODED_BLEND", "ENABLE_LEGACY_DLIGHTS", "ENABLE_ALPHA_TEST"];

// MaterialUniform header.z bits that are never read by the world WGSL (CPU,
// depth-prepass or RT only). Fixing them would only split pipelines.
const MATERIAL_FLAGS_UNREAD: u32 = MATERIAL_FLAG_PLANAR_ENVIRONMENT | MATERIAL_FLAG_SSR | MATERIAL_FLAG_GLOBAL_FOG | MATERIAL_FLAG_WATER_PRIMARY;
pub(super) const MATERIAL_FLAGS_PBR: u32 = MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_HEIGHT_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP | MATERIAL_FLAG_EMISSIVE_MAP | MATERIAL_FLAG_PACKED_RMO | MATERIAL_FLAG_HEIGHT_FROM_ALPHA | MATERIAL_FLAG_REFLECTION_PROBE | MATERIAL_FLAG_RMO_SPECULAR_ALPHA;
const MATERIAL_FLAGS_PLANAR: u32 = MATERIAL_FLAG_PLANAR_REFLECTION | MATERIAL_FLAG_PLANAR_DEBUG | MATERIAL_FLAG_BLENDED_ENVIRONMENT;
const MATERIAL_FLAGS_VERTEX_COLOR: u32 = MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX | MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX;
const MATERIAL_FLAGS_WAVES: u32 = MATERIAL_FLAG_RGB_WAVE | MATERIAL_FLAG_ALPHA_WAVE;
/// MATERIAL_KEY_TC_GEN value that leaves tcGen read from the uniform.
const MATERIAL_TC_GEN_DYNAMIC: u32 = u32::MAX;
const MATERIAL_FLAGS_W_PLANAR: u32 = MATERIAL_FLAG_AUTHORED_ENVIRONMENT | MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA;

/// TaystJK-style per-material fragment specialization (r_fragmentShaderMode 5).
///
/// The material checks in the world WGSL read `MaterialUniform.header` through
/// `material_flags()` / `material_flags_w()` / `material_tc_gen()`. A pipeline built
/// with this key fixes the bits in `flags_mask` / `flags_w_mask` (and tcGen and the
/// alpha function) as override constants, so the driver folds those branches away.
/// The key is taken from the uploaded uniform itself and every batch drawn with the
/// PSO has the same key, so the specialized program is exact by construction.
/// Masks only drop bits whose code is compiled out by the global variant anyway,
/// to keep the PSO count down; dropped bits are still read from the uniform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(in crate::renderer) struct MaterialFragmentKey {
    pub(in crate::renderer) flags: u32,
    pub(in crate::renderer) flags_mask: u32,
    pub(in crate::renderer) flags_w: u32,
    pub(in crate::renderer) flags_w_mask: u32,
    pub(in crate::renderer) tc_gen: u32,
    /// 1 none, 2 discard below params.x, 3 discard at/above -params.x.
    pub(in crate::renderer) alpha_func: u32,
    /// Structural vertex operations; numeric parameters remain uniforms.
    pub(in crate::renderer) vertex_recipe: VertexRecipe,
    pub(in crate::renderer) program: StageProgram,
    /// Effective (not removed) feature bits for a specialized base-pass program.
    /// None is the unclassified/default key. This is part of the PSO identity,
    /// not a WGSL material override or a runtime uniform.
    pub(in crate::renderer) specialized_features: Option<u16>,
}

impl MaterialFragmentKey {
    /// The full key of an uploaded material; `for_variant` narrows it.
    pub(in crate::renderer) fn from_material(header: [u32; 4], alpha_cutoff: f32) -> Self {
        Self {
            flags: header[2] & !MATERIAL_FLAGS_UNREAD,
            flags_mask: !MATERIAL_FLAGS_UNREAD,
            flags_w: header[3] & (MATERIAL_FLAG_DETAIL | MATERIAL_FLAGS_W_PLANAR | MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP | MATERIAL_FLAG_GLASS | MATERIAL_FLAG_RAIN_GLASS | MATERIAL_FLAG_SKY_OVERLAY | MATERIAL_FLAG_VERTEX_OVERLAY | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_FOLIAGE_WIND | MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE | MATERIAL_FLAG_VANILLA_WATER_WAKE | MATERIAL_FLAG_WORLD_SPECULAR_ALPHA | MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION | crate::material_flags::MATERIAL_FLAG_NO_WEATHER_GROUND | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY | crate::material_flags::MATERIAL_FLAG_SEABED | crate::material_flags::MATERIAL_FLAG_DEEP_SNOW | crate::material_flags::MATERIAL_FLAG_UNDER_LIGHTMAP),
            flags_w_mask: MATERIAL_FLAG_DETAIL | MATERIAL_FLAGS_W_PLANAR | MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP | MATERIAL_FLAG_GLASS | MATERIAL_FLAG_RAIN_GLASS | MATERIAL_FLAG_SKY_OVERLAY | MATERIAL_FLAG_VERTEX_OVERLAY | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_FOLIAGE_WIND | MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE | MATERIAL_FLAG_VANILLA_WATER_WAKE | MATERIAL_FLAG_WORLD_SPECULAR_ALPHA | MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION | crate::material_flags::MATERIAL_FLAG_NO_WEATHER_GROUND | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY | crate::material_flags::MATERIAL_FLAG_SEABED | crate::material_flags::MATERIAL_FLAG_DEEP_SNOW | crate::material_flags::MATERIAL_FLAG_UNDER_LIGHTMAP,
            tc_gen: header[0],
            alpha_func: if alpha_cutoff > 0.0 {
                2
            } else if alpha_cutoff < 0.0 {
                3
            } else {
                1
            },
            vertex_recipe: VertexRecipe {
                surface_material: ((header[3] & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT) as u8,
                ..VertexRecipe::default()
            },
            program: StageProgram::Specialized,
            specialized_features: None,
        }
    }

    pub(in crate::renderer) fn from_uniform(material: &crate::renderer::MaterialUniform) -> Self {
        let mut key = Self::from_material(material.header, material.params[0]);
        key.vertex_recipe = VertexRecipe::from_uniform(material);
        key
    }

    /// TaystJK-style classification: keep only the
    /// header bits whose code the global variant actually compiles in, so
    /// materials that differ elsewhere share one PSO (TaystJK collapses stages
    /// into a small set of shader types the same way). On Minimal that leaves
    /// lightmap multiply, colour/alpha source, waves, legacy sRGB output and the
    /// alpha function. Dropped bits stay readable from the uniform, so a dropped
    /// bit can never change the image; it only keeps a check whose code is dead.
    pub(in crate::renderer) fn for_variant(
        mut self,
        variant: WorldShaderVariantKey,
        alpha_test: bool,
    ) -> Self {
        let (keep, keep_w, fix_tc_gen) = Self::relevant_bits(variant, alpha_test);
        self.vertex_recipe = VertexRecipe::default();
        self.program = StageProgram::Specialized;
        self.specialized_features = None;
        self.flags &= keep;
        self.flags_mask &= keep;
        self.flags_w &= keep_w;
        self.flags_w_mask &= keep_w;
        if !fix_tc_gen {
            self.tc_gen = MATERIAL_TC_GEN_DYNAMIC;
        } else if !variant.ray_traced_shadows
            && self.tc_gen != MATERIAL_TC_GEN_DYNAMIC
            && self.tc_gen != 3
        {
            // Authored environment compositing only gates promotion of tcGen
            // Environment. Leave the bit specialized, with a canonical value.
            self.flags_w &= !MATERIAL_FLAG_AUTHORED_ENVIRONMENT;
        }
        if !alpha_test {
            self.alpha_func = 0;
        }
        if !(variant.point_lights || variant.area_lights) {
            // Only clustered and area lights read this mark. Legacy dlights draw
            // in their own pass, so there marked stages share the unmarked PSO.
            self.flags_w &= !MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP;
        }
        self
    }

    /// Header bits (z, w) and tcGen whose WGSL reads are live under `variant`.
    /// Mirrors the `material_flags()` / `material_flags_w()` / `material_tc_gen()`
    /// reads in shade_surface and its helpers (bsp_lean.wgsl).
    fn relevant_bits(variant: WorldShaderVariantKey, alpha_test: bool) -> (u32, u32, bool) {
        // Always live: implicit lightmap multiply, rgbGen/alphaGen vertex and
        // one-minus-vertex, rgbGen/alphaGen wave, legacy sRGB additive output,
        // and the explicit $lightmap stage's opaque-alpha override.
        let mut keep = MATERIAL_FLAG_IMPLICIT_LIGHTMAP
            | MATERIAL_FLAG_EXPLICIT_LIGHTMAP
            | MATERIAL_FLAGS_VERTEX_COLOR
            | MATERIAL_FLAGS_WAVES
            | MATERIAL_FLAG_LEGACY_SRGB;
        let mut keep_w = MATERIAL_FLAG_FOLIAGE_WIND | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_WORLD_SPECULAR_ALPHA;
        let mut fix_tc_gen = false;
        if variant.weather_surface {
            // Generated programs re-evaluate weather_live on the reduced key.
            // Walls still receive rain when PBR and dynamic lights are off.
            keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER;
            keep_w |= MATERIAL_FLAG_RAIN_GLASS | crate::material_flags::MATERIAL_FLAG_UNDER_LIGHTMAP;
        }
        if alpha_test {
            keep |= MATERIAL_FLAG_MASK_TEXTURE_ALPHA;
        }
        if variant.surface_deformation {
            keep |= MATERIAL_FLAG_OPAQUE_STAGE;
            keep_w |= MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE;
            if variant.snow_ground {
                // ninja_snow_receiver_active's weather-ground branch.
                keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER;
                keep_w |= crate::material_flags::MATERIAL_FLAG_NO_WEATHER_GROUND
                    | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY;
                fix_tc_gen = true;
            }
        }
        if variant.deep_snow {
            keep_w |= crate::material_flags::MATERIAL_FLAG_DEEP_SNOW | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY;
        }
        if variant.seabed {
            // seabed_receiver_active and seabed_overlay_cover.
            keep |= MATERIAL_FLAG_OPAQUE_STAGE;
            keep_w |= MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE | crate::material_flags::MATERIAL_FLAG_SEABED
                | crate::material_flags::MATERIAL_FLAG_WEATHER_GROUND_OVERLAY;
            fix_tc_gen = true;
        }
        if variant.pbr || variant.pom {
            keep |= MATERIAL_FLAGS_PBR | MATERIAL_FLAG_DYNAMIC_RECEIVER;
        }
        if variant.planar_reflections || variant.planar_debug {
            keep |= MATERIAL_FLAGS_PLANAR;
            keep_w |= MATERIAL_FLAGS_W_PLANAR;
            fix_tc_gen = true;
        }
        if variant.baked_sun_relight {
            keep_w |= MATERIAL_FLAG_SKY_OVERLAY | MATERIAL_FLAG_VERTEX_OVERLAY;
        }
        if variant.classic_render_flags || variant.baked_sun_relight {
            keep |= MATERIAL_FLAG_EXPLICIT_LIGHTMAP
                | MATERIAL_FLAG_HAS_LIGHTMAP
                | MATERIAL_FLAG_OPAQUE_STAGE
                | MATERIAL_FLAG_VERTEX_LIT;
        }
        if variant.dynamic_light_debug || variant.jump_shade {
            keep |= MATERIAL_FLAG_OPAQUE_STAGE | MATERIAL_FLAG_DYNAMIC_RECEIVER;
        }
        if variant.static_bsp_ao {
            keep |= MATERIAL_FLAG_VERTEX_LIT;
            fix_tc_gen = true;
        }
        if variant.tidewater_lighting {
            keep |= MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP
                | MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_DYNAMIC_RECEIVER | MATERIAL_FLAG_OPAQUE_STAGE;
            keep_w |= MATERIAL_FLAG_BAKED_ADDITIVE;
        }
        if variant.water_caustics {
            keep |= MATERIAL_FLAG_VERTEX_LIT;
        }
        if variant.map_light_simulation || variant.source_map_world {
            keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER | MATERIAL_FLAG_VERTEX_LIT;
        }
        if variant.cached_world_gi {
            keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER | MATERIAL_FLAG_HAS_LIGHTMAP;
            keep_w |= MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION;
            fix_tc_gen = true;
        }
        if variant.live_gi {
            keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER | MATERIAL_FLAG_HAS_LIGHTMAP;
            keep_w |= MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION;
            fix_tc_gen = true;
        }
        if variant.cascaded_shadows
            || variant.vertex_dlights
            || variant.legacy_dlights
            || variant.point_lights
            || variant.area_lights
        {
            keep |= MATERIAL_FLAG_DYNAMIC_RECEIVER;
        }
        if variant.detail_textures_enabled {
            keep_w |= MATERIAL_FLAG_DETAIL;
        }
        if variant.legacy_dlights || variant.point_lights || variant.area_lights {
            keep_w |= MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP;
        }
        keep_w |= MATERIAL_FLAG_VANILLA_WATER_WAKE;
        (keep, keep_w, fix_tc_gen)
    }

    /// The raster world vertex entries (main, autosprite, deform, fused and
    /// minimal share `world_vertex` and `generated_uv`) use these bits for the baked
    /// lightgrid, foliage wind, baked additive color, and snow deformation.
    /// Keep tcGen and the specialization policy for every bit they read.
    pub(in crate::renderer) fn for_ordinary_vertex(mut self) -> Self {
        let lightgrid = MATERIAL_FLAG_NORMAL_MAP
            | MATERIAL_FLAG_ROUGHNESS_MAP
            | MATERIAL_FLAG_METALLIC_MAP
            | MATERIAL_FLAG_SPECULAR_MAP
            | MATERIAL_FLAG_IMPLICIT_LIGHTMAP
            | MATERIAL_FLAG_VERTEX_LIT;
        let geometry = MATERIAL_FLAG_FOLIAGE_WIND | MATERIAL_FLAG_BAKED_ADDITIVE | MATERIAL_FLAG_WORLD_SPECULAR_ALPHA
            | MATERIAL_SURFACE_KIND_MASK;
        self.flags_mask &= lightgrid;
        self.flags &= self.flags_mask;
        self.flags_w_mask &= geometry;
        self.flags_w &= self.flags_w_mask;
        self.alpha_func = 0;
        self
    }

    /// `vs_generated` also evaluates the rgbGen and alphaGen waves.
    pub(in crate::renderer) fn for_generated_vertex(self) -> Self {
        let waves = self.flags_mask & (MATERIAL_FLAG_RGB_WAVE | MATERIAL_FLAG_ALPHA_WAVE);
        let mut vertex = self.for_ordinary_vertex();
        vertex.flags_mask |= waves;
        vertex.flags |= self.flags & waves;
        vertex
    }

    /// Texture and vector tcGen differ in the vertex UV calculation. The
    /// ordinary raster fragment entries consume the interpolated UV and only
    /// distinguish lightmap and environment tcGen in their material checks.
    pub(in crate::renderer) fn for_ordinary_fragment(mut self) -> Self {
        if self.tc_gen == 2 {
            self.tc_gen = 0;
        }
        self
    }

    pub(in crate::renderer) fn compilation_constants(self) -> [(&'static str, f64); 6] {
        [
            ("MATERIAL_KEY_FLAGS", f64::from(self.flags)),
            ("MATERIAL_KEY_FLAGS_MASK", f64::from(self.flags_mask)),
            ("MATERIAL_KEY_FLAGS_W", f64::from(self.flags_w)),
            ("MATERIAL_KEY_FLAGS_W_MASK", f64::from(self.flags_w_mask)),
            ("MATERIAL_KEY_TC_GEN", f64::from(self.tc_gen)),
            ("MATERIAL_KEY_ALPHA_FUNC", f64::from(self.alpha_func)),
        ]
    }
}

impl WorldShaderVariantKey {
    /// Whether the minimal world entries equal fs_main under these settings: every
    /// global feature they leave out is compiled out. Static AO, legacy fog and
    /// the jump-shade helper are kept by the minimal entries themselves. The base
    /// pass never compiles Legacy dlights in (see `base_pass_key`).
    pub(in crate::renderer) fn minimal_entry_compatible(self) -> bool {
        !self.pbr
            && !self.pom
            && !self.point_lights
            && !self.map_light_simulation
            && !self.source_map_world
            && !self.vertex_dlights
            && !self.area_lights
            && !self.irradiance_volume
            && !self.live_gi
            && !self.cached_world_gi
            && !self.local_shadows
            && !self.cascaded_shadows
            && !self.ray_traced_shadows
            && !self.planar_reflections
            && !self.tidewater_lighting
            && !self.weather_surface
            && !self.baked_sun_relight
            && !self.classic_render_flags
            && !self.planar_debug
            && !self.deluxe
            && !self.detail_textures_enabled
            && !self.surface_deformation
            && !self.rain_weather_light
            && !self.seabed
            && !self.deep_snow
            && !self.dynamic_light_debug
    }

    /// The same settings, drawn by the ubershader.
    pub(in crate::renderer) fn as_ubershader(self) -> Self {
        Self { ubershader: true, material_specialization: false, ..self }
    }

    /// The same settings, drawn by the general program. For passes whose camera does
    /// not carry this key's `world_features`.
    pub(in crate::renderer) fn without_ubershader(self) -> Self {
        Self { ubershader: false, ..self }
    }

    /// What still tells two ubershader pipelines apart: the projected-dlight code
    /// and the vertex stream it shares with baked relighting.
    pub(in crate::renderer) fn ubershader_identity(self) -> Self {
        Self {
            ubershader: true,
            legacy_dlights: self.legacy_dlights,
            baked_sun_relight: self.legacy_dlights || self.baked_sun_relight,
            ..Self::default()
        }
    }

    /// `CameraUniform::world_features`: one bit per `WORLD_FEATURES` entry that is on.
    pub(in crate::renderer) fn world_features(self) -> [u32; 4] {
        let mut words = [0; 4];
        let tidewater = ("ENABLE_TIDEWATER_LIGHTING", f64::from(u8::from(self.tidewater_lighting)));
        for (name, value) in self.compilation_constants().into_iter().chain([tidewater]) {
            if value == 0.0 { continue; }
            if let Some(bit) = WORLD_FEATURES.iter().position(|feature| *feature == name) {
                words[bit / 32] |= 1 << (bit % 32);
            }
        }
        words
    }

    /// The authored Legacy dlight contribution is a separate depth-equal pass.
    /// The base material BSP pass has ENABLE_LEGACY_DLIGHTS=0 even while the
    /// selected dynamic-light mode is Legacy. Treat its compiled PSOs as the
    /// *same program* across otherwise-identical variants (no runtime flags).
    pub(in crate::renderer) fn base_pass_key(mut self) -> Self {
        self.legacy_dlights = false;
        self
    }

    pub(in crate::renderer) fn compilation_constants(self) -> Vec<(&'static str, f64)> {
        let mut constants = vec![
            ("ENABLE_PBR", f64::from(u8::from(self.pbr))),
            ("ENABLE_POM", f64::from(u8::from(self.pom))),
            (
                "PBR_SHARED_MATERIAL_EVAL",
                f64::from(u8::from(self.pbr_shared_material_eval)),
            ),
            (
                "PBR_SHARED_TANGENT_FRAME",
                f64::from(u8::from(self.pbr_shared_tangent_frame)),
            ),
            ("POM_MIP_AWARE", f64::from(u8::from(self.pom_mip_aware))),
            (
                "POM_ADAPTIVE_STEPS",
                f64::from(u8::from(self.pom_adaptive_steps)),
            ),
            (
                "PBR_COMPANION_SAMPLER",
                f64::from(u8::from(self.pbr_companion_sampler)),
            ),
            (
                "PBR_VERTEX_LIGHTGRID",
                f64::from(u8::from(self.pbr_vertex_lightgrid)),
            ),
            (
                "ENABLE_POINT_LIGHTS",
                f64::from(u8::from(self.point_lights)),
            ),
            (
                "ENABLE_MAP_LIGHT_SIMULATION",
                f64::from(u8::from(self.map_light_simulation)),
            ),
            (
                "ENABLE_SOURCE_MAP_WORLD",
                f64::from(u8::from(self.source_map_world)),
            ),
            (
                "ENABLE_LEGACY_DLIGHTS",
                f64::from(u8::from(self.legacy_dlights)),
            ),
            (
                "ENABLE_VERTEX_DLIGHTS",
                f64::from(u8::from(self.vertex_dlights)),
            ),
            ("ENABLE_AREA_LIGHTS", f64::from(u8::from(self.area_lights))),
            (
                "ENABLE_IRRADIANCE_VOLUME",
                f64::from(u8::from(self.irradiance_volume)),
            ),
            ("ENABLE_VOXEL_GI", f64::from(u8::from(self.live_gi))),
            ("ENABLE_CACHED_WORLD_GI", f64::from(u8::from(self.cached_world_gi))),
            (
                "ENABLE_LOCAL_SHADOWS",
                f64::from(u8::from(self.local_shadows)),
            ),
            (
                "ENABLE_CASCADED_SHADOWS",
                f64::from(u8::from(self.cascaded_shadows)),
            ),
            (
                "ENABLE_PLANAR_REFLECTIONS",
                f64::from(u8::from(self.planar_reflections)),
            ),
            ("ENABLE_DETAIL_TEXTURES", f64::from(u8::from(self.detail_textures_enabled))),
            ("ENABLE_LEGACY_FOG", f64::from(u8::from(self.legacy_fog))),
            ("ENABLE_JUMP_SHADE", f64::from(u8::from(self.jump_shade))),
            (
                "ENABLE_WEATHER_SURFACE",
                f64::from(u8::from(self.weather_surface)),
            ),
            ("ENABLE_COMPACT_RAIN", f64::from(u8::from(self.compact_rain))),
            (
                "ENABLE_CLASSIC_RENDER_FLAGS",
                f64::from(u8::from(self.classic_render_flags)),
            ),
            ("ENABLE_BAKED_SUN_RELIGHT", f64::from(u8::from(self.baked_sun_relight))),
            (
                "ENABLE_STATIC_BSP_AO",
                f64::from(u8::from(self.static_bsp_ao)),
            ),
            (
                "ENABLE_PLANAR_DEBUG",
                f64::from(u8::from(self.planar_debug)),
            ),
            ("ENABLE_DELUXE", f64::from(u8::from(self.deluxe))),
            (
                "ENABLE_DELUXE_SPECULAR",
                f64::from(u8::from(self.deluxe_specular)),
            ),
            (
                "ENABLE_SURFACE_DEFORMATION",
                f64::from(u8::from(self.surface_deformation)),
            ),
            (
                "ENABLE_DYNAMIC_LIGHT_DEBUG",
                f64::from(u8::from(self.dynamic_light_debug)),
            ),
            ("ENABLE_SKY_DEBUG", f64::from(u8::from(self.sky_debug))),
        ];
        // Keep this at the end so established specialization indices stay stable.
        constants.push(("JK2_LEGACY_COLOR", f64::from(u8::from(self.jk2_legacy_color))));
        constants.push((
            "ENABLE_STATIC_BSP_AO_ATLAS",
            f64::from(u8::from(self.static_bsp_ao && self.static_bsp_ao_atlas)),
        ));
        constants.push(("ENABLE_RUNTIME_CELESTIAL", f64::from(u8::from(self.runtime_celestial))));
        constants.push(("ENABLE_WATER_CAUSTICS", f64::from(u8::from(self.water_caustics))));
        constants.push(("ENABLE_SEABED", f64::from(u8::from(self.seabed))));
        constants.push(("ENABLE_DEEP_SNOW", f64::from(u8::from(self.deep_snow))));
        // The stock BSP shaders intentionally do not declare the experimental
        // ray-query override. Only the lazily-created RT shader receives it, so
        // selecting any raster shadow mode keeps the normal WGSL/layout exactly
        // as it was before hardware RT support existed.
        if self.ray_traced_shadows {
            constants.push(("ENABLE_RAY_TRACED_SHADOWS", 1.0));
        }
        // Deep snow in the Fluid Ninja surface is that material in any weather.
        if self.snow_ground || self.deep_snow_material && self.surface_deformation {
            constants.push(("WEATHER_GROUND_LEVEL", if self.sand_ground { 2.0 } else { 1.0 }));
        }
        if self.snow_crust() { constants.push(("ENABLE_SNOW_CRUST", 1.0)); }
        if self.deep_snow && self.deep_snow_material { constants.push(("ENABLE_SNOW_BAKED", 1.0)); }
        constants
    }

    /// Its snow is wobble-fx's. Deep snow has its own choice; what the weather adds to other ground goes by the weather's
    /// where that one says the map's picture.
    fn snow_crust(self) -> bool { self.ground_crust && self.surface_deformation && !(self.deep_snow && self.deep_snow_material) }

    pub(in crate::renderer) fn short_label(self) -> String {
        let mut enabled = Vec::new();
        if self.jk2_legacy_color {
            enabled.push("jk2-ldr");
        }
        if self.pbr {
            enabled.push("pbr");
        }
        if self.pom {
            enabled.push("pom");
        }
        if self.pbr && self.pbr_shared_material_eval {
            enabled.push("pbr-cache");
        }
        if (self.pbr || self.pom) && self.pbr_shared_tangent_frame {
            enabled.push("tbn-cache");
        }
        if self.pom && self.pom_mip_aware {
            enabled.push("pom-mip");
        }
        if self.pom && self.pom_adaptive_steps {
            enabled.push("pom-adapt");
        }
        if self.pbr && self.pbr_companion_sampler {
            enabled.push("pbr-sampler");
        }
        if self.pbr && self.pbr_vertex_lightgrid {
            enabled.push("vertex-lightgrid");
        }
        if self.point_lights {
            enabled.push("point");
        }
        if self.source_map_world {
            enabled.push("source-map");
        }
        if self.map_light_simulation {
            enabled.push("map-light-sim");
        }
        if self.legacy_dlights {
            enabled.push("legacy-dlight");
        }
        if self.vertex_dlights {
            enabled.push("vertex-dlight");
        }
        if self.area_lights {
            enabled.push("area");
        }
        if self.live_gi { enabled.push("live-gi"); }
        if self.seabed { enabled.push("seabed"); }
        if self.deep_snow { enabled.push("deep_snow"); }
        if self.snow_crust() { enabled.push("snow-crust"); }
        if self.cached_world_gi { enabled.push("cached-world-gi"); }
        if self.local_shadows {
            enabled.push("local-shadow");
        }
        if self.cascaded_shadows {
            enabled.push("sun-shadow");
        }
        if self.ray_traced_shadows {
            enabled.push("rt-local");
        }
        if self.planar_reflections {
            enabled.push("planar");
        }
        if self.legacy_fog {
            enabled.push("legacy-fog");
        }
        if self.jump_shade {
            enabled.push("jump-shade");
        }
        if self.weather_surface {
            enabled.push(if self.compact_rain { "wet-compact" } else { "wet" });
        }
        if self.classic_render_flags {
            enabled.push("classic");
        }
        if self.baked_sun_relight { enabled.push("baked-light"); }
        if self.static_bsp_ao {
            enabled.push(if self.static_bsp_ao_atlas { "static-ao-atlas" } else { "static-ao" });
        }
        if self.planar_debug {
            enabled.push("planar-debug");
        }
        if self.deluxe {
            enabled.push(if self.deluxe_specular {
                "deluxe+spec"
            } else {
                "deluxe"
            });
        }
        if self.detail_textures_enabled {
            enabled.push("detail");
        }
        if self.surface_deformation {
            enabled.push("snow-deform");
        }
        if self.dynamic_light_debug {
            enabled.push("dlight-debug");
        }
        match self.material_map_debug {
            1 => enabled.push("normal-map-debug"),
            2 => enabled.push("height-map-debug"),
            3 => enabled.push("surface-normal-debug"),
            _ => {}
        }
        if self.material_specialization {
            enabled.push("specialized");
        }
        if self.ubershader {
            enabled.push("ubershader");
        }
        if self.sky_debug {
            enabled.push("sky-debug");
        }
        if enabled.is_empty() {
            "base".to_string()
        } else {
            enabled.join("+")
        }
    }
}

#[cfg(test)]
mod baked_sky_flag_tests {
    use super::*;

    #[test]
    fn overlay_relighting_is_not_foliage_wind() {
        let overlay = MATERIAL_FLAG_SKY_OVERLAY;
        let foliage = MATERIAL_FLAG_FOLIAGE_WIND;
        assert_eq!(overlay & foliage, 0, "sky overlay must never enable foliage wind");
        assert_eq!(overlay & MATERIAL_FLAG_BAKED_ADDITIVE, 0,
            "sky overlay must never enable baked additive gain");
        let material = MaterialFragmentKey::from_material([0, 0, 0, overlay], 0.0);
        assert_eq!(material.flags_w & overlay, overlay);
        assert_eq!(material.flags_w & foliage, 0);

        let baked = WorldShaderVariantKey {
            baked_sun_relight: true, ..Default::default()
        };
        assert_eq!(material.for_variant(baked, false).flags_w & overlay, overlay);
        assert_eq!(material.for_variant(WorldShaderVariantKey::default(), false).flags_w & overlay, 0);

        // Original foliage surfaces retain their own independent wind flag.
        let wind = MaterialFragmentKey::from_material([0, 0, 0, foliage], 0.0);
        assert_eq!(wind.flags_w & foliage, foliage);
        assert_eq!(wind.flags_w & overlay, 0);
    }
}

#[cfg(test)]
mod forward_plus_lean_tests {
    use super::*;

    #[test]
    fn raster_forward_plus_uses_lean_without_losing_point_lights() {
        let v = WorldShaderVariantKey { point_lights: true, lean_point_lights: true,
            material_specialization: true, ..Default::default() };
        assert!(!v.minimal_entry_compatible());
        assert!(super::super::programs::supported_variant(v));
        assert!(v.compilation_constants().contains(&("ENABLE_POINT_LIGHTS", 1.0)));
        let m = MaterialFragmentKey::from_material([0, 0, MATERIAL_FLAG_EXPLICIT_LIGHTMAP, MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP], 0.0);
        assert_ne!(m.for_variant(v, false).flags_w & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP, 0);
    }
}
