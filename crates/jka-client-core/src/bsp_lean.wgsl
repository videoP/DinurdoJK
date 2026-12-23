// TaystJK RB_CalcStretchTexCoords: reciprocal waveform scaled about (0.5, 0.5).
// Only evaluated for kind 6 (tcMod stretch).
// @djk-include materials/stage_animation.wgsl#tc_stretch_wave

// @djk-include geometry/world_model_camera.wgsl#Camera
struct Material {
    header: vec4<u32>,
    vector_s: vec4<f32>,
    vector_t: vec4<f32>,
    mods: array<vec4<f32>, 8>,
    color: vec4<f32>,
    params: vec4<f32>,
    pbr_params0: vec4<f32>, // xy normalScale, z fixed roughness (-1 = none), w reserved
    pbr_params1: vec4<f32>, // xyz fixed dielectric reflectance, w authored flag
    reflection_probe: vec4<f32>,
    planar_plane: vec4<f32>,
    wave_rgb: vec4<f32>,
    wave_alpha: vec4<f32>,
    wave_funcs: vec4<u32>,
    ocean_color: vec4<f32>, // linear authored texture tint, opacity; negative alpha = default
    ocean_material: vec4<f32>, // xyz reflectance, w roughness; negative = default
    ocean_waves: vec4<f32>, // xy reserved/amplitude hint, z/w authored blend factors
    ocean_blend_color: vec4<f32>, // analyzed mean color/brightness; never a texture lookup
    deform_move_vector: vec4<f32>,
    deform_move_wave: vec4<f32>,
};
// @djk-include lighting/reflections.wgsl#PlanarReflectionSettings
// @djk-include lighting/light_interface.wgsl#PointLight
// @djk-include lighting/light_interface.wgsl#ClusterRecord
struct LightingSettings {
    values: vec4<u32>, // enabled, light count, viewport width, viewport height
    local_shadows: vec4<u32>, // enabled, shadowed count, cubemap size, reserved
    feature_flags: vec4<u32>, // emissive area lights, voxel/probe GI, point/entity lights, reflection quality
    map_ambient: vec4<f32>, // xyz q3map2 ambient RGB; w RT sample count
    map_minlight: vec4<f32>, // source-.map q3map2 minlight RGB; unused by compute/fog consumers
    baked_sun_direction_strength: vec4<f32>, // xyz toward old sun, w removal strength
    baked_sun_radiance: vec4<f32>, // RGB old sun intensity / 255
    original_sun_shadow_view_proj: mat4x4<f32>,
    original_sun_shadow_params: vec4<f32>, // x requested, y shadow texel size, z cache ready
    baked_indirect_adjust: vec4<f32>, // x residual exposure, y residual saturation, z shadow PCF softness, w removal budget
    baked_indirect_curve: vec4<f32>, // x gamma-like power in linear light, y highlight retention, zw reserved
    baked_sun_debug_mode: vec4<u32>, // x: 0 off, 1 removal amount, 2 old-sun visibility
    runtime_sun_direction: vec4<f32>, // xyz toward sun; w 0..1 vanilla sky night blend
    runtime_sun_radiance: vec4<f32>, // xyz radiance, w live BSP sunlight enabled
};
// @djk-include materials/pbr_surface.wgsl#PbrSettings
// @djk-include lighting/baked.wgsl#StaticLightGridSettings
// @djk-include lighting/baked.wgsl#IrradianceVolumeSettings
// @djk-include lighting/baked.wgsl#StaticPbrLighting
struct ShadowSettings {
    view_proj: array<mat4x4<f32>, 4>,
    split_depths: vec4<f32>,
    light_direction_enabled: vec4<f32>,
    params: vec4<f32>, // map size, legacy base bias, shadow strength, Bevy mode
    camera_forward: vec4<f32>,
    cascade_texel_sizes: vec4<f32>,
    bevy_params: vec4<f32>, // depth bias, normal bias, overlap, cascade count
    dynamic_coverage: array<vec4<u32>, 4>,
};
// @djk-include lighting/world_fog.wgsl#SurfaceFogSettings
const CLUSTER_X: u32 = 16u;
const CLUSTER_Y: u32 = 9u;
const CLUSTER_Z: u32 = 24u;
const CLUSTER_NEAR: f32 = 1.0;
const CLUSTER_FAR: f32 = 65536.0;
const LOCAL_SHADOW_NEAR: f32 = 4.0;

const CLASSIC_FULLBRIGHT: u32 = 1u;
const CLASSIC_VERTEX_LIGHT: u32 = 2u;
const CLASSIC_LIGHTMAP_ONLY: u32 = 4u;

// Pipeline-specialized feature switches. These are WebGPU/WGSL override
// constants, not runtime uniforms: the renderer supplies them when a pipeline
// variant is created, allowing the driver to dead-strip disabled systems.
override ENABLE_PBR: bool = false;
override ENABLE_POM: bool = false;
override ENABLE_POINT_LIGHTS: bool = false;
override ENABLE_MAP_LIGHT_SIMULATION: bool = false;
override ENABLE_SOURCE_MAP_WORLD: bool = false;
override ENABLE_LEGACY_DLIGHTS: bool = false;
override ENABLE_VERTEX_DLIGHTS: bool = false;
override ENABLE_AREA_LIGHTS: bool = false;
override ENABLE_VOXEL_GI: bool = false;
override ENABLE_CACHED_WORLD_GI: bool = false;
override ENABLE_IRRADIANCE_VOLUME: bool = false;
override ENABLE_LOCAL_SHADOWS: bool = false;
override ENABLE_CASCADED_SHADOWS: bool = false;
override ENABLE_CLOUD_SHADOWS: bool = false;
override ENABLE_PLANAR_REFLECTIONS: bool = false;
// PBR optimization switches. These remain pipeline-specialized so each option
// can be benchmarked independently without paying a runtime branch in the hot path.
override PBR_SHARED_MATERIAL_EVAL: bool = true;
override PBR_SHARED_TANGENT_FRAME: bool = true;
override POM_MIP_AWARE: bool = true;
override POM_ADAPTIVE_STEPS: bool = false;
override PBR_COMPANION_SAMPLER: bool = false;
override PBR_VERTEX_LIGHTGRID: bool = false;
override ENABLE_OCEAN: bool = false;
// Legacy fog pipeline variant (WorldShaderVariantKey::legacy_fog).
override ENABLE_LEGACY_FOG: bool = false;
// jaPRO SP-physics jump-height helper variant (WorldShaderVariantKey::jump_shade).
override ENABLE_JUMP_SHADE: bool = false;
// Dev/debug render state that is off in almost every frame. Each one is decided on
// the cold path from the settings (see WorldShaderVariantKey) instead of being read
// from a uniform per fragment, which costs registers and ALU even while it is off.
// They default to on so a pipeline built without the constant keeps full behavior.
override ENABLE_CLASSIC_RENDER_FLAGS: bool = true; // r_fullbright / r_vertexLight / r_lightmap
override ENABLE_BAKED_SUN_RELIGHT: bool = false;
override ENABLE_STATIC_BSP_AO: bool = true; // cached BSP ambient occlusion
// r_staticBspAoMode atlas: AO from the world-density R8 atlas (bindings 18/19)
// instead of the lightmap composite. Off = no atlas fetch or sample.
override ENABLE_STATIC_BSP_AO_ATLAS: bool = false;
// Slang strips the night-only relight paths with this; WGSL keeps the uniform test.
override ENABLE_RUNTIME_CELESTIAL: bool = true;
override ENABLE_FORWARD_CLOUD_SHADOWS: bool = false;
// Reflected water light: Slang only (water_caustics.slang); declared so the shared
// constant list stays valid for the WGSL route.
override ENABLE_WATER_CAUSTICS: bool = false;
override ENABLE_DELUXE: bool = true; // directional baked lighting (deluxemap / lightgrid) on PBR surfaces
override ENABLE_DELUXE_SPECULAR: bool = true; // GGX lobe from the baked light direction
override ENABLE_PLANAR_DEBUG: bool = true; // r_planarDebug views
override ENABLE_DETAIL_TEXTURES: bool = false;
override ENABLE_DYNAMIC_LIGHT_DEBUG: bool = true; // r_dynamicLightDebug receiver view
// Sky cost probe and the experimental fractal sky (sky_debug key): together they
// were most of the sky program (469 -> 125 DXIL instructions without them).
override ENABLE_SKY_DEBUG: bool = true;
// Snow shells, Snowflow deformation and stock footprint stamps: only compiled in
// while footprints are on and the map has snow surfaces (surface_deformation key).
override ENABLE_SURFACE_DEFORMATION: bool = true;
// Per pipeline, not per variant key: off for DrawClass::Opaque so plain walls carry
// no discard and keep early depth rejection; on for Mask/Transparent/Sky.
override ENABLE_ALPHA_TEST: bool = true;
// Per-material specialization (r_fragmentShaderMode 1, MaterialFragmentKey). Header
// bits inside a *_MASK are compile-time constants for that pipeline, so the material
// checks on them fold away; bits outside it are still read from the uniform. Every
// material drawn with such a pipeline has exactly those bits, so the program stays
// exact. The defaults leave every check dynamic (the general program).
override MATERIAL_KEY_FLAGS: u32 = 0u;
override MATERIAL_KEY_FLAGS_MASK: u32 = 0u;
override MATERIAL_KEY_FLAGS_W: u32 = 0u;
override MATERIAL_KEY_FLAGS_W_MASK: u32 = 0u;
// header.x (tcGen mode); 0xffffffff reads it from the uniform.
override MATERIAL_KEY_TC_GEN: u32 = 4294967295u;
// 0: runtime alpha function, 1: none, 2: discard below params.x, 3: discard at/above -params.x.
override MATERIAL_KEY_ALPHA_FUNC: u32 = 0u;
// @djk-include materials/world_interface.wgsl#material_flags
// @djk-include materials/stage_animation.wgsl#material_tc_gen
// @djk-include materials/world_interface.wgsl#material_alpha_rejects
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var base_texture: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(1) @binding(34) var baked_local_texture: texture_2d_array<f32>;
// Composed static-sun shadow amount for r_staticWorldCsm (lightmap_sun.wgsl).
@group(1) @binding(35) var static_sun_aux: texture_2d<f32>;
@group(1) @binding(38) var static_sun_detail: texture_2d<f32>;
@group(1) @binding(2) var lightmap_texture: texture_2d<f32>;
@group(1) @binding(3) var lightmap_sampler: sampler;
@group(1) @binding(4) var<uniform> material: Material;
@group(1) @binding(5) var sky_rt: texture_2d<f32>;
@group(1) @binding(6) var sky_bk: texture_2d<f32>;
@group(1) @binding(7) var sky_lf: texture_2d<f32>;
@group(1) @binding(8) var sky_ft: texture_2d<f32>;
@group(1) @binding(9) var sky_up: texture_2d<f32>;
@group(1) @binding(10) var sky_dn: texture_2d<f32>;
@group(1) @binding(11) var sky_sampler: sampler;
// Fused additive siblings share the base draw geometry, but NOT material state.
// These are the same MaterialUniform blocks as their original separate passes.
@group(1) @binding(32) var<uniform> additive_stage1: Material;
@group(1) @binding(33) var<uniform> additive_stage2: Material;
@group(1) @binding(24) var additive_clamp_sampler: sampler;


