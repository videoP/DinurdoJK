// TaystJK RB_CalcStretchTexCoords: reciprocal waveform scaled about (0.5, 0.5).
// Only evaluated for kind 6 (tcMod stretch).
fn tc_stretch_wave(kind: u32, phase: f32) -> f32 {
    let x = fract(phase);
    if (kind == 0u) { return sin(x * 6.28318530718); }
    if (kind == 1u) { return select(select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if (kind == 2u) { return select(-1.0, 1.0, x < 0.5); }
    if (kind == 3u) { return x; }
    if (kind == 4u) { return 1.0 - x; }
    // Stable noise approximation for GF_NOISE, where the reference uses a LUT.
    let n0 = floor(phase);
    let t = fract(phase);
    let a = fract(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = fract(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return mix(a, b, t*t*(3.0 - 2.0*t));
}

struct Camera {
    view_proj: mat4x4<f32>,
    camera_pos_time: vec4<f32>,
    clip_plane: vec4<f32>,
    render_flags: vec4<u32>,
    camera_forward: vec4<f32>,
    unjittered_view_proj: mat4x4<f32>,
    previous_unjittered_view_proj: mat4x4<f32>,
    jump_shade: vec4<f32>,
    foliage_wind: vec4<f32>,
};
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
struct PlanarReflectionSettings {
    planes: array<vec4<f32>, 4>,
    // xy: main viewport, z: active planar slot count, w: tcGen environment promotion enabled.
    viewport: vec4<f32>,
    // x: 0 normal, 1 candidates, 2 selected plane, 3 texture preview, 4 raw applied sample, 5 binding test.
    debug: vec4<f32>,
};
struct PointLight {
    position_radius: vec4<f32>,
    color_intensity: vec4<f32>,
    emitter: vec4<f32>, // xyz normal/direction; w: -1 segment, 0 point, 1/2 area, 3 spot
    shape: vec4<f32>,   // spot: x inner cone cos, y outer cone cos
    shadow: vec4<f32>,
};
struct ClusterRecord {
    count: u32,
    indices: array<u32, 32>,
};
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
struct PbrSettings {
    // x: PBR companions, y: parallax, z: height scale * 1000,
    // w: bit 0 LDR baked BRDF, bit 1 promoted lightmaps retain UNORM intensity.
    values: vec4<u32>,
    // x: directional baked lighting enabled, y: deluxe specular scale,
    // z: detail distance fade enabled, w: detail fade distance in JKA units.
    deluxe: vec4<f32>,
};
struct StaticLightGridSettings {
    origin_enabled: vec4<f32>,
    inv_size: vec4<f32>,
    bounds: vec4<f32>,
};
struct StaticPbrLighting {
    diffuse_factor: vec3<f32>,
    specular: vec3<f32>,
    ibl_radiance: vec3<f32>,
};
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
struct SurfaceFogSettings {
    color_depth: vec4<f32>,
    flags: vec4<f32>, // global, color override, Legacy2 in-stage safe, Legacy1 post eligible
};
struct LocalFogVolume {
    mins: vec4<f32>,
    maxs: vec4<f32>,
    color_depth: vec4<f32>,
};
struct LegacyFogControl {
    values: vec4<f32>, // enabled, strength/scale, map has authored fog, r_drawfog mode
    local_fog_count: vec4<u32>,
    local_fogs: array<LocalFogVolume, 16>,
};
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
override ENABLE_CLUSTERED_LITE_DLIGHTS: bool = false;
override ENABLE_AREA_LIGHTS: bool = false;
override ENABLE_VOXEL_GI: bool = false;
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
fn material_flags() -> u32 {
    return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}
fn material_flags_w() -> u32 {
    return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}
fn material_tc_gen() -> u32 {
    if (MATERIAL_KEY_TC_GEN != 4294967295u) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}
fn material_alpha_rejects(alpha: f32) -> bool {
    let cutoff = material.params.x;
    if (MATERIAL_KEY_ALPHA_FUNC == 1u) {
        return false;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 2u) {
        return alpha < cutoff;
    }
    if (MATERIAL_KEY_ALPHA_FUNC == 3u) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var base_texture: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(1) @binding(34) var baked_local_texture: texture_2d_array<f32>;
// Composed static-sun shadow amount for r_staticWorldCsm (lightmap_sun.wgsl).
@group(1) @binding(35) var static_sun_aux: texture_2d<f32>;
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
@group(2) @binding(16) var<storage, read> legacy_dlight_surface_masks: array<u32>;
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

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) lightmap_uv: vec2<f32>,
    @location(5) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @location(4) static_ao: f32,
};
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
    @location(7) shell_coverage: f32,
    @location(8) pbr_lightgrid_direction: vec4<f32>,
    @location(9) pbr_lightgrid_lighting: vec4<f32>,
    @location(10) vertex_dlight: vec3<f32>,
    @location(11) @interpolate(flat) legacy_dlight_bits: u32,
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
    @location(7) shell_coverage: f32,
    @location(8) @interpolate(perspective, centroid) lightmap_uv: vec2<f32>,
};


// Waveform generators (rgbGen wave / alphaGen wave). Same functions as id Tech 3's
// tables: value = base + func(phase + time * frequency) * amplitude.
fn wave_noise(t: f32) -> f32 {
    let i = floor(t);
    let u = fract(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = fract(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = fract(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return mix(a, b, s);
}

fn wave_value(func: u32, p: vec4<f32>, time: f32) -> f32 {
    let x = fract(p.z + time * p.w);
    var v = 0.0;
    if (func == 0u) {
        v = sin(x * 6.28318530718);
    } else if (func == 1u) {
        v = select(select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if (func == 2u) {
        v = select(-1.0, 1.0, x < 0.5);
    } else if (func == 3u) {
        v = x;
    } else if (func == 4u) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}
// jk2mv/OpenJK RB_CalcWaveColor: non-noise waves are scaled by tr.identityLight
// before the 0..1 clamp (render_flags.y bits 17/18 = overbright output on).
fn rgb_wave_glow(func: u32, p: vec4<f32>, time: f32) -> f32 {
    var v = wave_value(func, p, time);
    if (func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}
// Bit 19: JK2 encoded color. The glow byte multiplies the encoded texel, so
// with sRGB-decoded textures the equivalent linear multiplier is decode(glow).
fn jk2_encoded_wave() -> bool {
    return (camera.render_flags.y & 524288u) != 0u;
}
fn rgb_wave_color(func: u32, p: vec4<f32>, time: f32) -> f32 {
    let g = rgb_wave_glow(func, p, time);
    if (jk2_encoded_wave()) {
        return select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}


// JaPro: subtract the remap offset, then apply a positive clampTime.
// vector_t.w is reserved for the limit; zero leaves the clock unbounded.
fn shader_stage_time() -> f32 {
    let elapsed = camera.camera_pos_time.w - material.params.w;
    return select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}

fn apply_wave_gens(color: vec4<f32>) -> vec4<f32> {
    var out = color;
    let time = shader_stage_time();
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        out = vec4<f32>(vec3<f32>(g), out.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return out;
}

// Stage tcMods (scroll/scale/rotate/transform/turb) applied to base coordinates.
// Shared by the per-vertex generated_uv and the per-pixel sky cloud layer.
// `world_pos` is the vertex position in this renderer's [x, z, -y] render
// space (JKA [x, y, z]); it only matters for tcMod turb (kind 5), which
// OpenJK's RB_CalcTurbulentTexCoords drives from (JKA x + JKA z) for S and
// JKA y for T, scaled by 1/128 * 0.125, NOT from the surface's own UV -
// using UV there aliases badly on any surface that tiles many times.
fn apply_tc_mods(base_uv: vec2<f32>, world_pos: vec3<f32>) -> vec2<f32> {
    var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= material.header.y) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            // TaystJK RB_CalcScrollTexCoords wraps the offset before later tcMods.
            // This matters when rotate follows scroll: a whole-texture offset
            // cannot be discarded after the rotation.
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if (kind == 2u) {
            uv = uv * a.yz;
        }
        if (kind == 3u) {
            // TaystJK RB_CalcRotateTexCoords negates degrees-per-second.
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        }
        if (kind == 4u) {
            uv = vec2<f32>(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if (kind == 6u) {
            let value = a.y + a.z * tc_stretch_wave(u32(b.y + 0.5), select(a.w + time*b.x, (time+a.w)*b.x, u32(b.y + 0.5) == 5u));
            if (abs(value) > 1.0e-6) {
                uv = (uv - vec2<f32>(0.5)) / value + vec2<f32>(0.5);
            }
        }
        if (kind == 5u) {
            let now = a.w + time * b.x;
            let wave = vec2<f32>(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}

fn generated_uv(input: VertexIn) -> vec2<f32> {
    var uv = input.uv;
    if (material_tc_gen() == 1u) {
        uv = input.lightmap_uv;
    }
    if (material_tc_gen() == 2u) {
        uv = vec2<f32>(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if (material_tc_gen() == 3u) {
        // Q3/JKA sphere-style environment mapping: view direction reflected by
        // the surface normal. Coordinates are in this renderer's transformed
        // [x,z,-y] space, so use render-space Y/Z for the two lookup axes.
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        // OpenJK computes s from JKA Y and t from JKA Z. The renderer uses
        // [x,z,-y], therefore JKA Y = -render Z and JKA Z = render Y.
        uv = vec2<f32>(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}

struct VertexLightgridSample {
    direction: vec4<f32>,
    lighting: vec4<f32>,
};

// Match JKSunny's R_SetupEntityLightingGrid: lightmapped surfaces outside
// the grid still use its boundary samples instead of losing all PBR response.
fn pbr_lightgrid_uvw(position: vec3<f32>, origin: vec3<f32>, inverse_size: vec3<f32>, bounds: vec3<f32>) -> vec3<f32> {
    let grid = clamp((position - origin) * inverse_size, vec3<f32>(0.0), max(bounds - vec3<f32>(1.0), vec3<f32>(0.0)));
    return (grid + vec3<f32>(0.5)) / max(bounds, vec3<f32>(1.0));
}

// R_LightDirForPoint falls back to the surface normal for a lightgrid
// direction behind the face. This is the baked-light approximation, not
// an extra light or a change to authored deluxemaps.
fn pbr_lightgrid_direction(encoded: vec3<f32>, geometric_normal: vec3<f32>) -> vec3<f32> {
    let direction = encoded * 2.0 - vec3<f32>(1.0);
    if (dot(direction, direction) > 1e-5) {
        let normalized = normalize(direction);
        if (dot(normalized, geometric_normal) > 0.2) { return normalized; }
    }
    return geometric_normal;
}

fn sample_vertex_static_lightgrid(world_position: vec3<f32>, geometric_normal: vec3<f32>) -> VertexLightgridSample {
    var result: VertexLightgridSample;
    result.direction = vec4<f32>(0.0);
    result.lighting = vec4<f32>(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if (!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map) {
        return result;
    }
    let jka_position = vec3<f32>(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = textureSampleLevel(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
    if (sampled.a > 0.0) {
        // Rend2 R_LightDirForPoint uses the geometric-normal fallback at each
        // BSP vertex, NOT independently for every fragment. Interpolate those
        // resolved vectors across the surface before the normal-map BRDF.
        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = vec4<f32>(direction, 1.0);
    }
    return result;
}

fn q3map_effective_distance(light: PointLight, distance_to_light: f32) -> f32 {
    let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}

fn q3map_surface_angle(light: PointLight, ndotl: f32) -> f32 {
    if (light.shadow.y <= 0.5) {
        return ndotl;
    }
    // Source-map q3map point metadata is packed into negative emitter.w:
    // -1 = no angle attenuation, -2 = ordinary Lambert, <-2 = _anglescale.
    if (light.emitter.w > -1.5) {
        return 1.0;
    }
    var angle = ndotl;
    if (light.emitter.w < -2.0001) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}

fn local_light_attenuation(light: PointLight, distance_to_light: f32) -> f32 {
    // Runtime/FX lights keep the engine's existing smooth finite-radius response.
    // Source-map q3map lights use q3map_light_scalar() instead.
    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {
        // UE DynamicLightingCommon.ush, RadialAttenuation.
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}

fn q3map_light_scalar(light: PointLight, distance_to_light: f32, surface_angle: f32) -> f32 {
    // color_intensity.a stores q3map photons / 255, so this returns exactly the
    // normalized lightmap-space scalar before authored light color is applied.
    let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if (light.shadow.y > 1.5) {
        // Quake3/JKA default: photons / distance^2 * angle. The radius is only
        // the q3map envelope used by clustering/culling and never softens falloff.
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if (light.shadow.y > 0.5) {
        // q3map2 linear: max(0, angle*photons*linearScale - distance*fade).
        // scene.rs stores radius = photons*linearScale/fade, so fade can be
        // eliminated algebraically. Unlike a normal edge fade, the distance term
        // is NOT multiplied by angle; this also keeps _anglescale behavior exact.
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}

fn q3map_fast_contribution_visible(light_scalar: f32) -> bool {
    // The reference compile uses -fast. q3map2 rejects scalar contributions <=
    // falloffTolerance (default 1) before light color is applied. The scalar here
    // is normalized from q3map's 0..255 lightmap accumulation domain.
    return light_scalar > (1.0 / 255.0);
}

fn local_light_surface_scale(light: PointLight) -> f32 {
    if (light.shadow.y < 0.0) {
        return 0.318309886; // Unreal's Diffuse_Lambert, 1 / PI.
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
}

fn transient_vertex_dlight(world_position: vec3<f32>, world_normal: vec3<f32>) -> vec3<f32> {
    if (!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = vec3<f32>(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if (light.shadow.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if (emission_visibility <= 0.0) { continue; }
        if (light.shadow.y < 0.0) {
            result += light.color_intensity.rgb * light.color_intensity.a
                * local_light_attenuation(light, distance_to_light) * ndotl * local_light_surface_scale(light);
            continue;
        }
        let falloff = max(1.0 - distance_to_light / radius, 0.0);
        result += light.color_intensity.rgb * light.color_intensity.a
            * (falloff * falloff) * ndotl * emission_visibility * 2.20;
    }
    return result;
}

// header.w bit 19: static world additive stages with no lightmap receiver.
// The map uploader stores authored BSP vertex RGB as one exact 24-bit integer
// in otherwise-unused lightmap_uv.x. Decode BEFORE interpolation: doing this
// in the fragment shader would interpolate the packed integer incorrectly.
// The sky compute updates vertex RGB only on bake changes. At fullbright/off,
// updated RGB == authored RGB and the recovered gain is exactly neutral.
fn baked_additive_vertex_gain(color: vec4<f32>, packed_rgb: f32) -> vec4<f32> {
    let packed = u32(round(packed_rgb));
    let authored = vec3<f32>(f32((packed >> 16u) & 255u),
        f32((packed >> 8u) & 255u), f32(packed & 255u)) / 255.0;
    // Baked sky gain can exceed 1.0 (up to 4x). Amplifying each additive
    // layer overexposes multi-stage effects such as this waterfall to white.
    // Additive overlays may lose sky light, but must never become brighter
    // than their original authored stage color. Preserve authored RGB/alpha.
    let gain = color.rgb / max(authored, vec3<f32>(1.0 / 255.0));
    return vec4<f32>(clamp(gain, vec3<f32>(0.0), vec3<f32>(1.0)), color.a);
}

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
    output.shell_coverage = deformation.w;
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
fn autosprite_input(original: VertexIn) -> VertexIn {
    var input = original;
    if (original.normal.z == -1337.0) {
        let right = normalize(vec3<f32>(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(vec3<f32>(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        input.position = original.position + right * original.normal.x + up * original.normal.y;
        input.normal = -normalize(camera.camera_forward.xyz);
    }
    return input;
}

fn billboard_oct_decode(e: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
    if (n.z < 0.0) {
        n.x = (1.0 - abs(e.y)) * select(-1.0, 1.0, e.x >= 0.0);
        n.y = (1.0 - abs(e.x)) * select(-1.0, 1.0, e.y >= 0.0);
    }
    return normalize(n);
}

fn autosprite2_input(original: VertexIn) -> VertexIn {
    var input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    // Lightmapped quads preserve their actual UVs: the long axis is oct-packed
    // into normal.xy and signed half-width into normal.z + 8192.
    if (!prepared && original.normal.z > 2048.0) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if (prepared) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if (length_sq > 0.000001) {
            input.position = original.position + minor * (half_width * inverseSqrt(length_sq));
            input.normal = normalize(cross(major, minor));
        } else {
            input.normal = normalize(major);
        }
    }
    return input;
}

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
fn moved_shader_input(original: VertexIn) -> VertexIn {
    var input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    input.position += material.deform_move_vector.xyz * scale;
    return input;
}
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

@vertex fn vs_main(input: VertexIn, @builtin(instance_index) instance_index: u32) -> VertexOut {
    return world_vertex(input, instance_index, 0xffffffffu);
}

@vertex fn vs_main_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    return world_vertex(input, instance_index, legacy_dlight_surface_id);
}

// OpenJK does not rasterize the authored sky brush at its literal world-space
// depth. The brush polygons only determine which angular part of the sky is
// visible; the generated outer sky is placed at zFar. Keep the original X/Y/W
// projection here so the BSP polygon remains the visibility mask, but force the
// reversed-Z depth to 0 (the camera far plane). This prevents distanceCull from
// clipping distant sky brushes while leaving ordinary world geometry unchanged.
fn sky_vertex(input: VertexIn, instance_index: u32, legacy_dlight_surface_id: u32) -> VertexOut {
    var output = world_vertex(input, instance_index, legacy_dlight_surface_id);
    output.clip_position.z = 0.0;
    return output;
}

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

fn geometric_frame(input: VertexOut) -> mat3x3<f32> {
    let geometric = normalize(input.world_normal);
    var helper = vec3<f32>(0.0, 0.0, 1.0);
    if (abs(geometric.z) > 0.9) {
        helper = vec3<f32>(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return mat3x3<f32>(tangent, bitangent, geometric);
}

fn cotangent_frame(input: VertexOut) -> mat3x3<f32> {
    let geometric = normalize(input.world_normal);
    let dp1 = dpdx(input.world_position);
    let dp2 = dpdy(input.world_position);
    let duv1 = dpdx(input.uv);
    let duv2 = dpdy(input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    if (abs(determinant) < 1e-8) {
        return geometric_frame(input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return mat3x3<f32>(tangent, bitangent, geometric);
}

fn companion_sample_height(uv: vec2<f32>, uv_dx: vec2<f32>, uv_dy: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) {
        if (POM_MIP_AWARE) {
            return textureSampleGrad(height_texture, pbr_sampler, uv, uv_dx, uv_dy);
        }
        return textureSampleLevel(height_texture, pbr_sampler, uv, 0.0);
    }
    if (POM_MIP_AWARE) {
        return textureSampleGrad(height_texture, base_sampler, uv, uv_dx, uv_dy);
    }
    return textureSampleLevel(height_texture, base_sampler, uv, 0.0);
}

fn companion_sample_normal(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) {
        return textureSample(normal_texture, pbr_sampler, uv);
    }
    return textureSample(normal_texture, base_sampler, uv);
}

fn parallax_uv(input: VertexOut, shared_frame: mat3x3<f32>) -> vec2<f32> {
    if (!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u) {
        return input.uv;
    }
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - input.world_position);
    let view_ts = vec3<f32>(
        dot(view_world, frame[0]),
        dot(view_world, frame[1]),
        dot(view_world, frame[2])
    );
    if (view_ts.z <= 0.05) {
        return input.uv;
    }

    let renderer_height_scale = max(f32(pbr_settings.values.z) * 0.001, 0.001);
    let height_scale = select(renderer_height_scale, material.params.y, material.params.y > 0.0);
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = u32(round(mix(8.0, 24.0, grazing)));
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    if (POM_ADAPTIVE_STEPS) {
        // Estimate how much the full parallax ray can move in screen pixels.
        // Sub-pixel displacement is invisible, while larger displacement earns
        // progressively more layers up to the original angle-driven budget.
        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if (displacement_pixels < 0.35) {
            return input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, u32(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / f32(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / f32(safe_layer_count);

    var uv = input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - select(first_height_sample.r, first_height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
    var previous_sampled_depth = sampled_depth;
    var i = 0u;
    loop {
        if (i >= layer_count || current_layer_depth >= sampled_depth) {
            break;
        }
        previous_uv = uv;
        previous_sampled_depth = sampled_depth;
        uv -= uv_step;
        current_layer_depth += layer_depth;
        let height_sample = companion_sample_height(uv, uv_dx, uv_dy);
        sampled_depth = 1.0 - select(height_sample.r, height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
        i += 1u;
    }

    // Linear refinement between the last two layer intersections removes most
    // of the visible stepping without a second expensive search loop.
    let after = sampled_depth - current_layer_depth;
    let before = previous_sampled_depth - (current_layer_depth - layer_depth);
    let denominator = after - before;
    var weight = 0.5;
    if (abs(denominator) >= 1e-5) {
        weight = clamp(after / denominator, 0.0, 1.0);
    }
    return mix(uv, previous_uv, weight);
}

fn cotangent_normal(input: VertexOut, uv: vec2<f32>, shared_frame: mat3x3<f32>) -> vec3<f32> {
    let geometric = normalize(input.world_normal);
    if (!ENABLE_PBR || (material_flags() & MATERIAL_FLAG_NORMAL_MAP) == 0u) {
        return geometric;
    }
    var map_normal = companion_sample_normal(uv).xyz * 2.0 - vec3<f32>(1.0);
    map_normal = normalize(vec3<f32>(
        map_normal.x * material.pbr_params0.x,
        map_normal.y * material.pbr_params0.y,
        map_normal.z
    ));
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(input);
    }
    return normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
}

fn sample_shadow_map_bevy_hardware(light_local: vec2<f32>, depth: f32, cascade: i32) -> f32 {
    return textureSampleCompareLevel(
        shadow_texture,
        shadow_sampler,
        light_local,
        cascade,
        depth
    );
}

// Faithful Bevy 0.19.1 Castano '13 directional-shadow filter from
// bevy_pbr/src/render/shadow_sampling.wgsl.
fn sample_shadow_map_bevy_castano(light_local: vec2<f32>, depth: f32, cascade: i32) -> f32 {
    let shadow_map_size = vec2<f32>(textureDimensions(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + vec2<f32>(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}

fn sample_cascade_shadow_legacy(world_position: vec3<f32>, normal: vec3<f32>, cascade: i32) -> f32 {
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4<f32>(world_position, 1.0);
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (var y: i32 = -1; y <= 1; y += 1) {
        for (var x: i32 = -1; x <= 1; x += 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            visibility += textureSampleCompare(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}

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
    // See bsp.wgsl: only X/Y bound the sky map; encoded sky depth is valid for any Z.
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

fn cluster_for_fragment(input: VertexOut) -> ClusterRecord {
    let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(u32(input.clip_position.x / f32(width) * f32(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(u32(input.clip_position.y / f32(height) * f32(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(u32(z_fraction * f32(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}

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
fn local_light_shadow_visibility(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> f32 {
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
// Cheap conservative test reused by the receiver early-out. It cannot
// reject a sample unless the existing face/octant metadata already says
// that no moving caster can affect that lamp-to-receiver direction.
fn baked_local_moving_maybe(light: PointLight, position: vec3<f32>) -> bool {
    if !ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5 { return false; }
    if light.shape.x < 0.0 {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=select(1u,0u,d.x>=0.0);
        if a.y>a.x && a.y>=a.z { face=select(3u,2u,d.y>=0.0); }
        if a.z>a.x && a.z>a.y { face=select(5u,4u,d.z>=0.0); }
        let packed = u32(-light.shape.x - 1.0);
        if (packed & (1u << face)) == 0u { return false; }
        // AABB-conservative moving-caster octants, generated only by A/B
        // variant B. A ray cannot be occluded by geometry in another octant.
        // Mask zero is the legacy unfiltered path, so old saves/variants match.
        let octants = (packed >> 6u) & 255u;
        if octants != 0u {
            let octant = select(0u, 1u, d.x >= 0.0)
                | select(0u, 2u, d.y >= 0.0)
                | select(0u, 4u, d.z >= 0.0);
            if (octants & (1u << octant)) == 0u { return false; }
        }
    }
    return true;
}
fn baked_local_moving_visibility(light: PointLight, position: vec3<f32>, normal: vec3<f32>) -> f32 {
    if !baked_local_moving_maybe(light,position) { return 1.0; }
    var moving=light;
    let cubes=textureNumLayers(local_shadow_texture);
    if cubes < 16u { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}


struct RasterGlassTriangle {
    a: vec4<f32>, b: vec4<f32>, c: vec4<f32>,
    color_a: vec4<f32>, color_b: vec4<f32>, color_c: vec4<f32>,
};
struct RasterGlassSlot {
    header: vec4<u32>,
    triangles: array<RasterGlassTriangle, 64>,
};
@group(2) @binding(17) var<storage, read> raster_glass_slots: array<RasterGlassSlot>;

fn raster_glass_throughput(light: PointLight, receiver: vec3<f32>) -> vec3<f32> {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return vec3<f32>(1.0);
    }
    let slot_index = u32(light.shadow.x - 1.0);
    if (slot_index >= arrayLength(&raster_glass_slots)) { return vec3<f32>(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if (count == 0u) { return vec3<f32>(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if (distance < 0.5 || distance > light.position_radius.w) { return vec3<f32>(1.0); }
    let direction = ray / distance;
    var throughput = vec3<f32>(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if (abs(determinant) <= 0.0000001) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if (u < 0.00001 || u > 0.99999) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if (v < 0.00001 || u + v > 0.99999) { continue; }
        let hit = dot(e2, q) * inv;
        // This is the essential depth test: a pane behind the receiver
        // never casts colored light onto a surface in front of it.
        if (hit < 0.25 || hit > distance - 0.25) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, vec3<f32>(0.0), vec3<f32>(1.0));
        if (all(throughput < vec3<f32>(0.001))) { return vec3<f32>(0.0); }
    }
    return throughput;
}

// Directional thin-glass transmission. Uses the same per-triangle linear RGB
// throughput as local lights, but the segment extends toward shaderSun rather
// than a finite point emitter. Opaque cascade visibility is always applied first.
fn raster_sun_glass_throughput(receiver: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u) { return vec3<f32>(1.0); }
    // Empty and overflow-disabled tables take one read instead of probing eight slots.
    if (arrayLength(&raster_glass_slots) <= 8u || raster_glass_slots[8u].header.x == 0u) {
        return vec3<f32>(1.0);
    }
    let toward_sun = -shadow_settings.light_direction_enabled.xyz;
    let len_sq = dot(toward_sun, toward_sun);
    if (len_sq < 1.0e-8) { return vec3<f32>(1.0); }
    let direction = toward_sun * inverseSqrt(len_sq);
    let safe_normal = normal * inverseSqrt(max(dot(normal, normal), 1.0e-12));
    let oriented = select(-safe_normal, safe_normal, dot(safe_normal, direction) >= 0.0);
    let origin = receiver + oriented * 0.5;
    var transmission = vec3<f32>(1.0);
    // Sun casters live in reserved slots after the local-light cubemaps.
    for (var slot = 8u; slot < 16u; slot += 1u) {
        if (slot >= arrayLength(&raster_glass_slots)) { break; }
        let count = min(raster_glass_slots[slot].header.x, 64u);
        if (count == 0u) { continue; }
        // Conservative ray-vs-slot sphere check, avoiding up to 64 triangle
        // tests for almost every sunlit fragment outside this glass patch.
        let bounds = raster_glass_slots[slot].triangles[0];
        let center = vec3<f32>(bounds.a.w, bounds.b.w, bounds.c.w);
        let offset = center - origin;
        let projected = dot(offset, direction);
        let radius = bounds.color_a.w;
        if (projected < -radius || dot(offset, offset) - projected * projected > radius * radius) { continue; }
        for (var i = 0u; i < count; i += 1u) {
            let tri = raster_glass_slots[slot].triangles[i];
            let e1 = tri.b.xyz - tri.a.xyz;
            let e2 = tri.c.xyz - tri.a.xyz;
            let p = cross(direction, e2);
            let determinant = dot(e1, p);
            if (abs(determinant) < 1e-7) { continue; }
            let inv = 1.0 / determinant;
            let t = origin - tri.a.xyz;
            let u = dot(t, p) * inv;
            if (u < -1e-5 || u > 1.00001) { continue; }
            let q = cross(t, e1);
            let v = dot(direction, q) * inv;
            if (v < -1e-5 || u + v > 1.00001) { continue; }
            // Only panes sunward of this receiver filter it. A pane behind the
            // receiving surface must not stain the ground in front of it.
            let hit = dot(e2, q) * inv;
            if (hit < 0.25) { continue; }
            let rgb = tri.color_a.rgb * (1.0 - u - v)
                    + tri.color_b.rgb * u + tri.color_c.rgb * v;
            transmission *= clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
            if (all(transmission < vec3<f32>(0.001))) { return vec3<f32>(0.0); }
        }
    }
    return transmission;
}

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

fn local_light_shadow_rgb(light: PointLight, world_position: vec3<f32>, receiver_normal: vec3<f32>) -> vec3<f32> {
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if (opaque_visibility <= 0.0) { return vec3<f32>(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(vec3<f32>(1.0), vec3<f32>(1.0, 0.05, 0.8),
            any(transmission < vec3<f32>(0.995))) * opaque_visibility;
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return (vec3<f32>(1.0) - transmission) * opaque_visibility;
    }
    return vec3<f32>(opaque_visibility) * transmission;
}

fn emitter_visibility(light: PointLight, direction_to_light: vec3<f32>) -> f32 {
    // Runtime spot/projected light. direction_to_light points receiver->source,
    // so -direction_to_light is the emitted ray direction source->receiver.
    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}

fn direct_light_source_enabled(light: PointLight) -> bool {
    if light.shape.w < -0.5 {return false;}
    if light.shape.w > 0.5 { return true; }
    let is_area_light = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
    if (is_area_light) {
        return ENABLE_AREA_LIGHTS;
    }
    if (ENABLE_POINT_LIGHTS) {
        // Source-map lights use Forward+ even when runtime dlights use Legacy/Vertex.
        // Keep transient lights exclusively on those cheaper paths to avoid doubling.
        if (ENABLE_MAP_LIGHT_SIMULATION
            && (ENABLE_LEGACY_DLIGHTS || ENABLE_VERTEX_DLIGHTS)
            && light.shadow.w >= 0.5) {
            return false;
        }
        return true;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS) {
        return light.shadow.w >= 0.5;
    }
    return false;
}

struct LegacyDynamicLighting { diffuse_factor: vec3<f32>, wet_specular: vec3<f32>, };


fn dynamic_light_debug_enabled() -> bool {
    // feature_flags.z low byte is the normal point-light/cluster mode. Bit 8 is
    // a session-only receiver diagnostic flag so the uniform ABI stays stable.
    // Callers test ENABLE_DYNAMIC_LIGHT_DEBUG first so the branch folds away.
    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}

fn runtime_dynamic_light_debug(input: VertexOut) -> vec3<f32> {
    if (camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }

    // Runtime/transient Vertex lighting is already accumulated in the vertex
    // output. Legacy runtime lights are drawn by their late additive pass. In
    // both modes we can still inspect shader-promoted area emitters through the
    // clustered list, because those are static geometry sources rather than
    // RE_AddLightToScene-style transient lights.
    var result = vec3<f32>(0.0);
    if (ENABLE_VERTEX_DLIGHTS) {
        result += input.vertex_dlight;
    }

    let cluster_sources = ENABLE_AREA_LIGHTS
        || (!ENABLE_VERTEX_DLIGHTS && !ENABLE_LEGACY_DLIGHTS
            && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS));
    if (!cluster_sources) {
        return result;
    }

    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let is_area = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
        // Debug means "show the active direct-local light result", not only
        // transient FX. In Vertex/Legacy modes runtime dlights are already
        // supplied by their mode-specific path, so the clustered side contributes
        // only active area emitters (authored q3map or shader-promoted). In
        // Clustered/Forward+/RT the GPU list already contains exactly the source
        // classes enabled by the current settings.
        let debug_source = select(true, is_area, ENABLE_VERTEX_DLIGHTS || ENABLE_LEGACY_DLIGHTS);
        if (!debug_source || !direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) {
            continue;
        }
        let emission = emitter_visibility(light, light_direction);
        if (emission <= 0.0) {
            continue;
        }
        let shadow = local_light_shadow_rgb(light, input.world_position, normal);
        let attenuation = local_light_attenuation(light, distance_to_light);
        result += light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission
            * shadow
            * ndotl
            * local_light_surface_scale(light);
    }
    return result;
}
fn legacy_dynamic_light(input: VertexOut) -> LegacyDynamicLighting {
    var result: LegacyDynamicLighting;
    result.diffuse_factor = vec3<f32>(0.0);
    result.wet_specular = vec3<f32>(0.0);
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    if (transient_count == 0u) { return result; }

    // OpenJK prunes runtime dlights at BSP-surface granularity before the
    // expensive projected-light work. Surface identity arrives as a normal flat
    // vertex attribute so this remains portable on backends without WGSL
    // primitive_index support. Unknown/procedural geometry keeps the conservative
    // all-lights fallback.
    // The authored-surface mask was fetched in the vertex stage and arrives
    // flat, so unlit surfaces avoid a storage-buffer read in every fragment.
    let dlight_bits = input.legacy_dlight_bits;
    if (dlight_bits == 0u) { return result; }

    // Preserve the existing Legacy/JKA projected-light response exactly. The
    // surface mask only removes lights that OpenJK-style coarse culling proved
    // cannot touch this surface; it does not change the per-triangle light math.
    let dp_x = dpdx(input.world_position);
    let dp_y = dpdy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) { return result; }
    var plane_normal = plane_cross * inverseSqrt(plane_len_sq);
    if (dot(plane_normal, input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) { continue; }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) { continue; }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let delta = light.position_radius.xyz - input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(delta);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(input.world_normal), delta / distance), 0.0);
                result.diffuse_factor += light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, delta);
        if (plane_distance <= 0.0 || plane_distance >= radius) { continue; }

        let projected_radius_sq = max(radius_sq - plane_distance * plane_distance, 1.0e-4);
        let planar_distance_sq = max(dot(delta, delta) - plane_distance * plane_distance, 0.0);
        let radial_sq = planar_distance_sq / projected_radius_sq;
        if (radial_sq >= 1.0) { continue; }
        let x = 1.0 - radial_sq;
        let blob = x * x * (3.0 - 2.0 * x);
        let plane_modulate = max(1.0 - (plane_distance * plane_distance) / radius_sq, 0.0);
        let distance_to_light = length(delta);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, delta / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        result.diffuse_factor += light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * blob
            * emission_visibility
            * 0.225;
    }
    return result;
}

// OpenJK ProjectDlightTexture2 projects a small radial dlight image onto the
// receiving triangle after the normal material stages. DinurdoJK keeps the
// same operation in a dedicated depth-equal pass, but evaluates the projection
// directly instead of re-running the entire material shader twice.
//
// This is the exact procedural fallback generated by OpenJK's
// R_CreateDlightImage when gfx/2d/dlight is unavailable: a 16x16 centered
// inverse-square blob, sampled with the same clamp + linear-filter semantics.
fn openjk_dlight_fallback_texel(coord: vec2<i32>) -> f32 {
    let x = f32(clamp(coord.x, 0, 15));
    let y = f32(clamp(coord.y, 0, 15));
    let dx = 7.5 - x;
    let dy = 7.5 - y;
    let distance_sq = max(dx * dx + dy * dy, 1.0e-6);
    var value = 4000.0 / distance_sq;
    if (value > 255.0) {
        value = 255.0;
    } else if (value < 75.0) {
        value = 0.0;
    }
    return value * (1.0 / 255.0);
}

fn sample_openjk_dlight_fallback(uv: vec2<f32>) -> f32 {
    let clamped_uv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    // OpenGL/WebGPU normalized linear sampling addresses texel centers at
    // (n + 0.5) / size. Reconstruct that filtering explicitly so this helper
    // does not require another sampled-texture binding in the hot world layout.
    let texel = clamped_uv * 16.0 - vec2<f32>(0.5);
    let base = vec2<i32>(i32(floor(texel.x)), i32(floor(texel.y)));
    let frac_part = fract(texel);
    let a = openjk_dlight_fallback_texel(base);
    let b = openjk_dlight_fallback_texel(base + vec2<i32>(1, 0));
    let c = openjk_dlight_fallback_texel(base + vec2<i32>(0, 1));
    let d = openjk_dlight_fallback_texel(base + vec2<i32>(1, 1));
    return mix(mix(a, b, frac_part.x), mix(c, d, frac_part.x), frac_part.y);
}

fn openjk_projected_dlight_contribution(input: VertexOut) -> vec3<f32> {
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = input.legacy_dlight_bits;
    if (transient_count == 0u || dlight_bits == 0u) {
        return vec3<f32>(0.0);
    }

    // ProjectDlightTexture2 derives a plane per triangle, rejects back-facing
    // triangles, and projects the radial dlight image into that plane. Fragment
    // derivatives recover the same constant triangle plane without rebuilding
    // the authored material shader.
    let dp_x = dpdx(input.world_position);
    let dp_y = dpdy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) {
        return vec3<f32>(0.0);
    }
    var plane_normal = plane_cross * inverseSqrt(plane_len_sq);
    if (dot(plane_normal, input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    // ProjectDlightTexture2 modulates its projected blob by the usable diffuse
    // stage when one is present. DinurdoJK's isolated pass is already issued
    // from the opaque receiver batch, so binding 0 is that stage's image and
    // input.uv carries the stage's generated/authored coordinates.
    let diffuse = base_texel_linear(textureSample(base_texture, base_sampler, input.uv)).rgb;
    var contribution = vec3<f32>(0.0);

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) {
            continue;
        }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) {
            continue;
        }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let to_light = light.position_radius.xyz - input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(to_light);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(input.world_normal), to_light / distance), 0.0);
                contribution += diffuse * light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, to_light);
        // OpenJK rejects backfaces and triangles whose plane is outside radius.
        if (plane_distance <= 0.0 || plane_distance >= radius) {
            continue;
        }

        let projected_radius_sq = radius_sq - plane_distance * plane_distance;
        if (projected_radius_sq <= 1.0e-6) {
            continue;
        }
        let planar = to_light - plane_normal * plane_distance;
        let planar_distance = length(planar);
        let projected_radius = sqrt(projected_radius_sq);
        if (planar_distance >= projected_radius) {
            continue;
        }

        // ProjectDlightTexture2 uses fac = 0.5 / projected_radius and centers
        // the dlight texture at (0.5, 0.5). The fallback image is radial, so its
        // orientation in the triangle plane is immaterial; only radius matters.
        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            vec2<f32>(0.5 + projected_texel_radius, 0.5)
        );
        if (dlight_image <= 0.0) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        // Preserve DinurdoJK's existing Legacy source-strength calibration while
        // replacing only the expensive full-material subtraction. The spatial
        // projection and triangle-plane attenuation above are OpenJK's.
        contribution += diffuse
            * light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * dlight_image
            * emission_visibility
            * 0.225;
    }
    return contribution;
}

fn clustered_dynamic_light_legacy(input: VertexOut, weather: WeatherSurfaceResponse) -> LegacyDynamicLighting {
    var result: LegacyDynamicLighting;
    result.diffuse_factor = vec3<f32>(0.0);
    result.wet_specular = vec3<f32>(0.0);
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }
    if baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001)) { return result; }
    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - input.world_position);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let already_baked=local_light_already_baked(light,input);
        if already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001)) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
        var energy = vec3<f32>(0.0);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += energy;
        } else {
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += select(energy * ndotl * local_light_surface_scale(light),vec3(0.0),already_baked);
        }
        if (ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0) {
            result.wet_specular += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
    }
    return result;
}

fn distribution_ggx(n: vec3<f32>, h: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let ndoth = max(dot(n, h), 0.0);
    let ndoth2 = ndoth * ndoth;
    let denominator = ndoth2 * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265359 * denominator * denominator, 1e-5);
}

fn geometry_schlick_ggx(ndotv: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndotv / max(ndotv * (1.0 - k) + k, 1e-5);
}

fn geometry_smith(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32) -> f32 {
    return geometry_schlick_ggx(max(dot(n, v), 0.0), roughness)
        * geometry_schlick_ggx(max(dot(n, l), 0.0), roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    // x^5 as a multiply chain: x is clamped to [0, 1], so this is exact and
    // avoids the log2/exp2 pair a general pow() lowers to.
    let x = clamp(1.0 - cos_theta, 0.0, 1.0);
    let x2 = x * x;
    return f0 + (vec3<f32>(1.0) - f0) * (x2 * x2 * x);
}

// Smith-GGX visibility term, G / (4 N.L N.V). The N.L and N.V numerators of the
// two Schlick-GGX factors cancel against the denominator, leaving no divide by
// N.L * N.V and no grazing-angle blow-up to clamp.
fn smith_ggx_visibility(ndotv: f32, ndotl: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return 0.25 / ((ndotv * (1.0 - k) + k) * (ndotl * (1.0 - k) + k));
}

fn companion_sample_roughness(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(roughness_texture, pbr_sampler, uv); }
    return textureSample(roughness_texture, base_sampler, uv);
}

fn companion_sample_metallic(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(metallic_texture, pbr_sampler, uv); }
    return textureSample(metallic_texture, base_sampler, uv);
}

fn companion_sample_specular(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(specular_texture, pbr_sampler, uv); }
    return textureSample(specular_texture, base_sampler, uv);
}

struct PbrMaterialSample {
    roughness: f32,
    metallic: f32,
    ao: f32,
    dielectric_f0: vec3<f32>,
    specular_scale: f32,
};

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

struct PbrSurface {
    geometric_n: vec3<f32>,
    n: vec3<f32>,
    specular_n: vec3<f32>,
    v: vec3<f32>,
    roughness: f32,
    metallic: f32,
    ao: f32,
    f0: vec3<f32>,
    baked_f0: vec3<f32>,
};

fn default_pbr_surface(input: VertexOut, albedo: vec3<f32>, weather: WeatherSurfaceResponse) -> PbrSurface {
    var result: PbrSurface;
    let geometric = normalize(input.world_normal);
    result.geometric_n = geometric;
    result.n = geometric;
    result.specular_n = weather_reflection_normal(geometric, weather);
    result.v = normalize(camera.camera_pos_time.xyz - input.world_position);
    result.roughness = weather_wet_roughness(0.65, weather);
    result.metallic = 0.0;
    result.ao = 1.0;
    result.f0 = vec3<f32>(0.04);
    result.baked_f0 = result.f0;
    return result;
}

fn evaluate_pbr_surface(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
) -> PbrSurface {
    var result = default_pbr_surface(input, albedo, weather);
    result.n = cotangent_normal(input, uv, shared_frame);
    result.specular_n = weather_reflection_normal(result.n, weather);
    let pbr = sample_pbr_material(uv);
    result.roughness = weather_wet_roughness(pbr.roughness, weather);
    result.metallic = pbr.metallic;
    result.ao = pbr.ao;
    result.f0 = mix(pbr.dielectric_f0, albedo, pbr.metallic) * pbr.specular_scale;
    result.baked_f0 = result.f0;
    if (pbr_settings.values.w != 0u) {
        result.baked_f0 = mix(pbr.dielectric_f0, legacy_rgb_encode(albedo), pbr.metallic) * pbr.specular_scale;
    }
    return result;
}

fn pbr_surface_for_path(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> PbrSurface {
    if (PBR_SHARED_MATERIAL_EVAL ||
        (ENABLE_SURFACE_DEFORMATION && ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags()))) {
        return shared_surface;
    }
    return evaluate_pbr_surface(input, albedo, uv, weather, shared_frame);
}

fn reflection_probe_specular(
    input: VertexOut, albedo: vec3<f32>, uv: vec2<f32>, weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>, shared_surface: PbrSurface, lighting: vec3<f32>,
) -> vec3<f32> {
    if (!ENABLE_PBR || (lighting_settings.feature_flags.w & 256u) == 0u || (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) == 0u) {
        return vec3<f32>(0.0);
    }
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    // Rend2 lightall CalcIBLContribution's cheap parallax correction:
    // cubeMapInfo=(probe-camera)/radius, viewDir=camera-fragment.
    let offset = (input.world_position - material.reflection_probe.xyz) / max(material.reflection_probe.w, 1.0);
    let reflection = reflect(-surface.v, surface.specular_n) + offset;
    let jka_reflection = vec3<f32>(reflection.x, -reflection.z, reflection.y);
    let lod = surface.roughness * f32(min(max(textureNumLevels(reflection_probe_texture), 1u) - 1u, 6u));
    let environment = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod);
    let light_luma = dot(lighting, vec3<f32>(0.2126, 0.7152, 0.0722));
    let light_scale = clamp(light_luma / max(environment.a, 0.0001), 0.0, 1.0);
    let nv = clamp(abs(dot(surface.specular_n, surface.v)) + 1e-5, 0.0, 1.0);
    let dfg = textureSampleLevel(environment_brdf, reflection_probe_sampler, vec2(surface.roughness, nv), 0.0).rg;
    return environment.rgb * light_scale * (surface.f0 * surface.ao * dfg.x + vec3<f32>(dfg.y));
}

// Rend2 lightall reconstructs directed light from the baked lightmap.
// Lightgrid RGB describes entity lighting; it must not attenuate the already
// baked world lighting a second time. Return direct scale, ambient share and
// the normal-mapped diffuse response relative to the original lightmap.
// Rend2's ordinary BSP lightmaps and diffuse images are UNORM. Only authored
// HDR lightmaps select IMGFLAG_SRGB and a linear-light BRDF. Reproduce the LDR
// material operation in that domain, then decode once for our linear scene.
fn rend2_baked_color(albedo: vec3<f32>, illumination: vec3<f32>, diffuse_factor: vec3<f32>, specular: vec3<f32>, legacy: bool) -> vec3<f32> {
    if (legacy) {
        return legacy_rgb_decode(legacy_rgb_encode(albedo) * legacy_rgb_encode(illumination) * diffuse_factor + specular);
    }
    return albedo * illumination * diffuse_factor + specular;
}

fn rend2_baked_light_factors(geometric_ndotl: f32, mapped_ndotl: f32) -> vec3<f32> {
    let direct_scale = 1.0 / max(geometric_ndotl, 0.25);
    let ambient_share = max(1.0 - geometric_ndotl * direct_scale, 0.0);
    return vec3<f32>(direct_scale, ambient_share, mapped_ndotl * direct_scale + ambient_share);
}

// Match Rend2 D_GGX + V_SmithJointApprox for authored RMO roughness. Its
// roughness is alpha, not the perceptual roughness used by our runtime lights.
// Include the PI radiance conversion and N.L from lightall here.
fn rend2_baked_specular_lobe(roughness: f32, nh: f32, nv: f32, nl: f32) -> f32 {
    let a2 = roughness * roughness;
    let d = (nh * a2 - nh) * nh + 1.0;
    let visibility = 0.5 / max(
        nl * (nv * (1.0 - roughness) + roughness)
        + nv * (nl * (1.0 - roughness) + roughness), 1e-6);
    return a2 * visibility * nl / max(d * d, 1e-8);
}

fn static_baked_pbr(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    lightmap_color: vec3<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> StaticPbrLighting {
    var result: StaticPbrLighting;
    result.diffuse_factor = vec3<f32>(1.0);
    result.specular = vec3<f32>(0.0);
    result.ibl_radiance = lightmap_color;
    if (!ENABLE_PBR || !ENABLE_DELUXE) {
        return result;
    }

    // Prefer a compiled deluxemap. Otherwise use the lightgrid direction,
    // with Rend2 R_LightDirForPoint's normal fallback for missing/invalid cells.
    let geometric_n = normalize(input.world_normal);
    var l = geometric_n;
    let deluxe_sample = textureSample(deluxemap_texture, lightmap_sampler, input.lightmap_uv);
    let jka_direction = deluxe_sample.rgb * 2.0 - vec3<f32>(1.0);
    let renderer_direction = vec3<f32>(jka_direction.x, jka_direction.z, -jka_direction.y);
    let compiled_deluxe = deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5;
    if (compiled_deluxe) {
        l = normalize(renderer_direction);
    } else if (static_lightgrid.origin_enabled.w > 0.5) {
        if (PBR_VERTEX_LIGHTGRID) {
            // The vertex shader already resolved Rend2's normal fallback.
            // Interpolating the direction avoids a hard per-pixel 0.2 cutoff.
            let interpolated_direction = input.pbr_lightgrid_direction.rgb;
            if (input.pbr_lightgrid_direction.a > 0.0
                && dot(interpolated_direction, interpolated_direction) > 1e-5) {
                l = normalize(interpolated_direction);
            }
        } else {
            // Kept for A/B builds with PBR_PROFILE_VERTEX_LIGHTGRID=false.
            let jka_position = vec3<f32>(input.world_position.x, -input.world_position.z, input.world_position.y);
            let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
                static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
            let encoded_direction = textureSample(static_lightgrid_direction, static_lightgrid_sampler, uvw);
            if (encoded_direction.a > 0.0) {
                l = pbr_lightgrid_direction(encoded_direction.rgb, geometric_n);
            }
        }
    }

    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let factors = rend2_baked_light_factors(max(dot(surface.geometric_n, l), 0.0), max(dot(surface.n, l), 0.0));
    result.diffuse_factor = vec3<f32>(factors.z * (1.0 - surface.metallic) * mix(1.0, surface.ao, factors.y));
    result.ibl_radiance = lightmap_color * (factors.x * 3.14159265359 + factors.y * surface.ao);

    let deluxe_specular_scale = clamp(pbr_settings.deluxe.y, 0.0, 1.0);
    if (ENABLE_DELUXE_SPECULAR && deluxe_specular_scale > 0.0) {
        let n = surface.specular_n;
        let v = surface.v;
        let ndotl = max(dot(n, l), 0.0);
        let ndotv = abs(dot(n, v)) + 1e-5;
        let half_vector = v + l;
        if (ndotl > 0.0 && dot(half_vector, half_vector) > 1e-8) {
            let h = normalize(half_vector);
            let lobe = rend2_baked_specular_lobe(surface.roughness, max(dot(n, h), 0.0), ndotv, ndotl);
            let legacy = pbr_settings.values.w != 0u;
            let f = fresnel_schlick(max(dot(h, v), 0.0), select(surface.f0, surface.baked_f0, legacy));
            let radiance = select(lightmap_color, legacy_rgb_encode(lightmap_color), legacy);
            result.specular = f * radiance * factors.x * lobe * deluxe_specular_scale;
        }
    }
    return result;
}



fn clustered_dynamic_light_pbr(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> vec3<f32> {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }
    if baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled() {
        return vec3<f32>(0.0);
    }
    let cluster = cluster_for_fragment(input);
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let specular_n = surface.specular_n;
    let v = surface.v;
    var illumination = vec3<f32>(0.0);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if local_light_already_baked(light,input) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let l = delta / distance_to_light;
        let h = normalize(v + l);
        let ndotl = max(dot(n, l), 0.0);
        let emission_visibility = emitter_visibility(light, l);
        let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            // A compiled lightmap is diffuse irradiance modulation, not a runtime
            // microfacet light. Keep source-map q3map lights out of the PBR BRDF.
            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            illumination += albedo * radiance;
            continue;
        }
        if (ndotl <= 0.0) {
            continue;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission_visibility
            * shadow_visibility
            * local_light_surface_scale(light);
        let ndf = distribution_ggx(specular_n, h, surface.roughness);
        let g = geometry_smith(specular_n, v, l, surface.roughness);
        let f = fresnel_schlick(max(dot(h, v), 0.0), surface.f0);
        let spec_ndotl = max(dot(specular_n, l), 0.0);
        let denominator = max(4.0 * max(dot(specular_n, v), 0.0) * max(spec_ndotl, 1e-4), 1e-4);
        let specular = (ndf * g / denominator) * f;
        let kd = (vec3<f32>(1.0) - f) * (1.0 - surface.metallic);
        let diffuse = kd * albedo / 3.14159265359;
        illumination += select(diffuse * radiance * ndotl,vec3(0.0),local_light_already_baked(light,input)) + specular * radiance * spec_ndotl;
    }
    return illumination;
}

fn legacy_srgb_channel_to_linear(value: f32) -> f32 {
    let c = clamp(value, 0.0, 1.0);
    return select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

fn legacy_authored_fog_color(color: vec3<f32>) -> vec3<f32> {
    // BSP fog parms are authored as the same display-space RGB values OpenJK
    // sent to its legacy framebuffer. DinurdoJK shades in linear space, so
    // convert the authored tint before blending; using it as linear makes the
    // fog visibly brighter/stronger than the original renderer.
    return vec3<f32>(
        legacy_srgb_channel_to_linear(color.r),
        legacy_srgb_channel_to_linear(color.g),
        legacy_srgb_channel_to_linear(color.b)
    );
}

fn openjk_fog_texel_alpha(texel_x: f32) -> f32 {
    // Exact global-row contents of OpenJK's 256x32 *fog texture:
    // R_FogFactor((x + 0.5)/256, 31.5/32) subtracts 1/512, multiplies S by
    // 8, indexes the 256-entry sqrt fog table, then stores 255*d in an 8-bit
    // alpha channel (C byte conversion truncates).
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

fn openjk_global_fog_alpha(forward_normalized: f32) -> f32 {
    // OpenJK generates S = forward/(depth*8) + 1/512 and linearly samples a
    // 256-wide fog texture. Mapping normalized UV to texel space subtracts
    // 0.5, exactly cancelling that +1/512 half-texel bias.
    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = fract(texel);
    let a0 = openjk_fog_texel_alpha(x0);
    let a1 = openjk_fog_texel_alpha(x0 + 1.0);
    return mix(a0, a1, frac_x);
}

// jaPRO SP-physics jump-height helper (jump_shade.rs). World Y is JKA Z, so heights
// compare directly. camera.jump_shade: x jump-line floor height, y highest reachable
// floor height, z gradient range below the line, w strength (0 while grounded).
// Compiled out unless the pipeline variant carries ENABLE_JUMP_SHADE.
fn apply_jump_shade(color: vec4<f32>, world_position: vec3<f32>) -> vec4<f32> {
    if (!ENABLE_JUMP_SHADE || camera.jump_shade.w <= 0.0
        || (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) == 0u) {
        return color;
    }
    // Only tint surfaces flat enough to land on. The facet slope comes from
    // world-position derivatives so bad smoothed vertex normals cannot mislabel
    // walls as floors; 0.71 is JKA's minimum walkable normal Z.
    let facet = cross(dpdx(world_position), dpdy(world_position));
    if (abs(facet.y) <= 0.71 * length(facet)) {
        return color;
    }
    let line = camera.jump_shade.x;
    var tint: vec3<f32>;
    var strength = camera.jump_shade.w;
    if (world_position.y < line) {
        // Landing below the jump line keeps speed: green at the line (ideal),
        // through yellow to red over the gradient range, then alternating
        // red/pink 16-unit bands so deeper drops still read.
        let depth = line - world_position.y;
        let range = camera.jump_shade.z;
        if (depth <= range) {
            let t = depth / range;
            tint = vec3<f32>(min(t * 2.0, 1.0), min((1.0 - t) * 2.0, 1.0), 0.0);
        } else if ((i32(floor((depth - range) / 16.0)) & 1) == 0) {
            tint = vec3<f32>(1.0, 0.0, 0.0);
        } else {
            tint = vec3<f32>(1.0, 0.45, 0.75);
        }
    } else {
        // At or above the line but still reachable: the speed-penalty zone. Dim
        // blue brightening to cyan at the apex, the highest floor you can reach.
        let above_start = line + 1.0;
        let apex = camera.jump_shade.y;
        if (world_position.y <= above_start || world_position.y > apex) {
            return color;
        }
        let u = clamp((world_position.y - above_start) / max(apex - above_start, 1.0), 0.0, 1.0);
        tint = mix(vec3<f32>(0.0, 0.0, 0.35), vec3<f32>(0.0, 0.7, 0.9), u);
        strength = strength * 0.85;
    }
    return vec4<f32>(mix(color.rgb, tint, strength), color.a);
}

fn local_fog_ray_box(origin: vec3<f32>, direction: vec3<f32>, mins: vec3<f32>, maxs: vec3<f32>) -> vec2<f32> {
    var entry = 0.0;
    var exit = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = direction[axis];
        if (abs(d) < 1.0e-6) {
            if (origin[axis] < mins[axis] || origin[axis] > maxs[axis]) {
                return vec2<f32>(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            entry = max(entry, min(t0, t1));
            exit = min(exit, max(t0, t1));
        }
    }
    return vec2<f32>(entry, exit);
}

fn local_brush_fog_distance(world_position: vec3<f32>) -> f32 {
    let delta = world_position - camera.camera_pos_time.xyz;
    let distance_to_surface = length(delta);
    if (legacy_fog.local_fog_count.x == 0u || distance_to_surface < 0.00001) {
        return distance_to_surface;
    }
    let dir = delta / distance_to_surface;
    let requested_color = legacy_authored_fog_color(surface_fog.color_depth.rgb);
    var matched = false;
    var fogged_length = 0.0;
    for (var index = 0u; index < min(legacy_fog.local_fog_count.x, 16u); index = index + 1u) {
        let fog = legacy_fog.local_fogs[index];
        if (abs(fog.color_depth.w - surface_fog.color_depth.w) > 0.01
            || any(abs(fog.color_depth.rgb - requested_color) > vec3<f32>(0.001))) {
            continue;
        }
        matched = true;
        let interval = local_fog_ray_box(camera.camera_pos_time.xyz, dir, fog.mins.xyz, fog.maxs.xyz);
        fogged_length = max(fogged_length,
            max(min(interval.y, distance_to_surface) - max(interval.x, 0.0), 0.0));
    }
    return select(distance_to_surface, fogged_length, matched);
}

fn apply_legacy_fog(color: vec4<f32>, world_position: vec3<f32>) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5) {
        return color;
    }
    // OpenJK r_drawfog 1 never folds fog into material stages: every fogged
    // surface is redrawn by the explicit fog pass after its material stages.
    if (drawfog_mode < 1.5) {
        return color;
    }
    // Legacy 2 is emitted as one post-material EXP2 geometry pass for all
    // authored BSP fog in DinurdoJK. Mixing an in-stage path with a fallback
    // path produced visibly different fog strengths between materials even at
    // the same depth. The separate pass preserves one equation/order for every
    // fogged BSP surface while still leaving dynamic entities untouched.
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
        vec3<f32>(0.55, 0.62, 0.70),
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
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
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
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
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
fn legacy_fog_dither_alpha(fog: vec4<f32>, pixel_position: vec2<f32>) -> vec4<f32> {
    if (fog.a <= 0.0 || fog.a >= 1.0) {
        return fog;
    }
    let bayer4 = array<f32, 16>(
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    );
    let x = u32(pixel_position.x) & 3u;
    let y = u32(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let fog_luma = clamp(dot(fog.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let assumed_scene_luma = 0.15;
    let result_luma = mix(assumed_scene_luma, fog_luma, fog.a);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = mix(dark_lsb, bright_lsb, sqrt(result_luma));
    let color_span = max(abs(fog_luma - assumed_scene_luma), 0.12);
    let alpha_jitter = ordered * linear_lsb / color_span;
    return vec4<f32>(fog.rgb, clamp(fog.a + alpha_jitter, 0.0, 1.0));
}

fn legacy_separate_fog(world_position: vec3<f32>) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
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

    let fog_color = select(
        vec3<f32>(0.55, 0.62, 0.70),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    let authored_depth = select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if (has_map_fog && surface_fog.flags.x < 0.5) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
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
            // Clip the ray to the BSP fog brush: other geometry, empty space,
            // and camera-to-brush distance cannot add local fog opacity.
            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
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

fn material_matches_planar_plane(selected_plane: vec4<f32>) -> bool {
    let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if (material_len2 <= 0.5) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}

fn planar_slot_for_surface(input: VertexOut, promoted_environment: bool) -> i32 {
    if (!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5) {
        return -1;
    }
    let active_count = min(u32(planar_reflection.viewport.z + 0.5), 4u);
    for (var slot = 0u; slot < 4u; slot = slot + 1u) {
        if (slot >= active_count) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        let selected_n_len2 = dot(selected_plane.xyz, selected_plane.xyz);
        if (selected_n_len2 <= 0.5) {
            continue;
        }
        if (promoted_environment) {
            // The CPU selected strictly planar tcGen environment faces. Match
            // the actual fragment plane so coarse/FULL PVS sub-batches can use
            // the same slot without depending on batch identity.
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
            if (distance_to_plane < 0.5) {
                return i32(slot);
            }
        } else if (material_matches_planar_plane(selected_plane)) {
            return i32(slot);
        }
    }
    return -1;
}

fn load_planar_texel(pixel: vec2<i32>, maximum: vec2<i32>, slot: i32) -> vec4<f32> {
    return textureLoad(
        planar_reflection_texture,
        clamp(pixel, vec2<i32>(0), maximum),
        slot,
        0
    );
}

fn sample_planar_reflection(
    fragment_position: vec2<f32>,
    slot: i32,
    soften_environment: bool
) -> vec4<f32> {
    let dimensions_u = textureDimensions(planar_reflection_texture);
    let dimensions = vec2<f32>(f32(dimensions_u.x), f32(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, vec2<f32>(1.0));
    let pixel = vec2<i32>(floor(fragment_position * dimensions / main_viewport));
    let maximum = vec2<i32>(
        max(i32(dimensions_u.x) - 1, 0),
        max(i32(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if (!soften_environment) {
        return center;
    }

    // Promoted environment stages should read as rough polished material, not
    // a literal mirror. Use the existing linear sampler as a wide five-tap
    // filter. At the quarter-resolution environment target a 3-texel radius is
    // roughly a 12-pixel full-resolution footprint, while retaining only five
    // reflection samples per fragment. Authored mirrors keep the exact texel
    // path above.
    let uv = clamp(
        fragment_position / main_viewport,
        vec2<f32>(0.0),
        vec2<f32>(1.0)
    );
    let texel = 1.0 / max(dimensions, vec2<f32>(1.0));
    let radius = texel * 3.0;
    let softened =
        textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + vec2<f32>(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - vec2<f32>(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + vec2<f32>(0.0, radius.y), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - vec2<f32>(0.0, radius.y), slot, 0.0) * 0.16;
    return vec4<f32>(softened.rgb * 0.90, softened.a);
}

// Original sun is a known RGB *direction* from q3map_sun/q3map_sunExt.
// The sun's authored intensity is not a calibrated linear-lightmap energy value.
// The decomposition is constrained by local baked-shadow samples rather than
// independent RGB clamps against an arbitrary (0.10,0.10,0.10) black floor.
fn baked_luminance(rgb: vec3<f32>) -> f32 {
    return dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn old_sun_texel_visible(pixel: vec2<i32>, receiver_depth: f32, sky_receiver_depth: f32, depth_bias: f32) -> f32 {
    let sky = textureLoad(sky_admission_texture, pixel, 4i, 0);
    let caster = textureLoad(shadow_texture, pixel, 4i, 0);
    let sky_ok = sky > 0.000001 && sky >= sky_receiver_depth - 0.0005;
    let caster_ok = receiver_depth + depth_bias >= caster;
    return select(0.0, 1.0, sky_ok && caster_ok);
}

fn original_sun_visibility(input: VertexOut, normal: vec3<f32>) -> f32 {
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    // Offset receiver *toward* the light in WORLD units to prevent large-map
    // reverse-Z precision and parallel-floor self-shadow stippling.
    let receiver = input.world_position + toward_old * 1.5;
    let clip = lighting_settings.original_sun_shadow_view_proj * vec4<f32>(receiver, 1.0);
    if (clip.w <= 0.0) { return 0.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) >= vec2<f32>(0.995)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 0.0; }
    let dims = vec2<i32>(textureDimensions(shadow_texture));
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    let texel_center = uv * vec2<f32>(dims);
    let old_layer = 4i;
    let encoded_receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let slope = 1.0 - max(dot(normalize(normal), toward_old), 0.0);
    let depth_bias = 0.00035 + 0.001 * slope;
    // Fast path: five visibility taps detect uniform sun/shadow regions.
    // The 4x4 filter runs only in the penumbra, not over whole floors.
    let radius = lighting_settings.baked_indirect_adjust.z;
    let center_pixel = clamp(vec2<i32>(floor(texel_center)), vec2<i32>(0), dims - vec2<i32>(1));
    var sum = old_sun_texel_visible(center_pixel, ndc.z, encoded_receiver_depth, depth_bias);
    for (var k = 0i; k < 4i; k += 1i) {
        let corner = vec2<f32>(select(-1.0, 1.0, (k & 1) != 0),
            select(-1.0, 1.0, (k & 2) != 0));
        let loc = clamp(vec2<i32>(floor(texel_center + corner * radius)),
            vec2<i32>(0), dims - vec2<i32>(1));
        sum += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
    }
    if (sum <= 0.0 || sum >= 5.0 || radius <= 0.001) {
        return sum * 0.2;
    }
    // Deterministic screen-resolution-independent 4x4 PCF, including SKY.
    var visible = 0.0;
    for (var y = 0i; y < 4i; y += 1i) {
        for (var x = 0i; x < 4i; x += 1i) {
            let step_xy = (vec2<f32>(f32(x), f32(y)) - vec2<f32>(1.5)) / 1.5;
            let loc = clamp(vec2<i32>(floor(texel_center + step_xy * radius)),
                vec2<i32>(0), dims - vec2<i32>(1));
            visible += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
        }
    }
    return visible * 0.0625;
}

// Each composed lightmap stores the sky gain at the same UV in the existing
// static-sun aux G/B/A channels. R continues to serve static-world CSM.
// Read this only for prepared overlay stages while the sky bake is enabled.
fn baked_sky_overlay_gain(uv: vec2<f32>) -> vec3<f32> {
    let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0).gba;
    return packed / max(vec3<f32>(1.0) - packed, vec3<f32>(0.001));
}

fn baked_indirect_tone(rgb: vec3<f32>) -> vec3<f32> {
    let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if (power > 1.0001) {
        // Lightmap textures are sampled in linear light. Power curves must be
        // applied to luminance as a common RGB gain, not to channels separately.
        // This is highlight-preserving tone shaping, not true light separation.
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = mix(low_light_gain, 1.0, highlight_weight);
    }
    let gray = vec3<f32>(luminance);
    return max(mix(gray, rgb, saturation) * (intensity * curve_gain), vec3<f32>(0.0));
}

// Q3Map2 applies gamma, then a hue-preserving exponential exposure, then
// overbright compensation. Undo that transform BEFORE subtracting photon units.
fn baked_file_to_linear(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb / 12.92, pow((rgb + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), rgb > vec3<f32>(0.04045));
}
fn baked_linear_to_file(rgb: vec3<f32>) -> vec3<f32> {
    return select(rgb * 12.92, 1.055 * pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055, rgb > vec3<f32>(0.0031308));
}
fn subtract_authored_baked_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    let fit = input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if (strength > 0.0 && flux > 0.0) {
        var encoded = lightmap;
        if (fit.w > 0.0) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        // Default compiler output has zero exposure and stores photon values
        // directly until saturation. Positive exposure uses the exponential curve.
        var raw_gamma = compensated * 255.0;
        if (fit.x > 0.0) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, vec3<f32>(0.0)), vec3<f32>(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, vec3<f32>(0.0));
        let gamma_residual = pow(residual / 255.0, vec3<f32>(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if (fit.x > 0.0) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if (fit.w > 0.0) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, vec3<f32>(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if (debug_mode == 1u) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return vec3<f32>(fraction, fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return mix(vec3<f32>(1.0, 0.03, 0.02), vec3<f32>(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}

// Filtering exposed samples before inverse lighting loses energy at edges:
// inverse(mean(exposure(L))) != mean(L). Subtract at each original luxel first.
fn sample_authored_baked_sun(lightmap: vec3<f32>, input: VertexOut) -> vec3<f32> {
    if (lighting_settings.baked_sun_direction_strength.w <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u) {
        return baked_indirect_tone(lightmap);
    }
    let dimensions = vec2<i32>(textureDimensions(lightmap_texture));
    let position = input.lightmap_uv * vec2<f32>(dimensions) - vec2<f32>(0.5);
    let origin = vec2<i32>(floor(position));
    let fraction = fract(position);
    let offsets = array<vec2<i32>, 4>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    let weights = vec4<f32>((1.0 - fraction.x) * (1.0 - fraction.y), fraction.x * (1.0 - fraction.y),
        (1.0 - fraction.x) * fraction.y, fraction.x * fraction.y);
    var result = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let coordinate = clamp(origin + offsets[i], vec2<i32>(0), dimensions - vec2<i32>(1));
        let texel = textureLoad(lightmap_texture, coordinate, 0);
        result += subtract_authored_baked_sun(texel.rgb, texel.a, input) * weights[i];
    }
    if (lighting_settings.baked_sun_debug_mode.x == 0u) { return baked_indirect_tone(result); }
    return result;
}

fn remove_baked_sun(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    if (!ENABLE_BAKED_SUN_RELIGHT) { return lightmap; }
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
fn light_bsp_surface(lightmap: vec3<f32>, flux: f32, input: VertexOut) -> vec3<f32> {
    // ONE shade_baked_local call site: under hardware RT its lamp loop inlines
    // ray queries, and the driver compiles every call site into each world PSO.
    // Fully Realtime: the authored lightmap/vertex light is discarded. A flat
    // ambient (Baked indirect brightness slider) stands in for indirect light;
    // the live sun/moon below supplies direct light with CSM shadows.
    let fully_realtime = (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u;
    let static_receiver = !fully_realtime && static_sun_lightmap_receiver(input);
    var unshadowed: vec3<f32>;
    if fully_realtime {
        unshadowed = vec3<f32>(0.25 * lighting_settings.baked_indirect_adjust.x);
    } else if static_receiver {
        unshadowed = shade_composed_sun(lightmap, flux, input);
    } else {
        unshadowed = select(remove_baked_sun(lightmap, flux, input), lightmap, composed_lightmap_receiver(input));
    }
    var remaining = unshadowed;
    if !fully_realtime { remaining = shade_baked_local(unshadowed, input); }
    if (static_receiver || lighting_settings.baked_sun_debug_mode.x != 0u
        || lighting_settings.runtime_sun_radiance.w < 0.5) {
        return remaining;
    }
    let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if (facing <= 0.0 || all(lighting_settings.runtime_sun_radiance.rgb <= vec3<f32>(0.0))) { return remaining; }
    let visibility = sun_shadow_transmission(input, input.world_normal);
    return remaining + lighting_settings.runtime_sun_radiance.rgb * facing * visibility;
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
    if (ENABLE_BAKED_SUN_RELIGHT && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 8u)) != 0u) {
        // Fade post-lightmap environmental overlays with the composed sky.
        stage_color = vec4<f32>(stage_color.rgb * baked_sky_overlay_gain(input.lightmap_uv), stage_color.a);
    }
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
    let gi_pbr_path = ENABLE_VOXEL_GI && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || dynamic_pbr_path);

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
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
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
        if (ENABLE_VERTEX_DLIGHTS) {
            base = vec4<f32>(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if (ENABLE_LEGACY_DLIGHTS) {
            let projected_lighting = legacy_dynamic_light(input);
            base = vec4<f32>(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
        if (ENABLE_CLUSTERED_LITE_DLIGHTS) {
            let clustered_lite = clustered_dynamic_light_legacy(input, weather);
            base = vec4<f32>(base.rgb + albedo * clustered_lite.diffuse_factor + clustered_lite.wet_specular, base.a);
        } else if (ENABLE_PBR && has_pbr_brdf_map) {
            base = vec4<f32>(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        } else if (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) {
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = vec4<f32>(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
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
        input.shell_coverage,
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
        contribution *= 1.0 - legacy_separate_fog(input.world_position).a;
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
fn legacy_additive_source(source: vec4<f32>, waveform: f32, has_wave: bool) -> vec4<f32> {
    if (!has_wave) {
        return source;
    }
    if (waveform <= 0.0) {
        return vec4<f32>(vec3<f32>(0.0), source.a);
    }
    // Textures were sRGB-decoded by sampling and modulated by rgbGen wave.
    // Recover their linear sample, perform the legacy modulation in encoded
    // space with the reference 8-bit wave, then decode for WGPU blending.
    let texel_linear = max(source.rgb / waveform, vec3<f32>(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return vec4<f32>(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}
fn encoded_world_output(color: vec4<f32>) -> vec4<f32> {
    if (LEGACY_WORLD_ENCODED_BLEND) {
        return vec4<f32>(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}
fn legacy_rgb_output(color: vec4<f32>) -> vec4<f32> {
    // An encoded-modulation stage already applied its wave in encoded space.
    if ((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage()) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if (LEGACY_WORLD_ENCODED_BLEND) {
            return vec4<f32>(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}

fn uses_legacy_constant_tint(flags_w: u32) -> bool {
    return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}

fn legacy_constant_sample(texel: vec4<f32>, rgb: vec3<f32>, encoded_tint: bool) -> vec4<f32> {
    if (encoded_tint) {
        let tint = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0;
        return vec4<f32>(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}

// header.w ENCODED_MODULATION: a non-identity rgbGen stage whose bind group
// holds the raw-byte (non-sRGB) view of its image, so base_texture samples the
// stored encoded texel. TaystJK ComputeColors + GL_MODULATE multiply those
// bytes by the rgbGen bytes; decode that product once for the linear scene.
fn encoded_modulation_stage() -> bool {
    return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}
fn legacy_encoded_modulate(encoded_texel: vec4<f32>, stage: vec4<f32>) -> vec4<f32> {
    let rgb = encoded_texel.rgb * clamp(stage.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}
// Linear readers of base_texture (modern lighting, debug paths) on such a stage.
fn base_texel_linear(texel: vec4<f32>) -> vec4<f32> {
    if (encoded_modulation_stage()) {
        return vec4<f32>(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}

fn legacy_rgb_encode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
                  12.92 * v, v <= vec3<f32>(0.0031308));
}
fn legacy_rgb_decode(value: vec3<f32>) -> vec3<f32> {
    let v = max(value, vec3<f32>(0.0));
    return select(pow((v + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)),
                  v / 12.92, v <= vec3<f32>(0.04045));
}
// JK2MV's fixed-function GL_DST_COLOR/GL_ZERO lightmap modulation works
// on encoded 8-bit color. WGPU's sRGB samplers return linear values, so only
// the JK2 variant re-encodes for this legacy multiply, then decodes once.
// In JKA this function specializes to the original single multiplication.
// JK2-only fast approximation of sRGB's transfer curve. The reference GL
// multiplication happened on encoded bytes; avoid six per-fragment pow()s.
// Max error (isolated curves) is below one encoded 8-bit step. JKA's shader
// specialization never enters this branch.
fn jk2_fast_encode(linear: vec3<f32>) -> vec3<f32> {
    let x = clamp(linear, vec3<f32>(0.0), vec3<f32>(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(high, 12.92 * x, x <= vec3<f32>(0.0031308));
}
fn jk2_fast_decode(encoded: vec3<f32>) -> vec3<f32> {
    let x = clamp(encoded, vec3<f32>(0.0), vec3<f32>(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(high, x / 12.92, x <= vec3<f32>(0.04045));
}
fn implicit_lightmap_rgb(diffuse: vec3<f32>, lightmap: vec3<f32>) -> vec3<f32> {
    if (JK2_LEGACY_COLOR) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}

fn classic_three_stage_rgb(input: VertexOut, shaded_base: vec4<f32>) -> vec4<f32> {
    let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    // 0: base diffuse; 2: baked lightmap; 5: stage-three overlay (non-sky).
    let diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    // alphaGen vertex multiplies the authored image alpha, not replaces it.
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = mix(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    // Runtime sun/cloud shadow, static AO and dynamic-light adjustments from
    // the normal world pipeline should not disappear when stages are fused.
    // Apply their delta to the legacy-composited result, attenuated by the
    // authored overlay coverage. With no extra lights, this is exactly mode 12.
    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return vec4<f32>(max(legacy_rgb_decode(encoded) + extra_lighting,
        vec3<f32>(0.0)), 1.0);
}

@fragment fn fs_legacy_srgb_three_stage(input: VertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) {
        discard;
    }
    let shaded_base = shade_surface(input);
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) { return shaded_base; }
    let result = apply_jump_shade(classic_three_stage_rgb(input, shaded_base), input.world_position);
    if (ENABLE_LEGACY_FOG) { return encoded_world_output(apply_legacy_fog(result, input.world_position)); }
    return encoded_world_output(result);
}


// Source additive draws previously computed each of these transformations in
// its own vertex shader. Reversing the primary affine tcMods gives the exact
// common pre-modified coordinates; applying each sibling's own tcMods then
// evaluates the same independent animated UV in one fragment shader.
fn additive_time(m: Material) -> f32 {
    let elapsed = camera.camera_pos_time.w - m.params.w;
    return select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}
fn additive_transform_uv(raw: vec2<f32>, m: Material) -> vec2<f32> {
    var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= m.header.y) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if (kind == 2u) {
            uv *= a.yz;
        } else if (kind == 3u) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        } else if (kind == 4u) {
            uv = vec2<f32>(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}
fn additive_untransform_uv(modified: vec2<f32>, m: Material) -> vec2<f32> {
    var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if (j >= m.header.y) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = u32(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if (kind == 2u) {
            uv /= a.yz;
        } else if (kind == 3u) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - vec2<f32>(0.5);
            uv = vec2<f32>(p.x * c - p.y * sn, p.x * sn + p.y * c) + vec2<f32>(0.5);
        } else if (kind == 4u) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - vec2<f32>(a.w, b.z);
            uv = vec2<f32>((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}
// The source stage tcMods run on vertices in JKA. A fused fragment can use
// interpolated UVs for its companions instead of rebuilding/inverting tcMods
// for each covered pixel (especially expensive on screen-filling water).
fn additive_vertex_output(base: VertexOut, count: u32) -> AdditiveVertexOut {
    var out: AdditiveVertexOut;
    out.clip_position = base.clip_position;
    out.uv = base.uv;
    out.color = base.color;
    out.world_position = base.world_position;
    out.world_normal = base.world_normal;
    out.lightmap_uv = base.lightmap_uv;
    out.shell_kind = base.shell_kind;
    out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, material);
    out.additive_uv1 = additive_transform_uv(raw_uv, additive_stage1);
    out.additive_uv2 = vec2<f32>(0.0);
    if (count == 3u) {
        out.additive_uv2 = additive_transform_uv(raw_uv, additive_stage2);
    }
    return out;
}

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

fn additive_stage_tint(m: Material, vertex_color: vec4<f32>, encoded_tint: bool) -> vec4<f32> {
    var color = vec4<f32>(select(m.color.rgb, vec3<f32>(1.0), encoded_tint), m.color.a);
    if ((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        color = vec4<f32>(color.rgb * vertex_color.rgb, color.a);
    } else if ((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        color = vec4<f32>(color.rgb * (vec3<f32>(1.0) - vertex_color.rgb), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        color.a *= vertex_color.a;
    } else if ((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        color.a *= (1.0 - vertex_color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = vec4<f32>(vec3<f32>(wave), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if ((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { color = vec4<f32>(color.rgb * vertex_color.rgb, color.a); }
    return color;
}
// `texel_encoded`: sampled through the raw-byte view (the flagged primary
// stage); companion slots always sample the decoded view.
fn additive_weighted_sample(texel: vec4<f32>, m: Material, vertex_color: vec4<f32>, sky_gain: vec3<f32>, texel_encoded: bool) -> vec4<f32> {
    var sample: vec4<f32>;
    if ((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u) {
        // Vanilla source: stored texel bytes x rgbGen bytes (see legacy_encoded_modulate).
        var encoded = texel.rgb;
        if (!texel_encoded) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        sample = vec4<f32>(encoded * clamp(tint.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), texel.a * tint.a);
        let sky = (m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u;
        // The baked sky gain is modern linear light; apply it after decoding.
        if (sky || !LEGACY_WORLD_ENCODED_BLEND) {
            sample = vec4<f32>(legacy_rgb_decode(sample.rgb), sample.a);
            if (sky) { sample = vec4<f32>(sample.rgb * sky_gain, sample.a); }
            if (LEGACY_WORLD_ENCODED_BLEND) { sample = vec4<f32>(legacy_rgb_encode(sample.rgb), sample.a); }
        }
    } else {
    var linear_texel = texel;
    if (texel_encoded) { linear_texel = vec4<f32>(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if ((m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        sample = vec4<f32>(sample.rgb * sky_gain, sample.a);
    }
    if ((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        sample = legacy_additive_source(sample, wave, has_wave);
    }
    // Encode EACH source before weighting/summing: E(a + b) differs from E(a) + E(b).
    if (LEGACY_WORLD_ENCODED_BLEND) {
        sample = vec4<f32>(legacy_rgb_encode(sample.rgb), sample.a);
    }
    }
    // Fixed hardware blend is ONE/ONE for every fused chain. Each authored
    // source blend retains its original factor: GL_ONE contributes raw color
    // and alpha; GL_SRC_ALPHA weights both by source alpha. The per-stage
    // uniform bit works for mixed chains without an additional PSO variant.
    let weight = select(sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return vec4<f32>(sample.rgb * weight, sample.a * weight);
}
fn additive_fused_contributions(input: AdditiveVertexOut, count: u32) -> vec4<f32> {
    var overlay_sky_gain = vec3<f32>(1.0);
    if (ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 8u)) != 0u
        && ((material.header.w | additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        overlay_sky_gain = baked_sky_overlay_gain(input.lightmap_uv);
    }
    let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, material, input.color, overlay_sky_gain, encoded_modulation_stage());
    // Every companion shares the same primary inverse tcMods. Evaluate that
    // inverse once per fragment, then apply independent authored sibling tcMods.
    // Three-stage fusion previously recomputed the inverse twice; no sampling,
    // stage ordering, blending or shader permutation changes.
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), additive_stage1, input.color, overlay_sky_gain, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, detail_sampler, uv1), additive_stage1, input.color, overlay_sky_gain, false);
    }
    if (count >= 3u) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), additive_stage2, input.color, overlay_sky_gain, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, detail_sampler, uv2), additive_stage2, input.color, overlay_sky_gain, false);
        }
    }
    return total;
}


@fragment fn fs_additive_fused2(input: AdditiveVertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 2u);
}
@fragment fn fs_additive_fused3(input: AdditiveVertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 3u);
}
// Competitive A/B: a deliberate short-circuit before authored material
// shading. Modes 11/12 use the prepared first BSP stage, retaining textured
// alpha-test silhouettes where required. No lightmap, PBR, fog or stage fusion.
fn competitive_one_stage(uv: vec2<f32>) -> vec4<f32> {
    let flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = vec4<f32>(1.0);
    if (!flat || ENABLE_ALPHA_TEST) {
        sample_color = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    }
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a)) {
        discard;
    }
    if (flat) {
        return vec4<f32>(0.72, 0.78, 0.81, 1.0);
    }
    return vec4<f32>(sample_color.rgb, sample_color.a * material.color.a);
}

// Experimental cheap world path: strip secondary material stages while still
// sampling the BSP baked lightmap. This is distinct from the existing unlit
// `competitive_one_stage` path. The normal classic lighting controls remain
// authoritative: r_fullbright, r_vertexLight and r_lightmap.
fn competitive_one_stage_lit(uv: vec2<f32>, lm_uv: vec2<f32>, vertex_color: vec4<f32>) -> vec4<f32> {
    let texel = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(alpha)) {
        discard;
    }
    let classic = select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = vec3<f32>(1.0);
    if (!fullbright) {
        if (vertex_lit) {
            light = select(vertex_color.rgb, vec3<f32>(1.0), debug_lightmap);
        } else if (has_lightmap && lm_uv.x >= 0.0) {
            light = textureSample(lightmap_texture, lightmap_sampler, lm_uv).rgb;
        } else if ((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u) {
            // Maps with LIGHTMAP_BY_VERTEX have no lightmap texture.
            light = vertex_color.rgb;
        }
    }
    // An authored first stage can itself be $lightmap; avoid multiplying its
    // lightmap texel twice. The stripped shader intentionally omits later
    // special-material stages, but must not fabricate a double-darkened face.
    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if (debug_lightmap) {
        return vec4<f32>(light, alpha);
    }
    return vec4<f32>(texel.rgb * select(light, vec3<f32>(1.0), source_is_lightmap), alpha);
}

@fragment fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if ((camera.render_flags.y & (1u << 23u)) != 0u) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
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
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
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
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));
}

@fragment fn fs_legacy_fog_pass(input: VertexOut) -> @location(0) vec4<f32> {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        discard;
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    )) {
        discard;
    }
    let fog = legacy_separate_fog(input.world_position);
    // Only Legacy 2 (EXP2) bands visibly; Legacy 1 keeps its authored 8-bit table.
    if (legacy_fog.values.w >= 1.5) {
        return encoded_world_output(legacy_fog_dither_alpha(fog, input.clip_position.xy));
    }
    return encoded_world_output(fog);
}

fn sky_uv(s: f32, t: f32) -> vec2<f32> {
    // Quake 3 MakeSkyVec maps [-1,1] to [0,1] and flips T. Keep a tiny
    // inset to avoid bilinear/trilinear sampling across a face edge.
    return clamp(vec2<f32>((s + 1.0) * 0.5, (1.0 - t) * 0.5), vec2<f32>(0.001), vec2<f32>(0.999));
}

// Cloud layer of a sky shader (R_InitSkyTexCoords). The view direction `d`
// (JKA axes, z up) is projected onto a spherical shell `height` above a
// 4096-unit-radius ground sphere, and the direction from the sphere's centre to
// that point gives the base coordinates as two angles in radians. The stage's
// tcMods are then applied on top, exactly like any other stage.
fn sky_cloud_uv(d: vec3<f32>, height: f32) -> vec2<f32> {
    let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return vec2<f32>(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}

fn sky_cloud_stage_color(vertex_color: vec4<f32>) -> vec4<f32> {
    var stage_color = material.color;
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = vec4<f32>(stage_color.rgb * (vec3<f32>(1.0) - vertex_color.rgb), stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}

// Preserve the map's original art in daylight. At night, gently suppress
// chroma (rod-dominated viewing) and diminish red > green > blue in linear RGB.
// Preserve alpha: authored sky cloud blends/alpha-tests must remain unchanged.
fn vanilla_sky_night_tone(color: vec4<f32>) -> vec4<f32> {
    let night = clamp(lighting_settings.runtime_sun_direction.w, 0.0, 1.0);
    if (night <= 0.0) { return color; }
    let luminance = dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let muted = mix(color.rgb, vec3<f32>(luminance), night * 0.35);
    let night_gain = mix(vec3<f32>(1.0), vec3<f32>(0.0125, 0.01875, 0.03), vec3<f32>(night));
    return vec4<f32>(muted * night_gain, color.a);
}

fn sky_cloud_color(input: VertexOut, d: vec3<f32>) -> vec4<f32> {
    // The engine never draws clouds on the bottom face of the sky box.
    let a = abs(d);
    if (d.z < 0.0 && a.z >= a.x && a.z >= a.y) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), vec3<f32>(0.0));
    let base = textureSample(base_texture, base_sampler, uv) * sky_cloud_stage_color(input.color);
    if ((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x)) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}

// The six Quake/JKA sky faces are projective: scaling the direction does
// not change S/T. The old shader normalized d on every pixel BEFORE dividing
// by its dominant component; the normalization cancels exactly. Work with
// the unnormalized view ray, and use one reciprocal for both UV components.
// This retains the BSP sky brush as the visibility mask; unlike moving UVs to
// the raw BSP vertices it cannot introduce cube-face seams when the camera
// moves across a large sky polygon.
fn sample_outer_sky(d: vec3<f32>) -> vec4<f32> {
    return outer_sky_identity_light(sample_outer_sky_raw(d));
}
fn sample_outer_sky_raw(d: vec3<f32>) -> vec4<f32> {
    let a = abs(d);
    if (a.x >= a.y && a.x >= a.z) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if (d.x >= 0.0) {
            return textureSample(sky_rt, sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return textureSample(sky_lf, sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if (a.y >= a.x && a.y >= a.z) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if (d.y >= 0.0) {
            return textureSample(sky_bk, sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return textureSample(sky_ft, sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if (d.z >= 0.0) {
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return textureSample(sky_dn, sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}

// Fast native PSO for the normal TaystJK outerbox stage only. Its material
// identity guarantees six sky faces, so it never tests cloud/no-outerbox modes
// and never uses discard; this permits early depth rejection of covered sky.
// The optional fractal override still behaves exactly as before.
// Sky cost sweep. Diagnostic modes affect only outer skybox texture shading.
// They deliberately retain sky BSP geometry, its pipeline, and framebuffer writes.
// Mode 1: raster/fill/color write, no texture. Mode 2: one texel repeatedly.
// Mode 3: one face with varying projective UV. Mode 0: original six-face selection.
fn sample_sky_cost_probe(d: vec3<f32>, probe: u32) -> vec4<f32> {
    if (probe == 1u) {
        return vec4<f32>(0.2, 0.4, 0.6, 1.0);
    }
    if (probe == 2u) {
        return textureSample(sky_rt, sky_sampler, vec2<f32>(0.5, 0.5));
    }
    if (probe == 3u) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}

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
fn fs_wireframe() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 1.0, 0.0, 1.0);
}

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
fn sky_box_direction(face: u32, p: f32, q: f32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(1.0, -p, q); }   // rt: +X, sky_uv(-d.y, d.z)
        case 1u: { return vec3<f32>(p, 1.0, q); }    // bk: +Y, sky_uv(d.x, d.z)
        case 2u: { return vec3<f32>(-1.0, p, q); }   // lf: -X, sky_uv(d.y, d.z)
        case 3u: { return vec3<f32>(-p, -1.0, q); }  // ft: -Y, sky_uv(-d.x, d.z)
        case 4u: { return vec3<f32>(-q, -p, 1.0); }  // up: +Z, sky_uv(-d.y, -d.x)
        default: { return vec3<f32>(q, -p, -1.0); }  // dn: -Z, sky_uv(-d.y, d.x)
    }
}

// Renderer space is JKA [x, z, -y]. Any box size works: depth is forced to the
// far value exactly as sky_vertex does for the BSP sky polygons.
fn sky_box_clip(d: vec3<f32>) -> vec4<f32> {
    let position = camera.camera_pos_time.xyz + vec3<f32>(d.x, d.z, -d.y) * 1024.0;
    var clip = camera.view_proj * vec4<f32>(position, 1.0);
    clip.z = 0.0;
    return clip;
}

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
fn outer_sky_identity_light(color: vec4<f32>) -> vec4<f32> {
    let sky_flags = camera.render_flags.y;
    var compensated = color;
    if ((sky_flags & 131072u) != 0u) {
        compensated = vec4<f32>(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if ((sky_flags & 262144u) != 0u) {
        compensated = vec4<f32>(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}
fn sky_box_uv(uv: vec2<f32>) -> vec2<f32> {
    return clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
}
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
};

@vertex fn vs_world_minimal(input: VertexIn) -> MinimalVertexOut {
    var output: MinimalVertexOut;
    let world_position = foliage_wind_position(input.position, material_flags_w(), camera.foliage_wind);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    output.uv = generated_uv(input);
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x); }
    output.world_ao = vec4<f32>(world_position, input.static_ao);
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
        base = vec4<f32>(base.rgb * clamp(input.world_ao.w, 0.0, 1.0), base.a);
    }
    var result = apply_jump_shade(base, input.world_ao.xyz);
    if (ENABLE_LEGACY_FOG) {
        result = apply_legacy_fog(result, input.world_ao.xyz);
    }
    return legacy_rgb_output(result);
}
