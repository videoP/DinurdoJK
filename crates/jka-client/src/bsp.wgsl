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
    pbr_params0: vec4<f32>, // xy normalScale, z fixed roughness (-1 = none), w cached roughness hint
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
    map_minlight: vec4<f32>, // source-.map q3map2 minlight RGB; w runtime-dlight falloff mode (0 stock, 1 physical)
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
struct IrradianceVolumeSettings {
    // Bevy LightProbe model: world -> unit 1x1x1 probe cube centered at origin.
    light_from_world: mat4x4<f32>,
    // xyz: per-axis falloff ratio, w: irradiance-volume intensity.
    falloff_intensity: vec4<f32>,
    // x: volume present/enabled. Remaining components are padding.
    volume_enabled_pad: vec4<f32>,
};
struct VoxelProbeGiSettings {
    origin_enabled: vec4<f32>,
    inv_cell: vec4<f32>,
    bounds_strength: vec4<f32>,
};
// @djk-include lighting/baked.wgsl#StaticPbrLighting
struct ShadowSettings {
    view_proj: array<mat4x4<f32>, 4>,
    split_depths: vec4<f32>,
    light_direction_enabled: vec4<f32>,
    params: vec4<f32>, // map size, legacy base bias, shadow strength, 1 = Bevy CSM
    camera_forward: vec4<f32>,
    cascade_texel_sizes: vec4<f32>,
    bevy_params: vec4<f32>, // depth bias, normal bias, overlap proportion, cascade count
    dynamic_coverage: array<vec4<u32>, 4>,
};
// @djk-include lighting/world_fog.wgsl#SurfaceFogSettings
struct OceanRenderSettings {
    map_scales: array<vec4<f32>, 3>, // xy inverse tile length, z displacement, w normal scale
    water_color: vec4<f32>,
    foam_color: vec4<f32>,
    ocean_info: vec4<f32>, // enabled, map size, JKA units per meter, windrow domain metres
    surface: vec4<f32>, // roughness, normal strength, sea spray enabled, wind foam streaks enabled
    clipmap: vec4<f32>, // centre x, centre z, coarsest cell size, active windrow layer
    sun_direction_intensity: vec4<f32>, // xyz light travel direction, w relative q3map intensity
    sun_color: vec4<f32>,
    sky_ambient: vec4<f32>, // rgb linear map-sky average, w real skybox present
    spray_info: vec4<f32>, // surface count, total particles, visible lifetime, lifetime randomness
    spray_bounds: array<vec4<f32>, 8>,
    spray_planes: array<vec4<f32>, 8>,
    swell: vec4<f32>,
    swell_motion: vec4<f32>,
    wind_motion: vec4<f32>,
    authored_bounds: vec4<f32>,
    authored_plane: vec4<f32>,
    // Outline of each promoted surface (see OceanMasks): per slot, first
    // triangle and triangle count; per triangle, two vec4s a.xy b.xy / c.xy.
    mask_ranges: array<vec4<f32>, 8>,
    mask_bounds: array<vec4<f32>, 8>,
    mask_tiles: array<vec4<u32>, 8>,
    mask_triangles: array<vec4<f32>, 512>,
    // Extra per-pool rendering data, NOT part of the coastal or spray inputs.
    sky_segments: array<vec4<f32>, 16>,
    appearance_a: vec4<f32>, // detail mode, foam gates, foam gain, promoted seam flatten (0/1)
    appearance_b: vec4<f32>, // body color mode, foam brightness, sun gain, foam debug
    appearance_c: vec4<f32>, // x visual fixes; y dynamic LOD ready; z mesh spacing; w analytic far radius
    hybrid_eye: vec4<f32>, // x Godot-mesh lift near the camera (metres); y active; z r_underwaterReflections
    // Submerged Hybrid: Blue Water's own clipmap through `vs_ocean_native`.
    // Its upstream `Surface` prefix: per level xy snapped centre (m), z cell (m), w 1 / cell.
    native_frames: array<vec4<f32>, 10>,
    native_clipmap: vec4<f32>, // segments, levels, clipmap centre x, z (m)
    native_detail: vec4<f32>, // finest level drawn, its morph, plane height (units), mask slot
    // The outline's 2-bit 32x32 tile classification (0 boundary, 1 outside, 2 inside), 16 vec4 per slot.
    mask_fine_tiles: array<vec4<u32>, 128>,
};
struct SkyFogRegion {
    bounds: vec4<f32>,
    plane: vec4<f32>,
    segments: array<vec4<f32>, 16>,
};
struct OceanOptics {
    inverse_view_projection: mat4x4<f32>, eye: vec4<f32>, forward: vec4<f32>,
    fog: vec4<f32>, params: vec4<f32>, minimum: array<vec4<f32>,8>, maximum: array<vec4<f32>,8>,
    sky_regions: array<SkyFogRegion, 8>,
    sky_info: vec4<f32>,
};
@group(5) @binding(0) var ocean_scene: texture_2d<f32>;
@group(5) @binding(1) var ocean_scene_sampler: sampler;
@group(5) @binding(2) var ocean_scene_depth: texture_2d<f32>;
@group(5) @binding(3) var<uniform> ocean_optics: OceanOptics;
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
override ENABLE_PLANAR_REFLECTIONS: bool = false;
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
// PBR optimization switches. These remain pipeline-specialized so each option
// can be benchmarked independently without paying a runtime branch in the hot path.
override PBR_SHARED_MATERIAL_EVAL: bool = true;
override PBR_SHARED_TANGENT_FRAME: bool = true;
override POM_MIP_AWARE: bool = true;
override POM_ADAPTIVE_STEPS: bool = false;
override PBR_COMPANION_SAMPLER: bool = false;
override PBR_VERTEX_LIGHTGRID: bool = false;
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var base_texture: texture_2d<f32>;
@group(1) @binding(1) var base_sampler: sampler;
@group(1) @binding(34) var baked_local_texture: texture_2d_array<f32>;
@group(1) @binding(37) var gi_atlas_texture: texture_2d_array<f32>;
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
@group(2) @binding(10) var voxel_gi_point: texture_3d<f32>;
@group(2) @binding(11) var voxel_gi_area: texture_3d<f32>;
@group(2) @binding(12) var<uniform> voxel_gi: VoxelProbeGiSettings;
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
@group(6) @binding(0) var ocean_displacement: texture_2d_array<f32>;
// Spatial mesh-LOD caches (not the 3 FFT frequency cascades).
@group(6) @binding(12) var ocean_displacement_medium: texture_2d_array<f32>;
@group(6) @binding(13) var ocean_displacement_far: texture_2d_array<f32>;
@group(6) @binding(1) var ocean_normal: texture_2d_array<f32>;
@group(6) @binding(2) var ocean_sampler: sampler;
@group(6) @binding(3) var<uniform> ocean: OceanRenderSettings;
@group(6) @binding(5) var<storage, read> ocean_windrow: array<f32>;
@group(6) @binding(14) var<storage, read> ocean_windrow_medium: array<f32>;
@group(6) @binding(15) var<storage, read> ocean_windrow_far: array<f32>;
struct OceanInteractionDomain {
    region: vec4<f32>, bounds: vec4<f32>, controls: vec4<f32>,
    identity: vec4<f32>,
};
struct OceanInteractionDomains { domains: array<OceanInteractionDomain, 4> };
@group(6) @binding(6) var ocean_interaction_field: texture_2d_array<f32>;
@group(6) @binding(7) var<uniform> ocean_interaction: OceanInteractionDomains;
struct CoastalParams { grid:vec4<f32>, control:vec4<u32>, limits:vec4<f32> };
struct CoastalPresentation { previous:vec4<f32>, current:vec4<f32>, slopes:vec4<f32>, accounting:vec4<f32> };
struct CoastalSurface { failed:u32, pad0:u32, pad1:u32, pad2:u32, cells:array<CoastalPresentation> };
struct CoastalSample { field:vec4<f32>, slope:vec2<f32> };
@group(6) @binding(9) var<uniform> coastal_params:CoastalParams;
@group(6) @binding(10) var<storage,read> coastal_lookup:array<vec4<i32>>;
@group(6) @binding(11) var<storage,read> coastal_surface:CoastalSurface;
fn coastal_hash(coordinate:vec2<i32>)->u32 {
    return (u32(coordinate.x)*73856093u)^(u32(coordinate.y)*19349663u);
}
fn coastal_cell(coordinate:vec2<i32>)->u32 {
    let tile=vec2<i32>(floor(vec2<f32>(coordinate)/16.0));
    let local=coordinate-tile*16;
    var index=coastal_hash(tile)&coastal_params.control.y;
    for (var probe=0u;probe<=coastal_params.control.y;probe++) {
        let record=coastal_lookup[index];
        if (record.w==0) {return 0xffffffffu;}
        if (all(record.xy==tile)) {
            let address=u32(record.z+local.y*16+local.x);
            if (coastal_params.control.w!=0u) {return bitcast<u32>(coastal_lookup[address/4u][address%4u]);}
            return address;
        }
        index=(index+1u)&coastal_params.control.y;
    }
    return 0xffffffffu;
}
fn coastal_open_at(coordinate:vec2<i32>,axis:u32)->bool {
    let k=coastal_cell(coordinate);if (k==0xffffffffu) {return false;}
    return (u32(coastal_surface.cells[k].accounting.w)&(1u<<axis))!=0u;
}
fn coastal_connected(a:vec2<i32>,b:vec2<i32>)->bool {
    let delta=b-a;if (all(delta==vec2<i32>(0))) {return true;}
    let x=select(0u,1u,delta.x>0);let y=select(2u,3u,delta.y>0);
    if (delta.x==0) {return coastal_open_at(a,y);}
    if (delta.y==0) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(vec2<i32>(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(vec2<i32>(a.x,b.y),x));
}
// Sky-promoted ocean uses the same FFT geometry and shader, but exterior
// pixels have no authored seabed or scene behind them. This flag exists only
// in the promoted per-pool render uniform (1 = original, 2 = extended).
// The original shoreline/outline and the separate coastal solver are never
// expanded. Checking the original water AABB is enough here because the
// precise sky-contact admission runs separately in ocean_mask_contains.
fn ocean_sky_exterior(position: vec2<f32>) -> bool {
    return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}

fn sample_coastal(position:vec3<f32>)->CoastalSample {
    var result:CoastalSample;
    result.field=vec4<f32>(0.0);result.slope=vec2<f32>(0.0);
    // Scope by stable slot and still-water plane so stacked pools cannot alias.
    if (ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface.failed!=0u || ocean.authored_plane.w<0.5
        || abs(ocean.spray_planes[0].z-coastal_params.grid.w)>0.1
        || abs(position.y-coastal_params.grid.z)>0.5) {return result;}
    let cell=position.xz*vec2<f32>(1.0,-1.0)/coastal_params.grid.x-vec2<f32>(0.5);
    let base=vec2<i32>(floor(cell));let blend=fract(cell);
    let anchor=vec2<i32>(floor(cell+vec2<f32>(0.5)));
    let alpha=coastal_params.limits.x;
    var total=0.0;var retained=0.0;
    for (var corner=0u;corner<4u;corner++) {
        let offset=vec2<i32>(i32(corner&1u),i32(corner>>1u));
        if (!coastal_connected(anchor,base+offset)) {continue;}
        let k=coastal_cell(base+offset);if (k==0xffffffffu) {continue;}
        let record=coastal_surface.cells[k];
        let sample=mix(record.previous,record.current,alpha);
        let geometric_weight=select(1.0-blend.x,blend.x,offset.x==1)*select(1.0-blend.y,blend.y,offset.y==1);
        retained+=geometric_weight;
        let w=geometric_weight*sample.w;
        result.field=vec4<f32>(result.field.xyz+sample.xyz*w,result.field.w);
        result.slope+=mix(record.slopes.xy,record.slopes.zw,alpha)*w;
        total+=w;
    }
    if (total>0.00001) {result.field=vec4<f32>(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}

// Bind the persistent field to the actual draw's body, not to a compacted
// surface-list index. Identical XZ on different planes cannot share ripples.
fn sample_ocean_interaction(position: vec3<f32>) -> vec4<f32> {
    if (ocean_interaction.domains[0].controls.w < 0.5) { return vec4<f32>(0.0); }
    let body_bounds = select(ocean.authored_bounds, ocean.spray_bounds[0], ocean.authored_plane.w > 0.5);
    let body_id = select(0.0, ocean.spray_planes[0].z+1.0, ocean.authored_plane.w > 0.5);
    for (var i = 0u; i < 4u; i++) {
        let domain = ocean_interaction.domains[i];
        if (domain.controls.x < 0.5 || abs(domain.identity.x-body_id) > 0.1 || abs(domain.region.w-position.y) > 0.5
            || any(abs(domain.bounds-body_bounds) > vec4<f32>(0.1))) { continue; }
        let uv = (position.xz-domain.region.xy)*domain.region.z;
        if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
        let field = textureSampleLevel(ocean_interaction_field, ocean_sampler, uv, i32(i), 0.0);
        return vec4<f32>(field.xyz*domain.controls.z, domain.controls.y);
    }
    return vec4<f32>(0.0);
}

// @djk-include geometry/world_vertex.wgsl#VertexIn
// @djk-include geometry/world_vertex.wgsl#world_specular_alpha
// With MSAA a partially covered pixel can have its center outside
// a distant BSP triangle. Use centroid UVs to sample inside the
// covered primitive rather than extrapolating diffuse/lightmap texels.
// At 1x sampling this is equivalent to center interpolation.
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
    @location(8) ocean_wave_height: f32,
    @location(9) ocean_uv_m: vec2<f32>,
    // 0 for ordinary geometry; for a clipmap vertex 2 + its mask slot, where
    // slot -1 (no mask) therefore encodes as 1. Flat so it stays exact.
    @location(10) @interpolate(flat) ocean_vertex: f32,
    // Optional vertex-sampled static lightgrid data. Disabled by default because
    // interpolation is an accuracy/performance tradeoff; the fragment path remains authoritative.
    @location(11) pbr_lightgrid_direction: vec4<f32>,
    @location(12) pbr_lightgrid_lighting: vec4<f32>,
    @location(13) vertex_dlight: vec3<f32>,
    @location(14) @interpolate(flat) legacy_dlight_bits: u32,
    @location(15) @interpolate(flat) baked_sun_fit: vec4<f32>,
};

// Fused additive stages only. Reuse locations unused by this shader family;
// ordinary world vertex/fragment entry points keep their original varyings.
// Affine tcMods commute with perspective-correct interpolation, so calculate
// each stage's coordinates per vertex as the original JKA stage path did.
struct AdditiveVertexOut {
    @builtin(position) clip_position: vec4<f32>,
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

// Promoted water does not draw its authored brush face. It draws a clipmap
// built for that surface, and every vertex says so: real BSP vertices carry
// cached static AO here, which is never negative.
//
// Recognising the ocean from the geometry rather than from the material flag,
// the ocean uniform and the ENABLE_OCEAN override means nothing can disagree
// with the draw call that selected the clipmap in the first place.
fn is_ocean_vertex(input: VertexIn) -> bool {
    return input.static_ao < -0.5;
}

// Clipmap vertices carry a grid offset in position.xz, their surface's plane
// height in position.y, the footprint in uv/lightmap_uv, their own cell size in
// color.r and, on a level's outer boundary, the parent cell size in color.g.
//
// Snapping those boundary vertices onto the parent lattice makes the mismatched
// half of them land exactly on a coarse vertex, so the 2:1 LOD seam closes with
// degenerate triangles instead of needing transition fans.
fn ocean_clipmap_center(input: VertexIn) -> vec2<f32> {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = select(clamp(ocean.clipmap.xy,minimum,maximum),ocean.clipmap.xy,sky_enabled);
    return round(origin / step) * step;
}

fn ocean_clipmap_position(input: VertexIn) -> vec3<f32> {
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(input);

    var offset = input.position.xz;
    if (promoted_dynamic) {
        // Runtime promoted grids store their maximum per-level half-width in G.
        // The live half-width in authored_plane.y picks the actual outer seam.
        // Snap only that active seam onto the parent 2:1 lattice; interior
        // vertices remain untouched and the outermost active level has no parent.
        let spacing = max(input.color.r, 1.0e-4);
        let vertex_half = max(abs(input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = select(
            min(requested_half, vertex_half),
            min(max(32.0, requested_half * 0.5), vertex_half),
            input.color.g < 0.0
        );
        let cell = round(input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if (on_outer_edge && spacing < step - 0.25) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = input.color.g;
        if (snap > 0.0) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = select(clamp(unfolded, minimum, maximum), unfolded, sky_enabled);
    // Promoted grids are shared by every pool of the map; the pool's own
    // promoted view uniform carries its plane height.
    let vertex_height = select(input.position.y, ocean.spray_planes[0].x, promoted_dynamic);
    return vec3<f32>(folded.x, select(vertex_height, ocean.authored_plane.y, ocean.authored_plane.x > 0.0), folded.y);
}

// Whether the undisplaced world xz point `p` lies on the surface's real
// outline. Triangles are grown by a fraction of a unit so shared edges between
// neighbouring pieces cannot open pinholes; only the silhouette matters.
fn ocean_mask_contains(slot: i32, p: vec2<f32>) -> bool {
    if (slot < 0 || slot >= 8) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = u32(range.y);
    let bounds = ocean.mask_bounds[slot];
    if (range.z > 0.5) {
        // Sky continuation is admitted ONLY beyond the source water AABB.
        // Source pools retain their exact land/shoreline mask inside it.
        if (any(p < bounds.xy) || any(p > bounds.zw)) {
            for (var i = 0u; i < u32(range.z); i = i + 1u) {
                let segment = ocean.sky_segments[i];
                let side = u32(segment.w);
                if ((side == 1u && p.x <= segment.x + 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 2u && p.x >= segment.x - 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 3u && p.y <= segment.x + 2.0 && p.x >= segment.y && p.x <= segment.z)
                    || (side == 4u && p.y >= segment.x - 2.0 && p.x >= segment.y && p.x <= segment.z)) {
                    return true;
                }
            }
            // Fill an exterior quadrant only when BOTH sky-connected edges
            // meet at its original water corner; independent strips leave gaps.
            let xside = select(select(0u, 2u, p.x > bounds.z), 1u, p.x < bounds.x);
            let zside = select(select(0u, 4u, p.y > bounds.w), 3u, p.y < bounds.y);
            if (xside != 0u && zside != 0u) {
                let xc = select(bounds.z, bounds.x, xside == 1u);
                let zc = select(bounds.w, bounds.y, zside == 3u);
                var found_x = false;
                var found_z = false;
                for (var i = 0u; i < u32(range.z); i = i + 1u) {
                    let s = ocean.sky_segments[i];
                    let side = u32(s.w);
                    if (side == xside && zc >= s.y - 2.0 && zc <= s.z + 2.0) { found_x = true; }
                    if (side == zside && xc >= s.y - 2.0 && xc <= s.z + 2.0) { found_z = true; }
                }
                if (found_x && found_z) { return true; }
            }
            return false;
        }
    }
    if (count == 0u) { return true; }
    if (any(p < bounds.xy) || any(p > bounds.zw)) { return false; }
    let tile_xy = vec2<u32>(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, vec2<f32>(1.0e-4)) * 8.0),
        vec2<f32>(0.0), vec2<f32>(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if (code == 1u) { return false; }
    if (code == 2u) { return true; }
    let first = u32(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;

        // Most clipmap fragments are nowhere near most source triangles. Do a
        // cheap triangle-AABB reject before the normalized edge-distance test.
        // Irregular/L-shaped water remains exact, but the common miss path no
        // longer executes three square roots per source triangle.
        let lo = min(a, min(b, c)) - vec2<f32>(tolerance);
        let hi = max(a, max(b, c)) + vec2<f32>(tolerance);
        if (any(p < lo) || any(p > hi)) {
            continue;
        }

        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if ((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance)) {
            return true;
        }
    }
    return false;
}

// This is a VERTEX-only predicate. Evaluate it before any texture fetch,
// Gerstner swell, coastal lookup, or interaction sampling, so an exactly-flat
// vertex costs just arithmetic and an early return instead of 3 FFT reads.
// Flattens the outermost clipmap ring where it joins the mesh-free infinite
// ocean. appearance_a.w is 1 only in a promoted per-pool
// render uniform that has that analytic tail.
fn promoted_ocean_edge_weight(position: vec3<f32>, mesh_center: vec2<f32>) -> f32 {
    if (floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5) { return 1.0; }
    // The CPU's analytic continuation uses this exact square radius, including
    // its underwater LOD limit. Do not flatten LOD ring joins.
    let radius = ocean.appearance_c.w;
    if (radius <= 0.0) { return 1.0; }
    // The seam attenuation MUST use position + per-pool uniforms only. A fine
    // and coarse LOD vertex at the same world position must get the exact
    // same height or the existing watertight 2:1 clipmap transition cracks.
    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}

fn sample_ocean_displacement(position: vec3<f32>, is_ocean: bool, mesh_center: vec2<f32>) -> vec4<f32> {
    if (!is_ocean) {
        return vec4<f32>(0.0);
    }
    let edge_weight = promoted_ocean_edge_weight(position, mesh_center);
    if (edge_weight <= 0.0) { return vec4<f32>(0.0); }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let camera_distance_m = distance(position, camera.camera_pos_time.xyz) / units_per_meter;
    // Direct port of water.gdshader vertex(): sample in the undisplaced world
    // XZ plane, preserve the raw wave height, then attenuate displacement only.
    let distance_factor = min(exp(-(camera_distance_m - 150.0) * 0.007), 1.0);
    let world_m = position.xz / units_per_meter;
    var displacement_m = vec3<f32>(0.0);
    var crest_scale = 1.0;
    // The clipping rings are concentric squares. Position-only selection
    // means the exact shared edge vertices of adjacent LODs use identical
    // displacement, rather than opening a crack from mismatched wave ages.
    // Both nearest mesh levels (0, 1) use live waves all the way to their
    // outer seam; blending begins *inside* the next coarser mesh ring.
    var medium_weight = 0.0;
    var far_weight = 0.0;
    if (ocean.appearance_c.y > 0.5) {
        let half_cells = select(128.0, max(ocean.authored_plane.y,1.0), ocean.authored_plane.w > 0.5);
        let base_spacing = ocean.appearance_c.z;
        let square_radius = max(abs(position.x-mesh_center.x),abs(position.z-mesh_center.y));
        let near_seam = half_cells * base_spacing * 2.0;
        let middle_seam = half_cells * base_spacing * 4.0;
        // Fade across a few coarse cells; no per-ring choice at the seam.
        medium_weight = smoothstep(near_seam,near_seam+base_spacing*16.0,square_radius);
        far_weight = smoothstep(middle_seam,middle_seam+base_spacing*32.0,square_radius);
    }
    if ocean.map_scales[0].z > 0.0 {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let uv=world_m * vec2<f32>(1.0,-1.0) * scale.xy;
        var sample: vec4<f32>;
        // One displacement-field read per FFT cascade in the steady state,
        // not simultaneous reads from live, medium AND far. The seam path
        // pays for blending to keep the seams watertight.
        if (far_weight >= 1.0) {
            sample=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,i32(i),0.0);
        } else if (medium_weight >= 1.0 && far_weight <= 0.0) {
            sample=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,i32(i),0.0);
        } else if (medium_weight <= 0.0) {
            sample=textureSampleLevel(ocean_displacement,ocean_sampler,uv,i32(i),0.0);
        } else {
            let medium=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,i32(i),0.0);
            if (far_weight > 0.0) {
                let far=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,i32(i),0.0);
                sample=mix(medium,far,far_weight);
            } else {
                let live=textureSampleLevel(ocean_displacement,ocean_sampler,uv,i32(i),0.0);
                sample=mix(live,medium,medium_weight);
            }
        }
        displacement_m += sample.xyz * vec3<f32>(1.0,1.0,-1.0) * scale.z;
        if sample.w < 0.0 { crest_scale = -sample.w; }
    }
    }
    displacement_m.x *= ocean.swell_motion.z;
    displacement_m.z *= ocean.swell_motion.z;
    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += vec3<f32>(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    let coastal=sample_coastal(position);
    // Incoming FFT has already forced the coastal solution. Replace that wave
    // field here; adding both elevations would count the incoming wave twice.
    displacement_m=mix(displacement_m,vec3<f32>(0.0,coastal.field.x/units_per_meter,0.0),coastal.field.w);
    // The selected pool's render uniform carries its effective amplitude;
    // no material multiplier attenuates the wave controls a second time.
    let interaction = sample_ocean_interaction(position);
    displacement_m.y += interaction.x / units_per_meter;
    // Hybrid: the Godot mesh and the native mesh read different wave fields, so
    // near the eye lift this one onto the surface the classification uses.
    if (ocean.hybrid_eye.y > 0.5) {
        let eye_distance_m = distance(position.xz, camera.camera_pos_time.xz) / units_per_meter;
        displacement_m.y += ocean.hybrid_eye.x * (1.0 - smoothstep(0.0, 60.0, eye_distance_m));
    }
    // A zero-weight vertex returns BEFORE any of these expensive samples.
    // Only the narrow transition strip pays for this multiply.
    return vec4<f32>(displacement_m * distance_factor * edge_weight,
        displacement_m.y * edge_weight);
}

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

// Ordinary world entries never see clipmap vertices: only the reserved ocean
// pipeline (vs_ocean*) and its wireframe overlay use ocean_world_vertex.
fn world_vertex(input: VertexIn, instance_index: u32, legacy_dlight_surface_id: u32) -> VertexOut {
    var output: VertexOut;
    // Only the planar-reflection pass sets render_flags.x, and it only exists while
    // ENABLE_PLANAR_REFLECTIONS is on.
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let source_position = input.position;
    let source_normal = input.normal;
    var deformation = vec4<f32>(source_position, 0.0);
    if (ENABLE_SURFACE_DEFORMATION) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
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
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        // No address for deforming/sprite/unsupported vertex paths by default.
        output.sky_dir_ao = vec4<f32>(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if (ENABLE_SURFACE_DEFORMATION) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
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
    output.ocean_wave_height = 0.0;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    output.ocean_vertex = 0.0;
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

fn ocean_world_vertex(input: VertexIn, instance_index: u32, legacy_dlight_surface_id: u32) -> VertexOut {
    var output: VertexOut;
    // Only the planar-reflection pass sets render_flags.x, and it only exists while
    // ENABLE_PLANAR_REFLECTIONS is on.
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let ocean_vertex = is_ocean_vertex(input);
    var source_position = input.position;
    var source_normal = input.normal;
    var ocean_grid_center = vec2<f32>(0.0);
    if (ocean_vertex) {
        ocean_grid_center = ocean_clipmap_center(input);
        source_position = ocean_clipmap_position(input);
        source_normal = vec3<f32>(0.0, 1.0, 0.0);
    }
    var deformation = vec4<f32>(source_position, 0.0);
    if (ENABLE_SURFACE_DEFORMATION) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let ocean_sample = sample_ocean_displacement(deformation.xyz, ocean_vertex, ocean_grid_center);
    let ocean_displacement_m = ocean_sample.xyz;
    let world_position = foliage_wind_position(
        deformation.xyz + ocean_displacement_m * max(ocean.ocean_info.z, 0.001),
        material_flags_w(), camera.foliage_wind);
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    if (ocean_vertex && output.clip_position.w > 0.0) {
        // The map's distanceCull sets the camera far plane, but water is meant to
        // reach the horizon. Reverse-Z puts the far plane at depth 0, so flatten
        // beyond-far vertices to the same epsilon the analytic far ocean writes
        // instead of letting the clipper cut the clipmap off. Only depth changes;
        // x/y/w, and so the screen position and interpolated world position, are exact.
        output.clip_position.z = max(output.clip_position.z, output.clip_position.w * 0.000001);
    }
    output.uv = vec2<f32>(0.0);
    if (!ocean_vertex) {
        output.uv = generated_uv(input);
    }
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = vec4<f32>(world_position - camera.camera_pos_time.xyz, input.static_ao);
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        // No address for deforming/sprite/unsupported vertex paths by default.
        output.sky_dir_ao = vec4<f32>(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if (ENABLE_SURFACE_DEFORMATION) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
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
    output.ocean_wave_height = ocean_sample.w;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    // Shared promoted grids carry no mask slot; the pool's promoted view has
    // it as its surface index (an unmasked slot has an empty mask range).
    let ocean_mask_slot = select(input.color.a, ocean.spray_planes[0].z, ocean.authored_plane.w > 0.5);
    output.ocean_vertex = select(0.0, 2.0 + ocean_mask_slot, ocean_vertex);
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

// Mode 5 only: immutable indexed-vertex table. No material or lightmap
// lookup per fragment. Two FP16 texels preserve integer and fractional parts.
fn material_gi_vertex_coord(index:u32,instance:u32)->vec3<f32> {
    if (!ENABLE_VOXEL_GI || voxel_gi.origin_enabled.w <= 4.5 || instance != 0u) {return vec3<f32>(0.0);}
    let dim=textureDimensions(voxel_gi_area);
    if (index>=dim.x*dim.y*dim.z/2u) {return vec3<f32>(0.0);}
    let i=index*2u;
    let p=vec3<i32>(i32(i%dim.x),i32((i/dim.x)%dim.y),i32(i/(dim.x*dim.y)));
    let a=textureLoad(voxel_gi_area,p,0);
    let b=textureLoad(voxel_gi_area,p+vec3<i32>(1,0,0),0);
    return vec3<f32>(a.xy+b.xy,a.z);
}
@vertex fn vs_main(input: VertexIn, @builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index:u32) -> VertexOut {
    var output=world_vertex(input, instance_index, 0xffffffffu);
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        output.sky_dir_ao=vec4<f32>(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if (ao_uv.x >= 0.0 && output.ocean_vertex <= 0.5) {
        output.ocean_uv_m = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}

@vertex fn vs_main_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) vertex_index:u32,
) -> VertexOut {
    var output=world_vertex(input, instance_index, legacy_dlight_surface_id);
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        output.sky_dir_ao=vec4<f32>(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if (ao_uv.x >= 0.0 && output.ocean_vertex <= 0.5) {
        output.ocean_uv_m = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}

// Only the OceanSurface PSO and its wireframe overlay (`ocean_surface_variant`,
// Enhanced layout whatever the world family) use these entries, and they draw
// only clipmap vertices. Ordinary vs_main has no clipmap code.
@vertex fn vs_ocean(input: VertexIn, @builtin(instance_index) instance_index: u32, @builtin(vertex_index) vertex_index:u32) -> VertexOut {
    var output=ocean_world_vertex(input, instance_index, 0xffffffffu);
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        output.sky_dir_ao=vec4<f32>(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    return output;
}

@vertex fn vs_ocean_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
    @builtin(vertex_index) vertex_index:u32,
) -> VertexOut {
    var output=ocean_world_vertex(input, instance_index, legacy_dlight_surface_id);
    if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5) {
        output.sky_dir_ao=vec4<f32>(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    return output;
}

// Submerged Hybrid draws Blue Water's own clipmap (`OceanVertex`: offset from
// its level's frame in metres, level) with this shader, so only the mesh comes
// from Blue Water while the displacement and material stay the Godot ones.
struct NativeOceanVertexIn {
    @location(0) position: vec2<f32>,
    @location(1) level: vec2<f32>,
};

fn native_ocean_mod2(x: vec2<f32>) -> vec2<f32> {
    return x - 2.0 * floor(x * 0.5);
}

// Blue Water's `surface.wgsl` vertex placement, verbatim: each level snapped to
// its own lattice, a ring's inner edge on the finer level's frame, and the
// geomorph that closes the 2:1 seam at a level's outer row. Returns metres.
fn native_ocean_grid(input: NativeOceanVertexIn) -> vec2<f32> {
    let levels = i32(ocean.native_clipmap.y);
    let segments = ocean.native_clipmap.x;
    let level = i32(clamp(input.level.x, 0.0, f32(levels - 1)));
    let frame = ocean.native_frames[level];
    let finer = ocean.native_frames[max(level - 1, 0)];
    let cell = frame.z;
    let lattice = input.position * frame.w;
    let inner = max(abs(lattice.x), abs(lattice.y)) <= segments / 4.0 && level > 0;
    let index = lattice + select(vec2<f32>(0.0), (finer.xy - frame.xy) * frame.w, inner);
    let snapped = frame.xy + index * cell;
    let reach = max(abs(snapped.x - ocean.native_clipmap.z), abs(snapped.y - ocean.native_clipmap.w))
        / (cell * (segments / 2.0));
    let receding = select(0.0, ocean.native_detail.y, level == i32(ocean.native_detail.x));
    let morph = max(smoothstep(0.6, 0.85, reach), receding);
    return snapped - native_ocean_mod2(index) * morph * cell;
}

@vertex fn vs_ocean_native(input: NativeOceanVertexIn) -> VertexOut {
    var output: VertexOut;
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let unfolded = native_ocean_grid(input) * units_per_meter;
    // The Godot clipmap's fold onto the pool rectangle (`ocean_clipmap_position`):
    // an unmasked pool has no fragment outline test, only this clamp.
    let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let folded = select(unfolded, clamp(unfolded, ocean.authored_bounds.xy, ocean.authored_bounds.zw),
        promoted_dynamic && !sky_enabled);
    let source_position = vec3<f32>(folded.x, ocean.native_detail.z, folded.y);
    let ocean_sample = sample_ocean_displacement(source_position, true,
        ocean.native_clipmap.zw * units_per_meter);
    let world_position = source_position + ocean_sample.xyz * units_per_meter;
    output.clip_position = camera.view_proj * vec4<f32>(world_position, 1.0);
    if (output.clip_position.w > 0.0) {
        // As `world_vertex`: water past the far plane keeps its screen position.
        output.clip_position.z = max(output.clip_position.z, output.clip_position.w * 0.000001);
    }
    output.uv = vec2<f32>(0.0);
    output.lightmap_uv = vec2<f32>(0.0);
    output.color = vec4<f32>(1.0);
    output.sky_dir_ao = vec4<f32>(world_position - camera.camera_pos_time.xyz, -1.0);
    output.world_position = world_position;
    output.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    output.shell_kind = 0u;
    output.shell_fog = vec2<f32>(0.0, local_fog_row(world_position));
    output.ocean_wave_height = ocean_sample.w;
    output.ocean_uv_m = source_position.xz / units_per_meter;
    output.ocean_vertex = 2.0 + ocean.native_detail.w;
    output.pbr_lightgrid_direction = vec4<f32>(0.0);
    output.pbr_lightgrid_lighting = vec4<f32>(0.0);
    output.vertex_dlight = vec3<f32>(0.0);
    output.legacy_dlight_bits = 0u;
    output.baked_sun_fit = vec4<f32>(0.0);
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
    var output=sky_vertex(input, instance_index, 0xffffffffu);
    output.sky_dir_ao=vec4<f32>(output.world_position-camera.camera_pos_time.xyz,output.sky_dir_ao.w);
    return output;
}

@vertex fn vs_sky_legacy(
    input: VertexIn,
    @location(6) legacy_dlight_surface_id: u32,
    @builtin(instance_index) instance_index: u32,
) -> VertexOut {
    var output=sky_vertex(input, instance_index, legacy_dlight_surface_id);
    output.sky_dir_ao=vec4<f32>(output.world_position-camera.camera_pos_time.xyz,output.sky_dir_ao.w);
    return output;
}

// @djk-include materials/pbr_surface.wgsl#geometric_frame

// @djk-include lighting/shadow_sampling.wgsl#sample_shadow_map_bevy_hardware

fn sample_cascade_shadow_legacy(input: VertexOut, normal: vec3<f32>, cascade: i32) -> f32 {
    let clip = shadow_settings.view_proj[u32(cascade)] * vec4<f32>(input.world_position, 1.0);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    ) {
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
            visibility += textureSampleCompare(
                shadow_texture,
                shadow_sampler,
                uv + offset,
                cascade,
                ndc.z - bias
            );
        }
    }
    return visibility / 9.0;
}

fn sample_cascade_shadow_bevy(input: VertexOut, normal: vec3<f32>, cascade: i32) -> f32 {
    if shadow_settings.params.w > 1.5 {
        return sample_dynamic_cascade(input.world_position, normal, cascade);
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[u32(cascade)];
    // Bevy stores direction_to_light; JKA stores light travel direction, so negate it.
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let offset_position = vec4<f32>(input.world_position + normal_offset + depth_offset, 1.0);
    let clip = shadow_settings.view_proj[u32(cascade)] * offset_position;
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < vec2<f32>(-1.0)) || ndc.z < 0.0 || any(ndc > vec3<f32>(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    let moving = sample_dynamic_cascade(input.world_position, normal, cascade);
    let static_vis = sample_shadow_map_bevy_castano(uv, ndc.z, cascade);
    // Original lightmaps already contain static shadowing. Only darken for
    // newly blocked sunlight, using static visibility as an admission gate.
    if shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5 {
        return 1.0 - (1.0 - moving) * static_vis;
    }
    return min(static_vis, moving);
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
    // Only the cascade's X/Y footprint bounds the sky map. The encoded sky depth is
    // valid for any receiver Z (it is atan-mapped, not clipped), and a receiver
    // outside the footprint is left to the shadow-map path, which also reports lit.
    // Rejecting on Z here made a receiver at the edge of a view-dependent Z range
    // read as "no sky", so lighting changed with camera orientation.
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
    if (!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u) {
        return 1.0;
    }
    if (shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let camera_depth = max(
        dot(
            input.world_position - camera.camera_pos_time.xyz,
            normalize(shadow_settings.camera_forward.xyz)
        ),
        0.0
    );

    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = i32(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0i;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1i; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2i; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3i; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[u32(cascade)]) {
        return 1.0;
    }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(input, normal, cascade);
        let next_cascade = cascade + 1i;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[u32(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(input, normal, next_cascade);
                visibility = mix(
                    visibility,
                    next_visibility,
                    (camera_depth - next_near_bound) / (this_far_bound - next_near_bound)
                );
            }
        }
        let sky = shader_sun_sky_admission(input, cascade);
        if shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5 {
            return 1.0 - (1.0 - visibility) * sky;
        }
        return visibility * sky;
    }

    var visibility = sample_cascade_shadow_legacy(input, normal, cascade);
    if (cascade < 2i && cascade + 1i < cascade_count) {
        let split = shadow_settings.split_depths[u32(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
            let next_visibility = sample_cascade_shadow_legacy(input, normal, cascade + 1i);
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
    // Bias in world units. A fixed normalized-depth bias erases human-sized
    // shadows at distance because perspective depth is reciprocal distance.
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
    if (opaque_visibility <= 0.0 || shadow_settings.params.w > 1.1 || (lighting_settings.feature_flags.z & 0x200u) == 0u) {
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

struct LegacyDynamicLighting {
    diffuse_factor: vec3<f32>,
    wet_specular: vec3<f32>,
};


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
        // rmoMap is R=roughness, G=metalness, B=ambient occlusion. Both
        // roughness_texture and metallic_texture point at the same packed image,
        // so sample it once instead of doing two identical fetches.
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
        // Rend2's gloss workflow stores glossiness in specular alpha. Only use
        // it when no roughness/RMO map is present; authored roughness wins.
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

    // Rend2 defines roughness=0 as mirror-like. Avoid the GGX singularity but
    // keep enough range for polished metals to produce tight highlights.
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



// Bevy's non-bindless/single-texture LightProbe query and irradiance-volume
// sampler. The map adapter supplies one volume, but the runtime behavior matches
// Bevy's bounded unit-cube probe model, per-axis falloff weighting, intensity,
// clamp-to-texel-center atlas sampling and Valve ambient-cube N² basis.
struct BevyIrradianceVolumeSample {
    irradiance: vec3<f32>,
    weight: f32,
};

fn bevy_irradiance_volume_light(world_position: vec3<f32>, N: vec3<f32>) -> BevyIrradianceVolumeSample {
    var result: BevyIrradianceVolumeSample;
    result.irradiance = vec3<f32>(0.0);
    result.weight = 0.0;
    if (!ENABLE_IRRADIANCE_VOLUME || irradiance_volume_info.volume_enabled_pad.x < 0.5) {
        return result;
    }

    // Direct port of Bevy light_probe_iterator_next()'s probe-space containment
    // and falloff weight calculation. Probe space is a 1x1x1 cube at ±0.5.
    let probe_space_pos = (irradiance_volume_info.light_from_world * vec4<f32>(world_position, 1.0)).xyz;
    let falloff = max(irradiance_volume_info.falloff_intensity.xyz, vec3<f32>(0.0001));
    let axis_weights = clamp(
        (vec3<f32>(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        vec3<f32>(0.0),
        vec3<f32>(1.0)
    );
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if (weight == 0.0) {
        return result;
    }

    // Match Bevy: derive the logical probe resolution from the packed 3D
    // texture itself instead of duplicating dimensions in probe metadata.
    let atlas_resolution = vec3<f32>(textureDimensions(irradiance_volume));
    let resolution = atlas_resolution / vec3<f32>(1.0, 2.0, 3.0);
    // Direct port of Bevy irradiance_volume_light(): clamp to voxel centers to
    // keep hardware trilinear filtering from bleeding across packed cube faces.
    let stp = clamp(
        (probe_space_pos + vec3<f32>(0.5)) * resolution,
        vec3<f32>(0.5),
        resolution - vec3<f32>(0.5)
    );
    let uvw = stp / atlas_resolution;
    let normal = normalize(N);
    let neg_offset = select(vec3<f32>(0.0), vec3<f32>(0.5), normal < vec3<f32>(0.0));
    let uvw_x = uvw + vec3<f32>(0.0, neg_offset.x, 0.0);
    let uvw_y = uvw + vec3<f32>(0.0, neg_offset.y, 1.0 / 3.0);
    let uvw_z = uvw + vec3<f32>(0.0, neg_offset.z, 2.0 / 3.0);
    let rgb_x = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_x, 0.0).rgb;
    let rgb_y = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_y, 0.0).rgb;
    let rgb_z = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_z, 0.0).rgb;
    let NN = normal * normal;

    // Bevy accumulates weighted probes then divides by total weight. With this
    // map's one source volume that normalization cancels the non-zero weight,
    // but retaining the exact weighted form keeps the probe-management semantics
    // faithful and makes the boundary/containment behavior identical.
    let weighted = (rgb_x * NN.x + rgb_y * NN.y + rgb_z * NN.z)
        * irradiance_volume_info.falloff_intensity.w * weight;
    result.irradiance = weighted / weight;
    result.weight = weight;
    return result;
}

// Source common_fxc.h bumpBasis, and the frame about the normal that the RC
// lightmap bake (rnm_bake.wgsl rnm_frame) rotated it by.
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

fn rnm_layer(uv: vec2<f32>, layer: i32) -> vec3<f32> {
    var dims = vec2<i32>(textureDimensions(gi_atlas_texture));
    var origin = vec2<i32>(0);
    var slice = layer;
    let grid = vec4<u32>(voxel_gi.inv_cell);
    if (voxel_gi.origin_enabled.w > 2.5 && voxel_gi.origin_enabled.w < 3.5 && grid.x != 0u) {
        let page = material.wave_funcs.w;
        if (page == 0u || page > grid.w || all(dims == vec2<i32>(1))) { return vec3<f32>(0.0); }
        let slot = (page - 1u) * 4u + u32(layer);
        dims = vec2<i32>(grid.yz);
        let stride = (dims + 127) / 128 * 128;
        origin = vec2<i32>(i32(slot % grid.x), i32(slot / grid.x)) * stride;
        slice = 0;
    }
    let at = uv * vec2<f32>(dims) - 0.5;
    let p = vec2<i32>(floor(at)); let f = fract(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, vec2(0), dims - 1), slice, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1, 0), vec2(0), dims - 1), slice, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(0, 1), vec2(0), dims - 1), slice, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1, 1), vec2(0), dims - 1), slice, 0).rgb;
    return max(mix(mix(a, b, f.x), mix(c, d, f.x), f.y), vec3<f32>(0.0));
}
// Packed atlas: keep interpolation within its authored page tile, even if
// the adjacent tile contains unrelated surfaces. Native page mode is unchanged.
fn surfel_atlas_layer(uv: vec2<f32>) -> vec3<f32> {
    let atlas_grid = vec4<u32>(voxel_gi.inv_cell);
    if (atlas_grid.x == 0u) { return rnm_layer(uv, 0); }
    let page_plus_one = material.wave_funcs.w;
    if (page_plus_one == 0u || page_plus_one > atlas_grid.w) { return vec3<f32>(0.0); }
    let page = page_plus_one - 1u;
    let tile = vec2<i32>(atlas_grid.yz);
    let origin = vec2<i32>(i32(page % atlas_grid.x), i32(page / atlas_grid.x)) * tile;
    let at = uv * vec2<f32>(tile) - 0.5;
    let p = vec2<i32>(floor(at)); let f = fract(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, vec2(0), tile - 1), 0, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1,0), vec2(0), tile - 1), 0, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(0,1), vec2(0), tile - 1), 0, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + vec2(1,1), vec2(0), tile - 1), 0, 0).rgb;
    return max(mix(mix(a,b,f.x),mix(c,d,f.x),f.y),vec3<f32>(0.0));
}
// Surfel probe grid (method 4, surfel_gi/probes.wgsl): world-space ambient
// cubes for receivers without BSP lightmap UVs. Six face slabs stacked in Z
// (+X,-X,+Y,-Y,+Z,-Z); a = face coverage. Returns premultiplied rgb and the
// N^2-weighted coverage; texel centres are clamped per slab, as Bevy's
// irradiance volume does, so filtering never crosses faces.
fn rc_probe_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    if (voxel_gi.bounds_strength.y < 1.5) { return vec4<f32>(0.0); }
    let dims = vec3<f32>(textureDimensions(voxel_gi_point));
    let lanes = select(1.0, 2.0, voxel_gi.bounds_strength.z > 1.5);
    let res = vec3<f32>(dims.x / lanes, dims.y, dims.z / 6.0);
    // Lattice point i sits at origin + i * spacing, i.e. at texel centre i.
    let cell = (position + n * 8.0 - voxel_gi.origin_enabled.xyz) / voxel_gi.bounds_strength.x + 0.5;
    let stp = clamp(cell, vec3<f32>(0.5), res - vec3<f32>(0.5));
    let nn = n * n;
    let fx = select(0.0, 1.0, n.x < 0.0);
    let fy = select(2.0, 3.0, n.y < 0.0);
    let fz = select(4.0, 5.0, n.z < 0.0);
    let sx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fx * res.z) / dims, 0.0);
    let sy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fy * res.z) / dims, 0.0);
    let sz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fz * res.z) / dims, 0.0);
    let first = sx * nn.x + sy * nn.y + sz * nn.z;
    if lanes < 1.5 { return first; }
    let offset = vec3<f32>(0.5, 0.0, 0.0);
    let dx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fx * res.z) / dims + offset, 0.0);
    let dy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fy * res.z) / dims + offset, 0.0);
    let dz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, vec3<f32>(stp.xy, stp.z + fz * res.z) / dims + offset, 0.0);
    let second = dx * nn.x + dy * nn.y + dz * nn.z;
    let sum = select(vec3<f32>(0.0), first.rgb / max(first.a, 0.05), first.a > 0.05)
        + select(vec3<f32>(0.0), second.rgb / max(second.a, 0.05), second.a > 0.05);
    return vec4<f32>(sum, select(0.0, 1.0, max(first.a, second.a) > 0.05));
}
fn rc_probe_covers(input: VertexOut) -> bool {
    return rc_probe_irradiance(input.world_position, normalize(input.world_normal)).a > 0.05;
}
// Whether voxel_probe_indirect's active RC receiver can light this fragment.
// Fully Realtime shrinks its flat ambient only there. Screen methods and the
// lightmap bake keep their previous whole-world ownership.
fn rc_receiver_covered(input: VertexOut) -> bool {
    if (!ENABLE_VOXEL_GI || camera.render_flags.x != 0u || voxel_gi.origin_enabled.w < 0.5) {
        return false;
    }
    if (voxel_gi.origin_enabled.w > 4.5) {
        let c = input.sky_dir_ao.xyz;
        let dims = vec3<f32>(textureDimensions(voxel_gi_point));
        let page = round(c.z);
        return !(page < 1.0 || page > dims.z || abs(c.z - page) > 0.001 || input.ocean_vertex > 0.0 || input.shell_kind != 0u
            || any(c.xy < vec2<f32>(0.0)) || any(c.xy > dims.xy));
    }
    if (voxel_gi.origin_enabled.w > 3.5) {
        if voxel_gi.bounds_strength.z < 0.0 { return false; } // dynamic-only GI does not replace world ambient
        let lm = input.lightmap_uv;
        let atlas = !(any(lm < vec2<f32>(0.0)) || any(lm > vec2<f32>(1.0))
            || all(textureDimensions(gi_atlas_texture) == vec2<u32>(1u))
            || !lightmapped_shadow_receiver(input));
        return atlas || (input.ocean_vertex <= 0.0 && input.shell_kind == 0u && rc_probe_covers(input));
    }
    return voxel_gi.origin_enabled.w > 1.5;
}
fn voxel_probe_indirect(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> vec3<f32> {
    if (!ENABLE_VOXEL_GI
        || camera.render_flags.x != 0u
        || voxel_gi.origin_enabled.w < 0.5) {
        return vec3<f32>(0.0);
    }

    var n = normalize(input.world_normal);
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if (ENABLE_PBR) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        n = surface.n;
        if ((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u) {
            diffuse_weight = 1.0 - surface.metallic;
            ambient_occlusion = surface.ao;
        }
    }
    // Material texture-space resolve (mode 5). Chart addresses come from
    // unwrapped BASE material UVs, never from authored BSP lightmap UVs.
    // A 3D slice is sampled at its exact center: hardware bilinear XY, no
    // mixing across pages. Each chart has the bake rasterizer's own gutters.
    if (voxel_gi.origin_enabled.w > 4.5) {
        let c=input.sky_dir_ao.xyz;
        let dims=vec3<f32>(textureDimensions(voxel_gi_point));
        let page=round(c.z);
        if (page<1.0 || page>dims.z || abs(c.z-page)>0.001 || input.ocean_vertex>0.0 || input.shell_kind!=0u
            || any(c.xy<vec2<f32>(0.0)) || any(c.xy>dims.xy)) {return vec3<f32>(0.0);}
        let coord=vec3<f32>(c.xy/dims.xy,(page-0.5)/dims.z);
        let incoming=max(textureSampleLevel(voxel_gi_point,static_lightgrid_sampler,coord,0.0).rgb,vec3<f32>(0.0));
        return incoming*albedo*diffuse_weight*ambient_occlusion*(voxel_gi.bounds_strength.w/3.141592653589793);
    }
    // Surfel surface-space resolve (mode 4). Slot 34 is a native BSP page
    // with physical diffuse irradiance. Missing/inline pages bind the 1x1
    // white fallback, which MUST NOT be interpreted as illumination.
    if (voxel_gi.origin_enabled.w > 3.5) {
        let lm = input.lightmap_uv;
        if (any(lm < vec2<f32>(0.0)) || any(lm > vec2<f32>(1.0))
            || all(textureDimensions(gi_atlas_texture)==vec2<u32>(1u))
            || !lightmapped_shadow_receiver(input)) {
            // No lightmap texel (vertex-lit props, misc_models): read the
            // same surfel cache through the world-space probe grid.
            if (input.ocean_vertex > 0.0 || input.shell_kind != 0u) { return vec3<f32>(0.0); }
            let probe = rc_probe_irradiance(input.world_position, n);
            if (probe.a <= 0.05) { return vec3<f32>(0.0); }
            return probe.rgb / probe.a * albedo * diffuse_weight * ambient_occlusion
                * (voxel_gi.bounds_strength.w / 3.141592653589793);
        }
        return surfel_atlas_layer(lm) * albedo * diffuse_weight * ambient_occlusion
            * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    // RC lightmap bake (mode 3, radiance_cascades/rnm_bake.wgsl): the page's
    // slot-34 layers hold flat irradiance and the three Source bump-basis
    // irradiances. Normal-mapped materials blend the basis layers exactly as
    // Source LightmappedGeneric (lightmappedgeneric_ps2_3_x.h: clamped dots
    // with the basis, squared, normalized by their sum); others use the flat
    // layer, as Source's unbumped lightmaps do.
    if (voxel_gi.origin_enabled.w > 2.5) {
        let lm = input.lightmap_uv;
        if (lm.x < 0.0 || all(textureDimensions(gi_atlas_texture) == vec2<u32>(1u))) { return vec3<f32>(0.0); }
        var incoming = rnm_layer(lm, 0);
        if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u) {
            let frame = rnm_frame(normalize(input.world_normal));
            var dp = vec3<f32>(saturate(dot(n, frame * RNM_BASIS[0])),
                saturate(dot(n, frame * RNM_BASIS[1])), saturate(dot(n, frame * RNM_BASIS[2])));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if (sum > 1e-5) {
                incoming = (dp.x * rnm_layer(lm, 1) + dp.y * rnm_layer(lm, 2) + dp.z * rnm_layer(lm, 3)) / sum;
            }
        }
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    // RC uses the two optional GI slots as screen-space one-slice images
    // (not voxel probes). Check the reconstructed receiver against this
    // material fragment to reject different-depth, displaced and portal hits.
    if (voxel_gi.origin_enabled.w > 1.5) {
        let size = textureDimensions(voxel_gi_point);
        let pixel = vec2<u32>(input.clip_position.xy);
        if (any(pixel >= size.xy)) { return vec3<f32>(0.0); }
        let coord = vec3<i32>(vec2<i32>(pixel), 0);
        let relative = textureLoad(voxel_gi_area, coord, 0);
        let current = input.world_position - camera.camera_pos_time.xyz;
        // Two half-float ULPs at distance, plus a small raster tolerance.
        if (relative.w < 0.5 || distance(relative.xyz, current) > max(1.0, length(current) * 0.002)) {
            return vec3<f32>(0.0);
        }
        let incoming = max(textureLoad(voxel_gi_point, coord, 0).rgb, vec3<f32>(0.0));
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    return vec3<f32>(0.0);
}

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
    if (drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog) {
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

// Fog colour (rgb) and amount (a) for this surface's fog assignment. Shared by
// the separate BSP fog pass and the promoted ocean so both use one equation.
fn legacy_fog_color_amount(world_position: vec3<f32>, fog_row: f32) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = select(
        vec3<f32>(0.55, 0.62, 0.70),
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

// The promoted GodotOcean surface is drawn by its own pipeline after (and
// displaced away from) the flat BSP water, so neither the in-stage path nor the
// depth-EQUAL separate fog pass can reach it. Like entities and grass, it fogs
// itself here with the same curves as legacy_separate_fog.
fn apply_ocean_legacy_fog(color: vec4<f32>, world_position: vec3<f32>, fog_row: f32) -> vec4<f32> {
    let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if (legacy_fog.values.x < 0.5 || drawfog_mode < 0.5) {
        return color;
    }
    if (map_has_authored_fog && !has_map_fog) {
        return color;
    }
    if (!map_has_authored_fog && !has_override) {
        return color;
    }
    // The ocean is drawn after the depth/policy prepass that drives the
    // fullscreen global fog pass, so it fogs itself in both Legacy modes.
    let fog = legacy_fog_color_amount(world_position, fog_row);
    return vec4<f32>(mix(color.rgb, fog.rgb, fog.a), color.a);
}

// @djk-include lighting/reflections.wgsl#material_matches_planar_plane

// @djk-include lighting/reflections.wgsl#planar_slot_for_surface

fn ocean_cubic_weights(a: f32) -> vec4<f32> {
    let a2 = a*a;
    let a3 = a2*a;
    return vec4<f32>(
        -a3 + a2*3.0 - a*3.0 + 1.0,
        a3*3.0 - a2*6.0 + 4.0,
        -a3*3.0 + a2*3.0 + a*3.0 + 1.0,
        a3
    ) / 6.0;
}

// Fast third-order B-spline filtering, translated directly from the upstream
// GodotOceanWaves shader / GPU Gems 2 implementation.
fn ocean_texture_bicubic(coords: vec3<f32>) -> vec4<f32> {
    let dims_u = textureDimensions(ocean_normal, 0);
    let dims = vec2<f32>(f32(dims_u.x), f32(dims_u.y));
    let dims_inv = vec2<f32>(1.0) / dims;
    let uv_texel = coords.xy * dims + vec2<f32>(0.5);
    let fuv = fract(uv_texel);
    let wx = ocean_cubic_weights(fuv.x);
    let wy = ocean_cubic_weights(fuv.y);
    let g = vec4<f32>(
        wx.x + wx.y,
        wx.z + wx.w,
        wy.x + wy.y,
        wy.z + wy.w
    );
    let base = floor(uv_texel);
    let h = vec4<f32>(
        wx.y / max(g.x, 1e-8) - 1.5 + base.x,
        wx.w / max(g.y, 1e-8) + 0.5 + base.x,
        wy.y / max(g.z, 1e-8) - 1.5 + base.y,
        wy.w / max(g.w, 1e-8) + 0.5 + base.y
    ) * vec4<f32>(dims_inv.x, dims_inv.x, dims_inv.y, dims_inv.y);
    let w = vec2<f32>(
        g.x / max(g.x + g.y, 1e-8),
        g.z / max(g.z + g.w, 1e-8)
    );
    let layer = i32(coords.z);
    let bottom = mix(
        textureSampleLevel(ocean_normal, ocean_sampler, vec2<f32>(h.y, h.w), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, vec2<f32>(h.x, h.w), layer, 0.0),
        w.x
    );
    let top = mix(
        textureSampleLevel(ocean_normal, ocean_sampler, vec2<f32>(h.y, h.z), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, vec2<f32>(h.x, h.z), layer, 0.0),
        w.x
    );
    return mix(bottom, top, w.y);
}

fn ocean_smith_masking_shadowing(cos_theta: f32, alpha: f32) -> f32 {
    let safe_sin = sqrt(max(1.0 - cos_theta*cos_theta, 1e-8));
    let a = cos_theta / max(alpha * safe_sin, 1e-8);
    let a_sq = a*a;
    return select(0.0, (1.0 - 1.259*a + 0.396*a_sq) / max(3.535*a + 2.181*a_sq, 1e-8), a < 1.6);
}

fn ocean_ggx_distribution(cos_theta: f32, alpha: f32) -> f32 {
    let a_sq = alpha*alpha;
    let d = 1.0 + (a_sq - 1.0) * cos_theta * cos_theta;
    return a_sq / max(3.14159265359 * d*d, 1e-8);
}

// Godot's environment/specular response: authored planar reflections first,
// then a configured reflection probe, then the actual map skybox. Directional
// environment sampling obeys the renderer's reflection-quality setting; map-sky
// diffuse ambient remains available even with reflections disabled.
fn ocean_environment(input: VertexOut, n: vec3<f32>, view_dir: vec3<f32>, ibl_roughness: f32) -> vec3<f32> {
    if (ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.z > 0.5) {
        let slot = planar_slot_for_surface(input, false);
        if (slot >= 0) {
            let tilt = n - vec3<f32>(0.0, sign(n.y), 0.0);
            let perturb = (camera.view_proj * vec4<f32>(tilt, 0.0)).xy * vec2<f32>(1.0,-1.0);
            let offset = clamp(perturb, vec2<f32>(-1.0), vec2<f32>(1.0)) * planar_reflection.viewport.xy * ocean_optics.params.y;
            return sample_planar_reflection(input.clip_position.xy + offset, slot, ibl_roughness > 0.25).rgb;
        }
    }
    if (ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u) {
        let reflection = reflect(-view_dir, n);
        let jka_reflection = normalize(vec3<f32>(reflection.x, -reflection.z, reflection.y));
        let mip_count = max(textureNumLevels(reflection_probe_texture), 1u);
        let lod = clamp(ibl_roughness, 0.0, 1.0) * f32(mip_count - 1u);
        return textureSampleLevel(
            reflection_probe_texture,
            reflection_probe_sampler,
            jka_reflection,
            lod
        ).rgb;
    }
    if ((lighting_settings.feature_flags.w & 255u) >= 1u && ocean.sky_ambient.w > 0.5) {
        return sample_map_sky_renderer(reflect(-view_dir, n), ibl_roughness);
    }
    return vec3<f32>(0.0);
}

fn ocean_dynamic_lighting(
    input: VertexOut,
    n: vec3<f32>,
    view_dir: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
) -> vec3<f32> {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }
    let cluster = cluster_for_fragment(input);
    var illumination = vec3<f32>(0.0);
    let f0 = vec3<f32>(0.02);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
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
        let ndotl = max(dot(n, l), 0.0);
        let h = normalize(view_dir + l);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            illumination += albedo
                * light.color_intensity.rgb
                * light_scalar
                * emitter_visibility(light, l)
                * local_light_shadow_rgb(light, input.world_position, n);
            continue;
        }
        if (ndotl <= 0.0) {
            continue;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emitter_visibility(light, l)
            * local_light_shadow_rgb(light, input.world_position, n)
            * local_light_surface_scale(light);
        let ndf = distribution_ggx(n, h, roughness);
        let g = geometry_smith(n, view_dir, l, roughness);
        let f = fresnel_schlick(max(dot(h, view_dir), 0.0), f0);
        let ndotv = max(dot(n, view_dir), 1e-4);
        let specular = (ndf * g / max(4.0 * ndotv * ndotl, 1e-4)) * f;
        let diffuse = (vec3<f32>(1.0) - f) * albedo / 3.14159265359;
        illumination += (diffuse + specular) * radiance * ndotl;
    }
    return illumination;
}

fn ocean_indirect_lighting(input: VertexOut, n: vec3<f32>, albedo: vec3<f32>) -> vec3<f32> {
    // Baseline comes from this map's sky, not a fixed reference-demo color.
    var indirect = albedo * ocean.sky_ambient.rgb * 0.68;

    // When the user enables the Bevy irradiance-volume path, let the BSP
    // lightgrid own diffuse indirect illumination. This makes indoor/covered
    // water respond to the actual map instead of remaining open-sky bright.
    if (ENABLE_IRRADIANCE_VOLUME && irradiance_volume_info.volume_enabled_pad.x > 0.5) {
        let probe = bevy_irradiance_volume_light(input.world_position, n);
        if (probe.weight > 0.0) {
            indirect = probe.irradiance * albedo;
        }
    }

    return indirect;
}

// Reproduce the authored blend against the captured scene. Transparency may
// live in RGB (screen/additive/modulate), independent of texture/alphaGen alpha.
fn ocean_authored_blend_factor(id: u32, src: vec4<f32>, dst: vec4<f32>) -> vec3<f32> {
    switch id {
        case 0u: { return vec3<f32>(0.0); }
        case 1u: { return vec3<f32>(1.0); }
        case 2u: { return src.rgb; }
        case 3u: { return vec3<f32>(1.0)-src.rgb; }
        case 4u: { return vec3<f32>(src.a); }
        case 5u: { return vec3<f32>(1.0-src.a); }
        case 6u: { return dst.rgb; }
        case 7u: { return vec3<f32>(1.0)-dst.rgb; }
        case 8u: { return vec3<f32>(dst.a); }
        case 9u: { return vec3<f32>(1.0-dst.a); }
        default: { return vec3<f32>(min(src.a,1.0-dst.a)); }
    }
}

fn ocean_authored_blend(src: vec4<f32>, dst: vec4<f32>, factors: vec2<u32>) -> vec3<f32> {
    return src.rgb * ocean_authored_blend_factor(factors.x,src,dst)
        + dst.rgb * ocean_authored_blend_factor(factors.y,src,dst);
}

// Wind-foam transport is one shared field. At slower mesh LODs, its *visible*
// transport state is cached on the same 32/24 Hz snapshots as displacement.
// The expensive transport compute still runs once globally at the live rate.
fn ocean_windrow_lod(index: u32, live_offset: u32, middle: f32, far: f32) -> f32 {
    if (far >= 1.0) {return ocean_windrow_far[index];}
    if (middle >= 1.0 && far <= 0.0) {return ocean_windrow_medium[index];}
    if (middle <= 0.0) {return ocean_windrow[live_offset+index];}
    if (far > 0.0) {return mix(ocean_windrow_medium[index],ocean_windrow_far[index],far);}
    return mix(ocean_windrow[live_offset+index],ocean_windrow_medium[index],middle);
}

// r_underwaterReflections (ocean.hybrid_eye.z): seen from below, the surface
// mirrors the submerged scene (total internal reflection outside Snell's
// window). Traced through the ocean optics capture (colour + linear depth,
// 1e6 sentinel for no receiver) that the transmission already reads. `n`
// faces the camera below; rgb the mirrored scene, a its hit confidence.
fn ocean_underwater_mirror(world: vec3<f32>, n: vec3<f32>, view_dir: vec3<f32>) -> vec4<f32> {
    if (ocean.hybrid_eye.z < 0.5) { return vec4<f32>(0.0); }
    let direction = reflect(-view_dir, n);
    // Only rays back down into the water reach the submerged scene.
    if (direction.y > -1e-3) { return vec4<f32>(0.0); }
    let eye = camera.camera_pos_time.xyz;
    let forward = camera.camera_forward.xyz;
    let dims = vec2<f32>(textureDimensions(ocean_scene));
    let units = max(ocean.ocean_info.z, 1.0);
    let limit = 100.0 * units;
    var previous = 0.5;
    for (var i = 1u; i <= 24u; i += 1u) {
        let fraction = f32(i) / 24.0;
        let along = max(fraction * fraction * limit, 1.0);
        let point = world + direction * along;
        let clip = camera.view_proj * vec4<f32>(point, 1.0);
        if (clip.w <= 1e-4) { break; }
        let uv = vec2<f32>(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        if (any(uv < vec2<f32>(0.002)) || any(uv > vec2<f32>(0.998))) { break; }
        let scene = textureLoad(ocean_scene_depth, vec2<i32>(uv * dims), 0).r;
        if (scene < 999999.0 && dot(point - eye, forward) >= scene) {
            var low = previous;
            var high = along;
            for (var s = 0u; s < 5u; s += 1u) {
                let middle = (low + high) * 0.5;
                let probe = world + direction * middle;
                let c = camera.view_proj * vec4<f32>(probe, 1.0);
                let u = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
                let d = textureLoad(ocean_scene_depth, vec2<i32>(clamp(u, vec2<f32>(0.0), vec2<f32>(0.999)) * dims), 0).r;
                if (d < 999999.0 && dot(probe - eye, forward) >= d) { high = middle; } else { low = middle; }
            }
            let hit = world + direction * high;
            let c = camera.view_proj * vec4<f32>(hit, 1.0);
            let hit_uv = clamp(vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5), vec2<f32>(0.0), vec2<f32>(0.999));
            let receiver = textureLoad(ocean_scene_depth, vec2<i32>(hit_uv * dims), 0).r;
            // Reject foreground silhouettes and rays that jump across a depth discontinuity.
            if (receiver >= 999999.0 || abs(dot(hit - eye, forward) - receiver) > max(0.15 * units, receiver * 0.005)) {
                return vec4<f32>(0.0);
            }
            let edge = min(min(hit_uv.x, hit_uv.y), min(1.0 - hit_uv.x, 1.0 - hit_uv.y));
            return vec4<f32>(textureSampleLevel(ocean_scene, ocean_scene_sampler, hit_uv, 0.0).rgb, smoothstep(0.02, 0.08, edge));
        }
        previous = along;
    }
    return vec4<f32>(0.0);
}

fn ocean_surface_sample(input: VertexOut, below: bool) -> vec4<f32> {
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let world_m = input.ocean_uv_m;
    // True 3D view distance: directly above the water is far, not distance zero.
    let dist = distance(input.world_position, camera.camera_pos_time.xyz) / units_per_meter;
    let map_size = ocean.ocean_info.y;

    // Screen-space FFT LOD. The generated normal arrays intentionally have one
    // mip. Once a cascade spans multiple source texels per screen pixel, keeping
    // it is wasted bandwidth and aliases; fade it out and leave the analytic
    // swell as the distant normal reference. This follows altitude, FOV and
    // resolution automatically rather than inventing another horizontal ring.
    let metres_per_pixel = max(length(dpdx(world_m)), length(dpdy(world_m)));

    // An opt-in one-switch bundle for comparing the restrained BSP-derived
    // appearance to the more complete FFT/foam presentation. Individual A/B
    // controls below still work with this switch off, and can be increased
    // further when a bundle is active. No FFT, map topology or material cache
    // needs rebuilding to toggle this runtime setting.
    let visual_mode = ocean.appearance_c.x;
    let tuned_foam_detail = max(ocean.appearance_a.x, select(0.0, 1.0, visual_mode > 0.5));
    // The bundle keeps both promoted-pool foam gates: they are what keeps a
    // near-flat pond from being blanketed by the shared FFT foam field.
    let tuned_foam_activity = ocean.appearance_a.y;
    let tuned_foam_gain = max(ocean.appearance_a.z,
        select(0.0, select(1.35, 1.15, visual_mode < 1.5), visual_mode > 0.5));

    // Preserve the upstream three-cascade sum while a cascade is resolvable.
    // Near water keeps the faithful bicubic/bilinear response. Distant or tiny
    // projected detail falls to one bilinear tap, then zero taps.
    var gradient_foam = vec3<f32>(0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let coords = vec3<f32>(world_m * vec2<f32>(1.0,-1.0) * scale.xy, f32(i));
        let texels_per_metre = map_size * max(scale.x, scale.y);
        let texels_per_pixel = metres_per_pixel * texels_per_metre;
        let cascade_weight = 1.0 - smoothstep(0.75, 2.25, texels_per_pixel);
        let detail_mode = tuned_foam_detail;
        if ((cascade_weight > 0.001 || detail_mode > 0.5)
            && (abs(scale.w) > 0.0 || ocean.foam_color.a > 0.5)) {
            let bilinear_weight = min(1.0, map_size * min(scale.x, scale.y) * 0.1);
            var sample = vec4<f32>(0.0);
            if (bilinear_weight >= 0.94 || (texels_per_pixel >= 0.70 && detail_mode < 1.5)) {
                sample = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, i32(i), 0.0);
            } else {
                let bicubic = ocean_texture_bicubic(coords);
                if (bilinear_weight <= 0.01) {
                    sample = bicubic;
                } else {
                    let bilinear = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, i32(i), 0.0);
                    sample = mix(bicubic, bilinear, bilinear_weight);
                }
            }
            // Mode 1 keeps foam even when normals become subpixel; mode 2
            // keeps the complete Godot cascade response, including gradients.
            let normal_weight = select(cascade_weight, 1.0, detail_mode > 1.5);
            let foam_weight = select(cascade_weight, 1.0, detail_mode > 0.5);
            gradient_foam += vec3<f32>(sample.x * scale.w * normal_weight,
                -sample.y * scale.w * normal_weight, sample.w * foam_weight);
        }
    }

    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    gradient_foam = vec3<f32>(gradient_foam.xy + ocean.swell.xy * ocean.swell.w * ocean.swell.z * cos(phase), gradient_foam.z);
    let wave_activity = select(1.0, ocean.spray_planes[0].y, ocean.authored_plane.w > 0.5);
    // Match the wave normals to the displaced geometry, and avoid ocean-sized
    // whitecaps on an almost-flat promoted pool.
    let foam_gain = select(1.0, ocean.spray_planes[0].w, ocean.authored_plane.w > 0.5);
    let raw_foam = gradient_foam.z;
    let activity_mode = tuned_foam_activity;
    let activity_gate = select(wave_activity, 1.0, activity_mode >= 1.5);
    let heuristic_gate = select(foam_gain, 1.0, activity_mode == 1.0 || activity_mode >= 2.5);
    gradient_foam = vec3<f32>(gradient_foam.xy, raw_foam * activity_gate * heuristic_gate);
    // Whitecaps carry no distance fade.
    let breaker_foam = smoothstep(0.0, 1.0, gradient_foam.z * 0.75 * tuned_foam_gain);
    var windrow_foam = 0.0;
    if (ocean.surface.w > 0.5 && dist < 180.0 && metres_per_pixel < 0.75) {
        let windrow_uv = fract(world_m / max(ocean.ocean_info.w, 1.0));
        let windrow_layer = u32(clamp(ocean.clipmap.w, 0.0, 1.0) + 0.5);
        let windrow_size = 256u;
        let windrow_cells = windrow_size * windrow_size;
        let p = windrow_uv * f32(windrow_size) - vec2<f32>(0.5);
        let base = vec2<i32>(floor(p));
        let f = fract(p);
        let n = i32(windrow_size);
        let x0 = u32((base.x % n + n) % n);
        let y0 = u32((base.y % n + n) % n);
        let x1 = (x0 + 1u) % windrow_size;
        let y1 = (y0 + 1u) % windrow_size;
        let offset = windrow_layer * windrow_cells;
        var mid_lod = 0.0;
        var far_lod = 0.0;
        if (ocean.appearance_c.y > 0.5) {
            let half_cells=select(128.0,max(ocean.authored_plane.y,1.0),ocean.authored_plane.w > 0.5);
            let spacing=ocean.appearance_c.z;
            let world_pos=world_m*units_per_meter;
            let radius=max(abs(world_pos.x-ocean.clipmap.x),abs(world_pos.y-ocean.clipmap.y));
            let near_seam=half_cells*spacing*2.0;
            let middle_seam=half_cells*spacing*4.0;
            mid_lod=smoothstep(near_seam,near_seam+spacing*16.0,radius);
            far_lod=smoothstep(middle_seam,middle_seam+spacing*32.0,radius);
        }
        let a = ocean_windrow_lod(y0*windrow_size + x0,offset,mid_lod,far_lod);
        let b = ocean_windrow_lod(y0*windrow_size + x1,offset,mid_lod,far_lod);
        let c = ocean_windrow_lod(y1*windrow_size + x0,offset,mid_lod,far_lod);
        let d = ocean_windrow_lod(y1*windrow_size + x1,offset,mid_lod,far_lod);
        let transported = mix(mix(a,b,f.x), mix(c,d,f.x), f.y);
        // Keep thin windrows visible farther than crest foam while still fading
        // sub-texel structure before it reaches the horizon.
        windrow_foam = smoothstep(0.08, 0.72, transported) * exp(-dist*0.0022);
    }
    windrow_foam *= activity_gate * heuristic_gate;
    // FFT foam accumulates over time. Explicit zero amplitude must hide any
    // old foam immediately, including transported windrows and foam A/B modes.
    let foam_factor = (1.0 - (1.0-breaker_foam) * (1.0-windrow_foam)) * ocean.foam_color.a;
    // Foam debug is deliberately before optics, allowing an unambiguous
    // check of simulation -> promoted gates -> final shading coverage.
    if (ocean.appearance_b.w > 0.5) {
        let debug_foam = select(raw_foam,
            select(gradient_foam.z, foam_factor, ocean.appearance_b.w >= 2.5),
            ocean.appearance_b.w >= 1.5);
        return vec4<f32>(vec3<f32>(clamp(debug_foam, 0.0, 1.0)), 1.0);
    }
    // Godot fades normals to 1.5% with distance; that flattens the far sea into a
    // mirror. With full-distance detail (mode 2) keep 40% so far waves still
    // roughen the reflection and the sun's glints.
    let normal_floor = select(0.015, 0.4 * ocean.surface.y, tuned_foam_detail > 1.5);
    let normal_fade = mix(normal_floor, ocean.surface.y, exp(-dist*0.0175));
    let interaction_plane = select(ocean.authored_plane.y, ocean.spray_planes[0].x, ocean.authored_plane.w > 0.5);
    let interaction = sample_ocean_interaction(vec3<f32>(world_m.x*units_per_meter, interaction_plane, world_m.y*units_per_meter));
    if (interaction.w > 0.5) {
        return vec4<f32>(0.08+max(-interaction.x,0.0)*0.4,
            0.08+length(interaction.yz)*2.0, 0.08+max(interaction.x,0.0)*0.4, 1.0);
    }
    // Interaction slopes describe geometry, independent of FFT normal gain.
    let interaction_lod = 1.0-smoothstep(0.75,2.0,metres_per_pixel/(4.0/units_per_meter));
    var n = normalize(vec3<f32>(-gradient_foam.x*normal_fade-interaction.y*interaction_lod,
        1.0, -gradient_foam.y*normal_fade-interaction.z*interaction_lod));
    let coastal=sample_coastal(vec3<f32>(world_m.x*units_per_meter,interaction_plane,world_m.y*units_per_meter));
    n=normalize(mix(n,normalize(vec3<f32>(-coastal.slope.x-interaction.y*interaction_lod,
        1.0,-coastal.slope.y-interaction.z*interaction_lod)),coastal.field.w));
    let view_dir = normalize(camera.camera_pos_time.xyz - input.world_position);
    n = select(n, -n, below);
    let dot_nv = max(dot(n, view_dir), 2e-5);
    let authored_water = material.ocean_color.a >= 0.0;
    let roughness = clamp(select(ocean.surface.x, material.ocean_material.w,
        authored_water && material.ocean_material.w >= 0.0 && ocean.authored_plane.z < 0.5), 0.001, 1.0);
    // Shared with wet ground and puddles (weather_surface.wgsl): one water Fresnel.
    var fresnel = water_fresnel(dot_nv, roughness);
    if (authored_water && material.ocean_material.x >= 0.0) {
        let f0 = clamp(dot(material.ocean_material.rgb, vec3<f32>(1.0/3.0)), 0.0, 1.0);
        fresnel = f0 + (1.0-f0)*pow(1.0-dot_nv, 5.0);
    }
    // Water -> air: total internal reflection outside Snell's window.
    if (below && 1.333 * 1.333 * (1.0 - dot_nv * dot_nv) > 1.0) { fresnel = 1.0; }

    // Upstream keeps direct-BRDF roughness separate from environment roughness.
    // Foam makes the reflected environment rougher while clean grazing water
    // remains sharper; using the one global roughness for both was too milky.
    let ibl_roughness = clamp((1.0 - fresnel) * foam_factor + 0.4, 0.0, 1.0);

    // Map-authored q3map sun. The renderer stores light travel direction, so
    // negate it to obtain surface -> light. Intensity is normalized such that
    // the common q3map value 250 maps to the upstream reference energy 1.0.
    let light_dir = normalize(-ocean.sun_direction_intensity.xyz);
    let sun_radiance = ocean.sun_color.rgb * ocean.sun_direction_intensity.w * ocean.appearance_b.z;
    let halfway = normalize(light_dir + view_dir);
    let dot_nl = max(dot(n, light_dir), 2e-5);
    let light_mask = ocean_smith_masking_shadowing(roughness, dot_nv);
    let view_mask = ocean_smith_masking_shadowing(roughness, dot_nl);
    let microfacet_distribution = ocean_ggx_distribution(max(dot(n, halfway), 0.0), roughness);
    let geometric_attenuation = 1.0 / (1.0 + light_mask + view_mask);
    var attenuation = vec3<f32>(1.0);
    if (ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5) {
        attenuation = sun_shadow_transmission(input, n);
    }
    let specular = sun_radiance * (fresnel * microfacet_distribution * geometric_attenuation /
        (4.0 * dot_nv + 0.1) * attenuation);

    let sss_modifier = vec3<f32>(0.9, 1.15, 0.85);
    let sss_height = max(0.0, input.ocean_wave_height + 2.5)
        * pow(max(dot(light_dir, -view_dir), 0.0), 4.0)
        * pow(0.5 - 0.5 * dot(light_dir, n), 3.0);
    let sss_near = 0.5*pow(dot_nv, 2.0);
    let lambertian = 0.5*dot_nl;
    let water_diffuse = (sss_height + sss_near) * sss_modifier / (1.0 + light_mask) + vec3<f32>(lambertian);
    // Existing path multiplies the foam's albedo by its diffuse tint again.
    // The bundled comparison keeps the foam tint only in albedo, making its
    // direct and ambient light respond as a whitecap instead of muddy foam.
    // Albedo stays at or below the configured foam color (single tint, no
    // brightness boost): lit foam must not exceed a white surface in the same
    // light, and there is no tonemap to roll an overshoot off.
    let foam_color = ocean.foam_color.rgb * ocean.appearance_b.y;
    let foam_diffuse = select(foam_color, vec3<f32>(1.0), visual_mode > 0.5);
    let direct_diffuse = mix(water_diffuse, foam_diffuse, foam_factor)
        * (1.0 - fresnel) * attenuation * sun_radiance;

    // Keep the global water color control as a tint relative to its
    // default, while the authored texture supplies each pool's base color.
    let default_water_color = vec3<f32>(0.010022826, 0.01960665, 0.02721178);
    var body_color = select(ocean.water_color.rgb,
        material.ocean_color.rgb * ocean.water_color.rgb / default_water_color,
        authored_water && ocean.authored_plane.w < 0.5);
    if (ocean.appearance_b.x == 1.0 || ocean.appearance_b.x >= 2.5) {
        body_color = ocean.water_color.rgb;
    }
    // Both geometric and analytic ocean share the same captured scene and
    // Beer-Lambert optics. The exterior eligibility mask is handled by
    // ocean_mask_contains; do not use it to override water transmission.
    var body_opacity = select(0.0, material.ocean_color.a, authored_water);
    // The ocean optics capture now recognizes the same extended underwater
    // medium outside the BSP. Do NOT force exterior opacity to 1: that would
    // discard the fogged transmission and recreate the hard-colored rectangle.
    // The authored alpha blends against Beer-Lambert-attenuated background.
    // Generators remain live; clipmap vertex colors contain mesh metadata,
    // so their authored averages were resolved at upload instead.
    if (authored_water && (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        body_color *= clamp(wave_value(material.wave_funcs.x, material.wave_rgb, shader_stage_time()), 0.0, 1.0);
    }
    if (authored_water && (material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        body_opacity *= clamp(wave_value(material.wave_funcs.y, material.wave_alpha, shader_stage_time()), 0.0, 1.0);
    }
    let albedo = mix(body_color, foam_color, foam_factor);
    let environment = ocean_environment(input, n, view_dir, ibl_roughness);
    // Below: where the trace hits, the mirrored submerged scene replaces the
    // sky/planar/probe environment (r_underwaterReflections).
    var below_environment = environment;
    if (below) {
        let mirror = ocean_underwater_mirror(input.world_position, n, view_dir);
        below_environment = mix(environment, mirror.rgb, mirror.a);
    }
    let indirect = ocean_indirect_lighting(input, n, albedo);
    let local_lights = ocean_dynamic_lighting(input, n, view_dir, albedo, roughness);

    let dims = vec2<f32>(textureDimensions(ocean_scene));
    let uv = input.clip_position.xy / dims;
    let water_depth = dot(input.world_position - camera.camera_pos_time.xyz, camera.camera_forward.xyz);
    let undistorted_depth = textureLoad(ocean_scene_depth, vec2<i32>(input.clip_position.xy), 0).r;
    // Ocean optics encodes no finite receiver (map sky, Blue Water sky/clouds)
    // with the 1e6 linear-depth sentinel. In a submerged view this captured
    // background must transmit through the water surface, not be replaced by
    // an authored JKA water stage whose source texture happens to be opaque.
    // Keep Fresnel/total-internal-reflection and optical absorption intact.
    let sky_transmission_below = below && undistorted_depth >= 999999.0;
    let thickness = max(undistorted_depth - water_depth, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = n - vec3<f32>(0.0, select(1.0, -1.0, below), 0.0);
    let screen_normal = (camera.view_proj * vec4<f32>(tilt, 0.0)).xy * vec2<f32>(1.0,-1.0);
    let offset = clamp(screen_normal, vec2<f32>(-1.0), vec2<f32>(1.0)) * ocean_optics.params.y * edge * min(thickness / 64.0, 1.0);
    var refracted_uv = clamp(uv + offset, 0.5/dims, 1.0-0.5/dims);
    if (dist < 180.0 && metres_per_pixel < 0.75) {
        let sample_depth = textureLoad(ocean_scene_depth, vec2<i32>(refracted_uv*dims), 0).r;
        if (sample_depth <= water_depth + 1.0) { refracted_uv = uv; }
    } else {
        // At this footprint the refraction displacement is sub-pixel. Preserve
        // transparency with the captured scene but skip the second depth lookup.
        refracted_uv = uv;
    }
    // The capture already contains absorption for real scene receivers.
    // Missing receiver/sky pixels retain the captured background; forcing
    // raw fog RGB here only on sky-exterior pixels creates the visible
    // interior/extension color boundary (also in the analytic far tail).
    let transmission = textureSampleLevel(ocean_scene, ocean_scene_sampler, refracted_uv, 0.0).rgb;
    let surface_light = indirect + albedo * direct_diffuse + local_lights;
    // alphaGen/texture alpha controls how much lit water replaces the
    // transmitted scene. Fresnel and foam still use the FFT ocean response.
    // A/B against Godot's fully shaded body, rather than JKA's alpha-blended
    // authored map water. Ignore authored blending in this comparison mode.
    let opaque_body_test = ocean.appearance_b.x >= 1.5;
    if (opaque_body_test) { body_opacity = max(body_opacity, 0.95); }
    // The baseline respects JKA stage transparency verbatim. A/B mode offers
    // a lit water-body floor in promoted oceans; otherwise near-opaque foam
    // swims on top of largely unchanged gray scene capture.
    if (visual_mode > 0.5 && ocean.authored_plane.w > 0.5 && !below) {
        body_opacity = max(body_opacity, select(0.42, 0.72, visual_mode > 1.5));
    }
    // Authored alphas describe the above-water material. They must not turn
    // the sky into a solid water-colored ceiling when viewed from below.
    if (sky_transmission_below) { body_opacity = 0.0; }
    var body_transmission = mix(transmission, surface_light, clamp(body_opacity, 0.0, 1.0));
    // Authored framebuffer blends are meaningful only over the authored
    // geometry. Extending them onto sky would simply reintroduce sky pixels.
    let authored_blend = authored_water && material.ocean_waves.z > 0.0
        && !opaque_body_test && !sky_transmission_below;
    let factors = vec2<u32>(u32(max(material.ocean_waves.z-1.0,0.0)),u32(material.ocean_waves.w));
    var stage = vec4<f32>(0.0);
    if (authored_blend) {
        // Use only the CPU-analyzed mean. The original image and its tcMods
        // never appear on the promoted surface; FFT supplies all wave detail.
        let tint = body_color / max(material.ocean_color.rgb,vec3<f32>(0.0001));
        stage = vec4<f32>(material.ocean_blend_color.rgb*tint,body_opacity);
        body_transmission = ocean_authored_blend(stage,vec4<f32>(transmission,1.0),factors);
    }
    // Foam is matte: no mirror reflection or sun glint on whitecaps.
    let glossy = 1.0 - foam_factor;
    var color = body_transmission * (1.0-fresnel) * (1.0-foam_factor)
        + surface_light * foam_factor + (specular + environment * fresnel) * glossy;
    if (below) {
        // Reflected/surface light travels from the interface to the eye through water.
        let ratios = vec3<f32>(38.0/7.5, 38.0/22.0, 1.0);
        let t = exp2(-4.321928 * ratios * length(input.world_position-camera.camera_pos_time.xyz) / max(ocean_optics.fog.w, 1.0));
        let depth = max(input.world_position.y-camera.camera_pos_time.y, 0.0);
        let ambient = ocean_optics.fog.rgb * exp2(-4.321928 * ratios * depth / max(ocean_optics.params.x, 1.0));
        var below_body = mix(transmission, surface_light * t + ambient * (1.0-t), clamp(body_opacity, 0.0, 1.0));
        if (authored_blend) {
            below_body = ocean_authored_blend(vec4<f32>(stage.rgb*t,stage.a),vec4<f32>(transmission,1.0),factors);
        }
        color = below_body * (1.0-fresnel) * (1.0-foam_factor)
            + (surface_light * foam_factor + (specular + below_environment * fresnel) * glossy) * t
            + ambient * (1.0-t) * (fresnel + (1.0-fresnel)*foam_factor);
    }
    return vec4<f32>(color, 1.0);
}

// Original sun is a known RGB *direction* from q3map_sun/q3map_sunExt.
// The sun's authored intensity is not a calibrated linear-lightmap energy value.
// The decomposition is constrained by local baked-shadow samples rather than
// independent RGB clamps against an arbitrary (0.10,0.10,0.10) black floor.
// @djk-include lighting/baked.wgsl#baked_luminance

// A low-end estimate of indirect irradiance near the receiver. Lightmap texels
// rather than adjacent SCREEN pixels make this stable with camera movement.
// Samples remain within the same bound texture, but may cross chart borders:
// therefore this is a soft limiter, not a claimed lightmap reconstruction.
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
// @djk-include lighting/baked.wgsl#light_bsp_surface

// fs_ocean's clipmap surface: shade_surface's shared prelude (snow normal,
// mirror clip) and the GodotOcean clipmap material.
fn ocean_shade_surface(vertex: VertexOut, front: bool) -> vec4<f32> {
    var input = vertex;
    let classic_flags = select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    if (ninja_snow) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        input.world_normal = snow.normal;
    }
    if (ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0) {
        discard;
    }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return vec4<f32>(vec3<f32>(0.035) + runtime_dynamic_light_debug(input), 1.0);
    }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let coastal=sample_coastal(vec3<f32>(input.ocean_uv_m.x*units_per_meter,
        ocean.spray_planes[0].x,input.ocean_uv_m.y*units_per_meter));
    if (coastal.field.w>0.999 && coastal.field.y<0.02) {discard;}
    if (!ocean_mask_contains(i32(round(input.ocean_vertex)) - 2, input.ocean_uv_m * units_per_meter)) {
        discard;
    }
    // The ocean pipeline never uses the fs_main_legacy_fog entry, so this
    // is the only place Legacy fog reaches the GodotOcean surface. It is
    // compiled only into Legacy fog world variants.
    let ocean_color = ocean_surface_sample(input, !front);
    // Numeric foam diagnostics must not be washed out by map fog.
    if (ENABLE_LEGACY_FOG && ocean.appearance_b.w < 0.5) {
        return apply_ocean_legacy_fog(ocean_color, input.world_position, input.shell_fog.y);
    }
    return ocean_color;
}

fn shade_surface(vertex: VertexOut, front: bool) -> vec4<f32> {
    var input = vertex;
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
    if (ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0) {
        discard;
    }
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
    let surface_uv = vanilla_wake_uv(parallax_uv(input, shared_frame), wake_slope);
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
        // Collapse multi-stage materials to one neutral opaque receiver. Alpha
        // test above remains respected, but textures/static lighting do not.
        if (!opaque_stage) {
            discard;
        }
        var debug_light = vec3<f32>(0.0);
        if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
            debug_light = runtime_dynamic_light_debug(input);
        }
        return vec4<f32>(vec3<f32>(0.035) + debug_light, base.a);
    }
    let weather = weather_surface_response(input);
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
    var shared_pbr = default_pbr_surface(input, albedo, weather);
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
    // base-texture × lightmap path. Explicit JKA shader scripts render their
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
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.ocean_uv_m);
        base = vec4<f32>(base.rgb * static_ao, base.a);
    }
    if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u) {
        base = vec4<f32>(base.rgb + reflection_probe_specular(input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
    if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u) {
        // When direct sun is added explicitly, its visibility already casts
        // shadows. Legacy mode instead darkens the existing baked illumination.
        if (lighting_settings.runtime_sun_radiance.w < 0.5 && !static_sun_lightmap_receiver(input)) {
        let shadow_rgb = sun_shadow_transmission(input, input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = vec4<f32>(base.rgb * (vec3<f32>(1.0) - shadow_strength * (vec3<f32>(1.0) - shadow_rgb)), base.a);
        }
        // The RC diffuse bounce already contains source visibility; do not
        // darken it a second time with the direct-sun shadow factor above.
        if (ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 1.5) {
            base = vec4<f32>(base.rgb + voxel_probe_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u {
            if cached_world_debug_mode() == 3u { return vec4<f32>(cached_world_debug_coverage(input), base.a); }
            return vec4<f32>(cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_CACHED_WORLD_GI && cached_world_grid().x != 0u) {
            base = vec4<f32>(base.rgb + cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        // Projected cloud shadows are applied once to the fully composited scene
        // in post.wgsl. Keeping them out of individual legacy material stages
        // avoids shader-dependent holes and prevents multipass surfaces from
        // receiving a different result than otherwise-identical neighbours.
        if (ENABLE_VERTEX_DLIGHTS) {
            base = vec4<f32>(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if (ENABLE_LEGACY_DLIGHTS) {
            let projected_lighting = legacy_dynamic_light(input);
            base = vec4<f32>(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
        if ((material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
            // Added once in this material's `$lightmap` stage instead.
        } else if (ENABLE_PBR && has_pbr_brdf_map) {
            base = vec4<f32>(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        } else {
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = vec4<f32>(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
    } else if (explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
        // Multi-stage JKA shaders (opaque base, alpha-blended texture, then a
        // `$lightmap` filter stage) overwrite or scale whatever an earlier stage
        // added, so point/RT lights added in the base stage never survive. The
        // lightmap stage is the one every later or earlier texture stage is
        // multiplied by: albedo * (lightmap + light) == albedo * lightmap +
        // albedo * light, which is exactly an additive local light.
        let stage_light = clustered_dynamic_light_legacy(input, weather);
        base = vec4<f32>(base.rgb + stage_light.diffuse_factor, base.a);
    }
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {
        // q3map2 `_minlight` is a floor on static surface lighting, using the
        // same worldspawn `_color` as `_ambient`. Applying it here after the
        // q3map point-light accumulation reproduces that minimum in normalized
        // lightmap space.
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

@fragment fn fs_legacy_dlight_pass(
    input: VertexOut,
    @builtin(front_facing) _front: bool,
) -> @location(0) vec4<f32> {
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

fn legacy_constant_sample(texel: vec4<f32>, rgb: vec3<f32>, encoded_tint: bool) -> vec4<f32> {
    if (encoded_tint) {
        // Vanilla stores rgbGen const in bytes and modulates the encoded texel.
        // Decode for the remaining linear lighting and fog before output encoding.
        let tint = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0;
        return vec4<f32>(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}

// header.w ENCODED_MODULATION: a non-identity rgbGen stage whose bind group
// holds the raw-byte (non-sRGB) view of its image, so base_texture samples the
// stored encoded texel. TaystJK ComputeColors + GL_MODULATE multiply those
// bytes by the rgbGen bytes; decode that product once for the linear scene.
// @djk-include materials/legacy_color.wgsl#encoded_modulation_stage
// @djk-include materials/legacy_color.wgsl#legacy_encoded_modulate
// Linear readers of base_texture (modern lighting, debug paths) on such a stage.
// @djk-include materials/legacy_color.wgsl#base_texel_linear

// @djk-include materials/legacy_color.wgsl#classic_three_stage_rgb

@fragment fn fs_legacy_srgb_three_stage(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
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
    let shaded_base = shade_surface(input, front);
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


@fragment fn fs_additive_fused2(input: AdditiveVertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 2u);
}
@fragment fn fs_additive_fused3(input: AdditiveVertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) {
        return competitive_one_stage(input.uv);
    }
    if (ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_fog.x, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u))) { discard; }
    return additive_fused_contributions(input, 3u);
}
// Secondary views have no matching transmission capture. Main-view glass
// uses the dedicated shared shader, independent of world shader family.
fn promoted_glass(input: VertexOut, front: bool) -> vec4<f32> {
    let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
    let facing = abs(dot(normalize(input.world_normal), to_eye));
    let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
    return vec4<f32>(mix(vec3<f32>(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
}

// Debug only. The vertex path has already applied the FFT, swell, coastal,
// interaction, horizontal, distance and edge displacement; this is its actual
// rasterized world-space position, interpolated across the visible triangle.
// It does NOT claim to be a camera-XZ wave-height probe.
fn hybrid_rendered_mesh_debug(input: VertexOut) -> vec4<f32> {
    let delta = input.world_position.y - camera.camera_pos_time.y;
    if (abs(delta) <= 8.0) { return vec4<f32>(1.0, 0.82, 0.02, 1.0); }
    if (delta > 0.0) { return vec4<f32>(0.02, 0.92, 0.19, 1.0); }
    return vec4<f32>(0.98, 0.08, 0.08, 1.0);
}

// Competitive A/B: a deliberate short-circuit before authored material
// shading. Modes 11/12 use the prepared first BSP stage, retaining textured
// alpha-test silhouettes where required. No lightmap, PBR, fog or stage fusion.
// @djk-include materials/legacy_color.wgsl#competitive_one_stage
// @djk-include materials/pbr_surface.wgsl#material_map_debug

@fragment fn fs_main(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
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
        return promoted_glass(input, front);
    }
    let shaded = shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}

@fragment fn fs_main_legacy_fog(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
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
        return promoted_glass(input, front);
    }
    let shaded = shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_fog_output(apply_jump_shade(shaded, input.world_position), input.world_position, input.clip_position.xy, input.shell_fog.y);
}

// The reserved ocean pipeline's fragment entry (never fs_main_legacy_fog:
// ocean_shade_surface applies Legacy fog itself).
@fragment fn fs_ocean(input: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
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
    if (input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0) {
        return hybrid_rendered_mesh_debug(input);
    }
    let shaded = ocean_shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}

@fragment fn fs_legacy_fog_pass(input: VertexOut, @builtin(front_facing) _front: bool) -> @location(0) vec4<f32> {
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
// tr_sky.cpp draws the outer box with glColor3f(identityLight); pre-compensate the output
// overbright gain. Bit 17: JK2 SDR (encoded-space halve), bit 18: linear halve.
// @djk-include geometry/sky.wgsl#outer_sky_identity_light
// @djk-include geometry/sky.wgsl#sample_outer_sky

// While the sky-extension ocean is active (r_oceanSkyExtend on and the camera's
// PVS sees the water) a map with an authored water/vertical-sky contact uses a
// black lower sky hemisphere.
// This is an angular horizon test in JKA Z-up, NOT a water height/depth test.
// Camera render_flags.y bit 16 is set per frame from the extension gate.
fn ocean_connected_sky_below_horizon(direction_z: f32) -> bool {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

@fragment fn fs_sky_outer(input: VertexOut) -> @location(0) vec4<f32> {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return vec4<f32>(0.012, 0.012, 0.012, 1.0);
    }
    let direction = vec3<f32>(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(direction.z)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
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
    if (ocean_connected_sky_below_horizon(raw_direction.z)) {
        // Clouds may be blended/additive: suppress rather than write an
        // opaque black cloud stage over the already black outer sky.
        if (material_tc_gen() == 4u || (material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) { discard; }
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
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
    @location(1) direction_z: f32, // JKA Z-up, interpolated on each sky face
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
    let direction = sky_box_direction(face, pq.x, pq.y);
    out.clip_position = sky_box_clip(direction);
    out.uv = vec2<f32>((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    out.direction_z = direction.z;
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
    @location(2) direction_z: f32,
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
    out.direction_z = d.z;
    return out;
}

@fragment fn fs_sky_cloud(input: SkyCloudOut) -> @location(0) vec4<f32> {
    if (ocean_connected_sky_below_horizon(input.direction_z)) { discard; }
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
// @djk-include geometry/sky.wgsl#sky_box_uv
fn sky_box_color(input: SkyBoxOut, color: vec4<f32>) -> vec4<f32> {
    if (ocean_connected_sky_below_horizon(input.direction_z)) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    // Reuse the exact OpenJK/JK2 overbright compensation and vanilla sky tint
    // of the world-sky path, including the authored cloud box.
    return outer_sky_identity_light(color);
}
@fragment fn fs_sky_box_rt(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_rt, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_bk(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_bk, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_lf(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_lf, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_ft(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_ft, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_up(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_up, sky_sampler, sky_box_uv(input.uv))); }
@fragment fn fs_sky_box_dn(input: SkyBoxOut) -> @location(0) vec4<f32> { return sky_box_color(input, textureSample(sky_dn, sky_sampler, sky_box_uv(input.uv))); }

// Phase 2: mesh-free continuation outside the camera-relative displaced grid.
// A single fullscreen triangle produces world-space intersections with the
// promoted water plane. No enormous BSP mesh, CPU tessellation, or far LOD
// update is needed. This entrypoint has its own lazy PSO, compiled only when
// r_oceanSkyExtend=2, and reuses the SAME per-pool material/FFT/optics bindings.
struct OceanFarVertex {
    @builtin(position) position: vec4<f32>,
};

@vertex fn vs_ocean_far(@builtin(vertex_index) i: u32) -> OceanFarVertex {
    var output: OceanFarVertex;
    // Standard oversize fullscreen triangle, no vertex buffer.
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    output.position = vec4<f32>(corner * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    return output;
}

struct OceanFarFragment {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment fn fs_ocean_far(pixel: OceanFarVertex) -> OceanFarFragment {
    // The inverse view-projection is already in the optical capture uniform,
    // updated using this exact frame's (possibly TAA-jittered) view matrix.
    let dimensions = vec2<f32>(textureDimensions(ocean_scene));
    let ndc = vec2<f32>(pixel.position.x / dimensions.x * 2.0 - 1.0,
        1.0 - pixel.position.y / dimensions.y * 2.0);
    // Reverse-Z perspective: avoid exactly 0 at the infinite far plane where
    // inverse projection produces homogeneous w=0.
    let a = ocean_optics.inverse_view_projection * vec4<f32>(ndc, 0.75, 1.0);
    let b = ocean_optics.inverse_view_projection * vec4<f32>(ndc, 0.25, 1.0);
    let ray = normalize(b.xyz / b.w - a.xyz / a.w);
    let eye = camera.camera_pos_time.xyz;
    let sea_height = ocean.spray_planes[0].x; // promoted BSP pool plane; Y up
    if (abs(ray.y) < 1.0e-7) { discard; }
    let distance_to_plane = (sea_height - eye.y) / ray.y;
    if (distance_to_plane <= 0.0) { discard; }
    let world = eye + ray * distance_to_plane;

    // The clipmap's current outermost *drawn* ring, not a made-up extension
    // distance or the original BSP footprint. For a square projected grid,
    // max(abs(dx),abs(dz)) is the matching exterior coverage predicate.
    let radius = ocean.appearance_c.w;
    // The mesh edge and this per-pixel test are two independent evaluations of the
    // same square, so a one-pixel line can fall between them and show the clear
    // colour. With the seam flattened (the edge flatten) the mesh is nearly flat
    // there, so start half an outer cell inside it and let the depth test pick.
    let edge_mode = floor(ocean.appearance_a.w);
    var seam_overlap = 0.0;
    if (radius > 0.0 && edge_mode == 1.0) {
        seam_overlap = 0.5 * min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    }
    if (radius <= 0.0 || max(abs(world.x-ocean.clipmap.x),
        abs(world.z-ocean.clipmap.y)) < radius - seam_overlap) { discard; }
    let pool_slot = i32(round(ocean.spray_planes[0].z));
    if (!ocean_mask_contains(pool_slot, world.xz)) { discard; }

    let projected = camera.view_proj * vec4<f32>(world, 1.0);
    // Reverse-Z maps the far horizon toward zero. Clamp the infinite part
    // just above sky clear depth (0), retaining foreground depth occlusion.
    let depth = clamp(projected.z / projected.w, 0.000001, 1.0);

    // Feed the existing physical/optical water shading with reconstructed
    // fragment inputs. Exterior shading already bypasses coastal bathymetry.
    var surface: VertexOut;
    surface.clip_position = pixel.position;
    surface.uv = vec2<f32>(0.0);
    surface.lightmap_uv = vec2<f32>(0.0);
    surface.color = vec4<f32>(1.0);
    surface.sky_dir_ao = vec4<f32>(world-eye, 0.0);
    surface.world_position = world;
    surface.world_normal = vec3<f32>(0.0, 1.0, 0.0);
    surface.shell_kind = 0u;
    surface.shell_fog = vec2<f32>(0.0, local_fog_row(world));
    surface.ocean_wave_height = 0.0;
    surface.ocean_uv_m = world.xz / max(ocean.ocean_info.z, 0.001);
    surface.ocean_vertex = 2.0 + f32(pool_slot);
    surface.pbr_lightgrid_direction = vec4<f32>(0.0);
    surface.pbr_lightgrid_lighting = vec4<f32>(0.0);
    surface.vertex_dlight = vec3<f32>(0.0);
    surface.legacy_dlight_bits = 0u;

    var result: OceanFarFragment;
    // Keep analytic pixels on the same material, optics and fog path as the
    // displaced mesh.
    let shaded = shade_surface(surface, eye.y >= sea_height);
    result.color = legacy_rgb_output(apply_jump_shade(shaded, world));
    result.depth = depth;
    return result;
}