@group(1) @binding(12) var normal_texture: texture_2d<f32>;
@group(1) @binding(13) var roughness_texture: texture_2d<f32>;
@group(1) @binding(14) var height_texture: texture_2d<f32>;
@group(1) @binding(15) var<uniform> surface_fog: SurfaceFogSettings;
@group(1) @binding(16) var metallic_texture: texture_2d<f32>;
@group(1) @binding(17) var specular_texture: texture_2d<f32>;
@group(1) @binding(18) var emissive_texture: texture_2d<f32>;
@group(1) @binding(19) var reflection_probe_texture: texture_cube<f32>;
@group(1) @binding(20) var reflection_probe_sampler: sampler;
@group(1) @binding(36) var environment_brdf: texture_2d<f32>;
@group(1) @binding(28) var pbr_sampler: sampler;
@group(1) @binding(29) var deluxemap_texture: texture_2d<f32>;
@group(1) @binding(30) var detail_texture: texture_2d<f32>;
@group(1) @binding(31) var detail_sampler: sampler;
@group(2) @binding(0) var<storage, read> dynamic_lights: array<PointLight>;
@group(2) @binding(1) var<storage, read> light_clusters: array<ClusterRecord>;
@group(2) @binding(2) var<uniform> lighting_settings: LightingSettings;
@group(2) @binding(3) var<uniform> pbr_settings: PbrSettings;
@group(2) @binding(4) var local_shadow_texture: texture_depth_cube_array;
@group(2) @binding(5) var local_shadow_sampler: sampler_comparison;
@group(2) @binding(6) var static_lightgrid_direction: texture_3d<f32>;
@group(2) @binding(7) var static_lightgrid_lighting: texture_3d<f32>;
@group(2) @binding(8) var static_lightgrid_sampler: sampler;
@group(2) @binding(9) var<uniform> static_lightgrid: StaticLightGridSettings;
@group(2) @binding(13) var irradiance_volume: texture_3d<f32>;
@group(2) @binding(14) var<uniform> irradiance_volume_info: IrradianceVolumeSettings;
@group(2) @binding(16) var<storage, read> legacy_dlight_surface_masks: array<u32>;
@group(2) @binding(18) var<storage, read> static_ao_atlas_uv: array<vec2<f32>>;
@group(2) @binding(19) var static_ao_atlas: texture_2d<f32>;
@group(2) @binding(20) var cached_world_atlas: texture_2d_array<f32>;
@group(2) @binding(21) var<storage,read> cached_world_gi: array<u32>;
fn cached_world_grid() -> vec4<u32> {
    return vec4<u32>(cached_world_gi[0],cached_world_gi[1],cached_world_gi[2],cached_world_gi[3]);
}
fn cached_world_uv(uv:vec2<f32>) -> vec2<f32> {
    let grid=cached_world_grid(); let page=material.wave_funcs.w;
    if grid.x==0u || page==0u || page>grid.w { return vec2(-1.0); }
    let record=page*4u;
    let size=vec2<u32>(cached_world_gi[record],cached_world_gi[record+1u]);
    let p=min(vec2<u32>(clamp(uv,vec2(0.0),vec2(1.0))*vec2<f32>(size)),size-1u);
    let chart=cached_world_gi[cached_world_gi[record+2u]+p.y*size.x+p.x];
    if chart==0u { return vec2(-1.0); }
    let t=bitcast<vec4<f32>>(vec4<u32>(cached_world_gi[chart],cached_world_gi[chart+1u],cached_world_gi[chart+2u],cached_world_gi[chart+3u]));
    return uv*t.xy+t.zw;
}

// Atlas coordinate of a static world vertex; negative when it has none (vertex
// lit, moved, instanced shells, or vertices appended after the BSP set).
fn static_ao_vertex_uv(vertex_index: u32, instance_index: u32) -> vec2<f32> {
    if (!ENABLE_STATIC_BSP_AO_ATLAS || instance_index != 0u
        || vertex_index >= arrayLength(&static_ao_atlas_uv)) {
        return vec2<f32>(-1.0);
    }
    return static_ao_atlas_uv[vertex_index];
}
// AO visibility from the packed varying: w <= 1 is vertex AO; the vertex stage
// writes 3 when the surface has atlas texels at `uv` (R8 occlusion, strength
// already applied by the baker).
fn static_ao_visibility(ao: f32, uv: vec2<f32>) -> f32 {
    if (ENABLE_STATIC_BSP_AO_ATLAS && ao > 2.0) {
        return 1.0 - textureSampleLevel(static_ao_atlas, static_lightgrid_sampler, uv, 0.0).r;
    }
    return clamp(ao, 0.0, 1.0);
}
@group(3) @binding(0) var shadow_texture: texture_depth_2d_array;
@group(3) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(2) var<uniform> shadow_settings: ShadowSettings;
@group(3) @binding(3) var<uniform> legacy_fog: LegacyFogControl;
@group(3) @binding(4) var weather_occlusion_height: texture_2d<f32>;
@group(3) @binding(5) var<uniform> weather_surface: WeatherSurfaceSettings;
@group(3) @binding(6) var weather_occlusion_sampler: sampler;
@group(3) @binding(7) var sky_admission_texture: texture_depth_2d_array;
@group(4) @binding(0) var planar_reflection_texture: texture_2d_array<f32>;
@group(4) @binding(1) var planar_reflection_sampler: sampler;
@group(4) @binding(2) var<uniform> planar_reflection: PlanarReflectionSettings;

// @djk-include geometry/world_vertex.wgsl#VertexIn
// @djk-include geometry/world_vertex.wgsl#world_specular_alpha
struct VertexOut {
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(1) @interpolate(perspective, centroid) lightmap_uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    // xyz: sky direction, w: cached static BSP AO. Packing AO here avoids
    // allocating another interpolator slot.
    @location(3) sky_dir_ao: vec4<f32>,
    @location(4) world_position: vec3<f32>,
    @location(5) world_normal: vec3<f32>,
    @location(6) @interpolate(flat) shell_kind: u32,
    @location(7) shell_fog: vec2<f32>, // shell coverage, interpolated local fog row
    @location(8) pbr_lightgrid_direction: vec4<f32>,
    @location(9) pbr_lightgrid_lighting: vec4<f32>,
    @location(10) vertex_dlight: vec3<f32>,
    @location(11) @interpolate(flat) legacy_dlight_bits: u32,
    // Static BSP AO atlas coordinate (valid when sky_dir_ao.w > 2).
    @location(12) static_ao_uv: vec2<f32>,
    @location(15) @interpolate(flat) baked_sun_fit: vec4<f32>,
};

// Fused additive stages only. Reuse locations unused by this shader family;
// ordinary world vertex/fragment entry points keep their original varyings.
// Affine tcMods commute with perspective-correct interpolation, so calculate
// each stage's coordinates per vertex as the original JKA stage path did.
struct AdditiveVertexOut {
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(1) @interpolate(perspective, centroid) additive_uv1: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(perspective, centroid) additive_uv2: vec2<f32>,
    @location(4) world_position: vec3<f32>,
    @location(5) world_normal: vec3<f32>,
    @location(6) @interpolate(flat) shell_kind: u32,
    @location(7) shell_fog: vec2<f32>, // shell coverage, interpolated local fog row
    @location(8) @interpolate(perspective, centroid) lightmap_uv: vec2<f32>,
};


// Waveform generators (rgbGen wave / alphaGen wave). Same functions as id Tech 3's
// tables: value = base + func(phase + time * frequency) * amplitude.
// @djk-include materials/stage_animation.wgsl#wave_noise


// JaPro: subtract the remap offset, then apply a positive clampTime.
// vector_t.w is reserved for the limit; zero leaves the clock unbounded.
// @djk-include materials/stage_animation.wgsl#shader_stage_time

// @djk-include materials/stage_animation.wgsl#apply_wave_gens

// Stage tcMods (scroll/scale/rotate/transform/turb) applied to base coordinates.
// Shared by the per-vertex generated_uv and the per-pixel sky cloud layer.
// `world_pos` is the vertex position in this renderer's [x, z, -y] render
// space (JKA [x, y, z]); it only matters for tcMod turb (kind 5), which
// OpenJK's RB_CalcTurbulentTexCoords drives from (JKA x + JKA z) for S and
// JKA y for T, scaled by 1/128 * 0.125, NOT from the surface's own UV -
// using UV there aliases badly on any surface that tiles many times.
// @djk-include materials/stage_animation.wgsl#apply_tc_mods

// @djk-include materials/stage_animation.wgsl#generated_uv

// @djk-include lighting/baked.wgsl#VertexLightgridSample

fn local_light_attenuation(light: PointLight, distance_to_light: f32) -> f32 {
    // Runtime/FX lights keep the engine's existing smooth finite-radius response.
    // Source-map q3map lights use q3map_light_scalar() instead.
    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {
        // UE DynamicLightingCommon.ush, RadialAttenuation.
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if (light.shadow.w >= 0.5) {
        // Runtime dlights (sabers, blasters, explosions) use the stock JKA
        // 1 - d^2/r^2 response. The steeper (1 - d/r)^2 below left them a
        // fraction of Legacy's brightness at typical wall/floor distances.
        let x = distance_to_light / radius;
        if (lighting_settings.map_minlight.w > 0.5) {
            // Windowed inverse-square: peaky near the source, long soft tail, and
            // exactly zero with zero slope at the radius so no visible edge. The
            // 0.25 core keeps the peak finite; the gain matches stock mid-range.
            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}

// @djk-include lighting/baked.wgsl#q3map_light_scalar

// @djk-include lighting/dynamic.wgsl#local_light_surface_scale

// header.w bit 19: static world additive stages with no lightmap receiver.
// The map uploader stores authored BSP vertex RGB as one exact 24-bit integer
// in otherwise-unused lightmap_uv.x. Decode BEFORE interpolation: doing this
// in the fragment shader would interpolate the packed integer incorrectly.
// The sky compute updates vertex RGB only on bake changes. At fullbright/off,
// updated RGB == authored RGB and the recovered gain is exactly neutral.
// @djk-include lighting/baked.wgsl#baked_additive_vertex_gain

fn world_vertex(input: VertexIn, instance_index: u32, legacy_dlight_surface_id: u32) -> VertexOut {
    var output: VertexOut;
    // Only the planar-reflection pass sets render_flags.x, and it only exists while
    // ENABLE_PLANAR_REFLECTIONS is on.
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    var deformation = vec4<f32>(input.position, 0.0);
    if (ENABLE_SURFACE_DEFORMATION) {
        deformation = deform_surface_deformation_vertex(
            input.position,
            input.normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let world_position = foliage_wind_position(deformation.xyz, material_flags_w(), camera.foliage_wind);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = vec4<f32>(world_position - camera.camera_pos_time.xyz, input.static_ao);
    output.world_position = world_position;
    output.world_normal = normalize(input.normal);
    if (ENABLE_SURFACE_DEFORMATION) {
        output.world_normal = surface_deformation_vertex_normal(
            input.position, input.normal, material_flags_w(), instance_index, allow_shell
        );
    }
    if ((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u) {
        output.color.a = world_specular_alpha(world_position, output.world_normal, camera.camera_pos_time.xyz);
    }
    output.baked_sun_fit = vec4<f32>(0.0);
    if (ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u) {
        let surface_count = arrayLength(&legacy_dlight_surface_masks) / 5u;
        if (legacy_dlight_surface_id < surface_count) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            output.baked_sun_fit = bitcast<vec4<f32>>(vec4<u32>(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    output.vertex_dlight = transient_vertex_dlight(world_position, output.world_normal);
    output.shell_kind = select(0u, 1u, instance_index != 0u);
    output.shell_fog = vec2<f32>(deformation.w, local_fog_row(world_position));
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, output.world_normal);
    output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;
    // Legacy dlight membership is constant for an authored BSP surface. Resolve
    // the storage-buffer lookup once per vertex and pass the resulting bitmask
    // flat to the fragment shader instead of reading the mask buffer for every
    // world fragment. Unknown/procedural geometry preserves the conservative
    // all-lights fallback used by the previous path.
    var legacy_dlight_bits = 0u;
    if (ENABLE_LEGACY_DLIGHTS) {
        legacy_dlight_bits = 0xffffffffu;
        if (instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu) {
            if (legacy_dlight_surface_id < arrayLength(&legacy_dlight_surface_masks)) {
                legacy_dlight_bits = legacy_dlight_surface_masks[legacy_dlight_surface_id];
            } else {
                legacy_dlight_bits = 0u;
            }
        }
    }
    output.legacy_dlight_bits = legacy_dlight_bits;
    return output;
}

// Port of TaystJK rd-vulkan/tr_shade_calc.cpp AutospriteDeform / Autosprite2Deform.
// Packed at BSP load, one quad at a time. These vertex entries are never
// selected by ordinary world materials; do not add their logic to vs_main.
// Recover the current camera's right/up from the UNJITTERED world-view matrix.
// This keeps full autosprites correctly oriented with camera pitch, roll and
// reflection views, without a new camera uniform field.
// @djk-include geometry/world_vertex.wgsl#autosprite_input

@vertex fn vs_autosprite(input: VertexIn, @builtin(instance_index) instance_index: u32) -> VertexOut {
    return world_vertex(autosprite_input(input), instance_index, 0xffffffffu);
}

@vertex fn vs_autosprite_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    return world_vertex(autosprite_input(input), instance_index, legacy_dlight_surface_id);
}

@vertex fn vs_autosprite2(input: VertexIn, @builtin(instance_index) instance_index: u32) -> VertexOut {
    return world_vertex(autosprite2_input(input), instance_index, 0xffffffffu);
}

@vertex fn vs_autosprite2_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    return world_vertex(autosprite2_input(input), instance_index, legacy_dlight_surface_id);
}

// TaystJK RB_CalcMoveVertexes. This entry is selected only for authored
// deformVertexes move stages; ordinary BSP vertex shaders do no extra math.
// @djk-include geometry/world_vertex.wgsl#moved_shader_input
@vertex fn vs_move(input: VertexIn, @builtin(instance_index) instance_index: u32) -> VertexOut {
    return world_vertex(moved_shader_input(input), instance_index, 0xffffffffu);
}
@vertex fn vs_move_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    return world_vertex(moved_shader_input(input), instance_index, legacy_dlight_surface_id);
}

@vertex fn vs_main(
    input: VertexIn,
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) vertex_index: u32,
) -> VertexOut {
    var output = world_vertex(input, instance_index, 0xffffffffu);
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if (ao_uv.x >= 0.0) {
        output.static_ao_uv = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}

@vertex fn vs_main_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) vertex_index: u32,
) -> VertexOut {
    var output = world_vertex(input, instance_index, legacy_dlight_surface_id);
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if (ao_uv.x >= 0.0) {
        output.static_ao_uv = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}

// OpenJK does not rasterize the authored sky brush at its literal world-space
// depth. The brush polygons only determine which angular part of the sky is
// visible; the generated outer sky is placed at zFar. Keep the original X/Y/W
// projection here so the BSP polygon remains the visibility mask, but force the
// reversed-Z depth to 0 (the camera far plane). This prevents distanceCull from
// clipping distant sky brushes while leaving ordinary world geometry unchanged.
// @djk-include geometry/sky.wgsl#sky_vertex

@vertex fn vs_sky(input: VertexIn, @builtin(instance_index) instance_index: u32) -> VertexOut {
    return sky_vertex(input, instance_index, 0xffffffffu);
}

@vertex fn vs_sky_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    return sky_vertex(input, instance_index, legacy_dlight_surface_id);
}

// @djk-include materials/pbr_surface.wgsl#geometric_frame

// @djk-include lighting/shadow_sampling.wgsl#sample_shadow_map_bevy_hardware

// @djk-include lighting/shadow_sampling.wgsl#sample_cascade_shadow_legacy

fn sample_cascade_shadow_bevy(world_position: vec3<f32>, normal: vec3<f32>, cascade: i32) -> f32 {
    if shadow_settings.params.w > 1.5 {
        return sample_dynamic_cascade(world_position, normal, cascade);
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[u32(cascade)];
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4<f32>(world_position + normal_offset + depth_offset, 1.0);
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < vec2<f32>(-1.0)) || ndc.z < 0.0 || any(ndc > vec3<f32>(1.0))) { return 1.0; }
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_dynamic_cascade(world_position, normal, cascade));
}

fn shader_sun_sky_admission(input: VertexOut, cascade: i32) -> f32 {
    if shadow_settings.params.w > 1.5 { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if (mode < 0.5) {
        return 1.0;
    }
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4<f32>(input.world_position, 1.0);
    if (clip.w <= 0.0) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    // Only X/Y bound the sky map; encoded sky depth is valid for any Z.
    if (any(abs(ndc.xy) > vec2<f32>(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    let dims = vec2<i32>(textureDimensions(sky_admission_texture));
    let pixel = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), dims - vec2<i32>(1));
    let sky_depth = textureLoad(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = select(1.0, 0.0, bevy_mode);
    if (abs(sky_depth - clear_depth) < 0.000001) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return select(
        select(0.0, 1.0, sky_depth <= receiver_depth + epsilon),
        select(0.0, 1.0, sky_depth >= receiver_depth - epsilon),
        bevy_mode
    );
}

fn cascaded_shadow_visibility(input: VertexOut, normal: vec3<f32>) -> f32 {
    if (!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let world_position = input.world_position;
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = i32(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0i;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1i; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2i; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3i; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[u32(cascade)]) { return 1.0; }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1i;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[u32(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = mix(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(input, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if (cascade < 2i && cascade + 1i < cascade_count) {
        let split = shadow_settings.split_depths[u32(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1i);
            visibility = mix(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(input, cascade);
}

// @djk-include lighting/dynamic.wgsl#cluster_for_fragment

fn sample_local_shadow_visibility(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> f32 {
    if (!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if (radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if (major_distance <= LOCAL_SHADOW_NEAR) {
        return 1.0;
    }
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);
    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(direction.y) < 0.9);
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / f32(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = u32(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread - bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread - bitangent * spread, shadow_index, depth_ref);
    return visibility * 0.25;
}
// @djk-include lighting/shadow_receivers.wgsl#local_light_shadow_visibility
// Cheap conservative test reused by the receiver early-out. It cannot
// reject a sample unless the existing face/octant metadata already says
// that no moving caster can affect that lamp-to-receiver direction.
// @djk-include lighting/baked.wgsl#baked_local_moving_maybe


// @djk-include lighting/shadow_receivers.wgsl#RasterGlassTriangle
@group(2) @binding(17) var<storage, read> raster_glass_slots: array<RasterGlassSlot>;

// @djk-include lighting/shadow_receivers.wgsl#raster_glass_throughput

fn sun_shadow_transmission(input: VertexOut, normal: vec3<f32>) -> vec3<f32> {
    if (!ENABLE_CASCADED_SHADOWS) { return vec3<f32>(1.0); }
    let opaque_visibility = cascaded_shadow_visibility(input, normal);
    if (opaque_visibility <= 0.0 || (lighting_settings.feature_flags.z & 0x200u) == 0u) {
        return vec3<f32>(opaque_visibility);
    }
    let transmission = raster_sun_glass_throughput(input.world_position, normal);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return vec3<f32>(opaque_visibility) * select(vec3<f32>(1.0), vec3<f32>(1.0, 0.05, 0.8), any(transmission < vec3<f32>(0.995)));
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return vec3<f32>(opaque_visibility) * (vec3<f32>(1.0) - transmission);
    }
    return vec3<f32>(opaque_visibility) * transmission;
}

// @djk-include lighting/shadow_receivers.wgsl#local_light_shadow_rgb

// @djk-include lighting/light_interface.wgsl#emitter_visibility

// @djk-include lighting/dynamic.wgsl#direct_light_source_enabled

struct LegacyDynamicLighting { diffuse_factor: vec3<f32>, wet_specular: vec3<f32>, };


// @djk-include lighting/dynamic.wgsl#dynamic_light_debug_enabled

// @djk-include lighting/brdf.wgsl#distribution_ggx

// @djk-include materials/pbr_surface.wgsl#companion_sample_roughness

fn sample_pbr_material(uv: vec2<f32>) -> PbrMaterialSample {
    var result: PbrMaterialSample;
    result.roughness = 0.65;
    result.metallic = 0.0;
    result.ao = 1.0;
    result.dielectric_f0 = vec3<f32>(0.04);
    result.specular_scale = 1.0;

    let packed_rmo = (material_flags() & MATERIAL_FLAG_PACKED_RMO) != 0u;
    if (packed_rmo && (material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u) {
        let rmo = companion_sample_roughness(uv);
        result.roughness = rmo.r;
        result.metallic = rmo.g;
        result.ao = rmo.b;
        if ((material_flags() & MATERIAL_FLAG_RMO_SPECULAR_ALPHA) != 0u) {
            result.specular_scale = rmo.a;
        }
    } else {
        if ((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u) {
            result.roughness = companion_sample_roughness(uv).r;
        }
        if ((material_flags() & MATERIAL_FLAG_METALLIC_MAP) != 0u) {
            result.metallic = companion_sample_metallic(uv).r;
        }
    }

    if ((material_flags() & MATERIAL_FLAG_SPECULAR_MAP) != 0u) {
        let specular = companion_sample_specular(uv);
        result.dielectric_f0 = clamp(specular.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
        if ((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) == 0u) {
            result.roughness = 1.0 - specular.a;
        }
    }

    if (material.pbr_params0.z >= 0.0) {
        result.roughness = material.pbr_params0.z;
    }
    if (material.pbr_params1.w > 0.5) {
        result.dielectric_f0 = clamp(material.pbr_params1.xyz, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    result.roughness = clamp(result.roughness, 0.02, 1.0);
    result.metallic = clamp(result.metallic, 0.0, 1.0);
    result.ao = clamp(result.ao, 0.0, 1.0);
    return result;
}

// @djk-include materials/pbr_surface.wgsl#PbrSurface

// @djk-include lighting/reflections.wgsl#reflection_probe_specular

// Rend2 lightall reconstructs directed light from the baked lightmap.
// Lightgrid RGB describes entity lighting; it must not attenuate the already
// baked world lighting a second time. Return direct scale, ambient share and
// the normal-mapped diffuse response relative to the original lightmap.
// Rend2's ordinary BSP lightmaps and diffuse images are UNORM. Only authored
// HDR lightmaps select IMGFLAG_SRGB and a linear-light BRDF. Reproduce the LDR
// material operation in that domain, then decode once for our linear scene.
// @djk-include lighting/baked.wgsl#rend2_baked_color

// @djk-include lighting/baked.wgsl#bevy_irradiance_volume_light



// @djk-include lighting/dynamic.wgsl#clustered_dynamic_light_pbr

// @djk-include lighting/world_fog.wgsl#openjk_local_fog_alpha
// @djk-include lighting/world_fog.wgsl#legacy_srgb_channel_to_linear

fn apply_legacy_fog(color: vec4<f32>, world_position: vec3<f32>, fog_row: f32) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5) {
        return color;
    }
    // Additive surfaces contribute radiance on top of the already-fogged scene,
    // so fade their light toward black rather than fogging the destination
    // again. Authored glow is replayed later into a separate bloom source and
    // must carry the same transmittance even in Legacy 1.
    if (surface_fog.flags.z > 1.5 || surface_fog.flags.y < -0.5) {
        // World additive stages are drawn before the fullscreen legacy global
        // fog pass, which fogs them with the surface behind (both modes). Only
        // glow replay bypasses that scene pass. Never fog a normal additive
        // stage twice when its source uses BSP global fog.
        if (surface_fog.flags.x > 0.5 && surface_fog.flags.y >= -0.5) {
            return color;
        }
        if ((map_has_authored_fog && !has_map_fog)
            || (!map_has_authored_fog && !has_override)) {
            return color;
        }
        let fog = legacy_fog_color_amount(world_position, fog_row);
        return vec4<f32>(color.rgb * (1.0 - fog.a), color.a);
    }
    // Authored local fog on opaque replacements is handled at color output.
    // Multiple-stage materials still use the separate fog pass.
    if (drawfog_mode < 1.5) {
        return color;
    }
    // Global fog on depth-writing surfaces comes from the fullscreen pass.
    // Other authored fog uses the output blend or the geometry redraw.
    if (drawfog_mode >= 1.5 && map_has_authored_fog && has_map_fog) {
        return color;
    }
    // If this map has authored fog, the strength control scales that authored
    // assignment only. It must not turn unfogged surfaces into manual fog.
    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }
    // Zero is the explicit "use the map" sentinel. Non-zero values override
    // the authored distance-to-opaque. A map without fog gets a neutral global
    // fallback so the Legacy mode remains useful as a manual fog control.
    var fog_color = select(
        bitcast<vec3<f32>>(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    // r_drawfog 2 mirrors OpenJK's hardware-fog stage handling: blend stages
    // use a neutral fog color so applying fog per material stage preserves the
    // fixed-function blend equation.
    if (surface_fog.flags.y > 1.5) {
        fog_color = vec3<f32>(1.0);
    } else if (surface_fog.flags.y > 0.5) {
        fog_color = vec3<f32>(0.0);
    }
    let authored_depth = select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = select(1.0, legacy_fog.values.y, has_override);
    // OpenJK's r_drawfog 2 global fog uses GL_EXP2 and chooses density so the
    // transmittance is 1/255 at depthForOpaque.
    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = openjk_local_fog_alpha(forward_distance / max(authored_depth, 1.0) * authored_scale, fog_row);
    let map_amount = select(
        local_map_amount,
        clamp(global_map_amount, 0.0, 1.0),
        surface_fog.flags.x > 0.5
    );
    // On a map with no authored fog, a non-zero slider remains our explicit
    // manual fog control and preserves its existing calibration.
    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = select(
        clamp(manual_amount, 0.0, 1.0),
        map_amount,
        has_map_fog
    );
    return vec4<f32>(mix(color.rgb, fog_color, amount), color.a);
}

// Legacy OpenGL dithers fixed-point framebuffer writes (GL_DITHER). The fog
// pass is blended in fixed function (SrcAlpha, OneMinusSrcAlpha), so the shader
// cannot dither the blended pixel itself; instead jitter the blend alpha so the
// 8-bit rounding of the result becomes ordered noise instead of contour bands.
// A change of d in alpha moves the result by d * |fog - scene|. The scene pixel
// is unknown here, so assume a typical dark-ish scene luminance and size d so
// the result moves by about one 8-bit sRGB code step (the same linear LSB
// model presentation shader uses). One scalar offset keeps neutral fog hues.
// @djk-include lighting/world_fog.wgsl#legacy_fog_dither_alpha

fn legacy_separate_fog(world_position: vec3<f32>, fog_row: f32) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return vec4<f32>(0.0);
    }
    // Pure-additive stages are fogged in-shader, not redrawn over the scene.
    if (surface_fog.flags.z > 1.5) {
        return vec4<f32>(0.0);
    }
    if (map_has_authored_fog && !has_map_fog) {
        return vec4<f32>(0.0);
    }
    if (!map_has_authored_fog && !has_override) {
        return vec4<f32>(0.0);
    }
    // Global fog on opaque/depth-writing geometry is applied by the fullscreen
    // legacy global fog pass in both modes. Local fog and transparent-only
    // global geometry still use this pass.
    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if (!separate_pass) {
        return vec4<f32>(0.0);
    }
    return legacy_fog_color_amount(world_position, fog_row);
}

// Fog colour (rgb) and amount (a) for this surface's fog assignment.
fn legacy_fog_color_amount(world_position: vec3<f32>, fog_row: f32) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = select(
        bitcast<vec3<f32>>(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    let authored_depth = select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = select(1.0, legacy_fog.values.y, has_override);

    var amount = 0.0;
    if (has_map_fog) {
        if (surface_fog.flags.x > 0.5) {
            if (drawfog_mode >= 1.5) {
                // Legacy 2 always uses the OpenJK/JKA GL_EXP2 curve. Because
                // every authored BSP surface reaches this same pass, material
                // complexity can no longer change the apparent fog strength.
                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {
                // Match RB_FogPass' filtered *fog texture, including its sqrt
                // table and 8-bit alpha quantization.
                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {
            amount = openjk_local_fog_alpha(forward_distance / max(authored_depth, 1.0) * authored_scale, fog_row);
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return vec4<f32>(fog_color, amount);
}

// @djk-include lighting/reflections.wgsl#material_matches_planar_plane

// @djk-include lighting/reflections.wgsl#planar_slot_for_surface

// Original sun is a known RGB *direction* from q3map_sun/q3map_sunExt.
// The sun's authored intensity is not a calibrated linear-lightmap energy value.
// The decomposition is constrained by local baked-shadow samples rather than
// independent RGB clamps against an arbitrary (0.10,0.10,0.10) black floor.
// @djk-include lighting/baked.wgsl#baked_luminance

// Each composed lightmap stores the sky gain at the same UV in the existing
// static-sun aux G/B/A channels. R continues to serve static-world CSM.
// Read this only for prepared overlay stages while the sky bake is enabled.
// @djk-include lighting/baked.wgsl#baked_sky_overlay_gain

fn remove_baked_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    if (!ENABLE_BAKED_SUN_RELIGHT) { return lightmap; }
    if lighting_settings.baked_indirect_adjust.x <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u { return vec3<f32>(0.0); }
    // A change-triggered compute pass already subtracted each original luxel.
    if (lighting_settings.baked_sun_debug_mode.y != 0u && input.baked_sun_fit.z == 4.0 && input.shell_kind == 0u) { return baked_indirect_tone(lightmap); }
    if (input.baked_sun_fit.z == 4.0) { return sample_authored_baked_sun(lightmap, input); }
    // The contour mask has an explicit 3x encoding range. Do not apply that
    // strength to legacy fallback surfaces without a projected lightmap.
    if ((lighting_settings.baked_sun_debug_mode.z & 16u) != 0u) { return baked_indirect_tone(lightmap); }
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    let old_facing = max(dot(normalize(input.world_normal), toward_old), 0.0);
    let fit_kind = u32(input.baked_sun_fit.z + 0.5);
    var visibility = select(1.0, 0.0, fit_kind == 3u);
    let shadow_map_requested = lighting_settings.original_sun_shadow_params.x > 0.5;
    let shadow_map_ready = lighting_settings.original_sun_shadow_params.z > 0.5;
    if (shadow_map_requested && fit_kind == 0u) {
        // Fail closed while the map-wide visibility cache is being built or
        // when its projection is invalid. Never treat a missing cache as lit.
        visibility = 0.0;
        if (shadow_map_ready) {
            visibility = original_sun_visibility(input, input.world_normal);
        }
    }
    let sun_rgb = max(lighting_settings.baked_sun_radiance.rgb, vec3<f32>(0.0)) * old_facing;
    let sun_y = baked_luminance(sun_rgb);
    let y = baked_luminance(lightmap);
    var removed_y = 0.0;
    if (old_facing > 0.0 && sun_y > 0.00001 && visibility > 0.0 && strength > 0.0) {
        // q3map_sun intensity is not calibrated to the compiled lightmap's
        // irradiance. Keep the estimate local and monotonic: cap the removal to
        // a fraction of this texel and to the texel's available RGB channels.
        // Do not sample neighboring packed lightmap charts to guess a baseline.
        // Unpaired surfaces retain the conservative cap. Paired surfaces
        // below use their measured residual and direct upper bound instead.
        let budget = y * lighting_settings.baked_indirect_adjust.w;
        let sun_unit = sun_rgb / sun_y;
        let channel_budget = min(
            min(lightmap.r / max(sun_unit.r, 0.001), lightmap.g / max(sun_unit.g, 0.001)),
            lightmap.b / max(sun_unit.b, 0.001));
        var energy = min(min(sun_y, budget), channel_budget);
        if (fit_kind == 1u) {
            // Use the lightmap's own shadow edge at its authored resolution.
            // Subtraction stops at the measured indirect baseline; dark texels
            // stay dark without projecting a coarse shadow-map edge onto them.
            energy = min(channel_budget, min(input.baked_sun_fit.y,
                max(y - input.baked_sun_fit.x, 0.0)));
        }
        removed_y = energy * strength * visibility;
        remaining = max(lightmap - sun_unit * removed_y, vec3<f32>(0.0));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if (debug_mode == 1u) {
        // Black means no estimated subtraction; red gets brighter as a larger
        // fraction of this lightmap sample is removed.
        let removed_fraction = clamp(removed_y / max(y, 0.001), 0.0, 1.0);
        return vec3<f32>(removed_fraction, removed_fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        if (old_facing <= 0.0) { return vec3<f32>(0.02, 0.03, 0.12); }
        if (!shadow_map_requested) { return vec3<f32>(1.0, 0.45, 0.02); }
        if (shadow_map_requested && !shadow_map_ready) { return vec3<f32>(0.1, 0.2, 1.0); }
        var shown_visibility = visibility;
        if (fit_kind == 1u) {
            shown_visibility = clamp((y - input.baked_sun_fit.x) / max(input.baked_sun_fit.y, 0.001), 0.0, 1.0);
        }
        if (shown_visibility <= 0.001) { return vec3<f32>(1.0, 0.03, 0.02); }
        return vec3<f32>(0.02, shown_visibility, 0.03);
    }
    // Night-mode controls affect ONLY surviving baked irradiance, not runtime
    // direct sun, local dynamic lights, textures or display gamma.
    remaining = baked_indirect_tone(remaining);
    return remaining;
}

// Runtime sunlight is evaluated AFTER cached subtraction/filtering and indirect
// tone controls. Its direction/intensity never modify the original-sun cache.
// Lean world programs carry no RC receiver.
fn rc_receiver_covered(input: VertexOut) -> bool { return false; }
// @djk-include lighting/baked.wgsl#light_bsp_surface

const RNM_BASIS = array<vec3<f32>, 3>(
    vec3<f32>(0.81649661064147949, 0.0, 0.57735025882720947),
    vec3<f32>(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    vec3<f32>(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947),
);
fn rnm_frame(n: vec3<f32>) -> mat3x3<f32> {
    let reference = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return mat3x3<f32>(t, cross(n, t), n);
}
// Bilinear read of one bake layer (rgba16float array, unfilterable binding).

fn cached_world_layer(uv: vec2<f32>, layer: u32) -> vec3<f32> {
    let grid = cached_world_grid();
    if (grid.x == 0u) { return vec3<f32>(0.0); }
    let slot = layer;
    let dims = vec2<i32>(grid.yz);
    let stride = (dims + 127) / 128 * 128;
    let origin = vec2<i32>(i32(slot % grid.x), i32(slot / grid.x)) * stride;
    let at = uv * vec2<f32>(dims) - 0.5;
    let p = vec2<i32>(floor(at)); let f = fract(at);
    let a = textureLoad(cached_world_atlas, origin + clamp(p, vec2(0), dims - 1), 0, 0);
    let b = textureLoad(cached_world_atlas, origin + clamp(p + vec2(1,0), vec2(0), dims - 1), 0, 0);
    let c = textureLoad(cached_world_atlas, origin + clamp(p + vec2(0,1), vec2(0), dims - 1), 0, 0);
    let d = textureLoad(cached_world_atlas, origin + clamp(p + vec2(1,1), vec2(0), dims - 1), 0, 0);
    let w=vec4<f32>((1.0-f.x)*(1.0-f.y),f.x*(1.0-f.y),(1.0-f.x)*f.y,f.x*f.y)
        *vec4<f32>(a.a,b.a,c.a,d.a);
    let total=dot(w,vec4<f32>(1.0));
    return max((a.rgb*w.x+b.rgb*w.y+c.rgb*w.z+d.rgb*w.w)/max(total,1e-6),vec3<f32>(0.0));
}
fn cached_world_debug_mode() -> u32 { return (lighting_settings.baked_sun_debug_mode.w >> 16u) & 3u; }
fn cached_world_debug_coverage(input: VertexOut) -> vec3<f32> {
    let grid = cached_world_grid();
    if grid.x == 0u { return vec3<f32>(1.0, 0.8, 0.0); }
    let uv = input.lightmap_uv;
    if !lightmapped_shadow_receiver(input) || any(uv < vec2(0.0)) || any(uv > vec2(1.0)) { return vec3<f32>(1.0, 0.0, 1.0); }
    let lm = cached_world_uv(uv);
    if any(lm < vec2(0.0)) || any(lm > vec2(1.0)) { return vec3<f32>(1.0, 0.0, 1.0); }
    let dims = vec2<i32>(grid.yz);
    let p = clamp(vec2<i32>(lm * vec2<f32>(dims)), vec2<i32>(0), dims - 1);
    let covered = textureLoad(cached_world_atlas, p, 0, 0).a > 0.0;
    return select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), covered);
}
fn cached_world_indirect(input: VertexOut, albedo: vec3<f32>, uv: vec2<f32>, weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>, shared_surface: PbrSurface) -> vec3<f32> {
    let original_lm = input.lightmap_uv;
    if (!ENABLE_CACHED_WORLD_GI || cached_world_grid().x == 0u || camera.render_flags.x != 0u
        || any(original_lm < vec2<f32>(0.0)) || any(original_lm > vec2<f32>(1.0)) || !lightmapped_shadow_receiver(input)) {
        return vec3<f32>(0.0);
    }
    let lm=cached_world_uv(original_lm);
    if any(lm<vec2(0.0)) || any(lm>vec2(1.0)) {return vec3<f32>(0.0);}
    var incoming = cached_world_layer(lm, 0u);
    if cached_world_debug_mode() == 2u { return incoming; }
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if (ENABLE_PBR) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        if ((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u) {
            diffuse_weight = 1.0 - surface.metallic; ambient_occlusion = surface.ao;
        }
        if ((material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u) {
            let frame = rnm_frame(normalize(input.world_normal));
            var dp = vec3<f32>(saturate(dot(surface.n, frame * RNM_BASIS[0])),
                saturate(dot(surface.n, frame * RNM_BASIS[1])), saturate(dot(surface.n, frame * RNM_BASIS[2])));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if (sum > 1e-5) {
                incoming = (dp.x * cached_world_layer(lm,1u) + dp.y * cached_world_layer(lm,2u) + dp.z * cached_world_layer(lm,3u)) / sum;
            }
        }
    }
    return incoming * albedo * diffuse_weight * ambient_occlusion * (lighting_settings.original_sun_shadow_params.w / 3.141592653589793);
}


fn shade_surface(vertex: VertexOut) -> vec4<f32> {
    var input = vertex;
    if (ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0) {
        discard;
    }
    let classic_flags = select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    var snow = NinjaSnowShading(vec3<f32>(1.0), input.world_normal, 1.0);
    if (ninja_snow) {
        snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        input.world_normal = snow.normal;
    }
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;

    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = vec4<f32>(select(material.color.rgb, vec3<f32>(1.0), encoded_tint), material.color.a);
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = vec4<f32>(
            stage_color.rgb * (vec3<f32>(1.0) - input.color.rgb),
            stage_color.a,
        );
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * input.color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = vec4<f32>(stage_color.rgb * input.color.rgb, stage_color.a); }

    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;
    // For promoted environment stages, the tcGen mode itself is authoritative.
    // The CPU-only candidate bit is still useful for discovery/budgeting, but
    // the active render representation (coarse vs FULL PVS sub-batches) must
    // not be able to make the replacement disappear.
    // Preserve multi-pass authored environment effects (e.g. glass whose
    // first stage filters the framebuffer and whose env stage adds the tint).
    // A selected Ultra planar slot must not silently replace their texture.
    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if (ENABLE_PLANAR_DEBUG) {
        planar_debug_mode = u32(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if (ENABLE_PLANAR_REFLECTIONS) {
        planar_slot = planar_slot_for_surface(input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;

    // Stage 1 diagnostic: prove that the material stage reaching this shader is
    // actually a planar-capable stage. Authored mirrors are cyan; tcGen
    // environment stages are orange.
    if (planar_debug_mode == 1u && planar_debug_surface) {
        let candidate_color = select(
            vec3<f32>(1.0, 0.45, 0.05),
            vec3<f32>(0.05, 0.85, 1.0),
            authored_planar
        );
        return vec4<f32>(candidate_color, 1.0);
    }

    // Stage 2 diagnostic: for tcGen environment use the fragment's actual
    // world-space plane membership. This deliberately bypasses material-plane
    // metadata so coarse/FULL PVS representation mismatches are visible.
    if (planar_debug_mode == 2u && planar_debug_surface) {
        let selection_color = select(
            vec3<f32>(0.95, 0.05, 0.08),
            vec3<f32>(0.05, 1.0, 0.18),
            selected_plane
        );
        return vec4<f32>(selection_color, 1.0);
    }

    let has_pbr_brdf_map = ninja_snow || (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    let static_pbr_path = ENABLE_DELUXE
        && has_pbr_brdf_map
        && classic_flags == 0u
        && (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) || vertex_baked_pbr);
    let reflection_pbr_path = (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u;
    let gi_pbr_path = (ENABLE_VOXEL_GI || ENABLE_CACHED_WORLD_GI) && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
    // Bevy's diffuse-indirect priority is lightmap first, then irradiance volume.
    // JKA LIGHTMAP_BY_VERTEX is also baked diffuse lighting, so treat it as the
    // same higher-priority class instead of double-lighting compiled static MD3s.
    let irradiance_pbr_path = ENABLE_IRRADIANCE_VOLUME
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || irradiance_pbr_path || dynamic_pbr_path);

    let wake_slope = vanilla_wake_slope(input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    input.world_normal = vanilla_wake_normal(input.world_normal, wake_slope);
    var shared_frame = mat3x3<f32>(
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0)
    );
    let needs_shared_frame = (ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u)
        || (needs_pbr_surface && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u);
    if (PBR_SHARED_TANGENT_FRAME && needs_shared_frame) {
        shared_frame = cotangent_frame(input);
    }
    var surface_uv = input.uv;
    if (ENABLE_POM) {
        surface_uv = parallax_uv(input, shared_frame);
    }
    surface_uv = vanilla_wake_uv(surface_uv, wake_slope);
    var source_sample = textureSample(base_texture, base_sampler, surface_uv);
    if (ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u) {
        // Synthetic neutral 2x fallback only, at authored-style tcMod scale 8 8.
        // Authored stages are never routed through this block.
        //
        // When distance fade is enabled, resolve its weight *before* sampling
        // the detail texture. At/after the fade distance the branch is coherent
        // for distant surfaces and skips the detail fetch/blend entirely.
        var detail_weight = 1.0;
        if (pbr_settings.deluxe.z > 0.5) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = input.world_position - camera.camera_pos_time.xyz;
            // Algebraically identical to pow(distance / fade_distance, 4),
            // but avoids both the sqrt in distance() and a general pow().
            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }

        if (detail_weight > 0.0) {
            let detail_linear = textureSample(
                detail_texture,
                detail_sampler,
                surface_uv * 8.0
            ).rgb;
            // Neutral 2x: recover the encoded sRGB detail before modulation.
            // 128 grey stays approximately neutral instead of darkening the base.
            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
            let detail_encoded = select(lo, hi, detail_linear > vec3<f32>(0.0031308));
            let detail_factor = detail_encoded * 2.0;

            let faded_detail_factor = mix(vec3<f32>(1.0), detail_factor, detail_weight);
            source_sample = vec4<f32>(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }

    // Planar promotion is a *source substitution for this exact shader stage*.
    // For tcGen environment this removes the legacy sphere-map image/UVs and
    // substitutes the rendered planar scene. Later shader stages (base decal,
    // lightmap, etc.) remain ordered and blended exactly as authored.
    var authored_portal_sample = vec4<f32>(0.0);
    var authored_portal_sampled = false;
    if (planar_candidate && selected_plane) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if (debug_raw) {
            return vec4<f32>(reflected.rgb, 1.0);
        }
        if (promoted_environment) {
            // Keep the legacy environment texture as the material's authored
            // reflection response. Opaque environment stages (for example the
            // imperial/square base stage) are genuine source replacement. But
            // blended environment stages such as byss/floor_byss used a dark
            // environment image and/or alpha to control how much reflection was
            // added. Replacing that with an unmasked HDR-ish scene sample makes
            // the floor look transparent. Preserve both its RGB response and
            // alpha while replacing only the reflected *content*.
            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = select(
                vec3<f32>(1.0),
                source_sample.rgb,
                blended_environment
            );
            source_sample = vec4<f32>(reflected.rgb * response, source_sample.a);
        } else if (authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u) {
            // Unlike a promoted tcGen environment pass, an id Tech 3 portal
            // draws the authored surface OVER a full secondary scene view.
            // Preserve the image texels, authored blending and alphaGen portal.
            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if ((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface) {
        return vec4<f32>(0.95, 0.05, 0.75, 1.0);
    }

    // Lightmap alpha carries internal sun visibility. Legacy material blending
    // must continue to see an opaque lightmap even when removal is disabled.
    // Preserve the lighting payload before replacing alpha for stage blending.
    let explicit_lightmap_flux = source_sample.a;
    if (explicit_lightmap_stage) { source_sample.a = 1.0; }

    // Classic id Tech 3 world-lighting controls. Keep them runtime flags so
    // development toggles do not create shader/pipeline permutations.
    if (explicit_lightmap_stage) {
        if (classic_fullbright || (classic_vertex_light && classic_lightmap_only)) {
            source_sample = vec4<f32>(1.0);
        } else if (classic_vertex_light) {
            source_sample = vec4<f32>(input.color.rgb, source_sample.a);
        }
    }

    // r_lightmap on an explicit multi-pass material effectively leaves the
    // opaque base as white, lets the lightmap/filter pass supply the visible
    // image, and suppresses later decorative passes. The compact implicit
    // base*lightmap path is handled below without needing a second pass.
    if (classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u) {
        if (opaque_stage) {
            source_sample = vec4<f32>(1.0);
            stage_color = vec4<f32>(1.0);
        } else {
            discard;
        }
    }

    // Explicit $lightmap stages use the stage's source sample, not the
    // synthesized implicit lightmap multiply below. Preserve blending order.
    // q3map vertex-lit faces have no lightmap. Only touch the authored vertex
    // color path, never unrelated animated/non-lightmapped shader stages.
    // The two cases exclude each other (explicit_lightmap_stage), so they share
    // ONE light_bsp_surface call site: every call site inlines the whole
    // runtime relight, including hardware-RT traversals, into each world PSO.
    let relight_explicit = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
    // header.w bit 22: authored full-bright identityLighting overlay on a vertex-lit base.
    let relight_vertex_overlay = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_VERTEX_OVERLAY) != 0u && !explicit_lightmap_stage;
    let relight_vertex_lit = (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u
        && !explicit_lightmap_stage) || relight_vertex_overlay;
    if (relight_explicit || relight_vertex_lit) {
        let baked = light_bsp_surface(select(input.color.rgb, source_sample.rgb, relight_explicit),
            select(0.0, explicit_lightmap_flux, relight_explicit), input);
        if (lighting_settings.baked_sun_debug_mode.x != 0u) {
            return vec4<f32>(baked, select(stage_color.a, source_sample.a, relight_explicit));
        }
        if (relight_explicit) {
            source_sample = vec4<f32>(baked, select(source_sample.a, 1.0, input.baked_sun_fit.z == 4.0 || composed_lightmap_receiver(input)));
        } else {
            // Vertex-lit stages, and the identityLighting overlay flagged in header.w
            // bit 22, take the surface's relit light (sun, shadow, sky gain, lamps).
            stage_color = vec4<f32>(material.color.rgb * baked, stage_color.a);
        }
    }
    // Raw-view stages: source_sample is the stored texel. Relit vertex light
    // is modern linear light, so that case keeps the linear product.
    var base: vec4<f32>;
    if (encoded_modulation_stage() && !relight_vertex_lit) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color;
    }
    // Multiply linear RGB after authored rgbGen/texture decoding, never alpha.
    if (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && input.lightmap_uv.x >= 0.0 && !relight_vertex_lit) {
        base = vec4<f32>(base.rgb * relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal), base.a);
    }
    if (ninja_snow) { base = ninja_snow_apply_albedo(base, snow); }
    // An authored masked base with BSP vertex alpha 127/255 and GE128 cannot
    // seed depth. For the narrowly identified multi-stage depth-equal case,
    // test the source texture's alpha while retaining the vertex alpha for
    // the actual stage output and for all sibling shaders.
    let mask_alpha = select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha)) {
        discard;
    }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        if (!opaque_stage) {
            discard;
        }
        var debug_light = vec3<f32>(0.0);
        if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
            debug_light = runtime_dynamic_light_debug(input);
        }
        return vec4<f32>(vec3<f32>(0.035) + debug_light, base.a);
    }
    var weather: WeatherSurfaceResponse;
    if (ENABLE_WEATHER_SURFACE) {
        weather = weather_surface_response(input);
    }
    let wetness = weather.wetness;
    let puddle = weather.puddle;
    // `puddle_debug <mode>`; see weather_surface_debug for what each mode paints.
    // Branch form: the uniform load itself must vanish from dry variants.
    var weather_debug_mode = 0u;
    if (ENABLE_WEATHER_SURFACE) {
        weather_debug_mode = u32(max(weather_surface.puddle.w, 0.0) + 0.5);
    }
    if (ENABLE_WEATHER_SURFACE && weather_debug_mode != 0u) {
        return vec4<f32>(weather_surface_debug(input, weather, weather_debug_mode), 1.0);
    }
    if (ENABLE_WEATHER_SURFACE && wetness > 0.001) {
        base = vec4<f32>(weather_wet_albedo(base.rgb, weather) * weather_ripple_relief(weather) * weather_water_depth_tint(weather), base.a);
    }
    // Vertex RGB is baked illumination, not the metal's base reflectance.
    // Rend2 lightall samples diffuse/F0 before multiplying by vertex lighting.
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let raw_albedo = select(albedo_texel, albedo_texel * snow.color_scale, ninja_snow && ninja_snow_composite_mode());
    let albedo = select(base.rgb, raw_albedo * material.color.rgb, vertex_baked_pbr);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {
        // q3map2 LightingAtSample starts style 0 at worldspawn `_ambient`
        // (tinted by worldspawn `_color`) before direct lights are accumulated.
        base = vec4<f32>(albedo * lighting_settings.map_ambient.rgb, base.a);
    }
    var reflection_lighting = select(stage_color.rgb, stage_color.rgb * material.color.rgb, encoded_tint);
    var shared_pbr: PbrSurface;
    if (ENABLE_PBR) {
        shared_pbr = default_pbr_surface(input, albedo, weather);
    }
    if (PBR_SHARED_MATERIAL_EVAL && needs_pbr_surface) {
        shared_pbr = evaluate_pbr_surface(input, albedo, surface_uv, weather, shared_frame);
    }
    if (ninja_snow && ENABLE_PBR) {
        shared_pbr.n = snow.normal;
        shared_pbr.specular_n = weather_reflection_normal(snow.normal, weather);
        shared_pbr.roughness = weather_wet_roughness(snow.roughness, weather);
    }

    // Bevy integrates irradiance volumes as diffuse indirect illumination:
    // irradiance * diffuse_color * diffuse_occlusion. Do that here rather than
    // multiplying base color earlier in the material stage. Lightmapped and
    // LIGHTMAP_BY_VERTEX surfaces were excluded above because baked diffuse has
    // higher priority in Bevy's light-probe source selection.
    if (irradiance_pbr_path) {
        var indirect_normal = normalize(input.world_normal);
        var diffuse_color = albedo;
        var diffuse_occlusion = 1.0;
        if (ENABLE_PBR) {
            let surface = pbr_surface_for_path(
                input,
                albedo,
                surface_uv,
                weather,
                shared_frame,
                shared_pbr
            );
            indirect_normal = surface.n;
            diffuse_color = diffuse_color * (1.0 - surface.metallic);
            diffuse_occlusion = surface.ao;
        }
        let probe = bevy_irradiance_volume_light(input.world_position, indirect_normal);
        // An enabled Bevy irradiance-volume path owns diffuse indirect lighting
        // for eligible unlightmapped surfaces. Outside the bounded probe there is
        // no probe irradiance, matching Bevy's light-probe query semantics.
        base = vec4<f32>(probe.irradiance * diffuse_color * diffuse_occlusion, base.a);
    }

    // Only the synthesized implicit material uses a single-pass
    // base-texture Ã— lightmap path. Explicit JKA shader scripts render their
    // `$lightmap` as its own ordered blend stage instead.
    if ((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) {
        let lightmap_sample = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if (classic_fullbright) {
            // Vanilla r_fullbright keeps the diffuse texture but replaces the
            // baked lightmap contribution with white.
            lightmap_color = vec3<f32>(1.0);
        } else if (classic_vertex_light) {
            // r_vertexLight substitutes the BSP vertex color for baked lightmap
            // sampling. r_lightmap + r_vertexLight is the vanilla white debug case.
            lightmap_color = select(input.color.rgb, vec3<f32>(1.0), classic_lightmap_only);
        }
        if (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
            && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u) {
            lightmap_color = light_bsp_surface(lightmap_color, lightmap_sample.a, input);
            if (lighting_settings.baked_sun_debug_mode.x != 0u) {
                return vec4<f32>(lightmap_color, base.a);
            }
        }
        if (classic_lightmap_only) {
            // r_lightmap removes the diffuse texture so the lighting data itself
            // is visible (the familiar white-walls/lightmap debug presentation).
            base = vec4<f32>(lightmap_color, base.a);
        } else {
            base = vec4<f32>(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
        reflection_lighting = lightmap_color;
        if (ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u) {
            // FP16 promotion retains the original UNORM byte intensity. Recover
            // a linear input for the helper, which reproduces Rend2's LDR math.
            let pbr_lightmap = select(lightmap_color, legacy_rgb_decode(lightmap_color), (pbr_settings.values.w & 2u) != 0u);
            let baked = static_baked_pbr(input, albedo, surface_uv, pbr_lightmap, weather, shared_frame, shared_pbr);
            base = vec4<f32>(rend2_baked_color(albedo, pbr_lightmap, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
            reflection_lighting = baked.ibl_radiance;
        }
    }

    if (ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u
        && vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u) {
        // BSP vertex lighting reaches the shader as the original UNORM bytes.
        let vertex_lighting = select(input.color.rgb, legacy_rgb_decode(input.color.rgb), pbr_settings.values.w != 0u);
        let baked = static_baked_pbr(input, albedo, surface_uv, vertex_lighting, weather, shared_frame, shared_pbr);
        base = vec4<f32>(rend2_baked_color(albedo, vertex_lighting, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
        reflection_lighting = baked.ibl_radiance;
    }

    // Static extra styles are only another authored lightmap contribution.
    // Do not also add runtime sun/lamps, probes, emissive or wetness on the
    // second pass; the original depth-seeding style already evaluated those.
    if ((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u) {
        // Fully Realtime has no authored lightmap, including extra styles.
        if (ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u) {
            return vec4<f32>(0.0, 0.0, 0.0, base.a);
        }
        return base;
    }

    // LIGHTMAP_BY_VERTEX surfaces have no lightmap texture to expose. Preserve
    // their compiled vertex lighting for r_lightmap; vanilla r_vertexLight +
    // r_lightmap deliberately resolves to white instead.
    if (classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap) {
        base = vec4<f32>(select(input.color.rgb, vec3<f32>(1.0), classic_vertex_light), base.a);
    }

    // Cached static BSP AO only modulates the normal baked-light contribution.
    // Classic debug/compatibility modes should show their source lighting rather
    // than a second modern AO modulation.
    if (ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.static_ao_uv);
        base = vec4<f32>(base.rgb * static_ao, base.a);
    }
    if (ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u) {
        base = vec4<f32>(base.rgb + reflection_probe_specular(input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
    if (ENABLE_CASCADED_SHADOWS && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
        // When direct sun is added explicitly, its visibility already casts
        // shadows. Legacy mode instead darkens the existing baked illumination.
        if (lighting_settings.runtime_sun_radiance.w < 0.5 && !static_sun_lightmap_receiver(input)) {
        let shadow_rgb = sun_shadow_transmission(input, input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = vec4<f32>(base.rgb * (vec3<f32>(1.0) - shadow_strength * (vec3<f32>(1.0) - shadow_rgb)), base.a);
        }
    }
    if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
        if ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u {
            if cached_world_debug_mode() == 3u { return vec4<f32>(cached_world_debug_coverage(input), base.a); }
            return vec4<f32>(cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_CACHED_WORLD_GI && cached_world_grid().x != 0u) {
            base = vec4<f32>(base.rgb + cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_VERTEX_DLIGHTS) {
            base = vec4<f32>(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if (ENABLE_LEGACY_DLIGHTS) {
            let projected_lighting = legacy_dynamic_light(input);
            base = vec4<f32>(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
        if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
            // Match Enhanced: add clustered lighting in the explicit lightmap stage.
        } else if (ENABLE_PBR && has_pbr_brdf_map) {
            base = vec4<f32>(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        } else if (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) {
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = vec4<f32>(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
    } else if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
        let stage_light = clustered_dynamic_light_legacy(input, weather);
        base = vec4<f32>(base.rgb + stage_light.diffuse_factor, base.a);
    }
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {
        base = vec4<f32>(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if (source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION) {
        // OFF is an editor-style global-light/fullbright source-map preview.
        // Enforce the diffuse texture as a neutral 1.0 light floor *after* the
        // normal lighting/shadow paths, so missing baked lightmaps, AO, CSM or
        // other optional lighting features cannot turn raw .map surfaces black.
        // Dynamic/emissive effects may still brighten the surface above this.
        base = vec4<f32>(max(base.rgb, albedo), base.a);
    }
    if (ENABLE_WEATHER_SURFACE && (wetness > 0.001 || puddle > 0.001)) {
        base = vec4<f32>(base.rgb + weather_surface_coat(input, weather) + weather_sun_glint(input, weather), base.a);
    }
    if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u) {
        // Emissive companions are authored as color data (sRGB texture format,
        // sampled here in linear space). They intentionally bypass scene light
        // attenuation, while bloom/HDR can consume the resulting bright color.
        base = vec4<f32>(base.rgb + textureSample(emissive_texture, base_sampler, surface_uv).rgb, base.a);
    }
    if (authored_portal_sampled) {
        // TaystJK tr_shade_calc.cpp AGEN_PORTAL: the distance fade reaches 1
        // once the viewer is portalRange units away. The texture's own alpha
        // still modulates the generated stage alpha.
        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if ((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u) {
            // Authored GL_ONE GL_SRC_ALPHA. The shader already contains the
            // reflected destination; set output alpha=0 so the GPU does NOT
            // blend the main scene behind the marble a second time.
            base = vec4<f32>(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {
            // Authored GL_ONE GL_ONE_MINUS_SRC_ALPHA (black alpha-zero mirror).
            base = vec4<f32>(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    if (!ENABLE_SURFACE_DEFORMATION) {
        return base;
    }
    return shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material_flags_w(),
        material_tc_gen(),
        input.shell_kind,
        input.shell_fog.x,
        base
    );
}

@fragment fn fs_legacy_dlight_pass(input: VertexOut) -> @location(0) vec4<f32> {
    if (input.legacy_dlight_bits == 0u || (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u || camera.render_flags.x != 0u) {
        discard;
    }

    // OpenJK performs this as a purpose-built projected-light redraw after the
    // authored material stages. Do not call shade_surface here: the previous
    // lit-minus-unlit implementation evaluated the complete world material
    // twice for every dlight fragment and dominated GPU time.
    var contribution = openjk_projected_dlight_contribution(input);
    if (dot(contribution, contribution) <= 1.0e-12) {
        discard;
    }

    // Separate Legacy fog has already been composited into the base world pass.
    // The old inline dlight lived underneath it, so attenuate this late additive
    // redraw by the same transmittance without re-running any material stages.
    if (ENABLE_LEGACY_FOG && !(ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        contribution *= 1.0 - legacy_separate_fog(input.world_position, input.shell_fog.y).a;
    }
    return vec4<f32>(contribution, 0.0);
}


// Shared authored RGB modulation. Display-space PSOs encode each source and
// blend against the encoded destination, as TaystJK's UNORM framebuffer does.
// Other redraws retain their existing linear output and authored blend factors.
// Enabled only by the display-space BSP PSOs (SDR alias or float transfer).
override LEGACY_WORLD_ENCODED_BLEND: bool = false;
// JK2MV legacy LDR lightmap modulation, specialized at map/protocol transition.
override JK2_LEGACY_COLOR: bool = false;
// Approximate TaystJK's additive SOURCE modulation: its 8-bit rgbGen wave
// multiplies the encoded texture sample before the blend. The scene target
// remains linear, so this does not emulate encoded-framebuffer destination
// blending (which would require access to the destination color).
// @djk-include materials/additive.wgsl#legacy_additive_source
// @djk-include materials/legacy_color.wgsl#encoded_world_output
// @djk-include materials/legacy_color.wgsl#legacy_rgb_output
// @djk-include materials/legacy_color.wgsl#legacy_fog_output

// @djk-include materials/legacy_color.wgsl#uses_legacy_constant_tint

// @djk-include materials/legacy_color.wgsl#legacy_constant_sample

// header.w ENCODED_MODULATION: a non-identity rgbGen stage whose bind group
// holds the raw-byte (non-sRGB) view of its image, so base_texture samples the
// stored encoded texel. TaystJK ComputeColors + GL_MODULATE multiply those
// bytes by the rgbGen bytes; decode that product once for the linear scene.
// @djk-include materials/legacy_color.wgsl#encoded_modulation_stage
// @djk-include materials/legacy_color.wgsl#legacy_encoded_modulate
// Linear readers of base_texture (modern lighting, debug paths) on such a stage.
// @djk-include materials/legacy_color.wgsl#base_texel_linear

// @djk-include materials/legacy_color.wgsl#classic_three_stage_rgb
// @djk-include materials/additive.wgsl#opaque_stack_blend
// @djk-include materials/additive.wgsl#opaque_stack_rgb

@fragment fn fs_legacy_srgb_three_stage(input: VertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) {
        discard;
    }
    let shaded_base = shade_surface(input);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded_base; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) { return shaded_base; }
    let result = apply_jump_shade(classic_three_stage_rgb(input, shaded_base), input.world_position);
    if (ENABLE_LEGACY_FOG) { return encoded_world_output(apply_legacy_fog(result, input.world_position, input.shell_fog.y)); }
    return encoded_world_output(result);
}


// Source additive draws previously computed each of these transformations in
// its own vertex shader. Reversing the primary affine tcMods gives the exact
// common pre-modified coordinates; applying each sibling's own tcMods then
// evaluates the same independent animated UV in one fragment shader.
// @djk-include materials/additive.wgsl#additive_time
// The source stage tcMods run on vertices in JKA. A fused fragment can use
// interpolated UVs for its companions instead of rebuilding/inverting tcMods
// for each covered pixel (especially expensive on screen-filling water).
// @djk-include materials/additive.wgsl#additive_vertex_output

@vertex fn vs_additive_fused2(input: VertexIn, @builtin(instance_index) instance_index: u32) -> AdditiveVertexOut {
    return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 2u);
}
@vertex fn vs_additive_fused3(input: VertexIn, @builtin(instance_index) instance_index: u32) -> AdditiveVertexOut {
    return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 3u);
}

@vertex fn vs_additive_fused2_legacy(input: VertexIn, @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32) -> AdditiveVertexOut {
    return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 2u);
}
@vertex fn vs_additive_fused3_legacy(input: VertexIn, @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32) -> AdditiveVertexOut {
    return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 3u);
}

// @djk-include materials/additive.wgsl#additive_stage_tint
// `texel_encoded`: sampled through the raw-byte view (the flagged primary
// stage); companion slots always sample the decoded view.
// @djk-include materials/additive.wgsl#additive_weighted_sample


@fragment fn fs_additive_fused2(input: AdditiveVertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 2u);
}
@fragment fn fs_additive_fused3(input: AdditiveVertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 3u);
}
// Competitive A/B: a deliberate short-circuit before authored material
// shading. Modes 11/12 use the prepared first BSP stage, retaining textured
// alpha-test silhouettes where required. No lightmap, PBR, fog or stage fusion.
// @djk-include materials/legacy_color.wgsl#competitive_one_stage
// @djk-include materials/pbr_surface.wgsl#material_map_debug

@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    if ((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return vec4<f32>(mix(vec3<f32>(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    let shaded = shade_surface(input);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}

@fragment fn fs_main_legacy_fog(input: VertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    if ((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return vec4<f32>(mix(vec3<f32>(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    let shaded = shade_surface(input);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_fog_output(apply_jump_shade(shaded, input.world_position), input.world_position, input.clip_position.xy, input.shell_fog.y);
}

@fragment fn fs_legacy_fog_pass(input: VertexOut) -> @location(0) vec4<f32> {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        discard;
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    let fog = legacy_separate_fog(input.world_position, input.shell_fog.y);
    // Only Legacy 2 (EXP2) bands visibly; Legacy 1 keeps its authored 8-bit table.
    if (legacy_fog.values.w >= 1.5) {
        return encoded_world_output(legacy_fog_dither_alpha(fog, input.clip_position.xy));
    }
    return encoded_world_output(fog);
}

// @djk-include geometry/sky.wgsl#sky_uv

// @djk-include geometry/sky.wgsl#sky_cloud_stage_color

// The six Quake/JKA sky faces are projective: scaling the direction does
// not change S/T. The old shader normalized d on every pixel BEFORE dividing
// by its dominant component; the normalization cancels exactly. Work with
// the unnormalized view ray, and use one reciprocal for both UV components.
// This retains the BSP sky brush as the visibility mask; unlike moving UVs to
// the raw BSP vertices it cannot introduce cube-face seams when the camera
// moves across a large sky polygon.
// @djk-include geometry/sky.wgsl#sample_outer_sky

@fragment fn fs_sky_outer(input: VertexOut) -> @location(0) vec4<f32> {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return vec4<f32>(0.012, 0.012, 0.012, 1.0);
    }
    let direction = vec3<f32>(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u) { return sample_sky_cost_probe(direction, probe); }
        if ((camera.render_flags.y & 2u) != 0u) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}

@fragment fn fs_sky(input: VertexOut) -> @location(0) vec4<f32> {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return vec4<f32>(0.012, 0.012, 0.012, 1.0);
    }
    // Convert the renderer's [x,z,-y] direction back to JKA coordinates.
    let raw_direction = vec3<f32>(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u && material_tc_gen() != 4u && (material_flags_w() & MATERIAL_FLAG_SKYBOX) != 0u) {
            return sample_sky_cost_probe(raw_direction, probe);
        }
    }
    let d = normalize(raw_direction);
    // The runtime override replaces sky cubemaps AND authored sky-cloud stages.
    // World geometry is never touched. Restore the OpenJK sky on the next frame
    // by switching this bit off.
    if (ENABLE_SKY_DEBUG && (camera.render_flags.y & 2u) != 0u) {
        if (material_tc_gen() == 4u) { discard; }
        return experimental_star_nest_sky(d);
    }
    if (material_tc_gen() == 4u) {
        // A cloud-layer stage of the sky shader (tcGen sky cloud).
        return sky_cloud_color(input, d);
    }
    if ((material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) {
        // skyParms "-" has no outerbox. OpenJK draws no skybox here, so leave
        // the scene clear color visible (global-fog color when the BSP has one).
        discard;
    }

    return sample_outer_sky(d);
}


// Diagnostic-only line overlay. The pipeline reuses vs_main so procedural
// vertex motion (Snowflow/ocean) stays identical to the filled geometry.
@fragment
// @djk-include diagnostics/wireframe.wgsl#fs_wireframe

// TaystJK DrawSkyBox: the outer box is drawn as six face quads with a one-texture
// program (vk.std_pipeline.skybox_pipeline, TYPE_SINGLE_TEXTURE_FIXED_COLOR)
// instead of choosing the face per pixel on the BSP sky polygons. The renderer
// draws it after the opaque world at far depth, so the depth test leaves only
// the pixels no world surface covered (TaystJK bounds it by clipping the sky
// polygons on the CPU instead). Each face samples only its own image with the
// same coordinates as sample_outer_sky: (p, q) are the sky_uv inputs on that
// face, so the interpolated UV equals the per-pixel projection exactly.
struct SkyBoxOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// JKA-space view direction of face point (p, q) in [-1, 1]^2: the inverse of
// sample_outer_sky, so (p, q) are that face's sky_uv inputs.
// @djk-include geometry/sky.wgsl#sky_box_direction

fn sky_box_vertex(face: u32, vertex_index: u32) -> SkyBoxOut {
    // Two triangles over the face, corners in (p, q) = [-1, 1]^2.
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let pq = corners[vertex_index];
    var out: SkyBoxOut;
    out.clip_position = sky_box_clip(sky_box_direction(face, pq.x, pq.y));
    out.uv = vec2<f32>((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    return out;
}

// TaystJK FillCloudBox + R_InitSkyTexCoords: a cloud-layer stage is drawn on the
// box faces subdivided SKY_SUBDIVISIONS (8) times, never the bottom face, with
// the cloud coordinate computed per grid vertex and the stage's tcMods applied
// per vertex, then shaded like any single-texture stage. Instance = face 0..4.
struct SkyCloudOut {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
};

@vertex fn vs_sky_cloud(@builtin(vertex_index) vertex_index: u32,
    @builtin(instance_index) face: u32) -> SkyCloudOut {
    let corners = array<vec2<u32>, 6>(
        vec2<u32>(0u, 0u), vec2<u32>(1u, 0u), vec2<u32>(1u, 1u),
        vec2<u32>(0u, 0u), vec2<u32>(1u, 1u), vec2<u32>(0u, 1u),
    );
    let cell = vertex_index / 6u;
    let grid = vec2<u32>(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = f32(grid.x) * 0.25 - 1.0;
    let q = f32(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    var out: SkyCloudOut;
    out.clip_position = sky_box_clip(d);
    out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), vec3<f32>(0.0));
    // Per vertex like TaystJK ComputeColors; cloud-box vertices carry no colour,
    // so rgbGen/alphaGen vertex see white and the result is constant per draw.
    out.color = sky_cloud_stage_color(vec4<f32>(1.0));
    return out;
}

@fragment fn fs_sky_cloud(input: SkyCloudOut) -> @location(0) vec4<f32> {
    let base = textureSample(base_texture, base_sampler, input.uv) * input.color;
    if (material_alpha_rejects(base.a)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}

@vertex fn vs_sky_box_rt(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(0u, i); }
@vertex fn vs_sky_box_bk(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(1u, i); }
@vertex fn vs_sky_box_lf(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(2u, i); }
@vertex fn vs_sky_box_ft(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(3u, i); }
@vertex fn vs_sky_box_up(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(4u, i); }
@vertex fn vs_sky_box_dn(@builtin(vertex_index) i: u32) -> SkyBoxOut { return sky_box_vertex(5u, i); }

// sky_uv's edge inset, kept per pixel so the result matches sample_outer_sky.
// tr_sky.cpp draws the outer box with glColor3f(identityLight); pre-compensate the output
// overbright gain. Bit 17: JK2 SDR (encoded-space halve), bit 18: linear halve.
// @djk-include geometry/sky.wgsl#outer_sky_identity_light
// @djk-include geometry/sky.wgsl#sky_box_uv
@fragment fn fs_sky_box_rt(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_rt, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_bk(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_bk, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_lf(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_lf, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_ft(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_ft, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_up(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_up, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_dn(input: SkyBoxOut) -> @location(0) vec4<f32> { return outer_sky_identity_light(textureSample(sky_dn, sky_sampler, sky_box_uv(input.uv))); }

// r_fragmentShaderMode 2: dedicated minimal entry points for ordinary world stages
// (texture x colour source x optional lightmap, alpha test, waves, legacy sRGB
// output). Selected per PSO only while every global feature these entries leave
// out is compiled out (WorldShaderVariantKey::minimal_entry_compatible), so the
// result equals fs_main / fs_main_legacy_fog for those stages. Unlike fs_main the
// vertex stage writes only the interpolants these stages read (TaystJK's
// gen_vert/gen_frag pair passes only what the stage uses), instead of
// VertexOut's twelve. Material checks still go through material_flags(), so the
// per-material override constants fold them exactly as in mode 1.
struct MinimalVertexOut {
    @builtin(position) @invariant clip_position: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) uv: vec2<f32>,
    @location(1) @interpolate(perspective, centroid) lightmap_uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    // xyz: world position (legacy fog, jump shade); w: cached static BSP AO.
    @location(3) world_ao: vec4<f32>,
    @location(5) fog_row: f32,
    // Static BSP AO atlas coordinate (valid when world_ao.w > 2).
    @location(4) static_ao_uv: vec2<f32>,
};

@vertex fn vs_world_minimal(
    input: VertexIn,
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) vertex_index: u32,
) -> MinimalVertexOut {
    var output: MinimalVertexOut;
    let world_position = foliage_wind_position(input.position, material_flags_w(), camera.foliage_wind);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x); }
    if ((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u) {
        output.color.a = world_specular_alpha(world_position, input.normal, camera.camera_pos_time.xyz);
    }
    output.world_ao = vec4<f32>(world_position, input.static_ao);
    output.fog_row = local_fog_row(world_position);
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if (ao_uv.x >= 0.0) {
        output.static_ao_uv = ao_uv;
        output.world_ao.w = 3.0;
    }
    return output;
}

// shade_surface with PBR, POM, planar, detail, classic flags, weather, map light
// simulation, dynamic lights, shadows and surface deformation compiled out.
@fragment fn fs_world_minimal(input: MinimalVertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = vec4<f32>(select(material.color.rgb, vec3<f32>(1.0), encoded_tint), material.color.a);
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * (vec3<f32>(1.0) - input.color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * input.color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = vec4<f32>(stage_color.rgb * input.color.rgb, stage_color.a); }
    let wake_slope = vanilla_wake_slope(input.world_ao.xyz, material_flags_w(), material_flags(), material_tc_gen());
    var source_sample = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, wake_slope));
    // As in shade_surface: lightmap alpha carries sun flux, but an explicit
    // $lightmap stage must blend as an opaque lightmap.
    if ((material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u) { source_sample.a = 1.0; }
    var base: vec4<f32>;
    if (encoded_modulation_stage()) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(source_sample, material.color.rgb, encoded_tint) * stage_color;
    }
    let mask_alpha = select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha)) {
        discard;
    }
    if ((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) {
        let lightmap_color = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
        base = vec4<f32>(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
    }
    if (ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
        base = vec4<f32>(base.rgb * static_ao_visibility(input.world_ao.w, input.static_ao_uv), base.a);
    }
    let result = apply_jump_shade(base, input.world_ao.xyz);
    if (ENABLE_LEGACY_FOG) {
        return legacy_fog_output(result, input.world_ao.xyz, input.clip_position.xy, input.fog_row);
    }
    return legacy_rgb_output(result);
}
